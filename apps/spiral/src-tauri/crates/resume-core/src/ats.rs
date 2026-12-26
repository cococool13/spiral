use serde::{Deserialize, Serialize};

use crate::model::{DateMark, ResumeDoc};
use crate::parse_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ContactField {
    Name,
    Email,
    Phone,
    Location,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Finding {
    UnknownHeading { raw: String },
    UnparsedDate { raw: String },
    MissingContact { field: ContactField },
}

pub fn check(text: &str, doc: &ResumeDoc) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut above = "";
    for line in text.lines() {
        if unknown_heading(line) && !is_known_field(line, above, doc) {
            findings.push(Finding::UnknownHeading {
                raw: line.trim().to_string(),
            });
        }
        above = line;
    }
    for role in doc.roles() {
        date_finding(&role.start, &mut findings);
        date_finding(&role.end, &mut findings);
    }
    for school in &doc.education {
        date_finding(&school.start, &mut findings);
        date_finding(&school.end, &mut findings);
    }
    for (value, field) in [
        (&doc.contact.name, ContactField::Name),
        (&doc.contact.email, ContactField::Email),
        (&doc.contact.phone, ContactField::Phone),
        (&doc.contact.location, ContactField::Location),
    ] {
        if value.trim().is_empty() {
            findings.push(Finding::MissingContact { field });
        }
    }
    findings
}

fn date_finding(mark: &DateMark, findings: &mut Vec<Finding>) {
    if mark.raw.trim().is_empty() || mark.year.is_some() || mark.present {
        return;
    }
    findings.push(Finding::UnparsedDate {
        raw: mark.raw.clone(),
    });
}

/// True when the line is a name, an employer, a place or a school the parser
/// already put in its own field, alone or together: "IBM, NEW YORK".
///
/// The parser also files a heading it does not know as an entry of its own or
/// as the place of the entry above, so an entry counts only when it has dates,
/// and its second line only when it follows straight on from the first.
fn is_known_field(line: &str, above: &str, doc: &ResumeDoc) -> bool {
    let parts: Vec<&str> = line.split([',', '|', '·', '•', '—', '–']).collect();
    let follows_on = !above.trim().is_empty() && !parse_text::looks_bulleted(above.trim());
    let dated = |start: &DateMark, end: &DateMark| !(start.raw.is_empty() && end.raw.is_empty());
    let mut fields = vec![&doc.contact.name, &doc.contact.location];
    for role in doc.roles().filter(|role| dated(&role.start, &role.end)) {
        fields.push(&role.title);
        if follows_on || parts.len() > 1 {
            fields.extend([&role.organization, &role.location]);
        }
    }
    let schools = doc.education.iter();
    for school in schools.filter(|school| dated(&school.start, &school.end)) {
        fields.push(&school.institution);
        if follows_on || parts.len() > 1 {
            fields.extend([&school.credential, &school.location]);
        }
    }
    let known = |part: &str| {
        let part = part.trim().to_lowercase();
        part.is_empty()
            || fields
                .iter()
                .any(|field| field.trim().to_lowercase() == part)
    };
    known(line) || parts.into_iter().all(known)
}

fn unknown_heading(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() < 3 || trimmed.len() > 40 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.contains('@') || lower.contains("http") {
        return false;
    }
    if parse_text::looks_bulleted(trimmed) || parse_text::known_heading(trimmed) {
        return false;
    }
    let words = trimmed.split_whitespace().count();
    if words == 0 || words > 4 {
        return false;
    }
    let letters: String = trimmed
        .chars()
        .filter(|ch| ch.is_ascii_alphabetic())
        .collect();
    if letters.is_empty() {
        return false;
    }
    let caps = letters.chars().all(|ch| ch.is_ascii_uppercase());
    caps || trimmed.ends_with(':')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_text::parse_text;

    fn two_page_text() -> String {
        let mut lines = vec![
            "Ada Lovelace".to_string(),
            "ada@example.com".to_string(),
            "555-0100".to_string(),
            "London".to_string(),
            String::new(),
            "EXPERIENCE".to_string(),
        ];
        for role in 0..6 {
            lines.push(format!("Analyst {role}, Office {role}"));
            lines.push("Jan 2020 - Dec 2021".to_string());
            for bullet in 0..8 {
                lines.push(format!(
                    "- Wrote report {role}-{bullet} for the board and filed the numbers the same week."
                ));
            }
        }
        lines.push(String::new());
        lines.push("SIDE QUESTS".to_string());
        lines.push("Kept a private index of the papers.".to_string());
        lines.join("\n")
    }

    #[test]
    fn two_page_check_finishes_within_100ms() {
        let text = two_page_text();
        let doc = parse_text(&text);
        assert!(text.len() > 2000, "fixture was {} bytes", text.len());
        let _ = check(&text, &doc);
        let started = std::time::Instant::now();
        let findings = check(&text, &doc);
        let elapsed = started.elapsed();
        assert!(
            elapsed.as_millis() < 100,
            "ats check took {elapsed:?} with {} findings",
            findings.len()
        );
        assert!(findings.iter().any(|finding| matches!(
            finding,
            Finding::UnknownHeading { raw } if raw == "SIDE QUESTS"
        )));
    }

    #[test]
    fn a_name_and_a_known_heading_are_not_findings() {
        let text = "Ada Lovelace\nada@example.com\n\nEXPERIENCE\nAnalyst, Admiralty\nJan 2021 - Present\n- Wrote it\n";
        let doc = parse_text(text);
        let findings = check(text, &doc);
        assert!(findings.iter().all(|finding| !matches!(
            finding,
            Finding::UnknownHeading { raw } if raw == "Ada Lovelace" || raw == "EXPERIENCE"
        )));
    }

    #[test]
    fn missing_contact_and_an_unparsed_date_are_named() {
        let mut doc = ResumeDoc::empty();
        doc.experience.push(crate::model::Role {
            id: "exp-0".into(),
            title: "Analyst".into(),
            organization: "Admiralty".into(),
            end: DateMark {
                raw: "last spring".into(),
                ..DateMark::default()
            },
            ..crate::model::Role::default()
        });
        let findings = check("", &doc);
        assert!(findings.contains(&Finding::MissingContact {
            field: ContactField::Name
        }));
        assert!(findings.contains(&Finding::UnparsedDate {
            raw: "last spring".into()
        }));
    }

    #[test]
    fn a_name_an_employer_or_a_place_in_capitals_is_not_a_heading() {
        for text in [
            "ADA LOVELACE\nada@example.com\n\nEXPERIENCE\nAnalyst, Admiralty\nJan 2021 - Present\n- Wrote it\n",
            "Ada Lovelace\n\nEXPERIENCE\nIBM\nAnalyst\nJan 2021 - Present\n- Wrote it\n",
            "Ada Lovelace\n\nEXPERIENCE\nAnalyst\nIBM\nNEW YORK\nJan 2021 - Present\n- Wrote it\n",
            "Ada Lovelace\n\nEXPERIENCE\nIBM, NEW YORK\nJan 2021 - Present\n- Wrote it\n",
            "Ada Lovelace\n\nEDUCATION\nMIT\nBSc Mathematics\n2016 - 2019\n",
        ] {
            let findings = check(text, &parse_text(text));
            assert!(
                !findings
                    .iter()
                    .any(|finding| matches!(finding, Finding::UnknownHeading { .. })),
                "{text}\n{findings:?}"
            );
        }
    }
}
