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
    done, titles = set(), {"exp": "EXPERIENCE", "proj": "PROJECTS", "lead": "LEADERSHIP", "edu": "EDUCATION"}
    extra = [h for h in page["headings"] if h not in ("Experience", "Projects", "Leadership", "Education", "Skills")]
    last = None
    for spot, text in f.items():
        section = spot.split("-")[0]
        if section in titles or section == "more":
            key = spot.split("-")[1] if section == "more" else section
            if (section, key) != last:
                out.append(("head", titles.get(section) or extra.pop(0).upper())); last = (section, key)
            if "-b-" in spot: out.append(("bullet", text)); continue
            entry = spot.split(".")[0]
            if entry in done: continue
            done.add(entry)
            get = lambda k: f.get(f"{entry}.{k}", "")
            out.append(("gap", ""))
            for kind, t in (("bold", get("who")), ("text", get("what")), ("text", " - ".join(x for x in (get("start"), get("end")) if x)), ("text", get("place"))):
                if t: out.append((kind, t))
        elif section == "skills":
            if last != ("skills",): out.append(("head", "SKILLS")); last = ("skills",); groups = OrderedDict()
            i = spot.split("-")[1].split(".")[0]; groups.setdefault(i, ["", []])
            if spot.endswith(".label"): groups[i][0] = text
            else: groups[i][1].append(text)
    if last == ("skills",) or any(k.startswith("skills-") for k in f):
        at = next(i for i, x in enumerate(out) if x == ("head", "SKILLS"))
        out[at + 1:at + 1] = [("text", (g + ": " if g else "") + ", ".join(v)) for g, v in groups.values()]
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
