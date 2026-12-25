//! The contact block, and finding the details wherever they were put.

use super::dates::is_only_dates;
use super::headings::heading_key;
use crate::model::Contact;
use regex::{Match, Regex};
use std::sync::OnceLock;

pub(super) fn email_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\w.+-]+@[\w-]+\.[\w.-]+").unwrap())
}

/// A run of digits and the punctuation people put between them. The shape
/// alone cannot tell a phone number from a street number, so `find_phone`
/// counts the digits afterwards — that is what separates "+44 20 7946 0958"
/// from "12 Acacia Avenue".
pub(super) fn phone_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\+?\(?\d[\d\s().-]{6,}\d").unwrap())
}

/// Every national format that reaches this app carries between 9 and 15 digits
/// — the E.164 ceiling. Anything shorter is a house number or a year.
pub(super) fn find_phone(line: &str) -> Option<&str> {
    phone_re()
        .find_iter(line)
        .map(|m| m.as_str())
        .find(|found| {
            let digits = found.chars().filter(char::is_ascii_digit).count();
            (9..=15).contains(&digits) && !is_only_dates(found) && !is_a_run_of_years(found)
        })
}

/// "2019 2020 2021" has as many digits as a phone number.
fn is_a_run_of_years(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|group| !group.is_empty())
        .all(|group| group.len() == 4 && (group.starts_with("19") || group.starts_with("20")))
}

pub(super) fn link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:https?://)?(?:[\w-]+\.)+[a-z]{2,}(?:/[\w./#?=&%~+:@-]*)?").unwrap()
    })
}

/// A scheme, a `www.` or a path. Without one, "Booking.com" is as likely to be
/// an employer as a website.
fn is_plainly_a_link(link: &str) -> bool {
    link.contains('/') || link.starts_with("www.")
}

/// The links on a line, by position. The domain inside an email address is not
/// one, and neither is "Node.js".
fn links_in(line: &str) -> Vec<Match<'_>> {
    const FILE_ENDINGS: [&str; 6] = [".js", ".ts", ".jsx", ".tsx", ".json", ".css"];
    let emails: Vec<Match> = email_re().find_iter(line).collect();
    link_re()
        .find_iter(line)
        .filter(|link| {
            !emails
                .iter()
                .any(|email| link.start() < email.end() && email.start() < link.end())
        })
        .filter(|link| {
            is_plainly_a_link(link.as_str())
                || !FILE_ENDINGS.iter().any(|end| link.as_str().ends_with(end))
        })
        .collect()
}

fn has_text(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// A line of nothing but email addresses, phone numbers and links.
pub(super) fn is_only_details(line: &str) -> bool {
    let mut leftover = line.to_string();
    for link in links_in(line).iter().rev() {
        leftover.replace_range(link.range(), "");
    }
    let leftover = email_re().replace_all(&leftover, "").into_owned();
    match find_phone(&leftover) {
        Some(phone) => !has_text(&leftover.replacen(phone, "", 1)),
        None => !has_text(&leftover),
    }
}

/// A detail written under an entry, such as a project's address. It says
/// something about the entry; it never names one. A bare "Booking.com" does.
pub(super) fn is_a_detail_line(line: &str) -> bool {
    is_only_details(line)
        && (email_re().is_match(line)
            || find_phone(line).is_some()
            || links_in(line)
                .iter()
                .any(|link| is_plainly_a_link(link.as_str())))
}

/// Whether everything on the line is already in the contact block, so that
/// leaving it out of a section loses nothing.
pub(super) fn is_in_contact(line: &str, contact: &Contact) -> bool {
    if !is_only_details(line) {
        return false;
    }
    let mut known: Vec<&str> = contact.links.iter().map(String::as_str).collect();
    known.extend([contact.email.as_str(), contact.phone.as_str()]);
    known.sort_by_key(|detail| std::cmp::Reverse(detail.len()));
    let mut leftover = line.to_string();
    for detail in known.into_iter().filter(|detail| !detail.is_empty()) {
        leftover = leftover.replace(detail, " ");
    }
    !has_text(&leftover)
}

/// What a page calls itself, rather than what the person is called.
pub(super) const DOCUMENT_TITLES: [&str; 5] =
    ["resume", "résumé", "curriculum vitae", "cv", "resumé"];

/// Separators people put between contact details. Stripping them is what turns
/// a leftover "· ·  London ·" back into "London".
pub(super) const CONTACT_SEPARATORS: [char; 7] = ['·', '|', ',', '-', '–', '—', '•'];

/// Separators that can divide a name from the contact details beside it on one
/// line. A bare hyphen is deliberately absent: "Anne-Marie" must survive.
pub(super) const NAME_SEPARATORS: [&str; 5] = ["·", "|", "•", " - ", " — "];

/// What sat above the first heading: the contact details, plus any prose that
/// was too long to be one. That prose is almost always an unlabelled summary,
/// and it is never an address.
pub(super) struct Header {
    pub(super) contact: Contact,
    pub(super) prose: Vec<String>,
}

/// A contact detail is short. Past this, the line is a sentence.
pub(super) const CONTACT_LENGTH: usize = 80;

/// A line under the name that is a sentence, not a city. "London, UK" stays
/// a location; "Senior analyst open to remote work" is the unlabelled summary.
pub(super) fn looks_like_header_prose(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.ends_with(['.', '!', '?']) {
        return true;
    }
    let words = trimmed.split_whitespace().count();
    words >= 6 && !trimmed.contains(',')
}

/// Takes the email, phone and links off a header line and returns the rest. A
/// second email or phone stays in the rest, because the block holds only one.
fn lift_details(line: &str, contact: &mut Contact) -> String {
    let mut leftover = line.to_string();
    let mut bare = Vec::new();
    for link in links_in(line).iter().rev() {
        if is_plainly_a_link(link.as_str()) {
            leftover.replace_range(link.range(), "");
        } else {
            bare.push(link.as_str());
        }
    }
    if let Some(email) = email_re().find(line).map(|m| m.as_str()) {
        if contact.email.is_empty() {
            contact.email = email.to_string();
        }
        if contact.email == email {
            leftover = leftover.replacen(email, "", 1);
        }
    }
    if let Some(phone) = find_phone(&leftover).map(str::to_string) {
        if contact.phone.is_empty() {
            contact.phone = phone.trim().to_string();
        }
        if contact.phone == phone.trim() {
            leftover = leftover.replacen(&phone, "", 1);
        }
    }
    // A domain inside a sentence is part of the sentence.
    if !looks_like_header_prose(strip_separators(&leftover)) {
        bare.retain(|link| {
            let Some(at) = leftover.rfind(link) else {
                return true;
            };
            if leftover[..at].trim_end().ends_with(" at") {
                return false;
            }
            leftover.replace_range(at..at + link.len(), "");
            true
        });
    } else {
        bare.clear();
    }
    for link in links_in(line) {
        let link = link.as_str();
        if (is_plainly_a_link(link) || bare.contains(&link))
            && !contact.links.iter().any(|known| known == link)
        {
            contact.links.push(link.to_string());
        }
    }
    leftover
}

pub(super) fn parse_contact(header: &[String]) -> Header {
    let mut prose: Vec<String> = Vec::new();
    let mut contact = Contact::default();
    // "RESUME" over the top of the page is a label, not a person.
    let header = match header.split_first() {
        Some((first, rest)) if DOCUMENT_TITLES.contains(&heading_key(first).as_str()) => rest,
        _ => header,
    };
    for line in header {
        let leftover = lift_details(line, &mut contact);
        let remainder = strip_separators(&leftover);
        if !has_text(remainder) {
            continue;
        }

        // Many templates put everything on line one: "Ada Lovelace | Address |
        // Phone | Email". The details have already been lifted out above, so
        // what remains before the first separator is the name. Whatever follows
        // it is still text the user typed — a job title, a city.
        if contact.name.is_empty() {
            let split = NAME_SEPARATORS
                .iter()
                .filter_map(|separator| remainder.find(separator))
                .min();
            let (name, rest) = remainder.split_at(split.unwrap_or(remainder.len()));
            contact.name = name.trim().to_string();
            contact.location = rest
                .split(['·', '|', '•'])
                .map(strip_separators)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            continue;
        }

        // The name line is the name, never a location. Everything below it that
        // is not an email, a phone number or a link is text the user typed, so
        // every such line is kept.
        if remainder.chars().count() > CONTACT_LENGTH || looks_like_header_prose(remainder) {
            prose.push(remainder.to_string());
        } else if contact.location.is_empty() {
            contact.location = remainder.to_string();
        } else {
            contact.location.push_str(" · ");
            contact.location.push_str(remainder);
        }
    }
    Header { contact, prose }
}

/// Contact lines arrive wrapped in the separators that divided them.
pub(super) fn strip_separators(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || CONTACT_SEPARATORS.contains(&c))
}

/// An email address or a phone number is worth finding wherever it was put —
/// several templates set the contact block in the footer. A link is not: below
/// the header it may belong to a project or be an employer, so it is only taken
/// from a contact block or when it is a LinkedIn profile.
pub(super) fn fill_missing_contact(contact: &mut Contact, lines: &[String]) {
    for line in lines {
        if contact.email.is_empty() {
            if let Some(found) = email_re().find(line) {
                contact.email = found.as_str().to_string();
            }
        }
        if contact.phone.is_empty() {
            if let Some(found) = find_phone(line) {
                contact.phone = found.trim().to_string();
            }
        }
    }
    for block in lines.split(|line| !is_only_details(line)) {
        let is_contact_block = block
            .iter()
            .any(|line| email_re().is_match(line) || find_phone(line).is_some());
        for link in block.iter().flat_map(|line| links_in(line)) {
            let link = link.as_str();
            if (is_contact_block || link.contains("linkedin.com/in/"))
                && !contact.links.iter().any(|known| known == link)
            {
                contact.links.push(link.to_string());
            }
        }
    }
}
