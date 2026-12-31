"""flatten.py FROM TO: the text of each .docx with every style written out on each run and paragraph, for
lines.swift to lay out. Apple's own importer leaves out named styles, hanging indents and line heights."""
import copy, io, sys, zipfile
from pathlib import Path
from lxml import etree
W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
P = ["pStyle", "keepNext", "pageBreakBefore", "framePr", "widowControl", "numPr", "pBdr", "tabs", "bidi", "spacing", "ind", "jc", "outlineLvl", "sectPr"]
R = ["rFonts", "b", "bCs", "i", "iCs", "caps", "strike", "color", "spacing", "kern", "sz", "szCs", "lang"]

def merged(order, *levels):
    held = {}
    for level in levels:
        for e in level if level is not None else []:
            if not isinstance(e.tag, str) or not e.tag.startswith(W): continue
            k = e.tag[len(W):]
            if k in held and k in ("ind", "spacing"):
                n = copy.deepcopy(held[k]); n.attrib.update(e.attrib); held[k] = n
            else: held[k] = copy.deepcopy(e)
    return [held[k] for k in order if k in held and held[k].get(W + "val") != "0" or k in held and k not in ("b", "bCs", "i", "iCs", "caps", "keepNext")]

def flat(data):
    z = zipfile.ZipFile(io.BytesIO(data))
    styles = etree.fromstring(z.read("word/styles.xml")); doc = etree.fromstring(z.read("word/document.xml"))
    d_r, d_p = styles.find(f".//{W}rPrDefault/{W}rPr"), styles.find(f".//{W}pPrDefault/{W}pPr")
    listed = etree.fromstring(z.read("word/numbering.xml")).find(f".//{W}lvl") if "word/numbering.xml" in z.namelist() else None
    by = {s.get(W + "styleId"): s for s in styles.iter(W + "style")}
    for p in doc.iter(W + "p"):
        pr = p.find(W + "pPr"); s = by[pr.find(W + "pStyle").get(W + "val")]
        new = merged(P, d_p, s.find(W + "pPr"), pr)
        pr[:] = [e for e in new if e.tag != W + "pStyle"]
        num = pr.find(f"{W}numPr/{W}numId")
        if num is not None and num.get(W + "val") != "0":
            for tag, inner in (("tab", None), ("t", listed.find(W + "lvlText").get(W + "val"))):
                r = etree.Element(W + "r"); r.append(copy.deepcopy(listed.find(W + "rPr"))); e = etree.SubElement(r, W + tag); e.text = inner
                p.insert(1, r)
        for r in p.iter(W + "r"):
            own = r.find(W + "rPr"); full = merged(R, d_r, s.find(W + "rPr"), own)
            if own is None: own = etree.Element(W + "rPr"); r.insert(0, own)
            own[:] = full
            # AppKit's XML reader drops a run of nothing but spaces.
            for t in r.iter(W + "t"): t.set("text", t.text or "")
    return etree.tostring(doc, xml_declaration=True, encoding="UTF-8", standalone=True)

src, dst = map(Path, sys.argv[1:3]); dst.mkdir(exist_ok=True)
for f in src.glob("*.docx"):
    (dst / f.with_suffix(".xml").name).write_bytes(flat(f.read_bytes())); (dst / f.with_suffix(".json").name).write_bytes(f.with_suffix(".json").read_bytes())
