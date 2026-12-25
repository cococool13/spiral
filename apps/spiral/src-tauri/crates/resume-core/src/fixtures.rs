//! Canonical sample resume used by FACTS checks and thumbnails. One source so
//! the Word/PDF twin test and the style picker cannot invent different people.

use crate::model::ResumeDoc;

/// One fact from every section, in one list, so the Word check and the
/// PDF/Word twin check cannot test different things. A section missing from
/// here is a section a template may silently stop rendering.
pub const FACTS: &[&str] = &[
    "Ada Lovelace",
    "ada@example.com",
    "(555) 123-4567",
    "London",
    "bias for provable results",
    "Analyst",
    "Admiralty",
    "Portsmouth",
    "Jan 2021",
    "Present",
    "Wrote the first algorithm",
    "from 9 days to 2",
    "Difference Works",
    "Jun 2020 — Dec 2020",
    "Difference Engine",
    "Drafted the notes",
    "University of London",
    "BSc Mathematics",
    "Cambridge",
    "2016 — 2019",
    "GPA 3.9",
    "Coursework: analysis, number theory",
    "President",
    "Mathematical Society",
    "Ran a weekly seminar",
    "De Morgan Medal",
    "Technical: Rust, Analysis, Notation",
    "Language: French, Latin",
    "Weaving",
];

/// A full enough sample that every template has sections to show. It is also
/// the document `FACTS` is drawn from — keep them in lockstep.
pub fn sample_resume() -> ResumeDoc {
    crate::parse_text::parse_text(
        "\
Ada Lovelace
ada@example.com · (555) 123-4567 · London

SUMMARY
Analytical engine programmer with a bias for provable results.

EXPERIENCE
Analyst, Admiralty
Portsmouth
Jan 2021 - Present
- Wrote the first algorithm
- Cut report turnaround from 9 days to 2

Intern, Difference Works
Jun 2020 - Dec 2020
- Checked 400 tables of logarithms

PROJECTS
Difference Engine
- Drafted the notes

EDUCATION
University of London
BSc Mathematics
Cambridge
2016 - 2019
- GPA 3.9
- Coursework: analysis, number theory

LEADERSHIP & ACTIVITIES
President, Mathematical Society
2018 - 2019
- Ran a weekly seminar for 60 members

AWARDS
De Morgan Medal
Dean's List

SKILLS
Technical: Rust, Analysis, Notation
Language: French, Latin

INTERESTS
Weaving, Music
",
    )
}
