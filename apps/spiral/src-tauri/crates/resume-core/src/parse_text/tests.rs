use super::headings::*;
use super::*;

#[test]
fn reads_the_name_from_the_first_line() {
    let doc = parse_text("Ada Lovelace\nada@example.com\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
}

#[test]
fn finds_email_and_phone_anywhere_in_the_header() {
    let doc = parse_text("Ada Lovelace\nLondon · (555) 123-4567 · ada@example.com\n");
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.contact.phone, "(555) 123-4567");
}

/// Whatever is left on a header line after the email, phone and links have
/// been taken is almost always the place the person lives. Dropping it
/// would lose text the user typed, which is the one thing this parser must
/// never do.
#[test]
fn keeps_the_leftover_header_text_as_a_location() {
    let doc = parse_text("Ada Lovelace\nLondon · (555) 123-4567 · ada@example.com\n");
    assert_eq!(doc.contact.location, "London");
}

/// Many templates put the whole contact block on line one. Taking that
/// line whole would make all of it the person's name.
#[test]
fn a_name_sharing_its_line_with_contact_details_is_read_alone() {
    let doc = parse_text("Ada Lovelace | 12 Acacia Ave | (555) 123-4567 | ada@example.com\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.email, "ada@example.com");
}

/// Splitting the name off line one must not discard the rest of it: a
/// title or a city sharing that line has nowhere else to go.
#[test]
fn text_after_the_name_on_line_one_is_kept_rather_than_dropped() {
    let doc = parse_text("Ada Lovelace | Senior Engineer | ada@example.com\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.contact.location, "Senior Engineer");
}

#[test]
fn a_hyphenated_name_is_not_split() {
    let doc = parse_text("Anne-Marie Saint-Clair\nanne@example.com\n");
    assert_eq!(doc.contact.name, "Anne-Marie Saint-Clair");
}

#[test]
fn a_name_with_a_spaced_dash_before_details_is_split_there() {
    let doc = parse_text("Ada Lovelace - ada@example.com\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
}

#[test]
fn does_not_mistake_the_name_line_for_a_location() {
    let doc = parse_text("Ada Lovelace\nada@example.com\n");
    assert_eq!(doc.contact.location, "");
}

#[test]
fn collects_links_and_ignores_the_email_as_a_link() {
    let doc = parse_text("Ada Lovelace\nada@example.com\ngithub.com/ada\n");
    assert_eq!(doc.contact.links, vec!["github.com/ada".to_string()]);
}

#[test]
fn empty_input_gives_an_empty_document() {
    assert_eq!(parse_text("   \n\n"), crate::model::ResumeDoc::empty());
}

const SAMPLE: &str = "\
Ada Lovelace
ada@example.com

SUMMARY
Analytical engine programmer.

EXPERIENCE
Analyst, Admiralty
Jan 2021 - Present
- Wrote the first algorithm

EDUCATION
University of London
BSc Mathematics, 2019

SKILLS
Rust, Analysis, Notation
";

#[test]
fn splits_into_the_sections_it_recognises() {
    let lines = lines_of(SAMPLE);
    let (header, sections) = split_sections(&lines);
    assert_eq!(header, vec!["Ada Lovelace", "ada@example.com"]);
    let kinds: Vec<Section> = sections.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        kinds,
        vec![
            Section::Summary,
            Section::Experience,
            Section::Education,
            Section::Skills
        ]
    );
}

#[test]
fn heading_matching_ignores_case_and_punctuation() {
    let lines = lines_of("Ada\n\nWork Experience:\nAnalyst\n");
    let (_, sections) = split_sections(&lines);
    assert_eq!(sections[0].0, Section::Experience);
}

#[test]
fn a_long_line_is_body_text_not_a_heading() {
    let long = "Experience building distributed systems across three teams and two continents";
    let lines = lines_of(&format!("Ada\n\nSUMMARY\n{long}\n"));
    let (_, sections) = split_sections(&lines);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].1, vec![long.to_string()]);
}

#[test]
fn summary_and_skills_land_on_the_document() {
    let doc = parse_text(SAMPLE);
    assert_eq!(doc.summary, "Analytical engine programmer.");
    assert_eq!(doc.skills.len(), 1);
    assert_eq!(doc.skills[0].label, "");
    assert_eq!(doc.skills[0].items, vec!["Rust", "Analysis", "Notation"]);
    assert_eq!(doc.contact.name, "Ada Lovelace");
}

#[test]
fn builds_a_role_from_a_title_line_a_date_line_and_bullets() {
    let doc = parse_text(SAMPLE);
    assert_eq!(doc.experience.len(), 1);
    let role = &doc.experience[0];
    assert_eq!(role.title, "Analyst");
    assert_eq!(role.organization, "Admiralty");
    assert_eq!(role.start.year, Some(2021));
    assert!(role.end.present);
    assert_eq!(role.bullets.len(), 1);
    assert_eq!(role.bullets[0].text, "Wrote the first algorithm");
    assert_eq!(role.bullets[0].id, "exp-0-b-0");
    assert_eq!(role.id, "exp-0");
}

#[test]
fn a_date_on_the_same_line_as_the_title_still_works() {
    let doc =
        parse_text("Ada\n\nEXPERIENCE\nAnalyst, Admiralty (Jan 2021 - Mar 2023)\n- Did the work\n");
    let role = &doc.experience[0];
    assert_eq!(role.title, "Analyst");
    assert_eq!(role.organization, "Admiralty");
    assert_eq!(role.end.year, Some(2023));
    assert_eq!(role.bullets.len(), 1);
}

#[test]
fn a_second_entry_starts_at_the_next_non_bullet_line() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- One\nIntern, Works\n2020 - 2021\n- Two\n",
    );
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[1].title, "Intern");
    assert_eq!(doc.experience[1].bullets[0].id, "exp-1-b-0");
}

#[test]
fn labelled_skill_lines_become_groups() {
    let doc = parse_text("Ada\n\nSKILLS\nTechnical: Rust, Python\nLanguage: French, Latin\n");
    assert_eq!(doc.skills.len(), 2);
    assert_eq!(doc.skills[0].label, "Technical");
    assert_eq!(doc.skills[0].items, vec!["Rust", "Python"]);
    assert_eq!(doc.skills[1].label, "Language");
}

/// A sentence that happens to contain a colon is not a category.
#[test]
fn a_long_phrase_before_a_colon_is_not_a_label() {
    let doc = parse_text("Ada\n\nSKILLS\nThings I have used across many teams: Rust, Python\n");
    assert_eq!(doc.skills.len(), 1);
    assert_eq!(doc.skills[0].label, "");
}

#[test]
fn leadership_awards_and_interests_are_parsed() {
    let doc = parse_text(
        "Ada\n\nLEADERSHIP & ACTIVITIES\nPresident, Chess Club\n2021 - 2022\n- Ran the league\n\nAWARDS\nDean's List\nDe Morgan Medal\n\nINTERESTS\nWeaving, Number theory\n",
    );
    assert_eq!(doc.leadership.len(), 1);
    assert_eq!(doc.leadership[0].title, "President");
    assert_eq!(doc.leadership[0].id, "lead-0");
    assert_eq!(doc.leadership[0].bullets[0].id, "lead-0-b-0");
    assert_eq!(doc.awards, vec!["Dean's List", "De Morgan Medal"]);
    assert_eq!(doc.interests, vec!["Weaving", "Number theory"]);
}

#[test]
fn education_keeps_institution_and_credential() {
    let doc = parse_text(SAMPLE);
    assert_eq!(doc.education.len(), 1);
    assert_eq!(doc.education[0].institution, "University of London");
    assert_eq!(doc.education[0].credential, "BSc Mathematics, 2019");
    assert_eq!(doc.education[0].id, "edu-0");
}

/// The most common entry shape in the wild: the dates sit on the heading
/// line and the office sits on the line below it.
#[test]
fn a_location_under_a_dated_heading_stays_in_the_same_role() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty  Jan 2021 - Present\nLondon, UK\n- Wrote the first algorithm\n",
    );
    assert_eq!(doc.experience.len(), 1, "split into phantom roles");
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Admiralty");
    assert_eq!(doc.experience[0].location, "London, UK");
    assert_eq!(doc.experience[0].bullets.len(), 1);
}

/// Dates on their own line, then the office, then the bullets — the most
/// common layout after a Word export.
#[test]
fn a_location_under_a_bare_date_stays_in_the_same_role() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\nJan 2021 - Present\nLondon, UK\n- Wrote the first algorithm\n",
    );
    assert_eq!(doc.experience.len(), 1, "split into phantom roles");
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Admiralty");
    assert_eq!(doc.experience[0].location, "London, UK");
    assert_eq!(doc.experience[0].bullets.len(), 1);
    assert_eq!(
        doc.experience[0].bullets[0].text,
        "Wrote the first algorithm"
    );
}

/// Two jobs with dates on the line below each title must still split.
#[test]
fn two_roles_with_dates_on_the_next_line_are_two_roles() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\nJan 2021 - Present\nIntern, Works\nJun 2019 - Dec 2020\n",
    );
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[1].title, "Intern");
}

#[test]
fn an_unmarked_achievement_under_a_bare_date_stays_a_bullet() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\nJan 2021 - Present\nWrote the first algorithm\nCut report turnaround from 9 days to 2\n",
    );
    assert_eq!(
        doc.experience.len(),
        1,
        "split into phantom roles: {:?}",
        doc.experience
            .iter()
            .map(|r| r.title.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(doc.experience[0].title, "Analyst");
    assert!(
        doc.experience[0]
            .bullets
            .iter()
            .any(|b| b.text == "Wrote the first algorithm"),
        "{:?}",
        doc.experience[0].bullets
    );
}

/// The same rule must not glue two dated headings together.
#[test]
fn two_dated_headings_in_a_row_are_two_roles() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty  2021 - 2023\nIntern, Works  2019 - 2021\n",
    );
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[1].title, "Intern");
}

/// PDF pages repeat their headings.
#[test]
fn a_second_heading_of_the_same_kind_adds_to_the_first() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- One\n\nEXPERIENCE\nIntern, Works\n2019 - 2021\n- Two\n",
    );
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[1].title, "Intern");
    assert_eq!(doc.experience[1].bullets[0].id, "exp-1-b-0");
}

/// Nothing the user typed may be dropped. An extra line under a role has to
/// land somewhere the Check screen can show it.
#[test]
fn extra_lines_under_a_role_are_kept() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst\nAdmiralty\nLondon, UK\nContract, three days a week\nJan 2021 - Present\n- Wrote it\n",
    );
    let role = &doc.experience[0];
    assert_eq!(role.title, "Analyst");
    assert_eq!(role.organization, "Admiralty");
    assert_eq!(role.location, "London, UK");
    assert!(
        role.bullets
            .iter()
            .any(|b| b.text == "Contract, three days a week"),
        "a line was dropped: {:?}",
        role.bullets
    );
}

#[test]
fn extra_lines_under_a_school_are_kept() {
    let doc = parse_text(
        "Ada\n\nEDUCATION\nUniversity of London\nBSc Mathematics\nLondon, UK\nThesis on the analytical engine\n",
    );
    let school = &doc.education[0];
    assert_eq!(school.institution, "University of London");
    assert_eq!(school.credential, "BSc Mathematics");
    assert_eq!(school.location, "London, UK");
    assert_eq!(school.notes[0].text, "Thesis on the analytical engine");
}

#[test]
fn a_credential_that_shares_a_line_with_its_dates_is_kept() {
    let doc = parse_text("Ada\n\nEDUCATION\nUniversity of London\nBSc Mathematics, 2016 - 2019\n");
    assert_eq!(doc.education[0].institution, "University of London");
    assert_eq!(doc.education[0].credential, "BSc Mathematics");
    assert_eq!(doc.education[0].start.raw, "2016");
    assert_eq!(doc.education[0].end.raw, "2019");
}

#[test]
fn a_third_header_line_is_kept_beside_the_second() {
    let doc = parse_text("Ada Lovelace\nLondon, UK\nOpen to relocation\nada@example.com\n");
    assert_eq!(doc.contact.location, "London, UK · Open to relocation");
}

#[test]
fn an_international_number_is_read_as_a_phone() {
    let doc = parse_text("Ada Lovelace\n+44 20 7946 0958 · ada@example.com\n");
    assert_eq!(doc.contact.phone, "+44 20 7946 0958");
    assert_eq!(doc.contact.location, "");
}

/// A street number is not a phone number.
#[test]
fn an_address_is_not_read_as_a_phone() {
    let doc = parse_text("Ada Lovelace\n12 Acacia Avenue, London\n");
    assert_eq!(doc.contact.phone, "");
    assert_eq!(doc.contact.location, "12 Acacia Avenue, London");
}

/// A bullet glyph alone on a line is what PDF extraction produces. It
/// belongs to the sentence under it.
#[test]
fn a_bullet_mark_alone_on_a_line_joins_the_line_below() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n•\nWrote the first algorithm\n",
    );
    assert_eq!(doc.experience[0].bullets.len(), 1);
    assert_eq!(
        doc.experience[0].bullets[0].text,
        "Wrote the first algorithm"
    );
}

/// Word writes its bullets in a symbol font, which arrives as a private-use
/// character rather than a dash.
#[test]
fn word_and_pdf_bullet_glyphs_are_read_as_bullets() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n\u{f0b7} Wrote it\n▪ Shipped it\n",
    );
    assert_eq!(doc.experience[0].bullets.len(), 2);
    assert_eq!(doc.experience[0].bullets[0].text, "Wrote it");
    assert_eq!(doc.experience[0].bullets[1].text, "Shipped it");
}

#[test]
fn an_ampersand_heading_matches_its_spelled_out_twin() {
    let doc = parse_text("Ada\n\nHONORS & AWARDS\nDean's List\n");
    assert_eq!(doc.awards, vec!["Dean's List"]);
}

/// Extractors leave double spaces inside headings.
#[test]
fn a_heading_with_ragged_spacing_still_matches() {
    let doc = parse_text("Ada\n\nWORK  HISTORY\nAnalyst, Admiralty\n");
    assert_eq!(doc.experience.len(), 1);
}

/// An award with a comma in it is one award, not two.
#[test]
fn awards_listed_one_per_line_are_never_split_on_their_commas() {
    let doc = parse_text("Ada\n\nAWARDS\nDean's List, Fall 2021\nDe Morgan Medal\n");
    assert_eq!(
        doc.awards,
        vec!["Dean's List, Fall 2021", "De Morgan Medal"]
    );
}

/// The word in front of a year is only part of the date when it is a month.
#[test]
fn the_word_before_a_year_is_kept_unless_it_is_a_month() {
    let doc = parse_text("Ada\n\nEXPERIENCE\nAnalyst, Acme 2021 - 2023\n- Did it\n");
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Acme");
    assert_eq!(doc.experience[0].start.raw, "2021");
    let (start, _) = parse_date_range("Acme 2021 - 2023").unwrap();
    assert_eq!(start.raw, "2021");
    assert_eq!(start.month, None);
}

/// Contact details do not always sit at the top. Losing an email address
/// costs the user the job, so it is looked for everywhere before giving up.
#[test]
fn contact_details_are_found_below_the_first_heading_too() {
    let doc = parse_text(
        "Ada Lovelace\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Did it\n\nCONTACT\nada@example.com | (555) 123-4567 | github.com/ada\n",
    );
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.contact.phone, "(555) 123-4567");
    assert_eq!(doc.contact.links, vec!["github.com/ada".to_string()]);
}

/// A resume with no headings at all: the roles are still roles.
#[test]
fn a_resume_with_no_headings_still_finds_its_roles() {
    let doc = parse_text(
        "Ada Lovelace\nada@example.com\n\nAnalyst, Admiralty\nJan 2021 - Present\n- Wrote the first algorithm\n\nIntern, Works\n2019 - 2020\n- Checked the tables\n",
    );
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[0].organization, "Admiralty");
    assert_eq!(doc.experience[1].title, "Intern");
}

/// Pasted from a markdown file, which is how a developer keeps a resume.
#[test]
fn a_markdown_resume_reads_as_a_resume() {
    let doc = parse_text(
        "# Ada Lovelace\n**ada@example.com**\n\n## Experience\n**Analyst**, Admiralty\n*Jan 2021 - Present*\n\n1. Wrote the first algorithm\n2. Cut turnaround to 2 days\n",
    );
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Admiralty");
    assert_eq!(doc.experience[0].bullets.len(), 2);
    assert_eq!(
        doc.experience[0].bullets[0].text,
        "Wrote the first algorithm"
    );
}

/// "RESUME" across the top is a label on the page, not what anyone is called.
#[test]
fn a_document_title_is_not_read_as_the_name() {
    let doc = parse_text("CURRICULUM VITAE\nAda Lovelace\nada@example.com\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
    let doc = parse_text("Résumé\nAda Lovelace\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
}

/// Whatever is submitted. None of these is a resume; none of them may take
/// the app down, and all of them have to come back in reasonable time.
#[test]
fn nothing_thrown_at_the_parser_makes_it_panic() {
    let long_word = "x".repeat(200_000);
    let dashes = "-".repeat(20_000);
    let years = "2021-".repeat(8_000);
    let many_lines = "Analyst, Admiralty\n2021 - 2023\n- Did it\n".repeat(2_000);
    let cases = [
        "",
        "\0\0\0",
        "\u{feff}Ada Lovelace",
        "\r\n\r\n\r\n",
        "«»‹›〈〉《》",
        "🙂🙂🙂 · 🙂",
        "אדה לאבלייס\nada@example.com",
        "エイダ・ラブレス\n東京",
        ":::::::::",
        "EXPERIENCE\nEXPERIENCE\nEXPERIENCE",
        "- - - - - - - -",
        &long_word,
        &dashes,
        &years,
        &many_lines,
    ];
    for case in cases {
        let doc = parse_text(case);
        // Serializing proves the document is well formed, not merely built.
        serde_json::to_string(&doc).unwrap();
    }
}

/// A rule drawn out of underscores, and the page number in a footer. Both
/// come out of a PDF as lines in the middle of a section.
#[test]
fn page_furniture_is_not_content() {
    let doc = parse_text(
        "Ada Lovelace\n________________________\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Wrote it\n-----\nPage 2 of 3\nIntern, Works\n2019 - 2020\n- Checked it\n",
    );
    assert_eq!(doc.experience.len(), 2);
    assert!(
        doc.roles()
            .all(|r| r.bullets.iter().all(|b| !b.text.is_empty())),
        "an empty bullet survived: {:?}",
        doc.experience
    );
    assert_eq!(doc.experience[1].title, "Intern");
}

/// But a year alone on a line is a date, not a page number.
#[test]
fn a_bare_year_is_never_mistaken_for_page_furniture() {
    let doc = parse_text("Ada\n\nEDUCATION\nUniversity of London\nBSc Mathematics\n2019\n");
    assert_eq!(doc.education[0].credential, "BSc Mathematics");
    assert!(
        doc.education[0].notes.iter().any(|n| n.text == "2019")
            || doc.education[0].location == "2019",
        "the year was dropped: {:?}",
        doc.education[0]
    );
}

/// Word's second bullet level is the letter o in a symbol font, and that is
/// exactly what comes out of a PDF: "o Managed the team".
#[test]
fn a_word_sub_bullet_is_a_bullet() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Ran the office\no Managed the team\n",
    );
    assert_eq!(doc.experience[0].bullets.len(), 2);
    assert_eq!(doc.experience[0].bullets[1].text, "Managed the team");
}

/// A resume written in another language is still a resume.
#[test]
fn headings_in_other_languages_are_recognised() {
    let doc = parse_text(
        "Ada Lovelace\n\nEXPERIENCIA LABORAL\nAnalista, Admiralty\n2021 - 2023\n- Escribió el primer algoritmo\n\nEDUCACIÓN\nUniversidad de Londres\n\nHABILIDADES\nRust, Análisis\n",
    );
    assert_eq!(doc.experience.len(), 1, "Spanish experience heading missed");
    assert_eq!(doc.education.len(), 1);
    assert_eq!(doc.skills[0].items.len(), 2);

    let doc = parse_text(
        "Ada Lovelace\n\nEXPÉRIENCE PROFESSIONNELLE\nAnalyste, Admiralty\n2021 - 2023\n- A écrit le premier algorithme\n\nFORMATION\nUniversité de Londres\n",
    );
    assert_eq!(doc.experience.len(), 1, "French experience heading missed");
    assert_eq!(doc.education.len(), 1);

    let doc = parse_text(
        "Ada Lovelace\n\nBERUFSERFAHRUNG\nAnalystin, Admiralty\n2021 - 2023\n- Schrieb den ersten Algorithmus\n\nAUSBILDUNG\nUniversität London\n",
    );
    assert_eq!(doc.experience.len(), 1, "German experience heading missed");
    assert_eq!(doc.education.len(), 1);
}

/// The promise, as a test: every line of a messy real-world resume comes
/// out somewhere in the document. A parser that loses a line loses a job.
#[test]
fn nothing_in_a_messy_resume_is_dropped() {
    const MESSY: &str = "\
Ada Lovelace | Senior Analyst
London, UK | +44 20 7946 0958 | ada@example.com | github.com/ada
Analytical engine programmer with a decade of work across three teams and two continents.

WORK  HISTORY ______ ______
Analyst | Admiralty, London\t\t\tJan 2021–Present
Reporting to the Astronomer Royal on numerical methods and their publication schedule.
•
Wrote the first published algorithm
\u{f0b7} Cut report turnaround from 9 days to 2

Intern | Difference Works, Leeds\t\t\tJun 2020-Dec 2020
- Checked 400 tables of logarithms

EDUCATION
University of London
BSc Mathematics
London, UK
2016 - 2019
Thesis on the analytical engine

Honors & Awards
De Morgan Medal, 2019
Dean's List

Skills: Rust, Analysis, Notation
";
    let doc = parse_text(MESSY);
    let rendered = serde_json::to_string(&doc).unwrap();
    for line in MESSY.lines() {
        // A heading is structure, not content: it becomes the section it
        // names. Everything else has to survive verbatim.
        let content = match (heading_of(line), heading_with_text(line)) {
            (Some(_), _) => String::new(),
            (None, Some((_, rest))) => rest,
            _ => line.to_string(),
        };
        // A date range is stored as its two ends, so "2021–Present" is two
        // words however it was typed.
        for word in content
            .split(|c: char| c.is_whitespace() || "-–—|".contains(c))
            .filter(|w| w.chars().any(char::is_alphanumeric))
        {
            let word = word.trim_matches(|c: char| !c.is_alphanumeric());
            assert!(
                rendered.contains(word),
                "{word:?} was dropped\nfrom: {line}\ninto: {rendered}"
            );
        }
    }
    // And it is read as a resume, not as one long contact block.
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.phone, "+44 20 7946 0958");
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[0].organization, "Admiralty, London");
    assert_eq!(doc.experience[0].bullets.len(), 3);
    assert!(doc.experience[0].end.present);
    assert_eq!(doc.education.len(), 1);
    assert_eq!(doc.awards.len(), 2);
    assert_eq!(doc.skills[0].items.len(), 3);
}

/// Word templates rule a heading off with underscores, broken into pieces
/// by the tabs between them. The rule is part of the line, and the line is
/// still a heading.
#[test]
fn a_heading_ruled_off_with_underscores_is_still_a_heading() {
    let doc = parse_text(
        "Ada\n\nLEADERSHIP ACTIVITIES      ______ ______ ______\nPresident, Chess Club\n",
    );
    assert_eq!(doc.leadership.len(), 1);
    assert_eq!(doc.leadership[0].title, "President");
}

/// A tab run pushing a date to the right margin makes a heading line long.
/// Length is how an entry heading is told from a sentence, so the padding
/// has to go before anything measures it.
#[test]
fn a_line_padded_out_to_the_margin_is_measured_without_the_padding() {
    let pad = " ".repeat(70);
    let prose = "Described the work in a paragraph rather than in bullets, which is what the hybrid templates ask for.";
    let doc = parse_text(&format!(
        "Ada\n\nEXPERIENCE\nAnalyst | Admiralty, London{pad}(2021)\n{prose}\nIntern | Works, Leeds{pad}(2019)\n{prose}\n"
    ));
    assert_eq!(doc.experience.len(), 2, "padding hid the second role");
    assert_eq!(doc.experience[1].title, "Intern");
}

/// A bullet is never a heading, however much its text looks like one.
#[test]
fn a_bullet_that_reads_like_a_heading_stays_a_bullet() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Experience\n- Skills: taught Rust to four teams\n",
    );
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.experience[0].bullets.len(), 2);
    assert!(doc.skills.is_empty());
}

/// "Summary: …" on one line is a heading and its first line of body.
#[test]
fn a_heading_sharing_its_line_with_the_text_under_it_is_still_a_heading() {
    let doc = parse_text("Ada\n\nProfessional Summary: Ten years in analysis.\nLed three teams.\n");
    assert_eq!(doc.summary, "Ten years in analysis. Led three teams.");
}

/// Entries written as a paragraph rather than bullets: the paragraph belongs
/// to the entry above it, and the short line after it starts the next one.
#[test]
fn paragraph_entries_split_at_the_next_short_line() {
    let long = "Tailored every experience section to the job description and studied each listing to find what mattered most to the hiring manager.";
    let doc = parse_text(&format!(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\nJan 2021 - Present\n{long}\nIntern, Works\nJan 2019 - Dec 2020\n{long}\n"
    ));
    assert_eq!(doc.experience.len(), 2);
    assert_eq!(doc.experience[1].title, "Intern");
    assert_eq!(doc.experience[0].bullets[0].text, long);
}

/// A paragraph under the name, with no heading over it, is the summary
/// almost every time — and it is certainly not part of the address.
#[test]
fn a_paragraph_in_the_header_becomes_the_summary() {
    let long = "Analytical engine programmer with ten years of experience across three teams and two continents.";
    let doc = parse_text(&format!(
        "Ada Lovelace\nLondon, UK\n{long}\nada@example.com\n"
    ));
    assert_eq!(doc.contact.location, "London, UK");
    assert_eq!(doc.summary, long);
}

/// A short unlabelled profile line is still a sentence, not a city.
#[test]
fn a_short_header_sentence_becomes_the_summary_not_the_location() {
    let doc = parse_text("Ada Lovelace\nSenior analyst open to remote work\nada@example.com\n");
    assert_eq!(doc.contact.location, "");
    assert_eq!(doc.summary, "Senior analyst open to remote work");
}

/// A real summary always wins over the guessed one.
#[test]
fn a_labelled_summary_beats_a_paragraph_in_the_header() {
    let long = "Analytical engine programmer with ten years of experience across three teams and two continents.";
    let doc = parse_text(&format!("Ada Lovelace\n{long}\n\nSUMMARY\nThe real one.\n"));
    assert_eq!(doc.summary, "The real one.");
}

/// Summary bullets are sentences. Joining them with a bare space glued the
/// last word of one onto the first of the next.
#[test]
fn a_summary_written_as_bullets_loses_its_marks() {
    let doc = parse_text("Ada\n\nSUMMARY\n- Ten years in analysis\n- Led three teams\n");
    assert_eq!(doc.summary, "Ten years in analysis. Led three teams.");
}

/// A letter-spaced heading has to survive whichever door the text came
/// through.
#[test]
fn a_letter_spaced_heading_names_its_section_from_a_paste() {
    let doc = parse_text(
        "A D A   L O V E L A C E\nada@example.com\n\nE D U C A T I O N\nUniversity of London\nBSc Mathematics\n2016 - 2019\n",
    );
    assert_eq!(doc.contact.name, "ADA LOVELACE");
    assert_eq!(
        doc.education.len(),
        1,
        "the letter-spaced heading did not name its section"
    );
    assert_eq!(doc.education[0].institution, "University of London");
}

/// A compound heading letter-spaced with the same gap between letters as
/// between words concatenates to one token. It is still the heading.
#[test]
fn a_letter_spaced_compound_heading_still_names_its_section() {
    let doc = parse_text(
        "Ada Lovelace\nada@example.com\n\nW O R K E X P E R I E N C E\nAnalyst, Admiralty\n2021 - 2023\n- Wrote it\n",
    );
    assert_eq!(
        doc.experience.len(),
        1,
        "WORKEXPERIENCE was not read as a heading"
    );
    assert_eq!(doc.experience[0].organization, "Admiralty");
}

/// Word writes a bullet as a paragraph property, so `import/docx` adds a
/// mark — but only when the line has none.
#[test]
fn a_line_that_already_has_a_mark_is_not_given_a_second_one() {
    for mark in [
        '-', '•', '*', '–', '—', '▪', '▫', '◦', '●', '‣', '∙', '\u{f0b7}',
    ] {
        assert!(
            looks_bulleted(&format!("{mark} Wrote the parser")),
            "{mark:?} was not recognised, so a second mark would be added"
        );
    }
}

/// A footer labelled CONTACT is not a job. The email still has to be found;
/// the heading itself must not become a phantom role.
#[test]
fn a_contact_footer_is_not_a_role() {
    let doc = parse_text(
        "Ada Lovelace\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Wrote it\n\nCONTACT\nada@example.com | (555) 123-4567\n",
    );
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.contact.phone, "(555) 123-4567");
}

/// Same shape: REFERENCES, or a line of nothing but contact details after
/// the last bullet.
#[test]
fn references_and_bare_contact_lines_are_not_roles() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Wrote it\n\nREFERENCES\nAvailable upon request\nlinkedin.com/in/ada\n",
    );
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.contact.links, vec!["linkedin.com/in/ada".to_string()]);
}

/// English "Languages" is a skills heading, the way the Spanish and French
/// tables already treat it. Left unmatched it became a phantom role.
#[test]
fn languages_are_skills() {
    let doc = parse_text("Ada\n\nLANGUAGES\nEnglish, French, Italian\n");
    assert!(doc.experience.is_empty());
    assert_eq!(doc.skills[0].items, vec!["English", "French", "Italian"]);
}

/// Certifications are awards, not a fourth job.
#[test]
fn certifications_are_awards() {
    let doc = parse_text("Ada\n\nCERTIFICATIONS\nAWS Solutions Architect, 2022\n");
    assert_eq!(doc.awards, vec!["AWS Solutions Architect, 2022"]);
}

/// Two-column PDFs glue the rail heading onto the first entry with a space:
/// "EXPERIENCE Analyst, Admiralty". The all-caps heading is the artifact;
/// a job titled "Experience Designer" is title case and must stay one line.
#[test]
fn an_all_caps_heading_glued_onto_the_entry_beside_it_still_splits() {
    let doc = parse_text("Ada\n\nEXPERIENCE Analyst, Admiralty\n2021 - 2023\n- Wrote it\n");
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Admiralty");
    let designer =
        parse_text("Ada\n\nEXPERIENCE\nExperience Designer, Acme\n2021 - 2023\n- Designed it\n");
    assert_eq!(designer.experience[0].title, "Experience Designer");
    assert_eq!(designer.experience[0].organization, "Acme");
}

#[test]
fn an_all_caps_compound_heading_is_not_split_at_and() {
    let skills = parse_text("Ada\n\nSKILLS AND INTERESTS\nRust, Analysis\n");
    assert_eq!(skills.skills[0].items, vec!["Rust", "Analysis"]);
    let honors = parse_text("Ada\n\nHONORS AND AWARDS\nDean's List\n");
    assert_eq!(honors.awards, vec!["Dean's List"]);
    let lead = parse_text(
        "Ada\n\nLEADERSHIP AND ACTIVITIES\nPresident, Chess Club\n2021 - 2022\n- Ran the league\n",
    );
    assert_eq!(lead.leadership.len(), 1);
    assert_eq!(lead.leadership[0].title, "President");
}

/// Numeric month-year dates have to leave the title, the way "Jan 2021"
/// already does.
#[test]
fn a_numeric_date_range_is_lifted_off_the_heading() {
    let doc = parse_text("Ada\n\nEXPERIENCE\nAnalyst, Admiralty 01/2021 - 03/2023\n- Wrote it\n");
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Admiralty");
    assert_eq!(doc.experience[0].start.raw, "01/2021");
    assert_eq!(doc.experience[0].start.month, Some(1));
}

#[test]
fn a_hyphenated_numeric_date_range_is_lifted_off_the_heading() {
    let doc = parse_text("Ada\n\nEXPERIENCE\nAnalyst, Admiralty 01-2021 - 03-2023\n- Wrote it\n");
    assert_eq!(doc.experience[0].title, "Analyst");
    assert_eq!(doc.experience[0].organization, "Admiralty");
    assert_eq!(doc.experience[0].start.raw, "01-2021");
    assert_eq!(doc.experience[0].start.month, Some(1));
}

fn titles(roles: &[crate::model::Role]) -> Vec<&str> {
    roles.iter().map(|role| role.title.as_str()).collect()
}

fn bullets(role: &crate::model::Role) -> Vec<&str> {
    role.bullets.iter().map(|b| b.text.as_str()).collect()
}

/// Every shape a page breaks a bullet into, each with a bullet after it.
#[test]
fn a_wrapped_bullet_is_one_bullet() {
    for (first, second) in [
        ("Wrote the first algorithm for the", "analytical engine"),
        ("Wrote the first algorithm for the", "Analytical Engine"),
        ("Cut report turnaround from", "9 days to 2"),
        ("Worked with Charles Babbage,", "Mary Somerville and others"),
        (
            "Checked long tables",
            "of logarithms before they went to the printer.",
        ),
        (
            "Moved every reporting table in the Admiralty to Babbage",
            "Analytical Engines",
        ),
        (
            "Moved every reporting table in the Admiralty to Babbage",
            "Engines and trained the harbour clerks",
        ),
        (
            "Kept the ledgers of the",
            "Admiralty from Jan 2020 to Mar 2021",
        ),
    ] {
        let doc = parse_text(&format!(
            "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- {first}\n{second}\n- Checked it\nIntern, Works\n2019 - 2020\n- Filed it\n"
        ));
        assert_eq!(titles(&doc.experience), ["Analyst", "Intern"], "{second}");
        assert_eq!(
            bullets(&doc.experience[0]),
            [format!("{first} {second}").as_str(), "Checked it"]
        );
        assert_eq!(doc.experience[0].start.raw, "2021");
    }
}

#[test]
fn a_bullet_wrapped_over_three_lines_is_one_bullet() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty 2021 - 2023\n- Wrote the first algorithm for the\nanalytical engine and the notes that\nexplain it to a full-\ntime clerk\n- Checked it\n",
    );
    assert_eq!(
        bullets(&doc.experience[0]),
        [
            "Wrote the first algorithm for the analytical engine and the notes that explain it to a full-time clerk",
            "Checked it"
        ]
    );
}

/// The other direction: a short heading after a bullet is a new entry.
#[test]
fn a_heading_after_a_bullet_is_not_a_wrapped_line() {
    let full = "Moved every reporting table in the Admiralty to paper";
    for heading in [
        "Intern, Works\n2019 - 2020",
        "Intern\nWorks\n2019 - 2020",
        "Intern, Works 2019 - 2020",
        "Intern, Works",
        "Intern at Works, 2019 - 2020",
        "iOS Intern, Works\n2019 - 2020",
    ] {
        for bullet in ["Checked it", "Moved the tables to paper.", full] {
            // Undated, below a full line, there is nothing to tell it by.
            if heading == "Intern, Works" && bullet == full {
                continue;
            }
            let doc = parse_text(&format!(
                "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- {bullet}\n{heading}\n- Filed it\n"
            ));
            assert_eq!(doc.experience.len(), 2, "{bullet} / {heading}");
            assert!(
                doc.experience[1].title.contains("Intern"),
                "{bullet} / {heading}: {:?}",
                doc.experience
            );
            assert_eq!(bullets(&doc.experience[0]), [bullet]);
            assert_eq!(bullets(&doc.experience[1]), ["Filed it"]);
        }
    }
    let doc = parse_text(&format!(
        "Ada\n\nPROJECTS\nDifference Engine\n- {full}\nAnalytical Engine\n- Filed it\n"
    ));
    assert_eq!(
        titles(&doc.projects),
        ["Difference Engine", "Analytical Engine"]
    );
}

/// A sentence after a finished bullet names no job, so it stays in this one.
#[test]
fn a_loose_sentence_after_a_bullet_stays_in_the_role() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Wrote the parser.\nThen trained the clerks.\n",
    );
    assert_eq!(titles(&doc.experience), ["Analyst"]);
    assert_eq!(
        bullets(&doc.experience[0]),
        ["Wrote the parser.", "Then trained the clerks."]
    );
}

#[test]
fn a_wrapped_paragraph_under_a_role_stays_whole() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\nReported to the Astronomer Royal on numerical methods and on the\nschedule for printing them, then trained three clerks\nto check the tables.\nIntern, Works\n2019 - 2020\n",
    );
    assert_eq!(titles(&doc.experience), ["Analyst", "Intern"]);
    assert_eq!(
        bullets(&doc.experience[0]),
        ["Reported to the Astronomer Royal on numerical methods and on the schedule for printing them, then trained three clerks to check the tables."]
    );
}

#[test]
fn a_word_that_is_also_a_heading_can_end_a_wrapped_bullet() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Taught communication and\nleadership\n- Checked it\n",
    );
    assert_eq!(
        bullets(&doc.experience[0]),
        ["Taught communication and leadership", "Checked it"]
    );
    assert!(doc.leadership.is_empty());
}

#[test]
fn a_wrapped_summary_gets_no_full_stop_in_the_middle() {
    for (lines, summary) in [
        (
            "ten years of experience across\nthree teams",
            "ten years of experience across three teams",
        ),
        (
            "Analyst with ten years of numerical work at Royal\nObservatory Greenwich and the Admiralty.",
            "Analyst with ten years of numerical work at Royal Observatory Greenwich and the Admiralty.",
        ),
        ("Ten years in analysis\nLed three teams", "Ten years in analysis. Led three teams."),
        (
            "Ten years of numerical analysis for the Admiralty\nLed three teams",
            "Ten years of numerical analysis for the Admiralty. Led three teams.",
        ),
        (
            "- Ten years in analysis for the\nAdmiralty\n- Led three teams",
            "Ten years in analysis for the Admiralty. Led three teams.",
        ),
    ] {
        assert_eq!(parse_text(&format!("Ada\n\nSUMMARY\n{lines}\n")).summary, summary);
    }
    let doc = parse_text(
        "Ada Lovelace\nAnalytical engine programmer with ten years across\nthree teams\nLondon, UK\ngithub.com/ada\n",
    );
    assert_eq!(
        doc.summary,
        "Analytical engine programmer with ten years across three teams"
    );
    assert_eq!(doc.contact.location, "London, UK");
    assert_eq!(doc.contact.links, ["github.com/ada"]);
}

#[test]
fn a_link_with_a_subdomain_is_read_whole() {
    let doc = parse_text("Ada Lovelace\nhttps://ada.github.io/cv\nwww.ada.co.uk\n");
    assert_eq!(
        doc.contact.links,
        ["https://ada.github.io/cv", "www.ada.co.uk"]
    );
    assert_eq!(doc.contact.location, "");
}

#[test]
fn a_dotted_word_in_the_body_is_not_a_contact_link() {
    let doc = parse_text(
        "Ada Lovelace\nNode.js developer\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\n- Built Node.js services for Booking.com\n",
    );
    assert!(doc.contact.links.is_empty(), "{:?}", doc.contact.links);
    assert_eq!(doc.contact.location, "Node.js developer");
}

#[test]
fn a_website_that_shares_the_email_domain_is_still_a_link() {
    let doc = parse_text("Ada Lovelace\nada@lovelace.dev\nlovelace.dev\n");
    assert_eq!(doc.contact.email, "ada@lovelace.dev");
    assert_eq!(doc.contact.links, ["lovelace.dev"]);
    assert_eq!(doc.contact.location, "");
}

#[test]
fn everything_after_the_name_is_kept_whatever_divides_it() {
    let doc = parse_text("Ada Lovelace | London · Open to work\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.location, "London · Open to work");
    let doc = parse_text("Ada Lovelace — Analyst | (555) 123-4567 | London\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.location, "Analyst · London");
}

#[test]
fn a_second_email_in_the_header_is_kept() {
    let doc = parse_text("Ada Lovelace\nada@example.com\nada@example.org\n");
    assert_eq!(doc.contact.email, "ada@example.com");
    assert_eq!(doc.contact.location, "ada@example.org");
}

#[test]
fn a_numeric_date_range_is_not_a_phone_number() {
    for (range, start) in [
        ("01-2021 - 03-2023", "01-2021"),
        ("2021-01 - 2023-03", "2021-01"),
        ("01.2021 - 03.2023", "01.2021"),
    ] {
        let doc = parse_text(&format!(
            "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n{range}\n- Wrote it\n"
        ));
        assert_eq!(doc.contact.phone, "", "{range}");
        assert_eq!(doc.experience[0].start.raw, start);
        assert_eq!(doc.experience[0].end.year, Some(2023));
    }
}

#[test]
fn an_employer_or_a_project_link_stays_in_its_entry() {
    let doc = parse_text(
        "Ada\nlinkedin.com/in/ada\n\nEXPERIENCE\nAnalyst\nBooking.com\n2021 - 2023\n- Wrote it\n\nPROJECTS\nDifference Engine\ngithub.com/ada/engine\n- Drafted it\n",
    );
    assert_eq!(doc.contact.links, ["linkedin.com/in/ada"]);
    assert_eq!(doc.experience[0].organization, "Booking.com");
    assert_eq!(doc.projects.len(), 1);
    assert_eq!(
        bullets(&doc.projects[0]),
        ["github.com/ada/engine", "Drafted it"]
    );
}

#[test]
fn a_word_between_two_dates_is_not_a_location() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\nSept 2019 to May 2023\nLondon\n- Wrote it\n",
    );
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.experience[0].location, "London");
}

#[test]
fn an_employer_keeps_its_full_stop() {
    let doc = parse_text("Ada\n\nEXPERIENCE\nAnalyst\nAcme Inc. 2021 - 2023\n- Wrote it\n");
    assert_eq!(doc.experience[0].organization, "Acme Inc.");
    assert_eq!(bullets(&doc.experience[0]), ["Wrote it"]);
}

#[test]
fn four_digit_quantities_do_not_date_a_role() {
    let doc = parse_text(
        "Ada\n\nEXPERIENCE\nAnalyst, Admiralty\n2021 - 2023\nCut latency from 2000 to 1500 ms\n",
    );
    assert_eq!(doc.experience.len(), 1);
    assert_eq!(doc.experience[0].start.raw, "2021");
    assert_eq!(
        bullets(&doc.experience[0]),
        ["Cut latency from 2000 to 1500 ms"]
    );
}

#[test]
fn a_job_title_in_capitals_is_not_cut_at_a_heading_word() {
    for title in [
        "DIRECTOR OF EDUCATION, ACME",
        "EDUCATION DIRECTOR, ACME",
        "HEAD OF SKILLS, ACME",
    ] {
        let doc = parse_text(&format!(
            "ADA LOVELACE\n\nEXPERIENCE\n{title}\n2021 - 2023\n- Wrote it\n"
        ));
        assert_eq!(doc.experience.len(), 1, "{title}");
        assert_eq!(doc.experience[0].organization, "ACME");
        assert_eq!(bullets(&doc.experience[0]), ["Wrote it"]);
        assert!(doc.education.is_empty() && doc.skills.is_empty());
    }
}

#[test]
fn an_organisation_that_starts_with_a_heading_word_is_not_cut() {
    for name in ["SkillsUSA", "SkillsBridge", "SKILLSUSA"] {
        let doc = parse_text(&format!(
            "Ada\n\nLEADERSHIP\n{name}, Chapter President\n2021 - 2023\n"
        ));
        assert_eq!(titles(&doc.leadership), [name]);
        assert!(doc.skills.is_empty());
    }
}

#[test]
fn underscores_inside_an_address_are_kept() {
    let doc = parse_text("__Ada Lovelace__\nada__l@example.com\n");
    assert_eq!(doc.contact.name, "Ada Lovelace");
    assert_eq!(doc.contact.email, "ada__l@example.com");
}

#[test]
fn accents_and_apostrophes_in_headings_are_read() {
    for heading in ["FÄHIGKEITEN", "Faehigkeiten", "Fa\u{308}higkeiten"] {
        let doc = parse_text(&format!("Ada\n\n{heading}\nRust\n"));
        assert_eq!(doc.skills.len(), 1, "{heading}");
    }
    for heading in ["Centres d'intérêt", "CENTRES D’INTÉRÊTS"] {
        let doc = parse_text(&format!("Ada\n\n{heading}\nTissage\n"));
        assert_eq!(doc.interests, ["Tissage"], "{heading}");
    }
}

#[test]
fn a_labelled_line_under_a_school_is_a_note_on_it() {
    for second in [
        "University of Paris\nBA Mathematics\n2012 - 2015",
        "University of Paris\nBA Mathematics",
    ] {
        let doc = parse_text(&format!(
            "Ada\n\nEDUCATION\nUniversity of London\nBSc Mathematics\n2016 - 2019\nActivities: Chess Club\nHonors: First class, De Morgan Medal, Dean's List, Faculty Prize\n{second}\n\nAWARDS\nRoyal Medal\n"
        ));
        let schools: Vec<&str> = doc
            .education
            .iter()
            .map(|s| s.institution.as_str())
            .collect();
        assert_eq!(schools, ["University of London", "University of Paris"]);
        assert_eq!(doc.education[0].notes.len(), 2);
        assert_eq!(doc.education[0].notes[0].text, "Activities: Chess Club");
        assert_eq!(doc.education[1].credential, "BA Mathematics");
        assert!(doc.leadership.is_empty());
        assert_eq!(doc.awards, ["Royal Medal"]);
    }
}

/// The same shape is still a heading where a new section is what it opens.
#[test]
fn a_labelled_line_after_the_last_entry_can_still_open_a_section() {
    let doc = parse_text(
        "Ada\n\nEDUCATION\nUniversity of London\n2016 - 2019\nSkills: Rust, Analysis\nLanguages: English, French\nCertifications: First Aid\n",
    );
    assert_eq!(doc.education.len(), 1);
    assert_eq!(doc.skills[0].items, ["Rust", "Analysis"]);
    assert_eq!(doc.awards, ["First Aid"]);
    let labels: Vec<&str> = doc.skills.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, ["", "Languages"]);
}
