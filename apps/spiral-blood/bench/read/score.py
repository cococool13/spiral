#!/usr/bin/env python3
"""Scores what the app read out of a folder of resumes against the right answers.

    score.py ANSWERS OUTPUTS [--json report.json] [--worst 20]

ANSWERS holds NNN.json in the shape of resume.Doc, and may hold manifest.csv, which names each layout kind.
OUTPUTS holds NNN.json from the app: a Doc, or {"doc": Doc, "flags": [path, ...]}. A flag is the path of a
field the app is unsure of, "experience.0.title"; one on a parent, "experience.0", covers all beneath it.

A fact is each filled field, bullet, skill, link, award and end of a date range. Each one is
  right    in its place, equal after folding case, spaces, quotes, dashes and ligatures
  wrong    another value stands in its place
  moved    its words are in the output, but somewhere else
  missing  its words are nowhere in the output
On top of those, an output value that is not a right one, and that holds a word found nowhere in the
answers, is invented. Anything not right, and not flagged, is silent.

Headlines are counted apart: resume.Doc says the app never reads one.
"""
import argparse
import csv
import json
import re
import sys
import unicodedata
from collections import Counter, defaultdict
from difflib import SequenceMatcher
from pathlib import Path

ENTRIES = {"experience": ("title", "organization"), "projects": ("title", "organization"), "leadership": ("title", "organization"), "education": ("institution", "credential")}
FOLDS = {**dict.fromkeys(map(ord, "‘’‚‛′`´ʻʼ"), "'"), **dict.fromkeys(map(ord, "“”„‟″«»"), '"'), **dict.fromkeys(map(ord, "‐‑‒–—―−"), "-"), 0xAD: None, 0x200B: None, 0xFEFF: None}


def fold(s):
    s = unicodedata.normalize("NFKC", unicodedata.normalize("NFKC", s or "").translate(FOLDS)).lower()
    s = re.sub(r"\s*-\s*", "-", s).replace("…", "...")
    return re.sub(r"\s+", " ", s).strip()


def fold_email(s):
    return re.sub(r"\s*[(\[]\s*dot\s*[)\]]\s*", ".", re.sub(r"\s*[(\[]\s*at\s*[)\]]\s*", "@", fold(s))).removeprefix("mailto:")


def fold_link(s):
    return re.sub(r"^(https?://)?(www\.)?", "", fold(s)).rstrip("/")


def tokens(s):
    return re.findall(r"\w+", fold(s))


def alike(a, b):
    """How much two texts share, from 0 to 1."""
    a, b = fold(a), fold(b)
    if a == b:
        return 1.0 if a else 0.0
    x, y = Counter(tokens(a)), Counter(tokens(b))
    shared = sum((x & y).values())
    return max(2 * shared / max(1, sum(x.values()) + sum(y.values())), SequenceMatcher(None, a, b).ratio() if shared and len(a) + len(b) < 160 else 0) * .999


def pair(left, right, like, least):
    """The best one-to-one pairs, so that a missed entry does not shift the rest. Ties keep their order."""
    scored = sorted(((like(a, b), -abs(i - j), i, j) for i, a in enumerate(left) for j, b in enumerate(right)), reverse=True)
    out, used = {}, set()
    for s, _, i, j in scored:
        if s < least:
            break
        if i not in out and j not in used:
            out[i] = j
            used.add(j)
    return out


def text_of(x):
    return x.get("text", "") if isinstance(x, dict) else x or ""


def lines_of(e):
    return e.get("bullets") or e.get("notes") or []


def entry_like(kind):
    a, b = ENTRIES.get(kind, ("title", "organization"))

    def like(x, y):
        dates = sum(fold((x.get(k) or {}).get("raw")) == fold((y.get(k) or {}).get("raw")) and bool((x.get(k) or {}).get("raw")) for k in ("start", "end"))
        mine, theirs = " ".join(text_of(t) for t in lines_of(x)), " ".join(text_of(t) for t in lines_of(y))
        # Title and organization are compared together too: a swapped pair is still the same job.
        both = alike(f"{x.get(a, '')} {x.get(b, '')}", f"{y.get(a, '')} {y.get(b, '')}")
        return 2 * alike(x.get(a), y.get(a)) + 2 * alike(x.get(b), y.get(b)) + both + dates + (2 * alike(mine, theirs) if mine else 0)
    return like


def date_text(d):
    d = d or {}
    return d.get("raw") or ("present" if d.get("present") else "")


def same_date(a, b):
    a, b = a or {}, b or {}
    if bool(a.get("present")) != bool(b.get("present")) or (a.get("raw") and fold(a["raw"]) != fold(b.get("raw"))):
        return False
    return all(a.get(k) is None or b.get(k) is None or a[k] == b[k] for k in ("year", "month"))


class File:
    """One resume being marked."""

    def __init__(self, name, truth, out, flags):
        self.name, self.flags, self.rows, self.extra, self.right = name, [f.replace("[", ".").replace("]", "") for f in flags], [], [], set()
        self.truth, self.out = truth, out
        self.known = set(w for _, s in strings(truth) for w in tokens(s))
        self.values = list(strings(out))
        self.whole = Counter(fold(s) for _, s in self.values if s)
        self.squashed = "\n".join(re.sub(r"\W", "", fold(s)) for _, s in self.values)

    def flagged(self, path):
        return any(path == f or path.startswith(f + ".") for f in self.flags)

    def fact(self, field, path, want, got, ok=None, at=None):
        """Marks one filled field. `at` is where the output keeps it, when that is not `path`."""
        if not want:
            return
        at = at or path
        if fold(want) == fold(got) if ok is None else ok:
            self.right.add(at)
            self.rows.append((field, path, "right", want, got, False))
            return
        found = re.sub(r"\W", "", fold(want))
        kind = "wrong" if got else "moved" if found and found in self.squashed else "missing"
        self.rows.append((field, path, kind, want, got or "", self.flagged(at)))

    def contact(self):
        a, b = self.truth.get("contact", {}), self.out.get("contact", {}) or {}
        for k in ("name", "phone", "location"):
            self.fact(f"contact.{k}", f"contact.{k}", a.get(k), b.get(k))
        self.fact("contact.email", "contact.email", a.get("email"), b.get("email"), fold_email(a.get("email")) == fold_email(b.get("email")))
        self.list("contact.links", a.get("links", []), b.get("links", []), "contact.links", fold_link)

    def list(self, field, want, got, base, key=fold, at=None):
        """A list whose items may be paired with near misses, in any order."""
        at = at or base
        got_text = [text_of(x) for x in got or []]
        pairs = pair([text_of(x) for x in want], got_text, lambda x, y: 1.0 if key(x) == key(y) else alike(x, y), .5)
        for i, x in enumerate(want):
            j = pairs.get(i)
            y = got_text[j] if j is not None else ""
            self.fact(field, f"{base}.{i}", text_of(x), y, bool(y) and key(text_of(x)) == key(y), f"{at}.{j}" if j is not None else at)

    def entry(self, field, a, b, base, at):
        school = "institution" in a
        for k in (("institution", "credential") if school else ("title", "organization")) + ("location",):
            self.fact(f"{field}.{k}", f"{base}.{k}", a.get(k), b.get(k), at=f"{at}.{k}")
        ends = [a.get("start"), a.get("end")]
        lone = [d for d in ends if date_text(d)]
        theirs = [d for d in (b.get("start"), b.get("end")) if date_text(d)]
        for k, d in zip(("start", "end"), ends):
            # A single date has no side: "2019" beside a degree may be kept as either end.
            other = theirs[0] if len(lone) == 1 and len(theirs) == 1 else b.get(k)
            side = next((s for s in ("start", "end") if b.get(s) is other), k)
            self.fact(f"{field}.dates", f"{base}.{k}", date_text(d), date_text(other), same_date(d, other), f"{at}.{side}")
        key = "notes" if school else "bullets"
        self.list(f"{field}.{key}", a.get(key, []), b.get(key, []), f"{base}.{key}", at=f"{at}.{key}")

    def entries(self, field, want, got, base, kind, at=None):
        at, got = at or base, got or []
        pairs = pair(want, got, entry_like(kind), 1.2)
        for i, a in enumerate(want):
            j = pairs.get(i)
            self.entry(field, a, got[j] if j is not None else {}, f"{base}.{i}", f"{at}.{j}" if j is not None else at)

    def skills(self):
        a, b = self.truth.get("skills", []), self.out.get("skills", []) or []
        like = lambda x, y: 2 * alike(x.get("label"), y.get("label")) + alike(" ".join(x.get("items", [])), " ".join(y.get("items", [])))
        pairs = pair(a, b, like, .3)
        for i, g in enumerate(a):
            j = pairs.get(i)
            h = b[j] if j is not None else {}
            at = f"skills.{j}" if j is not None else "skills"
            self.fact("skills.label", f"skills.{i}.label", g.get("label"), h.get("label"), at=f"{at}.label")
            self.list("skills.items", g.get("items", []), h.get("items", []), f"skills.{i}.items", at=f"{at}.items")

    def extras(self):
        a, b = self.truth.get("extras", []), self.out.get("extras", []) or []

        def like(x, y):
            body = lambda e: " ".join(s for p, s in strings(e) if p != "title")
            return 2 * alike(x.get("title"), y.get("title")) + alike(body(x), body(y))
        pairs = pair(a, b, like, .5)
        for i, x in enumerate(a):
            j = pairs.get(i)
            y = b[j] if j is not None else {}
            at = f"extras.{j}" if j is not None else "extras"
            self.fact("extras.title", f"extras.{i}.title", x.get("title"), y.get("title"), at=f"{at}.title")
            self.list("extras.lines", x.get("lines", []), y.get("lines", []), f"extras.{i}.lines", at=f"{at}.lines")
            self.entries("extras.entries", x.get("entries", []), y.get("entries", []), f"extras.{i}.entries", "", f"{at}.entries")

    def mark(self):
        self.contact()
        self.fact("summary", "summary", self.truth.get("summary"), self.out.get("summary"))
        self.fact("headline", "headline", self.truth.get("headline"), self.out.get("headline"))
        for k in ENTRIES:
            self.entries(k, self.truth.get(k, []), self.out.get(k, []), k, k)
        self.skills()
        for k in ("awards", "interests"):
            self.list(k, self.truth.get(k, []), self.out.get(k, []), k)
        self.extras()
        for path, s in self.values:
            if path in self.right or not s:
                continue
            news = [w for w in tokens(s) if w not in self.known]
            if news:
                self.extra.append((path, s, news, self.flagged(path)))
        return self


def strings(doc, path=""):
    """Every printed string of a document and where it is."""
    if isinstance(doc, dict):
        if "raw" in doc:
            if doc.get("raw"):
                yield path, doc["raw"]
            return
        for k, x in doc.items():
            if k == "text":
                yield path, x or ""
            elif k not in ("id", "said", "from", "flags"):
                yield from strings(x, f"{path}.{k}" if path else k)
    elif isinstance(doc, list):
        for i, x in enumerate(doc):
            yield from strings(x, f"{path}.{i}")
    elif isinstance(doc, str) and doc:
        yield path, doc


def percent(n, of):
    return f"{100 * n / of:6.2f}%" if of else "     -"


# The worst mistakes are the ones a person would miss and an employer would not.
WEIGHT = {"contact.name": 9, "contact.email": 9, "contact.phone": 8, "experience.organization": 7, "experience.title": 7, "experience.dates": 7, "education.institution": 6, "education.credential": 6, "education.dates": 5}


def score(answers, outputs):
    kinds, files, absent = {}, [], []
    sheet = answers / "manifest.csv"
    if sheet.exists():
        kinds = {r["id"]: r.get("layout_kind", "") for r in csv.DictReader(sheet.open(newline=""))}
    for path in sorted(answers.glob("*.json")):
        truth = json.loads(path.read_text())
        got = outputs / path.name
        if not got.exists():
            absent.append(path.stem)
        raw = json.loads(got.read_text() or "{}") if got.exists() else {}
        doc = raw.get("doc", raw) or {}
        files.append((File(path.stem, truth, doc, raw.get("flags", []) or []).mark(), kinds.get(path.stem, "all")))
    return files, absent


def tally(rows, extra):
    c = Counter(r[2] for r in rows)
    bad = [r for r in rows if r[2] != "right"]
    return dict(facts=len(rows), right=c["right"], wrong=c["wrong"], moved=c["moved"], missing=c["missing"], invented=len(extra),
                flagged=sum(r[5] for r in bad) + sum(e[3] for e in extra), silent=sum(not r[5] for r in bad) + sum(not e[3] for e in extra))


def report(files, absent, worst):
    rows = [r for f, _ in files for r in f.rows if r[0] != "headline"]
    heads = [r for f, _ in files for r in f.rows if r[0] == "headline"]
    extra = [e for f, _ in files for e in f.extra]
    t = tally(rows, extra)
    out = [f"{len(files)} resumes, {t['facts']} facts" + (f", {len(absent)} with no output: {' '.join(absent[:12])}" if absent else ""), "",
           f"In the right place     {percent(t['right'], t['facts'])}  {t['right']}",
           f"SILENTLY WRONG         {percent(t['silent'], t['facts'])}  {t['silent']}   not right, or invented, and not flagged", "",
           f"Wrong value            {percent(t['wrong'], t['facts'])}  {t['wrong']}", f"In the wrong place     {percent(t['moved'], t['facts'])}  {t['moved']}",
           f"Missing                {percent(t['missing'], t['facts'])}  {t['missing']}", f"Invented or altered    {percent(t['invented'], t['facts'])}  {t['invented']}   output values with words not in the answers",
           f"Wrong but flagged      {percent(t['flagged'], t['facts'])}  {t['flagged']}"]
    good = [f for f, _ in files if not f.extra and all(r[2] == "right" or r[0] == "headline" for r in f.rows)]
    out += [f"Resumes with no fault  {percent(len(good), len(files))}  {len(good)}"]
    if heads:
        n = sum(r[2] == "right" for r in heads)
        out += [f"Headlines (not above)  {percent(n, len(heads))}  {n} of {len(heads)}"]

    def table(title, groups):
        lines = ["", f"{title:<26}{'facts':>7}{'right':>9}{'silent':>8}{'wrong':>7}{'moved':>7}{'missing':>9}{'invented':>10}"]
        for k, (rs, es) in sorted(groups.items(), key=lambda g: tally(*g[1])["right"] / max(1, len(g[1][0]))):
            x = tally(rs, es)
            lines.append(f"{k:<26}{x['facts']:>7}{percent(x['right'], x['facts']):>9}{x['silent']:>8}{x['wrong']:>7}{x['moved']:>7}{x['missing']:>9}{x['invented']:>10}")
        return lines
    by_kind, by_field = defaultdict(lambda: ([], [])), defaultdict(lambda: ([], []))
    for f, kind in files:
        by_kind[kind][0].extend(r for r in f.rows if r[0] != "headline")
        by_kind[kind][1].extend(f.extra)
        for r in f.rows:
            by_field[r[0]][0].append(r)
        for e in f.extra:
            by_field[re.sub(r"\.\d+", "", e[0])][1].append(e)
    out += table("Layout kind", by_kind) + table("Field", by_field)
    faults = [(WEIGHT.get(r[0], 3) + (0 if r[5] else 10) + (3 if r[2] == "wrong" else 0), f.name, r[1], r[2] + (", flagged" if r[5] else ""), r[3], r[4]) for f, _ in files for r in f.rows if r[2] != "right" and r[0] != "headline"]
    faults += [(6 + (0 if e[3] else 10), f.name, e[0], "invented " + " ".join(e[2][:4]) + (", flagged" if e[3] else ""), "", e[1]) for f, _ in files for e in f.extra]
    # One resume that failed as a whole must not fill the list: each file's own order comes first.
    seen, ranked = Counter(), []
    for x in sorted(faults, key=lambda x: (-x[0], x[1], x[2])):
        ranked.append((seen[x[1]] // 2, -x[0], x))
        seen[x[1]] += 1
    out += ["", f"The {worst} worst"]
    short = lambda s: s if len(s) < 70 else s[:67] + "..."
    out += [f"  {x[1]}  {x[2]:<30} {x[3]:<18} want {short(x[4])!r}  got {short(x[5])!r}" for _, _, x in sorted(ranked)[:worst]] or ["  none"]
    return "\n".join(out), dict(t, resumes=len(files), faultless=len(good), absent=absent,
                                kinds={k: tally(*g) for k, g in by_kind.items()}, fields={k: tally(*g) for k, g in by_field.items()})


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("answers", type=Path)
    p.add_argument("outputs", type=Path)
    p.add_argument("--json", type=Path, help="also write the numbers here")
    p.add_argument("--worst", type=int, default=20)
    a = p.parse_args()
    files, absent = score(a.answers, a.outputs)
    if not files:
        sys.exit(f"No answers in {a.answers}")
    text, numbers = report(files, absent, a.worst)
    print(text)
    if a.json:
        a.json.write_text(json.dumps(numbers, indent=1))


if __name__ == "__main__":
    main()
