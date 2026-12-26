//! Dates as people write them, kept exactly as written.

use crate::model::DateMark;
use regex::{Captures, Regex};
use std::sync::OnceLock;

pub(super) const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Words that belong to the year after them without being a month.
const PERIODS: [&str; 12] = [
    "spring", "summer", "fall", "autumn", "winter", "early", "mid", "late", "q1", "q2", "q3", "q4",
];

pub(super) fn month_number(word: &str) -> Option<u8> {
    let w = word.trim_end_matches('.').to_lowercase();
    if w.len() < 3 {
        return None;
    }
    MONTHS
        .iter()
        .position(|m| *m == w || m.starts_with(&w))
        .map(|i| i as u8 + 1)
}

/// One date: "2021-01", "01/2021", "15.01.2021", or an optional word and day
/// in front of a year. Only 1900 to 2099 is a year: "1500 ms" is not.
const DATE: &str = r"(?:(?P<iso_year>(?:19|20)\d{2})[-/.](?P<iso_month>0[1-9]|1[0-2])|(?:(?P<first>\d{1,2})(?P<mark>[/.-]))?(?P<second>\d{1,2})[/.-](?P<num_year>(?:19|20)\d{2})|(?:\d{1,2}(?:st|nd|rd|th)?\.?\s+)?(?:(?P<word>\p{L}{3,9}|Q[1-4])\.?,?\s*(?:\d{1,2}(?:st|nd|rd|th)?,?\s+)?)?(?P<year>(?:19|20)\d{2}))";

/// The date that ends the text in front of a separator.
fn start_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(&format!(r"(?i)(?:^|[^\w])(?P<raw>{DATE})[\s,.)\]]*$")).unwrap())
}

/// The date, or the word for an open end, that begins the text after one.
fn end_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(&format!(
            r"(?i)^[\s(\[]*(?:(?:(?:the|until)\s+)?(?P<open>present|currently|current|now|ongoing|today|date)|(?P<raw>{DATE}))\b"
        ))
        .unwrap()
    })
}

/// The dash between two dates is written every way there is: spaced, unspaced,
/// hyphen, en dash, or a word. An unspaced hyphen also appears inside words and
/// phone numbers, so this regex is deliberately over-eager and `find_range`
/// decides which match is real.
pub(super) fn separator_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)\s*[–—−]\s*|\s+(?:to|until|through)\s+|\s*-\s*").unwrap())
}

/// A date read from its match, and where its raw text begins and ends.
struct Found {
    mark: DateMark,
    from: usize,
    to: usize,
    bare_year: bool,
}

fn read_date(text: &str, caps: &Captures) -> Option<Found> {
    let raw = caps.name("raw")?;
    let number = |name: &str| caps.name(name).and_then(|m| m.as_str().parse::<u16>().ok());
    let mut from = raw.start();
    let mut bare_year = false;
    let (year, month) = if let Some(year) = number("iso_year") {
        (year, number("iso_month"))
    } else if let Some(year) = number("num_year") {
        let second = number("second")?;
        let month = match number("first") {
            None if (1..=12).contains(&second) => Some(second),
            None => return None,
            // "15.01.2021" is day first. With slashes the order depends on the
            // country, so it is only read when one of the two cannot be a month.
            Some(first) if first > 12 && second > 12 => return None,
            Some(first) if second > 12 => Some(first),
            Some(first) if first > 12 || &caps["mark"] == "." => Some(second),
            Some(_) => None,
        };
        (year, month)
    } else {
        let word = caps.name("word").map(|m| m.as_str());
        let month = word.and_then(month_number);
        let dated =
            month.is_some() || word.is_some_and(|w| PERIODS.contains(&w.to_lowercase().as_str()));
        if !dated {
            // A word that is not a month is an employer, not part of the date.
            from = caps.name("year")?.start();
            bare_year = true;
        }
        (number("year")?, month.map(u16::from))
    };
    Some(Found {
        mark: DateMark {
            raw: text[from..raw.end()].to_string(),
            year: Some(year),
            month: month.map(|m| m as u8),
            present: false,
        },
        from,
        to: raw.end(),
        bare_year,
    })
}

/// Two years with a word such as "to" between them can be quantities:
/// "Cut latency from 2000 to 1950 ms", "Served 1900 to 2000 customers".
fn reads_as_quantities(before: &str, separator: &str, after: &str, falling: bool) -> bool {
    const AFTER_DATES: [&str; 11] = [
        "in",
        "at",
        "with",
        "as",
        "for",
        "and",
        "part-time",
        "full-time",
        "part",
        "full",
        "remote",
    ];
    let spelled = separator.trim().chars().all(char::is_alphabetic);
    let starts_lower = |word: &str| word.starts_with(char::is_lowercase);
    let mut words = before.split_whitespace().rev();
    let measured = words.next().is_some_and(|w| w.eq_ignore_ascii_case("from"))
        && words.next().is_some_and(starts_lower);
    let unit = after
        .split_whitespace()
        .next()
        .is_some_and(|w| starts_lower(w) && !AFTER_DATES.contains(&w));
    spelled && (falling || measured || (unit && !before.trim().is_empty()))
}

/// The range on a line and the line without it.
///
/// A date range needs two sides and a separator. One lone year is a date on a
/// degree line, not a range, and returning `None` for it keeps the entry
/// splitter from mistaking an education line for the start of a new role.
///
/// Every candidate separator is tried, not just the first. "Full-Stack
/// Engineer, Acme 2021 - 2023" offers the hyphen inside the job title before it
/// offers the real one. Each side has to touch the separator, which is what
/// keeps "Producer, Today Show 2019 - 2021" from starting today.
pub(super) fn split_dates(line: &str) -> Option<(DateMark, DateMark, String)> {
    // Two guards against input that is not a resume. A date line is short, and
    // the separator it needs is one of the first few: without the cap, a line
    // of ten thousand hyphens is scanned once per hyphen.
    if line.len() > 1_000 {
        return None;
    }
    separator_re().find_iter(line).take(8).find_map(|split| {
        let left = &line[..split.start()];
        let right = &line[split.end()..];
        let start = read_date(left, &start_re().captures(left)?)?;
        let before = &left[..start.from];
        // "555-2019" is the middle of a number, not a year.
        let mut back = before.chars().rev();
        if back.next().is_some_and(|c| "-/.".contains(c))
            && back.next().is_some_and(|c| c.is_ascii_digit())
        {
            return None;
        }
        let caps = end_re().captures(right)?;
        if let Some(open) = caps.name("open") {
            let after = &right[open.end()..];
            let mut next = after.trim_start().chars();
            let names_something = after.starts_with(' ')
                && next.next().is_some_and(char::is_uppercase)
                && next.next().is_some_and(char::is_lowercase);
            // "2019 - Today Show" names a programme; "2021 - Present London" does not.
            let ambiguous = start.bare_year
                && ["today", "now", "date", "current"]
                    .contains(&open.as_str().to_lowercase().as_str());
            if ambiguous && names_something {
                return None;
            }
            let end = DateMark {
                raw: open.as_str().to_string(),
                present: true,
                ..DateMark::default()
            };
            return Some((start.mark, end, text_around(before, "", after)));
        }
        let end = read_date(right, &caps)?;
        let after = &right[end.to..];
        if start.bare_year
            && end.bare_year
            && reads_as_quantities(
                before,
                split.as_str(),
                after,
                start.mark.year > end.mark.year,
            )
        {
            return None;
        }
        let between = right[..end.from].trim_start_matches(['(', '[', ' ']);
        let text = text_around(before, between, after);
        Some((start.mark, end.mark, text))
    })
}

pub fn parse_date_range(line: &str) -> Option<(DateMark, DateMark)> {
    split_dates(line).map(|(start, end, _)| (start, end))
}

/// Whether the line is a date range and nothing else, which is the signal the
/// entry splitter reads.
pub(super) fn is_only_dates(line: &str) -> bool {
    split_dates(line).is_some_and(|(_, _, rest)| rest.is_empty())
}

fn is_joint(c: char) -> bool {
    c.is_whitespace() || ",;:|·•–—".contains(c)
}

/// Trims the punctuation that divided the dates from the text, and nothing that
/// belongs to the text: "Inc.", "(Remote)", "C++" and "A-" all stay whole.
fn trim_joint_end(text: &str) -> &str {
    let mut text = text;
    loop {
        let shorter = text.trim_end_matches(is_joint);
        let shorter = match shorter.strip_suffix(['-', '/']) {
            Some(rest) if rest.is_empty() || rest.ends_with(char::is_whitespace) => rest,
            _ => shorter,
        };
        if shorter.len() == text.len() {
            return text;
        }
        text = shorter;
    }
}

fn trim_joint_start(text: &str) -> &str {
    let mut text = text;
    loop {
        let shorter = text.trim_start_matches(is_joint);
        let shorter = match shorter.strip_prefix(['-', '/']) {
            Some(rest) if rest.is_empty() || rest.starts_with(char::is_whitespace) => rest,
            _ => shorter,
        };
        if shorter.len() == text.len() {
            return text;
        }
        text = shorter;
    }
}

/// The text on both sides of a range, put back together. Empty means the line
/// was nothing but dates.
fn text_around(before: &str, between: &str, after: &str) -> String {
    let has_text = |s: &str| s.chars().any(char::is_alphanumeric);
    let mut before = before.trim_end();
    if let Some(at) = before.len().checked_sub(4) {
        if before
            .get(at..)
            .is_some_and(|w| w.eq_ignore_ascii_case("from"))
            && !before[..at].ends_with(char::is_alphanumeric)
        {
            before = &before[..at];
        }
    }
    let mut head = trim_joint_end(before);
    let mut tail = trim_joint_start(after);
    let mut joint = format!(
        "{}{}",
        &before[head.len()..],
        &after[..after.len() - tail.len()]
    );
    while !has_text(between)
        && ((head.ends_with('(') && tail.starts_with(')'))
            || (head.ends_with('[') && tail.starts_with(']')))
    {
        let outer = trim_joint_end(&head[..head.len() - 1]);
        joint.push_str(&head[outer.len()..head.len() - 1]);
        head = outer;
        let outer = trim_joint_start(&tail[1..]);
        joint.push_str(&tail[1..tail.len() - outer.len()]);
        tail = outer;
    }
    let head = trim_joint_start(head);
    let mut out = head.to_string();
    if has_text(between) {
        out = format!("{out} {}", between.trim()).trim().to_string();
    }
    if !has_text(tail) {
        let open = head.matches(['(', '[']).count() > head.matches([')', ']']).count();
        if open && tail.starts_with([')', ']']) {
            out.push_str(&tail[..1]);
        }
    } else if out.is_empty() || out.ends_with(['(', '[']) || tail.starts_with([')', ']']) {
        out.push_str(tail);
    } else {
        match joint.chars().find(|c| !c.is_whitespace()) {
            None => out.push(' '),
            Some(c) if ",;:".contains(c) => out.extend([c, ' ']),
            Some(c) => out.extend([' ', c, ' ']),
        }
        out.push_str(tail);
    }
    if has_text(&out) {
        out.trim().to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_month_year_range() {
        let (start, end) = parse_date_range("Jan 2021 - Mar 2023").unwrap();
        assert_eq!(start.year, Some(2021));
        assert_eq!(start.month, Some(1));
        assert_eq!(end.year, Some(2023));
        assert_eq!(end.month, Some(3));
        assert!(!end.present);
    }

    #[test]
    fn reads_present_as_an_open_end() {
        let (_, end) = parse_date_range("2021 – Present").unwrap();
        assert!(end.present);
        assert_eq!(end.year, None);
    }

    #[test]
    fn keeps_the_raw_text_exactly_as_written() {
        let (start, _) = parse_date_range("September 2019 to May 2023").unwrap();
        assert_eq!(start.raw, "September 2019");
    }

    #[test]
    fn a_line_without_a_range_is_not_a_date_line() {
        assert!(parse_date_range("Analyst, Admiralty").is_none());
        assert!(parse_date_range("Graduated 2019").is_none());
    }

    #[test]
    fn a_dash_without_spaces_around_it_is_still_a_date_range() {
        let (start, end) = parse_date_range("Jan 2021–Mar 2023").unwrap();
        assert_eq!(start.month, Some(1));
        assert_eq!(end.year, Some(2023));
        let (start, end) = parse_date_range("2019-2021").unwrap();
        assert_eq!(start.year, Some(2019));
        assert_eq!(end.year, Some(2021));
    }

    /// ATS templates write months as numbers.
    #[test]
    fn a_numeric_month_year_range_is_still_a_range() {
        let (start, end) = parse_date_range("01/2021 - 03/2023").unwrap();
        assert_eq!(start.year, Some(2021));
        assert_eq!(start.month, Some(1));
        assert_eq!(start.raw, "01/2021");
        assert_eq!(end.year, Some(2023));
        assert_eq!(end.month, Some(3));
    }

    #[test]
    fn a_numeric_month_year_range_with_hyphens_is_still_a_range() {
        let (start, end) = parse_date_range("01-2021 - 03-2023").unwrap();
        assert_eq!(start.year, Some(2021));
        assert_eq!(start.month, Some(1));
        assert_eq!(start.raw, "01-2021");
        assert_eq!(end.year, Some(2023));
        assert_eq!(end.month, Some(3));
    }

    /// A hyphen inside a word is not a separator; the range beside it is.
    #[test]
    fn a_hyphenated_title_does_not_hide_the_date_beside_it() {
        let (start, end) = parse_date_range("Full-Stack Engineer, Acme 2021 - 2023").unwrap();
        assert_eq!(start.year, Some(2021));
        assert_eq!(end.year, Some(2023));
    }

    /// Allowing an unspaced dash must not turn a phone number into a range.
    #[test]
    fn a_phone_number_is_never_read_as_a_date_range() {
        assert!(parse_date_range("Call 555-123-4567").is_none());
    }

    #[test]
    fn to_date_reads_as_an_open_end() {
        let (_, end) = parse_date_range("2021 to date").unwrap();
        assert!(end.present);
    }

    fn rest(line: &str) -> String {
        split_dates(line)
            .unwrap_or_else(|| panic!("no range in {line:?}"))
            .2
    }

    #[test]
    fn nothing_is_left_of_a_line_of_only_dates() {
        for line in [
            "Sept 2019 to May 2023",
            "From 2019 until 2021",
            "(Jan 2021 - Mar 2023)",
            "2019 – 2021.",
            "(2019) - (2021)",
            "1 January 2020 - 15 March 2021",
            "January 1, 2020 - March 15, 2021",
            "2021-01 - 2023-03",
            "01.2021 – 03.2023",
            "Fall 2019 - Spring 2021",
            "2021 to the present",
        ] {
            assert_eq!(rest(line), "", "{line}");
        }
    }

    #[test]
    fn taking_the_dates_out_keeps_the_punctuation_of_the_text() {
        for (line, kept) in [
            (
                "Analyst, Admiralty (Remote) 2021 - 2023",
                "Analyst, Admiralty (Remote)",
            ),
            (
                "Analyst, Admiralty (Jan 2021 - Mar 2023)",
                "Analyst, Admiralty",
            ),
            ("Analyst (2021 - 2023, remote)", "Analyst (remote)"),
            ("Analyst (London, 2021 - 2023)", "Analyst (London)"),
            ("Acme Inc. 2021 - 2023", "Acme Inc."),
            ("Developer, C++ 2021 - 2023", "Developer, C++"),
            ("Analyst - 2021 - 2023", "Analyst"),
            ("2021 - 2023 | Analyst", "Analyst"),
            ("Analyst 2021 - 2023 | London", "Analyst | London"),
            (
                "Analyst, Acme, 2021 - 2023, London",
                "Analyst, Acme, London",
            ),
            (
                "Analyste, Acme janvier 2020 - mars 2021",
                "Analyste, Acme janvier mars",
            ),
        ] {
            assert_eq!(rest(line), kept, "{line}");
        }
    }

    #[test]
    fn a_word_for_now_inside_a_name_is_not_a_date() {
        let (start, end) = parse_date_range("Producer, Today Show 2019 - 2021").unwrap();
        assert_eq!((start.year, end.year), (Some(2019), Some(2021)));
        assert_eq!(
            rest("Producer, Today Show 2019 - 2021"),
            "Producer, Today Show"
        );
        assert_eq!(
            rest("Editor, Date Magazine 2019 - Today"),
            "Editor, Date Magazine"
        );
    }

    #[test]
    fn quantities_are_not_years() {
        for line in [
            "Cut latency from 2000 to 1500 ms",
            "Cut latency from 2000 to 1900 ms",
            "Raised signups from 1950 to 2010",
            "Served 1900 to 2000 customers a day",
            "Moved 1200 - 1500 crates",
        ] {
            assert!(parse_date_range(line).is_none(), "{line}");
        }
        assert!(parse_date_range("Analyst, Acme from 2019 to 2021").is_some());
    }

    #[test]
    fn a_full_numeric_date_is_read_whole() {
        let (start, end) = parse_date_range("15.01.2021 - 03/20/2023").unwrap();
        assert_eq!((start.raw.as_str(), start.month), ("15.01.2021", Some(1)));
        assert_eq!((end.raw.as_str(), end.month), ("03/20/2023", Some(3)));
        let (start, _) = parse_date_range("03/04/2021 - Present").unwrap();
        assert_eq!((start.year, start.month), (Some(2021), None));
    }
}
