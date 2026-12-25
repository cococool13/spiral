//! Raw text into the lines the rest of the parser works on.
//!
//! Everything here repairs how the text arrived rather than reading what it
//! says: markdown markers, bullet glyphs stranded on their own line, headings
//! welded to the entry beside them, and the furniture a page prints.

use super::headings::{all_caps_needles, heading_key, heading_of};
use regex::Regex;
use std::sync::OnceLock;

/// Marks that are a bullet even alone on a line — a row of dashes is a rule,
/// not a marker.
pub(super) const LONE_MARKS: [char; 10] = ['•', '▸', '►', '▪', '▫', '◦', '●', '‣', '∙', '\u{f0b7}'];

/// Glyphs that are a bullet wherever they appear. A PDF laid out in columns
/// hands back "Analyst • Wrote the first algorithm• Cut turnaround to 2 days"
/// as one line, because the two columns share a baseline. Cutting at these
/// puts the bullets back. A hyphen and an interpunct are deliberately absent:
/// both appear inside ordinary sentences.
pub(super) const INLINE_MARKS: [char; 7] = ['•', '▸', '►', '▪', '‣', '●', '\u{f0b7}'];

pub(super) fn split_inline_bullets(line: &str) -> Vec<String> {
    if !line.chars().skip(1).any(|c| INLINE_MARKS.contains(&c)) {
        return vec![line.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for (index, c) in line.chars().enumerate() {
        if index > 0 && INLINE_MARKS.contains(&c) {
            let head = current.trim().to_string();
            if !head.is_empty() {
                out.push(head);
            }
            current = String::new();
        }
        current.push(c);
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

/// A capital letter that starts an ordinary word, as in "University". "USA"
/// has none, which is what keeps "SkillsUSA" whole.
fn starts_a_word(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_uppercase) && chars.next().is_some_and(char::is_lowercase)
}

fn is_all_caps(text: &str) -> bool {
    !text.contains(char::is_lowercase)
}

/// "EDUCATIONUniversity of London" — a heading in a left rail, extracted onto
/// the same line as the entry beside it, with no space at the join. A title-case
/// heading is less certain, because names are written that way too ("SkillsUSA",
/// "SkillsBridge"), so it is only cut in a resume with no heading on a line of
/// its own.
pub(super) fn split_glued_heading(
    line: &str,
    headings_stand_alone: bool,
) -> Option<(String, String)> {
    let mut previous = '\0';
    for (index, c) in line.char_indices() {
        // No heading is longer than this, and the cap is what keeps a very long
        // line from being normalised once per character.
        if index > 48 {
            return None;
        }
        if index > 0
            && previous.is_alphabetic()
            && (c.is_uppercase() || c.is_numeric())
            && heading_of(&line[..index]).is_some()
        {
            let (heading, rest) = line.split_at(index);
            let clear_cut = c.is_numeric() || starts_a_word(rest);
            if clear_cut && (is_all_caps(heading) || !headings_stand_alone) {
                return Some((heading.to_string(), rest.to_string()));
            }
        }
        previous = c;
    }
    None
}

/// "EXPERIENCE Analyst, Admiralty" — a section rail extracted onto the same
/// line as the entry, with a space at the join. The heading is all caps; a job
/// titled "Experience Designer" is title case and must not split. Neither must
/// "EDUCATION DIRECTOR, ACME" when the headings have lines of their own.
/// The whole line is tried first: "SKILLS AND INTERESTS" is one heading, not
/// "SKILLS" plus leftover "AND INTERESTS".
pub(super) fn split_caps_heading(
    line: &str,
    headings_stand_alone: bool,
) -> Option<(String, String)> {
    if heading_of(line).is_some() || (headings_stand_alone && is_all_caps(line)) {
        return None;
    }
    let mut last = None;
    for (index, c) in line.char_indices() {
        if c != ' ' {
            continue;
        }
        let prefix = &line[..index];
        if !is_all_caps(prefix) {
            break;
        }
        if heading_of(prefix).is_none() {
            continue;
        }
        let rest = line[index..].trim();
        let starts_like_an_entry = rest
            .chars()
            .next()
            .is_some_and(|ch| ch.is_uppercase() || ch.is_numeric());
        if starts_like_an_entry {
            last = Some((prefix.to_string(), rest.to_string()));
        }
    }
    last
}

/// "programmer.EXPERIENCE" — PDF extraction often concatenates the last
/// sentence of a section with the next heading, with no space at the join.
/// The heading is the suffix; a job titled "Experience Designer" is not.
pub(super) fn split_glued_heading_tail(
    line: &str,
    headings_stand_alone: bool,
) -> Option<Vec<String>> {
    let mut previous = '\0';
    for (index, c) in line.char_indices() {
        if index > 0 {
            let glued = (previous.is_lowercase() || matches!(previous, '.' | '!' | '?'))
                && c.is_uppercase();
            if glued {
                let tail = &line[index..];
                let body = line[..index].trim();
                if !body.is_empty() {
                    // "MyEducation" is a name; "programmer.Education" is not.
                    let is_name =
                        headings_stand_alone && previous.is_lowercase() && !is_all_caps(tail);
                    if heading_of(tail).is_some() && !is_name {
                        return Some(vec![body.to_string(), tail.to_string()]);
                    }
                    if let Some((heading, rest)) = split_caps_heading(tail, headings_stand_alone) {
                        return Some(vec![body.to_string(), heading, rest]);
                    }
                }
            }
        }
        previous = c;
    }
    None
}

/// "LondonSUMMARYAnalytical" — a PDF whose extractor dropped every line
/// break. All-caps heading names are the only reliable cuts; title-case
/// "Experience Designer" is not all caps and stays one line.
pub(super) fn split_embedded_headings(line: &str) -> Vec<String> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for needle in all_caps_needles() {
        let mut from = 0;
        while let Some(rel) = line[from..].find(needle.as_str()) {
            let start = from + rel;
            let end = start + needle.len();
            if heading_cut_ok(line, start, end) && !spans.iter().any(|&(s, e)| start < e && end > s)
            {
                spans.push((start, end));
            }
            from = start + 1;
        }
    }
    if spans.is_empty() {
        return vec![line.to_string()];
    }
    spans.sort_by_key(|span| span.0);
    let mut out = Vec::new();
    let mut at = 0;
    for (start, end) in spans {
        let before = line[at..start].trim();
        if !before.is_empty() {
            out.push(before.to_string());
        }
        out.push(line[start..end].to_string());
        at = end;
    }
    let tail = line[at..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

/// The heading has to be glued to a word on at least one side. With ordinary
/// spaces around it, as in "DIRECTOR OF EDUCATION, ACME", it is just a word.
fn heading_cut_ok(line: &str, start: usize, end: usize) -> bool {
    let mut before = line[..start].chars().rev();
    let previous = before.next();
    let glued_before = previous.is_some_and(|c| {
        matches!(c, '.' | '!' | '?' | ')') || c.is_ascii_digit() || {
            c.is_lowercase() && before.next().is_some_and(char::is_alphabetic)
        }
    });
    let glued_after = starts_a_word(&line[end..]);
    let before_ok = previous.is_none_or(|c| !c.is_uppercase());
    let after_ok = !line[end..].starts_with(char::is_lowercase);
    before_ok && after_ok && (glued_before || glued_after)
}

/// Numbered lists become bullets: "1. Wrote it" is an achievement, and read as
/// a plain line it would be an employer's name.
pub(super) fn number_marker_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\(?\d{1,2}[.)]\s+").unwrap())
}

/// Drops the "__" pairs that mark bold text. They sit on the edges of words;
/// the ones inside "ada__l@example.com" are part of the address.
fn without_bold_underscores(line: &str) -> String {
    let strip = |word: &str| -> (String, usize) {
        if !word.contains(char::is_alphanumeric) {
            return (word.replace("__", ""), 0);
        }
        let end = word.trim_end_matches(|c: char| c.is_ascii_punctuation() && c != '_');
        let (core, tail) = word.split_at(end.len());
        let opened = core.strip_prefix("__").unwrap_or(core);
        let closed = opened.strip_suffix("__").unwrap_or(opened);
        let marks = (core.len() - closed.len()) / 2;
        (format!("{closed}{tail}"), marks)
    };
    let words: Vec<(String, usize)> = line.split(' ').map(strip).collect();
    if words.iter().map(|(_, marks)| marks).sum::<usize>() % 2 != 0 {
        return line.to_string();
    }
    let words: Vec<String> = words.into_iter().map(|(word, _)| word).collect();
    words.join(" ")
}

/// A resume kept in a text editor is kept in markdown. The emphasis markers
/// are formatting, not content — and `*` is also a bullet, so they have to go
/// before "**Analyst**, Admiralty" is read as one.
pub(super) fn unmarkdown(line: &str) -> String {
    let line = without_bold_underscores(&line.replace("**", ""));
    // "# Ada Lovelace" is a name with a markdown heading marker in front of it.
    let line = line
        .trim_start_matches('>')
        .trim_start()
        .trim_start_matches('#')
        .trim();
    // A whole line in italics — "*Jan 2021 - Present*" — is one pair of marks
    // around content, not a bullet followed by a stray asterisk.
    let italic = line.len() > 2
        && ((line.starts_with('*') && line.ends_with('*'))
            || (line.starts_with('_') && line.ends_with('_')))
        && !line[1..].starts_with(' ');
    let line = if italic {
        line[1..line.len() - 1].trim()
    } else {
        line
    };
    match number_marker_re().find(line) {
        Some(marker) => format!("- {}", &line[marker.end()..]),
        None => line.to_string(),
    }
}

/// Furniture printed by the page rather than written by the person: a page
/// number in a footer, or a rule drawn out of underscores. Both arrive as lines
/// in the middle of a section, where an empty bullet or a nameless entry is
/// what they turn into.
///
/// A bare number is deliberately not matched — "2019" on a line of its own is a
/// date on a degree, and dropping it would delete a fact.
pub(super) fn furniture_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(page\s+\d{1,3}(\s*(of|/)\s*\d{1,3})?|\d{1,2}\s*(of|/)\s*\d{1,2}|[-–—]\s*\d{1,3}\s*[-–—])$")
            .unwrap()
    })
}

pub(super) fn is_furniture(line: &str) -> bool {
    // A line with no letter and no digit in it draws something; it says nothing.
    !line.chars().any(char::is_alphanumeric)
        || furniture_re().is_match(line)
        || is_skip_heading(line)
}

/// Headings that name the page, not a section of work. Left in the body they
/// become phantom roles; dropped here they still reach `fill_missing_contact`.
pub(super) fn is_skip_heading(line: &str) -> bool {
    matches!(
        heading_key(line).as_str(),
        "contact"
            | "contact information"
            | "personal details"
            | "personal information"
            | "references"
            | "references available upon request"
            | "available upon request"
    )
}

/// Lines are the unit of everything below. Blank lines are dropped here so no
/// later stage has to keep checking for them.
///
/// One repair happens at this level: PDF extraction often puts the bullet glyph
/// on a line of its own and the sentence on the next one. Left alone that is an
/// empty bullet followed by a line the entry splitter reads as a new role, so
/// the glyph is folded onto the line it belongs to.
pub(super) fn lines_of(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut pending: Option<char> = None;
    let headings_stand_alone = input
        .lines()
        .any(|line| heading_of(&unmarkdown(&untrack(line.trim()))).is_some());
    for line in input.lines().flat_map(split_inline_bullets) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // Letter-spacing repair runs first, because the wide gap between words
        // is the only thing that tells "A D A   L O V E L A C E" from three
        // separate words — and the collapse on the next line destroys it.
        let line = untrack(line);
        // Word and PDF alike pad a line out with tabs to push a date to the
        // right margin. Those runs arrive as whitespace, and a line's length is
        // how the parser tells a heading from a sentence — so one space it is.
        let mut line = unmarkdown(&line.split_whitespace().collect::<Vec<_>>().join(" "));
        if let Some(mark) = pending.take() {
            line = format!("{mark} {line}");
        }
        let mut chars = line.chars();
        if let (Some(mark), None) = (chars.next(), chars.next()) {
            if LONE_MARKS.contains(&mark) {
                pending = Some(mark);
                continue;
            }
        }
        if is_furniture(&line) {
            continue;
        }
        for piece in split_embedded_headings(&line) {
            if let Some((heading, rest)) = split_glued_heading(&piece, headings_stand_alone)
                .or_else(|| split_caps_heading(&piece, headings_stand_alone))
            {
                lines.push(heading);
                lines.push(rest.trim().to_string());
            } else if let Some(parts) = split_glued_heading_tail(&piece, headings_stand_alone) {
                lines.extend(parts);
            } else {
                lines.push(piece);
            }
        }
    }
    lines
}

/// "A D A   L O V E L A C E" back into "ADA LOVELACE".
///
/// Designers letter-space names and section headings, and both a PDF extractor
/// and a Word export store the tracking as real space between the glyphs — so
/// every letter reads as a word. Whole sections disappear this way, because a
/// heading like "E D U C A T I O N" matches nothing.
///
/// It must run before the whitespace collapse: the wider gap is the word
/// boundary.
fn untrack(line: &str) -> String {
    split_on_wide_gaps(line)
        .into_iter()
        .map(|segment| {
            let letters: Vec<&str> = segment.split_whitespace().collect();
            // Three or more, all single characters: this was one word, spread.
            if letters.len() >= 3 && letters.iter().all(|l| l.chars().count() == 1) {
                letters.concat()
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_on_wide_gaps(line: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut spaces = 0usize;
    for c in line.chars() {
        if c.is_whitespace() {
            spaces += 1;
            continue;
        }
        if spaces >= 2 && !current.is_empty() {
            segments.push(std::mem::take(&mut current));
        } else if spaces == 1 && !current.is_empty() {
            current.push(' ');
        }
        spaces = 0;
        current.push(c);
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

/// Every character a resume uses to mark a bullet. `\u{f0b7}` is the one Word
/// writes: its bullets are a Symbol-font glyph in the private-use area, and
/// both Word export and PDF extraction hand it over unchanged.
pub(super) const BULLET_MARKS: [char; 14] = [
    '-', '•', '▸', '►', '*', '–', '—', '▪', '▫', '◦', '●', '‣', '∙', '\u{f0b7}',
];

/// Word's second bullet level is a lowercase o set in Courier, so a sub-bullet
/// arrives as the letter itself. "o " in front of a capital is that marker;
/// "of the team" is not, and the capital is what tells them apart.
pub(super) fn is_sub_bullet(line: &str) -> bool {
    let mut chars = line.chars();
    chars.next() == Some('o')
        && chars.next() == Some(' ')
        && chars.next().is_some_and(char::is_uppercase)
}

pub(super) fn is_bullet(line: &str) -> bool {
    line.starts_with(BULLET_MARKS) || is_sub_bullet(line)
}

pub(super) fn bullet_text(line: &str) -> String {
    if is_sub_bullet(line) {
        return line[1..].trim().to_string();
    }
    line.trim_start_matches(BULLET_MARKS).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(input: &str) -> String {
        lines_of(input).join("\n")
    }

    /// Letter-spaced headings and names are how a designed resume loses whole
    /// sections on the way in.
    #[test]
    fn tracking_is_read_back_as_words() {
        assert_eq!(one("A D A   L O V E L A C E"), "ADA LOVELACE");
        assert_eq!(one("E D U C A T I O N"), "EDUCATION");
    }

    /// An ordinary line is left exactly as it was. Two initials are not a
    /// letter-spaced word, and neither is a line with real words in it.
    #[test]
    fn ordinary_lines_are_not_squeezed_together() {
        assert_eq!(one("J. R. R. Tolkien"), "J. R. R. Tolkien");
        assert_eq!(one("R  C  Python"), "R C Python");
        assert_eq!(
            one("ANALYST | Admiralty 2021 — 2023"),
            "ANALYST | Admiralty 2021 — 2023"
        );
    }

    #[test]
    fn ragged_whitespace_collapses_without_joining_lines() {
        assert_eq!(
            one("  Ada   Lovelace \n\n\n  Analyst  "),
            "Ada Lovelace\nAnalyst"
        );
    }

    /// Every mark in `BULLET_MARKS` is a bullet, and the mark is stripped from
    /// the text.
    #[test]
    fn every_bullet_mark_is_recognised_and_stripped() {
        for mark in BULLET_MARKS {
            let line = format!("{mark} Wrote the parser");
            assert!(is_bullet(&line), "{mark:?} is not read as a bullet");
            assert_eq!(
                bullet_text(&line),
                "Wrote the parser",
                "mark {mark:?} survived"
            );
        }
    }

    #[test]
    fn a_lone_mark_is_joined_to_the_line_under_it() {
        assert_eq!(one("•\nWrote the parser"), "• Wrote the parser");
    }

    #[test]
    fn furniture_is_dropped_and_a_bare_year_is_not_furniture() {
        assert_eq!(one("Page 2 of 3"), "");
        assert_eq!(one("_______"), "");
        assert_eq!(one("2019"), "2019");
    }

    /// PDF extractors glue the last sentence onto the next heading. The
    /// heading has to come off; a role titled "Experience Designer" must not.
    #[test]
    fn a_heading_glued_onto_the_sentence_before_it_still_splits() {
        assert_eq!(
            one("Analytical engine programmer.EXPERIENCE"),
            "Analytical engine programmer.\nEXPERIENCE"
        );
        assert_eq!(
            one("Experience Designer, Acme"),
            "Experience Designer, Acme"
        );
    }

    /// A PDF extractor that drops every line break still has the all-caps
    /// headings, and those are enough to put the sections back.
    #[test]
    fn all_caps_headings_are_cut_out_of_a_run_on_line() {
        assert_eq!(
            one("LondonSUMMARYAnalytical engine programmer.EXPERIENCEAnalyst, Admiralty"),
            "London\nSUMMARY\nAnalytical engine programmer.\nEXPERIENCE\nAnalyst, Admiralty"
        );
    }
}
