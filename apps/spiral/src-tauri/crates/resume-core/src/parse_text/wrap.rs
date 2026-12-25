//! Lines a page broke in the middle of a sentence, put back together.
//!
//! A PDF, or a paste from one, gives one line per line on the page. A line is
//! only rejoined on evidence that the sentence was still running. Without it
//! the line stays where it was.

use super::contact::{email_re, is_only_details, looks_like_header_prose};
use super::dates::{is_only_dates, parse_date_range};
use super::entries::{opens_with_a_verb, split_title_and_org};
use super::headings::Section;
use super::lines::is_bullet;

/// Shorter than this, a line did not reach the margin of any page.
const WRAP_LENGTH: usize = 45;

/// Words no sentence ends on.
const DANGLING: [&str; 41] = [
    "the",
    "a",
    "an",
    "and",
    "or",
    "of",
    "for",
    "with",
    "from",
    "by",
    "as",
    "at",
    "that",
    "which",
    "into",
    "using",
    "including",
    "between",
    "within",
    "than",
    "via",
    "per",
    "across",
    "und",
    "oder",
    "der",
    "die",
    "das",
    "für",
    "mit",
    "von",
    "et",
    "le",
    "la",
    "les",
    "des",
    "du",
    "de",
    "el",
    "con",
    "para",
];

/// Words a sentence seldom ends on, though "helped customers log in" does.
const LEANING: [&str; 6] = ["in", "on", "to", "over", "through", "under"];

const ABBREVIATIONS: [&str; 17] = [
    "inc.", "ltd.", "co.", "corp.", "llc.", "bros.", "vs.", "e.g.", "i.e.", "etc.", "dr.", "mr.",
    "ms.", "st.", "no.", "approx.", "dept.",
];

/// A full stop that ends a sentence, not the one in "Acme Inc." or "U.S.".
pub(super) fn ends_a_sentence(text: &str) -> bool {
    let last = text.split_whitespace().next_back().unwrap_or("");
    let initials = last.len() > 2
        && last
            .split_terminator('.')
            .all(|part| part.chars().count() == 1)
        && last.starts_with(char::is_alphabetic);
    text.ends_with(['.', '!', '?'])
        && !initials
        && !ABBREVIATIONS.contains(&last.trim_start_matches('(').to_lowercase().as_str())
}

fn last_word(line: &str) -> &str {
    line.split_whitespace().next_back().unwrap_or("")
}

fn first_word(line: &str) -> &str {
    line.split_whitespace().next().unwrap_or("")
}

/// "engine" but not "iOS" or "eBay".
fn starts_lower(line: &str) -> bool {
    let word = first_word(line);
    word.starts_with(char::is_lowercase) && !word.contains(char::is_uppercase)
}

fn is_dangling(line: &str, next: &str) -> bool {
    let word = last_word(line);
    let opened = line.matches('(').count() > line.matches(')').count();
    DANGLING.contains(&word)
        || matches!(word, "&" | "+")
        || (word.chars().count() > 3 && word.ends_with(['/', '-', '\u{ad}']))
        || (opened && next.contains(')'))
}

fn is_leaning(line: &str) -> bool {
    line.ends_with(',') || LEANING.contains(&last_word(line))
}

/// Words in the middle of a name or a title that stay lowercase.
fn is_small_word(word: &str) -> bool {
    DANGLING.contains(&word) || LEANING.contains(&word)
}

/// Every word is capitalised, the way a job title or an employer is.
fn is_heading_shaped(line: &str) -> bool {
    line.split_whitespace()
        .filter(|word| !is_small_word(word))
        .all(|word| {
            !word
                .trim_start_matches(|c: char| !c.is_alphanumeric())
                .starts_with(char::is_lowercase)
        })
}

/// "- Taught communication and" over "leadership": the second line is the end
/// of the sentence, not the name of a section.
pub(super) fn is_wrapped_heading_word(above: &str, line: &str) -> bool {
    starts_lower(line)
        && !ends_a_sentence(above)
        && (is_bullet(above) || above.chars().count() >= WRAP_LENGTH)
        && (is_dangling(above, line) || is_leaning(above) || line.ends_with('.'))
}

/// Two halves of a wrapped line. A word broken at a hyphen or a slash gets no
/// space; the hyphen stays, because "full-" over "stack" needs it.
pub(crate) fn join(first: &str, second: &str) -> String {
    if let Some(whole) = first.strip_suffix('\u{ad}') {
        return format!("{whole}{second}");
    }
    let broken = last_word(first).chars().count() > 1
        && (first.ends_with('/') || (first.ends_with('-') && starts_lower(second)));
    let space = if broken { "" } else { " " };
    format!("{first}{space}{second}")
}

struct Wrapping {
    section: Option<Section>,
    /// The longest line, which is where the page's margin was.
    width: usize,
    dated: bool,
}

impl Wrapping {
    /// Whether a sentence was running on `above` at all: a bullet, or a plain
    /// line too long and too wordy to be a heading or an address.
    fn is_running_text(&self, above: &str, in_bullet: bool) -> bool {
        match self.section {
            _ if in_bullet => true,
            Some(Section::Summary) => true,
            None => looks_like_header_prose(above) && !email_re().is_match(above),
            Some(_) => {
                above.chars().count() >= WRAP_LENGTH
                    && !is_heading_shaped(above)
                    && parse_date_range(above).is_none()
            }
        }
    }

    fn continues(&self, above: &str, in_bullet: bool, rest: &[String]) -> bool {
        let line = rest[0].as_str();
        if is_bullet(line) || !self.is_running_text(above, in_bullet) {
            return false;
        }
        let reached_margin = above.chars().count() >= WRAP_LENGTH
            && above.chars().count() + 1 + first_word(line).chars().count() > self.width;
        if ends_a_sentence(above) {
            return reached_margin && ends_a_sentence(line) && parse_date_range(line).is_none();
        }
        if is_dangling(above, line) {
            return true;
        }
        if parse_date_range(line).is_some() || is_only_details(line) {
            return false;
        }
        let dates_below = rest.get(1).is_some_and(|next| is_only_dates(next));
        if starts_lower(line) {
            // In a resume written without capitals this could be a job title.
            let begun = above.trim_start_matches(|c: char| !c.is_alphanumeric());
            return !dates_below || begun.starts_with(char::is_uppercase);
        }
        if is_leaning(above) {
            return !dates_below;
        }
        if !reached_margin || opens_with_a_verb(line) {
            return false;
        }
        match self.section {
            Some(Section::Summary) => true,
            None | Some(Section::Awards | Section::Interests | Section::Skills) => {
                !is_heading_shaped(line)
            }
            Some(_) => {
                let dates_soon = rest[1..]
                    .iter()
                    .take(3)
                    .take_while(|next| !is_bullet(next))
                    .any(|next| parse_date_range(next).is_some());
                if is_heading_shaped(line) {
                    // Where the other entries have dates, so would this one.
                    in_bullet
                        && self.dated
                        && !dates_soon
                        && self.section != Some(Section::Education)
                } else {
                    !dates_below && (self.dated || split_title_and_org(line).1.is_empty())
                }
            }
        }
    }
}

/// Rejoins the wrapped lines of one section, or of the header when `section`
/// is `None`.
pub(super) fn rejoin(body: &[String], section: Option<Section>) -> Vec<String> {
    // A list of skills has no sentences in it, and joining two would make one.
    if section == Some(Section::Skills) {
        return body.to_vec();
    }
    let wrapping = Wrapping {
        section,
        width: body.iter().map(|l| l.chars().count()).max().unwrap_or(0),
        dated: body.iter().any(|line| parse_date_range(line).is_some()),
    };
    let mut out: Vec<String> = Vec::new();
    let mut in_bullet = false;
    for (index, line) in body.iter().enumerate() {
        let above = index.checked_sub(1).map(|i| body[i].as_str());
        if above.is_some_and(|above| wrapping.continues(above, in_bullet, &body[index..])) {
            let whole = out.pop().expect("a line above was pushed");
            out.push(join(&whole, line));
        } else {
            in_bullet = is_bullet(line);
            out.push(line.clone());
        }
    }
    out
}
