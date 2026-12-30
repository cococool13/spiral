"""Answers for resumes that others published under an open licence.

Each is written in the career notation, with F file | repository | licence | layout kind | producer after its @ line.
Long text is never retyped. "start words ~ end words" takes the span between them from the file itself, "-+" takes every
bullet that follows the entry's title, "-+3" the next three, and ".+" and "A+" do the same for a section's lines and awards."""
import json
import re
import shutil
import sys
from pathlib import Path

import career
import check

MARKS = "•‣◦▪●·○➤∙–-*\uf0b7"
OPEN = {"present", "now", "today", "current", "ongoing"}


class Literal(career.Dates):
    """Dates exactly as printed."""

    def __init__(self):
        super().__init__("yyyy", " – ", "Present")

    def mark(self, d):
        if d.strip().lower() in OPEN:
            return dict(raw=d, year=None, month=None, present=True)
        m = re.fullmatch(r"(\d{1,2})[/.](\d{4})|(\d{4})-(\d\d)", d)
        if m:
            y, mo = (m.group(2), m.group(1)) if m.group(2) else (m.group(3), m.group(4))
            return dict(raw=d, year=int(y), month=int(mo), present=False)
        y = re.search(r"(19|20)\d\d", d)
        mo = [i + 1 for i, n in enumerate(career.MONTHS["en"]) if re.search(rf"\b{n[:3]}", d, re.I)]
        return dict(raw=d, year=int(y.group()) if y else None, month=mo[0] if mo else None, present=False)

    def span(self, start, end):
        return "", self.mark(start), self.mark(end)


def tidy(s):
    s = re.sub(r"\u00ad\s*", "", s.replace("\u200b", ""))
    return re.sub(r"\s+", " ", s).strip()


def pdf_lines(path, marks):
    """(text, is a bullet) for each paragraph-like run of lines: a bullet goes on while its lines keep its indent."""
    import pymupdf
    out = []
    with pymupdf.open(path) as d:
        for p in d:
            rows = []
            for b in p.get_text("dict", flags=pymupdf.TEXT_PRESERVE_WHITESPACE)["blocks"]:
                for l in b.get("lines", []):
                    t = "".join(s["text"] for s in l["spans"])
                    if t.strip():
                        first = next(s for s in l["spans"] if s["text"].strip())
                        if rows and rows[-1][0].strip() in marks and abs(rows[-1][2] - l["bbox"][3]) < 5:
                            mark = rows.pop()
                            rows.append((mark[0].strip() + " " + t.strip(), first["bbox"][0], l["bbox"][3], True))
                            continue
                        body = next((s for s in l["spans"] if s["text"].strip() and s["text"].strip() not in marks), first)
                        x = body["bbox"][0]
                        rows.append((t.strip(), x, l["bbox"][3], len(t.strip()) > 2 and t.strip()[0] in marks and t.strip()[1] in " \u00a0"))
            hang = None
            for t, x, y, bullet in rows:
                if bullet:
                    out.append([t[1:].strip(), True])
                    hang = (x, y)
                elif hang and abs(x - hang[0]) < 4.5 and 0 < y - hang[1] < 22:
                    out[-1][0] = glue([out[-1][0], t]) + ("\u00ad" if t.endswith("\u00ad") else "")
                    hang = (hang[0], y)
                else:
                    out.append([t, False])
                    hang = None
    return [(tidy(t) + ("\u00ad" if t.rstrip().endswith("\u00ad") else ""), b) for t, b in out]


def glue(lines):
    """Lines as running text, with a word the page broke put back together."""
    whole = ""
    for t in lines:
        broken = whole.endswith("\u00ad") or re.search(r"\w-$", whole) and t[:1].islower()
        whole = whole.rstrip("\u00ad") + ("" if broken or not whole else " ") + t
    return tidy(whole)


def html_lines(path):
    from html.parser import HTMLParser
    out = []

    class P(HTMLParser):
        skip = 0

        def handle_starttag(self, tag, _):
            self.skip += tag in ("style", "script", "head")
            if tag in ("li", "p", "h1", "h2", "h3", "h4", "div", "section", "span", "time"):
                out.append(["", tag == "li"])

        def handle_endtag(self, tag):
            self.skip -= tag in ("style", "script", "head")

        def handle_data(self, t):
            if not self.skip and out:
                out[-1][0] += t
    P().feed(path.read_text())
    return [(tidy(t), b) for t, b in out if t.strip()]


def docx_lines(path):
    import docx
    from docx.text.paragraph import Paragraph
    out = []

    def walk(box):
        for x in box.iter_inner_content():
            if isinstance(x, Paragraph):
                listed = bool(x._p.xpath("./w:pPr/w:numPr")) or (x.style is not None and "List" in x.style.name)
                for t in x.text.split("\n"):
                    if t.strip():
                        out.append((tidy(t.lstrip("●•-– ") if t.strip()[0] in "●•-" else t), listed or t.strip()[0] in "●•-"))
            else:
                for r in x.rows:
                    for c in dict.fromkeys(r.cells):
                        walk(c)
    walk(docx.Document(path))
    return out


def md_lines(path):
    out = []
    for t in path.read_text().splitlines():
        t = t.strip()
        if t:
            bullet = t[:2] in ("- ", "* ", "• ")
            out.append((tidy(plain(t[2:] if bullet else t)), bullet))
    return out


def plain(t):
    """Markdown without its marks: [text](url) shows as text."""
    t = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", t)
    return re.sub(r"\*\*|__|(?<!\w)[*_](?=\S)|(?<=\S)[*_](?!\w)|^#+\s*|`", "", t)


class Source:
    def __init__(self, path, marks):
        kind = path.suffix.lower()
        page = path.with_suffix(".html")
        self.lines = html_lines(page) if page.exists() else pdf_lines(path, marks) if kind == ".pdf" else docx_lines(path) if kind == ".docx" else md_lines(path)
        self.at = 0

    def find(self, text, start=0):
        want = check.squash(text)
        for i in range(start, len(self.lines)):
            if want in check.squash(self.lines[i][0]):
                return i
        for i in range(start, len(self.lines) - 1):
            if want in check.squash(" ".join(t for t, _ in self.lines[i:i + 3])):
                return i
        return None

    def go(self, text, near=""):
        """Moves to the entry whose title is `text`, with `near` beside it."""
        hits, want = [], check.squash(near)
        for start in (self.at, 0):
            i = self.find(text, start)
            while i is not None and not hits:
                if want in check.squash(" ".join(t for t, _ in self.lines[max(0, i - 3):i + 4])):
                    hits.append(i)
                i = self.find(text, i + 1)
        i = hits[0] if hits else self.find(text, self.at)
        i = self.find(text) if i is None else i
        if i is None:
            raise ValueError(f"not in the file: {text}")
        self.at = i

    def bullets(self, n):
        i, out = self.at, []
        while i < len(self.lines) and not self.lines[i][1]:
            i += 1
        while i < len(self.lines) and self.lines[i][1] and (n is None or len(out) < n):
            out.append(self.lines[i][0])
            i += 1
        self.at = i
        if not out or n and len(out) != n:
            raise ValueError(f"{n} bullets wanted, {len(out)} found at {self.lines[max(0, i - 3):i + 2]}")
        return out

    def span(self, text):
        a, b = (x.strip() for x in text.split(" ~ "))
        whole = glue(t for t, _ in self.lines)
        m = re.search(re.escape(a) + r".*?" + re.escape(b), whole)
        if not m:
            raise ValueError(f"no span: {text}")
        return m.group()


def read(block, root):
    lines, out, src, meta = block.strip().splitlines(), [], None, None
    for raw in lines:
        mark, body = raw[0], raw[1:].strip()
        if mark == "F":
            meta = [x.strip() for x in body.split("|")]
            src = Source(root / meta[0], meta[5] if len(meta) > 5 else MARKS)
            continue
        m = re.fullmatch(r"([-.A])\+(\d*)", raw.strip())
        if m:
            out += [f"{m.group(1)} {t}" for t in src.bullets(int(m.group(2)) if m.group(2) else None)]
            continue
        if " ~ " in raw:
            raw = "|".join((p[:1] * 0 + " " + src.span(p)) if " ~ " in p else p for p in raw[1:].split("|"))
            raw = mark + raw
        if mark in "XEPL*+":
            cells = [x.strip() for x in raw[1:].split("|")]
            src.go(cells[0] or cells[1], cells[1] if len(cells) > 1 else "")
        out.append(raw)
    c = career.parse("\n".join(out))[0]
    c.update(dates=Literal(), sections=[(k, "", c[k]) for k in ("summary", "experience", "education", "projects", "leadership", "skills", "awards", "interests") if c[k]] + [("extra", x["title"], x) for x in c["extras"]])
    return c, meta


def main():
    """published.py ANSWERS.txt SOURCES OUT: copies each file and writes its answers, saying what no answer covers."""
    root, out = Path(sys.argv[2]), Path(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    rows = []
    for block in re.split(r"(?m)^(?=@ )", Path(sys.argv[1]).read_text()):
        if not block.strip():
            continue
        name = block.split("|")[0][2:].strip()
        try:
            c, meta = read(block, root)
        except (ValueError, IndexError) as e:
            print("!!", name, e)
            continue
        path = root / meta[0]
        doc = career.truth(c)
        text, pages, _ = check.pdf_text(path) if path.suffix == ".pdf" else (check.docx_text(path) if path.suffix == ".docx" else path.read_text(), 0, 0)
        for fault in check.missing(doc, text):
            print("  missing", name, fault)
        known = set(w for _, s in check.leaves(doc) for w in re.findall(r"\w+", check.unicodedata.normalize("NFKC", s).lower()))
        rest = [w for w in re.findall(r"\w+", check.unicodedata.normalize("NFKC", tidy(text)).lower()) if w not in known]
        print(f"{name}: not in the answers: {' '.join(rest)[:260]}")
        shutil.copy(path, out / (name + path.suffix.lower()))
        (out / f"{name}.json").write_text(json.dumps(doc, ensure_ascii=False, indent=1) + "\n")
        rows.append(dict(name=name, file=name + path.suffix.lower(), origin="published template sample", licence=meta[2], url=meta[1], layout_kind=meta[3], layout=name, producer=meta[4], career=name,
                         career_kind=c["kind"], language=c["lang"], pages=pages))
    (out / "rows.json").write_text(json.dumps(rows, indent=1))
    print(len(rows), "made")


if __name__ == "__main__":
    main()
