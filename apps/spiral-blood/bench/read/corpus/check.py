"""Proof that an answer file says what the rendered file shows."""
import re
import unicodedata
from collections import Counter


def letters(text):
    return Counter(c for c in unicodedata.normalize("NFKC", unicodedata.normalize("NFKC", text).lower()) if c.isalnum())


def squash(text):
    return "".join(c for c in unicodedata.normalize("NFKD", unicodedata.normalize("NFKC", text).lower()) if c.isalnum())


def leaves(doc, path=""):
    """Every printed string of an answer."""
    if isinstance(doc, dict):
        for k, x in doc.items():
            if k not in ("id", "said", "from", "year", "month", "present"):
                yield from leaves(x, f"{path}.{k}" if path else k)
    elif isinstance(doc, list):
        for i, x in enumerate(doc):
            yield from leaves(x, f"{path}.{i}")
    elif doc:
        yield path, doc


def collisions(words):
    """Words printed on top of other words."""
    boxes = [(x0, y0 + (y1 - y0) * .3, x1, y1 - (y1 - y0) * .3, w) for x0, y0, x1, y1, w, *_ in words if len(w) > 1]
    out = []
    for i, a in enumerate(boxes):
        for b in boxes[i + 1:]:
            wide, tall = min(a[2], b[2]) - max(a[0], b[0]), min(a[3], b[3]) - max(a[1], b[1])
            if wide > 2 and tall > 1:
                out.append(f"{a[4]} over {b[4]}")
    return out


def pdf_text(path):
    import pymupdf
    out, off = [], []
    with pymupdf.open(path) as d:
        for p in d:
            out.append(p.get_text("text", flags=pymupdf.TEXT_PRESERVE_WHITESPACE))
            box = p.rect + (-1, -1, 1, 1)
            for w in p.get_text("words", clip=pymupdf.INFINITE_RECT()):
                if not box.contains(pymupdf.Rect(w[:4])):
                    off.append(w[4])
            off += collisions(p.get_text("words"))
        return "\n".join(out), off


def docx_text(path):
    """Every word Word would show, headers, footers and text boxes included, each box once."""
    import zipfile
    from xml.etree import ElementTree as E
    W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
    out = []

    def walk(n):
        if n.tag.endswith("}Fallback"):
            return
        if n.tag == W + "t":
            out.append(n.text or "")
        elif n.tag in (W + "tab", W + "br"):
            out.append(" ")
        for c in n:
            walk(c)
        if n.tag == W + "p":
            out.append("\n")
    with zipfile.ZipFile(path) as z:
        for n in sorted(z.namelist()):
            if re.fullmatch(r"word/(document|header\d*|footer\d*|footnotes)\.xml", n):
                walk(E.fromstring(z.read(n)))
    return "".join(out)


def missing(doc, text):
    """Answers that cannot be read in the file, and how."""
    whole, count = squash(re.sub(r"[-\u00ad\u2010]\n", "", text)), Counter(re.findall(r"\w+", unicodedata.normalize("NFKC", text).lower()))
    bad = []
    for path, s in leaves(doc):
        if squash(s) in whole or squash(s) in squash(text):
            continue
        lost = [w for w in re.findall(r"\w+", unicodedata.normalize("NFKC", s).lower()) if w not in count and squash(w) not in whole]
        if lost:
            bad.append((path, s, lost))
    return bad


def extra_letters(expected, text):
    """What the file shows beyond what was drawn, and what it lost."""
    a, b = letters(expected), letters(text)
    return sum((b - a).values()), "".join(sorted((a - b).elements()))
