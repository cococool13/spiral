"""Made-up careers in a short notation, and the dates and headings a file can print them with.

@ id | kind | language            N name | headline | email | phone | location | link; link
S summary                         X title | organisation | location | start | end    (a job)
E school | credential | location | start | end    P project    L leadership
- a bullet of the entry above     K label: skill; skill    A award    I interest; interest
+ heading of a custom section     . a line in it     * title | organisation | location | start | end
H section=heading                 O order of sections, by letter
Dates are 2019-03, 2019, 2019-03-15 or now."""
import random
import re

KEYS = {"X": "experience", "E": "education", "P": "projects", "L": "leadership"}


def parse(text):
    out, c, last = [], None, None
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        mark, body = line[0], line[1:].strip()
        cells = [x.strip() for x in body.split("|")]
        if mark == "@":
            c = dict(id=cells[0], kind=cells[1], lang=cells[2] if len(cells) > 2 else "en", name="", headline="", email="",
                     phone="", location="", links=[], summary="", experience=[], education=[], projects=[], leadership=[],
                     skills=[], awards=[], interests=[], extras=[], headings={}, order="")
            out.append(c)
        elif mark == "N":
            cells += [""] * (6 - len(cells))
            c["name"], c["headline"], c["email"], c["phone"], c["location"] = cells[:5]
            c["links"] = [x.strip() for x in cells[5].split(";") if x.strip()]
        elif mark == "S":
            c["summary"] = body
        elif mark in KEYS or mark == "*":
            cells += [""] * (5 - len(cells))
            last = dict(title=cells[0], org=cells[1], location=cells[2], start=cells[3], end=cells[4], bullets=[])
            (c["extras"][-1]["entries"] if mark == "*" else c[KEYS[mark]]).append(last)
        elif mark == "-":
            last["bullets"].append(body)
        elif mark == "K":
            label, colon, rest = body.partition(":")
            c["skills"].append((label.strip() if colon else "", [x.strip() for x in (rest if colon else body).split(";") if x.strip()]))
        elif mark == "A":
            c["awards"].append(body)
        elif mark == "I":
            c["interests"] += [x.strip() for x in body.split(";") if x.strip()]
        elif mark == "+":
            c["extras"].append(dict(title=body, lines=[], entries=[]))
        elif mark == ".":
            c["extras"][-1]["lines"].append(body)
        elif mark == "H":
            key, _, name = body.partition("=")
            c["headings"][key.strip()] = name.strip()
        elif mark == "O":
            c["order"] = body
        else:
            raise ValueError(f"{c and c['id']}: {line}")
    return out


MONTHS = {
    "en": "January February March April May June July August September October November December",
    "de": "Januar Februar März April Mai Juni Juli August September Oktober November Dezember",
    "fr": "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
    "es": "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre",
    "pt": "janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro",
    "it": "gennaio febbraio marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre",
    "nl": "januari februari maart april mei juni juli augustus september oktober november december",
    "sv": "januari februari mars april maj juni juli augusti september oktober november december",
    "pl": "styczeń luty marzec kwiecień maj czerwiec lipiec sierpień wrzesień październik listopad grudzień",
}
MONTHS = {k: v.split() for k, v in MONTHS.items()}
SHORT = {
    "en": "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", "de": "Jan. Feb. März Apr. Mai Juni Juli Aug. Sept. Okt. Nov. Dez.",
    "fr": "janv. févr. mars avr. mai juin juil. août sept. oct. nov. déc.", "es": "ene. feb. mar. abr. may. jun. jul. ago. sept. oct. nov. dic.",
    "pt": "jan. fev. mar. abr. mai. jun. jul. ago. set. out. nov. dez.", "it": "gen. feb. mar. apr. mag. giu. lug. ago. set. ott. nov. dic.",
    "nl": "jan. feb. mrt. apr. mei jun. jul. aug. sep. okt. nov. dec.", "sv": "jan. feb. mars apr. maj juni juli aug. sep. okt. nov. dec.",
    "pl": "sty. lut. mar. kwi. maj cze. lip. sie. wrz. paź. lis. gru.",
}
SHORT = {k: v.split() for k, v in SHORT.items()}
NOW = {"en": ["Present", "present", "Current", "Now", "Today", "Ongoing"], "de": ["heute", "Heute", "aktuell"], "fr": ["aujourd'hui", "présent", "à ce jour"],
       "es": ["actualidad", "Actualidad", "presente"], "pt": ["atual", "Presente", "o momento"], "it": ["oggi", "presente", "in corso"],
       "nl": ["heden", "nu"], "sv": ["nu", "pågående"], "pl": ["obecnie", "nadal"]}
SINCE = {"en": "Since", "de": "Seit", "fr": "Depuis", "es": "Desde", "pt": "Desde", "it": "Dal", "nl": "Sinds", "sv": "Sedan", "pl": "Od"}
STYLES = ["mon", "month", "mm/yyyy", "yyyy-mm", "yyyy", "mon'yy", "mm.yyyy", "MON", "mon.", "month,"]
FOREIGN = ["mon", "month", "mm/yyyy", "mm.yyyy", "yyyy"]


class Dates:
    """How one file writes its dates."""

    def __init__(self, style, sep, now, lang="en", since=False):
        self.style, self.sep, self.now, self.lang, self.since = style, sep, now, lang, since

    @staticmethod
    def pick(rng, lang, style=None):
        style = style if style and (lang == "en" or style in FOREIGN or "mon" not in style) else rng.choice(STYLES if lang == "en" else FOREIGN)
        sep = rng.choice([" – ", " - ", "–", " — ", " to "] if lang == "en" else [" – ", " - ", "–"])
        if sep == "–" and style == "yyyy-mm":
            sep = " – "
        return Dates(style, sep, rng.choice(NOW[lang]), lang, rng.random() < 0.08)

    def mark(self, d):
        if not d:
            return dict(raw="", year=None, month=None, present=False)
        if d == "now":
            return dict(raw=self.now, year=None, month=None, present=True)
        if not re.fullmatch(r"\d{4}(-\d\d){0,2}", d):  # written as is: "Summer 2019", "Expected May 2027"
            y = re.search(r"(19|20)\d\d", d)
            m = [i + 1 for i, n in enumerate(MONTHS["en"]) if re.search(rf"\b{n[:3]}", d)]
            return dict(raw=d, year=int(y.group()) if y else None, month=m[0] if m else None, present=False)
        p = [int(x) for x in d.split("-")]
        y, m = p[0], p[1] if len(p) > 1 else None
        s, L = self.style, self.lang
        if len(p) == 3:
            raw = {"en": f"{m:02}/{p[2]:02}/{y}"}.get(L, f"{p[2]:02}.{m:02}.{y}")
        elif not m or s == "yyyy":
            raw, m = str(y), None
        else:
            raw = {"mon": f"{SHORT[L][m-1]} {y}", "month": f"{MONTHS[L][m-1]} {y}", "mm/yyyy": f"{m:02}/{y}", "yyyy-mm": f"{y}-{m:02}",
                   "mon'yy": f"{SHORT[L][m-1]} '{y%100:02}", "mm.yyyy": f"{m:02}.{y}", "MON": f"{SHORT[L][m-1].upper()} {y}",
                   "mon.": f"{SHORT[L][m-1]}{'' if m == 5 else '.'} {y}", "month,": f"{MONTHS[L][m-1]}, {y}",
                   "mm/yy": f"{m:02}/{y%100:02}", "yyyy/mm": f"{y}/{m:02}", "m/yyyy": f"{m}/{y}", "mon-yy": f"{SHORT[L][m-1]}-{y%100:02}", "yyyy mon": f"{y} {SHORT[L][m-1]}"}[s]
        return dict(raw=raw, year=y, month=m, present=False)

    def span(self, start, end):
        """The printed text, and what it says at each end."""
        a, b = self.mark(start), self.mark(end)
        if b["present"] and self.since and a["raw"]:
            b["raw"] = ""
            return f"{SINCE[self.lang]} {a['raw']}", a, b
        if a["raw"] and a["raw"] == b["raw"]:
            a = self.mark("")
        return self.sep.join(x["raw"] for x in (a, b) if x["raw"]), a, b


HEADINGS = {
    "en": dict(summary=["Summary", "Professional Summary", "Profile", "About Me", "Objective", "Career Summary"],
               experience=["Experience", "Work Experience", "Professional Experience", "Employment History", "Work History", "Employment"],
               education=["Education", "Education and Training", "Academic Background"], projects=["Projects", "Selected Projects", "Key Projects"],
               leadership=["Leadership", "Leadership Experience", "Leadership & Activities"], skills=["Skills", "Technical Skills", "Core Skills", "Areas of Expertise", "Core Competencies"],
               awards=["Awards", "Honors & Awards", "Awards and Honors"], interests=["Interests", "Hobbies & Interests", "Hobbies"]),
    "de": dict(summary=["Profil", "Kurzprofil"], experience=["Berufserfahrung", "Beruflicher Werdegang"], education=["Ausbildung", "Bildung"], projects=["Projekte"],
               leadership=["Führungserfahrung"], skills=["Kenntnisse", "Fähigkeiten"], awards=["Auszeichnungen"], interests=["Interessen"]),
    "fr": dict(summary=["Profil"], experience=["Expérience professionnelle", "Parcours professionnel"], education=["Formation"], projects=["Projets"],
               leadership=["Responsabilités associatives"], skills=["Compétences"], awards=["Distinctions"], interests=["Centres d'intérêt", "Loisirs"]),
    "es": dict(summary=["Perfil profesional", "Resumen"], experience=["Experiencia laboral", "Experiencia profesional"], education=["Educación", "Formación académica"],
               projects=["Proyectos"], leadership=["Liderazgo"], skills=["Habilidades", "Competencias"], awards=["Premios"], interests=["Intereses"]),
    "pt": dict(summary=["Resumo profissional", "Perfil"], experience=["Experiência profissional"], education=["Formação acadêmica", "Formação"], projects=["Projetos"],
               leadership=["Liderança"], skills=["Competências", "Habilidades"], awards=["Prêmios"], interests=["Interesses"]),
    "it": dict(summary=["Profilo"], experience=["Esperienza professionale", "Esperienza"], education=["Formazione", "Istruzione e formazione"], projects=["Progetti"],
               leadership=["Ruoli di responsabilità"], skills=["Competenze"], awards=["Premi"], interests=["Interessi"]),
    "nl": dict(summary=["Profiel"], experience=["Werkervaring"], education=["Opleiding"], projects=["Projecten"], leadership=["Bestuurswerk"], skills=["Vaardigheden"],
               awards=["Prijzen"], interests=["Interesses", "Hobby's"]),
    "sv": dict(summary=["Profil"], experience=["Arbetslivserfarenhet"], education=["Utbildning"], projects=["Projekt"], leadership=["Ledarskap"], skills=["Kompetenser"],
               awards=["Utmärkelser"], interests=["Intressen"]),
    "pl": dict(summary=["Profil zawodowy", "Podsumowanie"], experience=["Doświadczenie zawodowe"], education=["Wykształcenie"], projects=["Projekty"],
               leadership=["Działalność społeczna"], skills=["Umiejętności"], awards=["Nagrody"], interests=["Zainteresowania"]),
}
ODD = dict(summary=["Who I am", "In short", "Hello"], experience=["Where I've been", "What I've done", "Places I've worked", "The work so far"],
           education=["Where I studied", "School", "Learning"], projects=["Things I've made", "Side quests"], leadership=["Where I've led", "Pitching in"],
           skills=["What I'm good at", "Tools of the trade", "What I bring"], awards=["Nice things people said", "Recognition"], interests=["Off the clock", "When I'm not working"])
LETTER = dict(S="summary", X="experience", E="education", P="projects", L="leadership", K="skills", A="awards", I="interests")
DEFAULT_ORDER = "SXPEKLA+I"


def view(c, rng, opts):
    """One file's version of a career: what it leaves out, its headings and its dates. `opts` comes from the layout."""
    import copy
    v = copy.deepcopy(c)
    lang = c["lang"]
    v["dates"] = opts.get("dates") or Dates.pick(rng, lang, opts.get("date_style"))
    if lang == "en" or not re.search("[a-z]", opts.get("date_sep", "")):
        v["dates"].sep = opts.get("date_sep", v["dates"].sep)
    first = opts.get("whole", False)
    if not first:
        if rng.random() < 0.25:
            v["summary"] = ""
        if rng.random() < 0.4:
            v["headline"] = ""
        if rng.random() < 0.3:
            v["interests"] = []
        for r in v["experience"] + v["projects"]:
            if len(r["bullets"]) > 2 and rng.random() < 0.5:
                r["bullets"].pop(rng.randrange(len(r["bullets"])))
        if len(v["links"]) > 1 and rng.random() < 0.4:
            v["links"].pop()
        for _, items in v["skills"]:
            rng.shuffle(items)
    if opts.get("flat_skills"):
        v["skills"] = [("", [i for _, items in v["skills"] for i in items])] if v["skills"] else []
    if opts.get("paragraphs"):
        for r in v["experience"] + v["projects"] + v["leadership"]:
            r["bullets"] = [" ".join(b if b[-1] in ".!?" else b + "." for b in r["bullets"])] if r["bullets"] else []
    if opts.get("no_schools_place"):
        for e in v["education"]:
            e["location"] = ""
    odd = opts.get("odd") and lang == "en"
    names = {}
    for key, choices in dict(ODD if odd else HEADINGS[lang], **opts.get("headings", {}).get(lang, {})).items():
        names[key] = c["headings"].get(key) or rng.choice(choices)
    order = c["order"] or DEFAULT_ORDER
    if not c["order"] and not first and rng.random() < 0.3:
        order = rng.choice(["SKXPEL+AI", "SEXPKLA+I", "SXEKPL+AI", "KSXEPLA+I"])
    if not c["order"] and opts.get("orders"):
        order = rng.choice(opts["orders"])
    v["sections"] = []
    left = [("extra", x["title"], x) for x in v["extras"]]
    for i, letter in enumerate(order):
        if letter == "+":  # one custom section each, and the last mark takes the rest
            n = 1 if "+" in order[i + 1:] else len(left)
            v["sections"] += left[:n]
            left = left[n:]
        elif v[LETTER[letter]]:
            v["sections"].append((LETTER[letter], names[LETTER[letter]], v[LETTER[letter]]))
    v["sections"] += left
    v["no_headings"] = bool(opts.get("no_headings"))
    if v["no_headings"]:  # only what still reads without a heading above it
        v["sections"] = [s for s in v["sections"] if s[0] in ("summary", "experience", "education")]
        v["sections"].sort(key=lambda s: ["summary", "experience", "education"].index(s[0]))
    if opts.get("at_words") and v["email"]:
        a, d = v["email"].split("@")
        v["email"] = f"{a} (at) " + " (dot) ".join(d.rsplit(".", 1))
    return v


def truth(v):
    """The answers, in the shape of resume.Doc."""
    def bullets(xs):
        return [dict(id="", text=x, said="", **{"from": ""}) for x in xs]

    def role(r):
        _, a, b = v["dates"].span(r["start"], r["end"])
        return dict(id="", title=r["title"], organization=r["org"], location=r["location"], start=a, end=b, bullets=bullets(r["bullets"]))

    doc = dict(contact=dict(name=v["name"], email=v["email"], phone=v["phone"], location=v["location"], links=v["links"]), headline=v["headline"], summary="",
               experience=[], education=[], projects=[], leadership=[], awards=[], interests=[], skills=[], extras=[])
    for key, title, body in v["sections"]:
        if key == "extra":
            doc["extras"].append(dict(id="", title=title, lines=bullets(body["lines"]), entries=[role(r) for r in body["entries"]]))
        elif key == "education":
            for r in body:
                _, a, b = v["dates"].span(r["start"], r["end"])
                doc["education"].append(dict(id="", institution=r["title"], credential=r["org"], location=r["location"], start=a, end=b, notes=bullets(r["bullets"])))
        elif key in ("experience", "projects", "leadership"):
            doc[key] = [role(r) for r in body]
        elif key == "skills":
            doc["skills"] = [dict(label=k, items=items) for k, items in body]
        else:
            doc[key] = body
    return doc
