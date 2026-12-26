//! Blocks of lines into roles, schools, skills and lists.

use super::contact::is_a_detail_line;
use super::dates::{is_only_dates, parse_date_range, split_dates};
use super::headings::heading_with_text;
use super::lines::{bullet_text, is_bullet, BULLET_MARKS};
use super::wrap::ends_a_sentence;
use crate::model::{bullet_id, entry_id, Bullet, Role, School, SkillGroup};
use regex::Regex;
use std::sync::OnceLock;

pub(super) fn split_items(line: &str) -> Vec<String> {
    line.split([',', '·', '|', ';'])
        .map(|s| s.trim_start_matches(BULLET_MARKS).trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// A label is a short run of words before a colon — "Technical: Rust, Python".
/// The length cap stops a sentence containing a colon from becoming a label.
pub(super) fn labelled(line: &str) -> Option<(String, &str)> {
    let stripped = line.trim_start_matches(BULLET_MARKS).trim();
    let (label, rest) = stripped.split_once(':')?;
    let label = label.trim();
    if label.is_empty() || label.chars().count() > 28 || label.contains('.') {
        return None;
    }
    Some((label.to_string(), rest))
}

/// Skills come as one comma-separated line, several lines, bullets, or the
/// labelled groups the university templates use. All four collapse to the same
/// shape: an unlabelled group is simply one with an empty label.
pub(super) fn parse_skills(body: &[String]) -> Vec<SkillGroup> {
    let mut groups: Vec<SkillGroup> = Vec::new();
    let mut loose: Vec<String> = Vec::new();
    for line in body {
        match labelled(line) {
            Some((label, rest)) => groups.push(SkillGroup {
                label,
                items: split_items(rest),
            }),
            None => loose.extend(split_items(line)),
        }
    }
    if !loose.is_empty() {
        groups.insert(
            0,
            SkillGroup {
                label: String::new(),
                items: loose,
            },
        );
    }
    groups
}

fn is_year_token(s: &str) -> bool {
    let t = s.trim().trim_matches(|c: char| c == '(' || c == ')').trim();
    let t = t.strip_prefix("in ").unwrap_or(t).trim();
    year_token_re().is_match(t)
}

fn year_token_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(19|20)\d{2}(\s*[-–—]\s*((19|20)\d{2}|present))?$").unwrap()
    })
}

fn reattach_years(mut items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in items.drain(..) {
        if is_year_token(&item) {
            if let Some(previous) = out.last_mut() {
                previous.push_str(", ");
                previous.push_str(&item);
                continue;
            }
        }
        out.push(item);
    }
    out
}

/// Awards and interests are plain lines — one per entry, or one comma-separated
/// line. Nothing is inferred beyond that.
///
/// The comma only divides when the whole section is that one line. A list
/// written one item per line is already divided, and "Dean's List, Fall 2021"
/// is one award with a comma in it, not two awards. A trailing "2022" is the
/// date on a certification, not a second award.
pub(super) fn parse_lines(body: &[String]) -> Vec<String> {
    let one_line = body.len() == 1;
    body.iter()
        .flat_map(|line| {
            let stripped = line.trim_start_matches(BULLET_MARKS).trim();
            if one_line && stripped.contains(',') && stripped.len() < 120 {
                reattach_years(split_items(stripped))
            } else {
                vec![stripped.to_string()]
            }
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// "Analyst, Admiralty" · "Analyst at Admiralty" · "Analyst — Admiralty".
/// One separator only; a title containing a comma keeps everything after the
/// first one as the organisation, which the Check screen lets a human fix.
pub(super) fn split_title_and_org(line: &str) -> (String, String) {
    // A pipe divides before a comma does: "Job Title | Company, Location" is a
    // title and a company, not a title-with-a-pipe-in-it and a city.
    for sep in [" — ", " – ", " - ", " | ", " • ", " · ", ", ", " at "] {
        if let Some((title, org)) = line.split_once(sep) {
            return (title.trim().to_string(), org.trim().to_string());
        }
    }
    (line.trim().to_string(), String::new())
}

/// One entry per block, ids minted from `section`. Experience, Projects and
/// Leadership are the same shape and differ only in that prefix.
pub(super) fn roles_of(body: &[String], section: &str) -> Vec<Role> {
    blocks_of(body)
        .iter()
        .enumerate()
        .map(|(i, block)| parse_role(block, section, i))
        .collect()
}

/// A heading line is short. Anything this long with no dates in it is a
/// sentence about the job, which is how the resumes that use paragraphs instead
/// of bullets are written.
pub(super) const PROSE_LENGTH: usize = 90;

/// "Activities: Chess Club", "GPA: 3.9", "Technologies: Rust" — a labelled line
/// about an entry, never the name of one.
fn is_labelled_detail(line: &str) -> bool {
    const LABELS: [&str; 11] = [
        "gpa",
        "grade",
        "minor",
        "thesis",
        "dissertation",
        "coursework",
        "relevant coursework",
        "technologies",
        "tech stack",
        "stack",
        "tools",
    ];
    heading_with_text(line).is_some()
        || labelled(line).is_some_and(|(label, rest)| {
            !rest.trim().is_empty() && LABELS.contains(&label.to_lowercase().as_str())
        })
}

/// A plain line begins a new entry once the current one has bullets, once a
/// line of nothing but dates has closed its heading, or when it carries dates
/// of its own and the current entry already has some. A sentence, a labelled
/// detail or a contact detail never does.
///
/// The case this rule exists for: "Analyst, Admiralty — Jan 2021 to Present"
/// followed by "London, UK", which is the office and not another role. A line
/// holding *only* dates is different — it closes a heading, so what follows it
/// is the next entry, **unless** that next line is a short location and is not
/// itself followed by another date (which would be the next job's heading).
pub(super) fn blocks_of(body: &[String]) -> Vec<Vec<String>> {
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut seen_text = false;
    let mut seen_label = false;
    let mut seen_date = false;
    let mut date_closed_the_heading = false;
    for (i, line) in body.iter().enumerate() {
        let bullet = is_bullet(line);
        let dated = parse_date_range(line).is_some();
        let prose = !bullet && !dated && line.chars().count() > PROSE_LENGTH;
        let label = !bullet && is_labelled_detail(line);
        let sentence = !dated && (ends_a_sentence(line) || opens_with_a_verb(line));
        let next_is_date = body
            .get(i + 1)
            .is_some_and(|next| parse_date_range(next).is_some());
        let location_after_dates = date_closed_the_heading
            && !seen_text
            && !seen_label
            && !dated
            && is_a_detail(line)
            && !next_is_date;
        let achievement = !dated && looks_like_achievement(line);
        let starts_new = !bullet
            && !prose
            && !label
            && !is_a_detail_line(line)
            && !location_after_dates
            && ((seen_text && !sentence)
                || ((date_closed_the_heading || seen_label) && !achievement)
                || (seen_date && dated));
        if blocks.is_empty() || starts_new {
            blocks.push(Vec::new());
            seen_text = false;
            seen_label = false;
            seen_date = false;
            date_closed_the_heading = false;
        }
        seen_text |= bullet || prose;
        seen_label |= label;
        seen_date |= dated;
        date_closed_the_heading |= is_only_dates(line);
        blocks.last_mut().expect("just pushed").push(line.clone());
    }
    blocks
}

/// An employer and a city are a few words with no full stop after them. This is
/// what keeps "Reporting to the Astronomer Royal on numerical methods." out of
/// the location field of a role that happens not to name a city.
pub(super) fn is_a_detail(text: &str) -> bool {
    text.split_whitespace().count() <= 6 && !ends_a_sentence(text)
}

/// Unmarked achievements land in the same block as the role. Being short with no
/// full stop is not enough to make a line a location.
fn looks_like_achievement(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit()) || ends_a_sentence(text) || opens_with_a_verb(text)
}

pub(super) fn opens_with_a_verb(text: &str) -> bool {
    let first = text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches([',', ':'])
        .to_lowercase();
    matches!(
        first.as_str(),
        "wrote"
            | "cut"
            | "led"
            | "built"
            | "managed"
            | "developed"
            | "created"
            | "designed"
            | "implemented"
            | "delivered"
            | "trained"
            | "launched"
            | "improved"
            | "reduced"
            | "increased"
            | "ran"
            | "helped"
            | "assisted"
            | "worked"
            | "checked"
            | "migrated"
            | "shipped"
            | "owned"
            | "drove"
    )
}

pub(super) fn parse_role(block: &[String], section: &str, index: usize) -> Role {
    let mut role = Role {
        id: entry_id(section, index),
        ..Role::default()
    };
    let mut heading_taken = false;
    let keep = |role: &mut Role, text: String| {
        role.bullets.push(Bullet {
            id: bullet_id(section, index, role.bullets.len()),
            text,
        });
    };
    for line in block {
        if is_bullet(line) {
            keep(&mut role, bullet_text(line));
            continue;
        }
        // The date may share the line with the title: take it, keep the rest.
        let text = match split_dates(line) {
            Some((start, end, rest)) => {
                role.start = start;
                role.end = end;
                rest
            }
            None => line.clone(),
        };
        if text.is_empty() {
            continue;
        }
        if !heading_taken {
            let (title, org) = split_title_and_org(&text);
            role.title = title;
            role.organization = org;
            heading_taken = true;
        } else if looks_like_achievement(&text)
            || !is_a_detail(&text)
            || is_labelled_detail(&text)
            || is_a_detail_line(&text)
        {
            // A sentence is never an employer or a city, however empty the
            // field is. It is something the person did in the job.
            keep(&mut role, text);
        } else if role.organization.is_empty() {
            // "Analyst" on one line and "Admiralty" on the next is as common as
            // the two of them sharing a line.
            role.organization = text;
        } else if role.location.is_empty() {
            role.location = text;
        } else {
            // Anything further is a sentence about the job written without a
            // marker. It becomes a bullet rather than being thrown away.
            keep(&mut role, text);
        }
    }
    role
}

/// A thesis title or a line of coursework written under a degree's dates looks
/// exactly like the start of the next school: one plain line after a line of
/// nothing but dates. It is told apart afterwards — a school with no dates, no
/// credential and no notes of its own, sitting under one that has dates, is a
/// note on that one.
pub(super) fn schools_of(body: &[String]) -> Vec<School> {
    let mut schools: Vec<School> = Vec::new();
    for block in blocks_of(body) {
        let school = parse_school(&block, schools.len());
        let is_a_stray_line = school.credential.is_empty()
            && school.notes.is_empty()
            && school.start.raw.is_empty()
            && school.end.raw.is_empty();
        let index = schools.len().saturating_sub(1);
        match schools.last_mut() {
            Some(previous) if is_a_stray_line && !previous.end.raw.is_empty() => {
                let note = bullet_id("edu", index, previous.notes.len());
                previous.notes.push(Bullet {
                    id: note,
                    text: school.institution,
                });
            }
            _ => schools.push(school),
        }
    }
    schools
}

pub(super) fn parse_school(block: &[String], index: usize) -> School {
    let mut school = School {
        id: entry_id("edu", index),
        ..School::default()
    };
    let keep = |school: &mut School, text: String| {
        school.notes.push(Bullet {
            id: bullet_id("edu", index, school.notes.len()),
            text,
        });
    };
    for line in block {
        if is_bullet(line) {
            keep(&mut school, bullet_text(line));
            continue;
        }
        // "BSc Mathematics, 2016 - 2019" is a credential with a range on it,
        // not a date line that happens to mention a degree.
        let text = match split_dates(line) {
            Some((start, end, rest)) => {
                school.start = start;
                school.end = end;
                rest
            }
            None => line.clone(),
        };
        if text.is_empty() {
            continue;
        }
        if school.institution.is_empty() {
            school.institution = text;
        } else if is_labelled_detail(&text) || is_a_detail_line(&text) {
            keep(&mut school, text);
        } else if school.credential.is_empty() {
            school.credential = text;
        } else if school.location.is_empty() {
            school.location = text;
        } else {
            // A thesis title or a line of coursework.
            keep(&mut school, text);
        }
    }
    school
}
