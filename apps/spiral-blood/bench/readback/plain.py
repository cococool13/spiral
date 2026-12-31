"""The same facts as a page of ours, set the plainest way there is: one column, one fact to a line, capitals
for headings and a bullet before each line. What a parser misses here it would miss anywhere."""
from collections import OrderedDict
from docx import Document
from docx.shared import Pt
from reportlab.lib.pagesizes import letter
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

def parts(page):
    """[(kind, text)] with kind one of name, text, head, bold, bullet, gap."""
    f = OrderedDict((x["spot"], x["text"]) for x in page["facts"])
    out = [("name", f.get("name", ""))]
    for k in ("headline", "email", "phone", "location"):
        if f.get(k): out.append(("text", f[k]))
    out += [("text", v) for k, v in f.items() if k.startswith("link-")]
    if f.get("summary"): out += [("head", "SUMMARY"), ("text", f["summary"])]
    done, groups = set(), None
    for x in page["facts"]:
        spot, text = x["spot"], x["text"]
        if spot == "heading": out.append(("head", text.upper())); groups = None; continue
        if spot in ("name", "headline", "email", "phone", "location", "summary") or spot.startswith("link-"): continue
        if spot.startswith(("skills-", "interests-")):
            # One line to a group: its label, then all of it.
            group = spot.split(".")[0].rsplit("-", 1)[0] if not spot.endswith(".label") else spot.split(".")[0]
            if group != groups: out.append(("text", "")); groups = group
            was = out[-1][1]
            out[-1] = ("text", text + ": " if spot.endswith(".label") else was + (", " if was and not was.endswith(": ") else "") + text)
            continue
        if "." not in spot: out.append(("bullet", text)); continue
        entry = spot.split(".")[0]
        if entry in done: continue
        done.add(entry)
        get = lambda k: f.get(f"{entry}.{k}", "")
        out.append(("gap", ""))
        for kind, t in (("bold", get("who")), ("text", get("what")), ("text", " - ".join(x for x in (get("start"), get("end")) if x)), ("text", get("place"))):
            if t: out.append((kind, t))
    return out

def write(page, stem):
    d = Document(); d.styles["Normal"].font.name = "Arial"; d.styles["Normal"].font.size = Pt(10)
    for kind, t in parts(page):
        if kind == "head": d.add_heading(t, 1)
        elif kind == "bullet": d.add_paragraph("• " + t)
        elif kind == "gap": d.add_paragraph("")
        else: d.add_paragraph().add_run(t).bold = kind in ("name", "bold")
    d.save(f"{stem}.docx")
    if "Plain" not in pdfmetrics.getRegisteredFontNames():
        for n, p in (("Plain", "Arial"), ("Plain-Bold", "Arial Bold")): pdfmetrics.registerFont(TTFont(n, f"/System/Library/Fonts/Supplemental/{p}.ttf"))
    c = canvas.Canvas(f"{stem}.pdf", pagesize=letter); y = 740
    for kind, t in parts(page):
        if kind == "gap": y -= 10; continue
        font = "Plain-Bold" if kind in ("name", "head", "bold") else "Plain"; size = 16 if kind == "name" else 10
        if kind == "head": y -= 10
        line, x = ("• " if kind == "bullet" else ""), 54
        for w in t.split() + [None]:
            if w is None or pdfmetrics.stringWidth(f"{line} {w}", font, size) > 500:
                if y < 50: c.showPage(); y = 740
                c.setFont(font, size); c.drawString(x, y, line.strip()); y -= 14; line = w or ""
            else: line = f"{line} {w}".strip() if line.strip() else w
        if kind == "name": y -= 4
    c.save()
