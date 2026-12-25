// Lead — the name and a headline carried between two rules, then experience
// written as outcomes rather than duties. Structure follows Jobscan's executive
// template, for applicants with a long record. Spiral's own wording and
// typography.

#set page(paper: "us-letter", margin: (x: 58pt, y: 52pt))
#set text(font: "Liberation Serif", size: 10pt, fill: ink)
#set par(justify: false, leading: 0.65em, spacing: 0.85em)

#let section(title) = block(sticky: true, above: 12pt, below: 6pt)[
  #line(length: 100%, stroke: 0.7pt + ink)
  #v(3pt)
  #align(center)[#text(size: 10.5pt, weight: "bold", tracking: 0.06em, fill: accent)[#upper(title)]]
  #v(2pt)
  #line(length: 100%, stroke: 0.7pt + ink)
]

#let role-entry(role) = {
  grid(
    columns: (1fr, auto),
    align: (left, right),
    [#text(weight: "bold")[#role.organization]#following(role.organization, ", ", join-parts((role.location, role.title), " • "))],
    text[#date-range(role.start, role.end)],
  )
  for bullet in bullets-of(role) {
    block(inset: (left: 16pt), above: 4pt, below: 4pt)[▸ #bullet]
  }
  v(7pt)
}

#align(center)[#text(size: 18pt, weight: "bold", tracking: 0.2em)[#upper(doc.contact.name)]]
#if doc.headline != "" [
  #v(3pt)
  #align(center)[#text(weight: "bold")[#doc.headline]]
]
#v(5pt)
#line(length: 100%, stroke: 0.7pt + ink)
#v(3pt)
#align(center)[#text(size: 9.5pt)[#contact-line(sep: " • ")]]
#v(3pt)
#line(length: 100%, stroke: 0.7pt + ink)

#if doc.summary != "" [ #v(8pt) #doc.summary ]

#if has(doc.skills) [
  #section("Core Competencies")
  #skills-lines().join(linebreak())
]

#if has(doc.experience) [
  #section("Professional Experience")
  #for role in doc.experience [ #role-entry(role) ]
]

#if has(doc.projects) [
  #section("Selected Projects")
  #for role in doc.projects [ #role-entry(role) ]
]

#if has(doc.leadership) [
  #section("Board & Leadership")
  #for role in doc.leadership [ #role-entry(role) ]
]

#if has(doc.education) [
  #section("Education")
  #for school in doc.education [
    #grid(
      columns: (1fr, auto),
      align: (left, right),
      [#text(weight: "bold")[#school.institution]#following(school.institution, " — ", school.credential)#following(school.institution + school.credential, ", ", school.location)],
      text[#date-range(school.start, school.end)],
    )
    #for note in notes-of(school) [ #linebreak() #note ]
    #v(4pt)
  ]
]

#if has(doc.awards) [
  #section("Awards")
  #doc.awards.join(linebreak())
]

#if has(doc.interests) [
  #section("Interests")
  #doc.interests.join(" · ")
]
