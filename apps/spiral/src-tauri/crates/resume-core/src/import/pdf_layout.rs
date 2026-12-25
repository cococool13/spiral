//! Reading order from glyph positions, not from the content stream.
//!
//! A PDF stores characters in whatever order the writer emitted them. Two
//! columns often interleave — a line from the left, a line from the right —
//! and `extract_text` prints that stream. This module collects each character
//! with its page position and rebuilds the order a person would read: top to
//! bottom, and when the page is two independent columns, the left column then
//! the right. Dates sitting on the same line as a title stay on that line.

use crate::parse_text::{has_dates, has_only_dates, join_wrapped, known_heading, looks_bulleted};
use pdf_extract::{output_doc, Document, MediaBox, OutputDev, OutputError, Transform};

/// A second column starts near the middle of the page. Dates and a
/// right-aligned contact sit past this, on the same row as the heading.
const FLUSH_RIGHT: f64 = 0.62;
const COLUMN_LEFT: f64 = 0.42;
const COLUMN_RIGHT: f64 = 0.48;
/// Fraction of font size. Farther in y than this is a new line.
const LINE_Y: f64 = 0.65;
/// Fraction of font size. Close enough in y to still be the same row.
const SAME_ROW_Y: f64 = 0.4;
/// A jump this many font-sizes right, still on the row, is the other column.
const COLUMN_GAP: f64 = 4.5;
const MIN_ADVANCE: f64 = 8.0;
/// Header lines sit this many page points above both columns.
const HEADER_GAP: f64 = 4.0;
/// Fraction of font size. More space than this divides a header from a column.
const HEADER_BREAK: f64 = 2.0;
/// Fraction of font size. The most two lines of one bullet are apart.
const LEADING: f64 = 2.2;
/// Fraction of font size. Lines that start this close together are aligned.
const ALIGNED: f64 = 0.4;
const MIN_PAGE_FOR_COLUMNS: f64 = 80.0;
const MIN_GUTTER: f64 = 18.0;
/// Gap between glyph boxes that inserts a space.
const LETTER_GAP: f64 = 0.1;

#[derive(Debug)]
struct Glyph {
    x: f64,
    y: f64,
    w: f64,
    size: f64,
    ch: String,
}

#[derive(Debug)]
struct Line {
    y: f64,
    x0: f64,
    x1: f64,
    /// Where the words start, past any bullet mark.
    text_x: f64,
    size: f64,
    text: String,
}

struct Page {
    width: f64,
    glyphs: Vec<Glyph>,
}

struct Collector {
    pages: Vec<Page>,
    flip: Transform,
}

impl Collector {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            flip: Transform::identity(),
        }
    }
}

impl OutputDev for Collector {
    fn begin_page(
        &mut self,
        _page_num: u32,
        media_box: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.flip = Transform::row_major(1., 0., 0., -1., 0., media_box.ury - media_box.lly);
        self.pages.push(Page {
            width: (media_box.urx - media_box.llx).max(1.0),
            glyphs: Vec::new(),
        });
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        ch: &str,
    ) -> Result<(), OutputError> {
        if ch.is_empty() || ch == "\n" || ch == "\r" {
            return Ok(());
        }
        let Some(page) = self.pages.last_mut() else {
            return Ok(());
        };
        let position = trm.post_transform(&self.flip);
        // `trm` holds the page scale but not the font size.
        let size = (trm.m21.hypot(trm.m22) * font_size).abs().max(1.0);
        page.glyphs.push(Glyph {
            x: position.m31,
            y: position.m32,
            w: (width * trm.m11.hypot(trm.m12) * font_size).abs(),
            size,
            ch: ch.to_string(),
        });
        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

pub fn text_from_positions(bytes: &[u8]) -> Result<String, OutputError> {
    let mut collector = Collector::new();
    let doc = Document::load_mem(bytes)?;
    output_doc(&doc, &mut collector)?;
    Ok(pages_to_text(&collector.pages))
}

fn pages_to_text(pages: &[Page]) -> String {
    pages
        .iter()
        .map(|page| reading_order(&cluster_lines(&page.glyphs, page.width), page.width))
        .filter(|page| !page.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn cluster_lines(glyphs: &[Glyph], page_width: f64) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut current: Vec<&Glyph> = Vec::new();
    let mut last_end = f64::NEG_INFINITY;
    let mut last_y = f64::NAN;
    for glyph in glyphs {
        if !current.is_empty() && starts_new_line(glyph, last_end, last_y, page_width) {
            lines.push(line_from_stream(&current));
            current.clear();
        }
        current.push(glyph);
        last_end = glyph.x + glyph.w;
        last_y = glyph.y;
    }
    if !current.is_empty() {
        lines.push(line_from_stream(&current));
    }
    lines
}

fn starts_new_line(glyph: &Glyph, last_end: f64, last_y: f64, page_width: f64) -> bool {
    let size = glyph.size.max(1.0);
    let y_jump = (glyph.y - last_y).abs();
    if y_jump > size * LINE_Y {
        return true;
    }
    if glyph.x < last_end && y_jump > size * SAME_ROW_Y {
        return true;
    }
    let jumped_right =
        glyph.x - last_end > size.max(MIN_ADVANCE) * COLUMN_GAP && y_jump <= size * SAME_ROW_Y;
    jumped_right && glyph.x <= page_width * FLUSH_RIGHT
}

fn line_from_stream(glyphs: &[&Glyph]) -> Line {
    let mut text = String::new();
    for (i, glyph) in glyphs.iter().enumerate() {
        if i > 0 && !glyph.ch.chars().all(char::is_whitespace) {
            let prev = glyphs[i - 1];
            if !prev.ch.chars().all(char::is_whitespace)
                && box_gap(prev, glyph) > glyph.size * LETTER_GAP
            {
                text.push(' ');
            }
        }
        if glyph.ch.chars().all(char::is_whitespace) {
            if !text.ends_with(' ') {
                text.push(' ');
            }
        } else {
            text.push_str(&glyph.ch);
        }
    }
    let x0 = glyphs.iter().map(|g| g.x).fold(f64::INFINITY, f64::min);
    Line {
        y: glyphs.iter().map(|g| g.y).sum::<f64>() / glyphs.len() as f64,
        x0,
        x1: glyphs
            .iter()
            .filter(|g| !g.ch.trim().is_empty())
            .map(|g| g.x + g.w)
            .fold(x0, f64::max),
        text_x: glyphs
            .iter()
            .skip(1)
            .find(|g| g.ch.contains(char::is_alphanumeric))
            .map_or(x0, |g| g.x),
        size: glyphs.iter().map(|g| g.size).fold(0.0, f64::max),
        text: text.trim().to_string(),
    }
}

fn box_gap(a: &Glyph, b: &Glyph) -> f64 {
    (b.x - (a.x + a.w)).max(a.x - (b.x + b.w)).max(0.0)
}

fn reading_order(lines: &[Line], page_width: f64) -> String {
    let lines: Vec<&Line> = lines.iter().filter(|line| !line.text.is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let Some(gutter) = gutter_between_columns(&lines, page_width) else {
        return join_by_y(&lines);
    };
    let (left, right): (Vec<&Line>, Vec<&Line>) =
        lines.iter().copied().partition(|line| line.x0 < gutter);
    let body_y = first_y(&left).max(first_y(&right));
    let (mut header, mut right): (Vec<&Line>, Vec<&Line>) = right
        .into_iter()
        .partition(|line| line.y < body_y - HEADER_GAP);
    // Lines above the left column that run straight on into the right one are
    // the top of that column, which simply starts higher.
    let last = header.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y));
    let is_column_top = last
        .is_some_and(|last| first_y(&right) - last.y <= last.size * HEADER_BREAK)
        || header.iter().any(|line| known_heading(&line.text));
    if is_column_top {
        right.append(&mut header);
    }
    [join_by_y(&header), join_by_y(&left), join_by_y(&right)]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn gutter_between_columns(lines: &[&Line], page_width: f64) -> Option<f64> {
    if lines.len() < 4 || page_width < MIN_PAGE_FOR_COLUMNS {
        return None;
    }
    let left: Vec<f64> = lines
        .iter()
        .map(|line| line.x0)
        .filter(|&x| x < page_width * COLUMN_LEFT)
        .collect();
    let right: Vec<f64> = lines
        .iter()
        .map(|line| line.x0)
        .filter(|&x| x > page_width * COLUMN_RIGHT)
        .collect();
    if left.len() < 2 || right.len() < 2 {
        return None;
    }
    let left_max = left.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let right_min = right.iter().copied().fold(f64::INFINITY, f64::min);
    if right_min - left_max < MIN_GUTTER {
        return None;
    }
    if right_min > page_width * FLUSH_RIGHT {
        return None;
    }
    Some((left_max + right_min) / 2.0)
}

fn first_y(lines: &[&Line]) -> f64 {
    lines
        .iter()
        .map(|line| line.y)
        .fold(f64::INFINITY, f64::min)
}

fn join_by_y(lines: &[&Line]) -> String {
    let mut ordered = lines.to_vec();
    ordered.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x0.total_cmp(&b.x0)));
    rejoin_bullets(&ordered).join("\n")
}

/// Puts a bullet the page wrapped back on one line.
///
/// Three things have to agree: the line hangs under the words of the bullet
/// and further in than the headings, it follows at the same size and spacing,
/// and its first word would not have fitted on the line above. Bullets set any
/// other way are left for `parse_text` to judge by their words.
fn rejoin_bullets(lines: &[&Line]) -> Vec<String> {
    let aligned = |x: f64, line: &Line| (line.x0 - x).abs() <= line.size * ALIGNED;
    let is_mark = |line: &Line| !line.text.contains(char::is_alphanumeric);
    // Where the words of the bullet a line belongs to start, if it has one.
    let mut hangs: Vec<Option<f64>> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let above = i.checked_sub(1).map(|i| lines[i]);
        hangs.push(if looks_bulleted(&line.text) {
            (!is_mark(line)).then_some(line.text_x)
        } else if above.is_some_and(|above| {
            looks_bulleted(&above.text)
                && is_mark(above)
                && (line.y - above.y).abs() <= line.size * LINE_Y
        }) {
            Some(line.x0)
        } else {
            above
                .and(hangs.last().copied().flatten())
                .filter(|&x| aligned(x, line))
        });
    }
    let margin = lines
        .iter()
        .zip(&hangs)
        .filter(|(line, _)| !looks_bulleted(&line.text))
        .map(|(line, _)| line.x0)
        .fold(f64::INFINITY, f64::min);
    let right = lines
        .iter()
        .zip(&hangs)
        .filter(|(_, hang)| hang.is_some())
        .map(|(line, _)| line.x1)
        .fold(f64::NEG_INFINITY, f64::max);

    let mut out: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let wraps = i > 0 && !looks_bulleted(&line.text) && hangs[i].is_some() && {
            let above = lines[i - 1];
            let letters = line.text.chars().count() as f64;
            let first = line.text.split(' ').next().unwrap_or("").chars().count() as f64;
            let first_width = (line.x1 - line.x0) * first / letters;
            let step = line.y - above.y;
            !is_mark(above)
                && line.x0 > margin + line.size * ALIGNED
                && step > line.size * LINE_Y
                && step <= line.size * LEADING
                && (line.size - above.size).abs() <= line.size * 0.1
                && above.x1 + first_width >= right - line.size * 0.5
                && !has_dates(&line.text)
                && !known_heading(&line.text)
                && !lines
                    .get(i + 1)
                    .is_some_and(|next| has_only_dates(&next.text))
        };
        if wraps {
            let whole = out.pop().expect("a line above was pushed");
            out.push(join_wrapped(&whole, &line.text));
        } else {
            out.push(line.text.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(y: f64, x0: f64, text: &str) -> Line {
        Line {
            y,
            x0,
            x1: x0 + text.chars().count() as f64 * 5.0,
            text_x: match text.find(char::is_alphanumeric) {
                Some(at) if at > 0 => x0 + 10.0,
                _ => x0,
            },
            size: 11.0,
            text: text.to_string(),
        }
    }

    fn glyph(x: f64, y: f64, ch: &str) -> Glyph {
        Glyph {
            x,
            y,
            w: 6.0,
            size: 11.0,
            ch: ch.to_string(),
        }
    }

    #[test]
    fn a_single_column_reads_top_to_bottom() {
        let lines = [
            line(10.0, 50.0, "Ada Lovelace"),
            line(30.0, 50.0, "EXPERIENCE"),
            line(50.0, 50.0, "Analyst, Admiralty Jan 2021"),
            line(70.0, 50.0, "Wrote the first algorithm"),
        ];
        let refs: Vec<&Line> = lines.iter().collect();
        let text = reading_order(&lines, 612.0);
        assert_eq!(
            text,
            "Ada Lovelace\nEXPERIENCE\nAnalyst, Admiralty Jan 2021\nWrote the first algorithm"
        );
        assert!(gutter_between_columns(&refs, 612.0).is_none());
    }

    #[test]
    fn two_independent_columns_read_left_then_right() {
        let lines = [
            line(10.0, 40.0, "Ada Lovelace"),
            line(40.0, 40.0, "EXPERIENCE"),
            line(40.0, 320.0, "SKILLS"),
            line(60.0, 40.0, "Analyst, Admiralty"),
            line(60.0, 320.0, "Rust, Analysis"),
            line(80.0, 40.0, "Wrote the first algorithm"),
            line(80.0, 320.0, "Python"),
        ];
        let text = reading_order(&lines, 612.0);
        let experience = text.find("EXPERIENCE").unwrap();
        let algorithm = text.find("Wrote the first algorithm").unwrap();
        let skills = text.find("SKILLS").unwrap();
        let rust = text.find("Rust").unwrap();
        assert!(
            experience < algorithm && algorithm < skills && skills < rust,
            "interleaved:\n{text}"
        );
        assert!(text.contains("Ada Lovelace"));
    }

    #[test]
    fn a_flush_right_date_stays_on_the_heading_line() {
        let glyphs = [
            glyph(50.0, 100.0, "A"),
            glyph(56.0, 100.0, "n"),
            glyph(430.0, 100.0, "2"),
            glyph(436.0, 100.0, "0"),
        ];
        let lines = cluster_lines(&glyphs, 612.0);
        assert_eq!(
            lines.len(),
            1,
            "flush-right date split off: {:?}",
            lines.iter().map(|l| &l.text).collect::<Vec<_>>()
        );
        assert!(lines[0].text.contains('A') && lines[0].text.contains('2'));
    }

    #[test]
    fn a_mid_page_jump_starts_the_other_column() {
        let glyphs = [
            glyph(50.0, 100.0, "L"),
            glyph(56.0, 100.0, "e"),
            glyph(62.0, 100.0, "f"),
            glyph(68.0, 100.0, "t"),
            glyph(320.0, 100.0, "R"),
            glyph(326.0, 100.0, "t"),
        ];
        let lines = cluster_lines(&glyphs, 612.0);
        assert_eq!(
            lines.len(),
            2,
            "mid-page jump stayed one line: {:?}",
            lines.iter().map(|l| &l.text).collect::<Vec<_>>()
        );
    }

    /// Chrome draws a page at 0.24 scale with 50-unit type, which is 12 points.
    #[test]
    fn a_scaled_page_keeps_its_lines_apart() {
        let mut collector = Collector::new();
        let page = MediaBox {
            llx: 0.0,
            lly: 0.0,
            urx: 612.0,
            ury: 792.0,
        };
        collector.begin_page(1, &page, None).unwrap();
        for (y, text) in [(700.0, "Ada"), (685.0, "London")] {
            for (i, ch) in text.chars().enumerate() {
                let at = Transform::row_major(0.24, 0.0, 0.0, 0.24, 50.0 + i as f64 * 6.0, y);
                collector
                    .output_character(&at, 0.5, 0.0, 50.0, &ch.to_string())
                    .unwrap();
            }
        }
        let glyph = &collector.pages[0].glyphs[0];
        assert!((glyph.size - 12.0).abs() < 0.01 && (glyph.w - 6.0).abs() < 0.01);
        assert_eq!(pages_to_text(&collector.pages), "Ada\nLondon");
    }

    #[test]
    fn a_header_right_of_the_gutter_is_read_before_both_columns() {
        let lines = [
            line(10.0, 300.0, "Ada Lovelace"),
            line(24.0, 300.0, "ada@example.com"),
            line(60.0, 40.0, "EXPERIENCE"),
            line(60.0, 320.0, "SKILLS"),
            line(75.0, 40.0, "Analyst, Admiralty"),
            line(75.0, 320.0, "Rust"),
        ];
        assert_eq!(
            reading_order(&lines, 612.0),
            "Ada Lovelace\nada@example.com\nEXPERIENCE\nAnalyst, Admiralty\nSKILLS\nRust"
        );
    }

    #[test]
    fn a_right_column_that_starts_higher_is_not_a_header() {
        for first in ["SKILLS", "Rust"] {
            let lines = [
                line(40.0, 320.0, first),
                line(55.0, 320.0, "Python"),
                line(60.0, 40.0, "EXPERIENCE"),
                line(70.0, 320.0, "Notation"),
                line(75.0, 40.0, "Analyst, Admiralty"),
            ];
            assert_eq!(
                reading_order(&lines, 612.0),
                format!("EXPERIENCE\nAnalyst, Admiralty\n{first}\nPython\nNotation")
            );
        }
    }

    #[test]
    fn a_line_hanging_under_a_full_bullet_is_the_rest_of_it() {
        let lines = [
            line(10.0, 50.0, "Analyst, Admiralty"),
            line(25.0, 55.0, "• Moved the reporting tables to Babbage"),
            line(40.0, 65.0, "Analytical Engines"),
            line(55.0, 55.0, "• Checked it"),
            line(70.0, 50.0, "Intern, Works"),
        ];
        assert_eq!(
            reading_order(&lines, 612.0),
            "Analyst, Admiralty\n• Moved the reporting tables to Babbage Analytical Engines\n• Checked it\nIntern, Works"
        );
    }

    /// The same words, once with room left on the line above and once level
    /// with the headings: neither shows that the page broke the line.
    #[test]
    fn a_line_after_a_bullet_stays_apart_without_the_layout_to_join_it() {
        for (above, x0) in [
            ("• Checked it", 65.0),
            ("• Moved the reporting tables to Babbage", 50.0),
        ] {
            let lines = [
                line(10.0, 50.0, "Analyst, Admiralty"),
                line(25.0, 55.0, above),
                line(40.0, x0, "Intern, Works"),
                line(55.0, 55.0, "• Filed the reporting tables for Babbage"),
            ];
            assert!(reading_order(&lines, 612.0).contains("\nIntern, Works\n"));
        }
    }
}
