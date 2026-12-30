"""Layouts drawn by PDF libraries: reportlab, fpdf2, and macOS's own text-to-PDF filter."""
import subprocess
import tempfile
from html import escape
from pathlib import Path

import plain

FONTS = Path("/System/Library/Fonts/Supplemental")


def run(rs):
    form = {"b": "<b>%s</b>", "i": "<i>%s</i>", "s": '<font size="8">%s</font>', "": "%s"}
    return "".join(form[s] % escape(t, quote=False) for t, s in rs)


def reportlab(v, f, spec, target):
    from reportlab.lib import colors, pagesizes
    from reportlab.lib.styles import ParagraphStyle
    from reportlab.pdfbase import pdfmetrics
    from reportlab.pdfbase.ttfonts import TTFont
    from reportlab.platypus import BaseDocTemplate, Frame, FrameBreak, HRFlowable, PageTemplate, Paragraph, Spacer, Table
    face = spec["font"]
    for tail, name in (("", ""), (" Bold", "-B"), (" Italic", "-I"), (" Bold Italic", "-BI")):
        pdfmetrics.registerFont(TTFont(face + name, str(FONTS / f"{face}{tail}.ttf")))
    pdfmetrics.registerFontFamily(face, normal=face, bold=face + "-B", italic=face + "-I", boldItalic=face + "-BI")
    size, ink = spec.get("size", 10), colors.HexColor(spec.get("ink", "#222222"))
    st = lambda **k: ParagraphStyle("x", **dict(dict(fontName=face, fontSize=size, leading=size * 1.28), **k))
    P, base, right = Paragraph, st(), st(alignment=2)

    def story(bs, width):
        out = []
        for b in bs:
            t = b["t"]
            if t == "name":
                out.append(P(f"<b>{escape(b['text'], quote=False)}</b>", st(fontSize=size * 2.1, leading=size * 2.6, textColor=ink, alignment=spec.get("align", 0))))
            elif t == "headline":
                out.append(P(escape(b["text"], quote=False), st(fontSize=size * 1.15, leading=size * 1.5, alignment=spec.get("align", 0))))
            elif t == "contact":
                xs = [escape(x, quote=False) for _, x in b["items"]]
                out += [P(x, base) for x in xs] if spec.get("contact_lines") else [P(" &nbsp;•&nbsp; ".join(xs), st(alignment=spec.get("align", 0)))]
            elif t == "h":
                out += [Spacer(1, size * .8), P(f"<b>{escape(b['text'], quote=False)}</b>", st(fontSize=size * 1.2, leading=size * 1.6, textColor=ink, keepWithNext=1))]
                if spec.get("rule"):
                    out.append(HRFlowable(width="100%", color=ink, thickness=.7, spaceBefore=1, spaceAfter=3))
            elif t == "b":
                out.append(P(escape(b["text"], quote=False), st(leftIndent=12, bulletIndent=2), bulletText=spec.get("mark", "•")))
            elif t == "p":
                out.append(P(escape(b["text"], quote=False), base))
            elif t == "skills":
                out.append(P((f"<b>{escape(b['label'], quote=False)}:</b> " if b["label"] else "") + escape(", ".join(b["items"]), quote=False), base))
            elif t == "gap":
                out.append(Spacer(1, size * .45))
            else:
                l, r, m = P(run(b["l"]), base), run(b["r"]), b["m"]
                if spec["entry"] == "margin":
                    cells, widths = [[P(escape(m), base), l]], [width * .23, width * .77]
                elif r:
                    cells, widths = [[l, P(r, right)]], [width * .66, width * .34]
                else:
                    out.append(l)
                    continue
                out.append(Table(cells, colWidths=widths, style=[("VALIGN", (0, 0), (-1, -1), "TOP")] + [(p + "PADDING", (0, 0), (-1, -1), 0) for p in ("LEFT", "RIGHT", "TOP", "BOTTOM")]))
        return out
    page = pagesizes.A4 if spec.get("paper") == "A4" else pagesizes.letter
    w, h, m = *page, spec.get("margin", 50)
    pad = dict(leftPadding=0, rightPadding=0, topPadding=0, bottomPadding=0)
    if spec.get("cols"):
        s, top = spec["side_width"], 80
        a = Frame(m, m, s, h - 2 * m - top, **pad)
        b = Frame(m + s + 22, m, w - 2 * m - s - 22, h - 2 * m - top, **pad)
        later = Frame(m + s + 22, m, w - 2 * m - s - 22, h - 2 * m, **pad)

        def tint(c, d):
            c.setFillColor(colors.HexColor(spec["tint"]))
            c.rect(0, 0, m + s + 10, h, stroke=0, fill=1)
        doc = BaseDocTemplate(str(target), pagesize=page, pageTemplates=[PageTemplate("one", [Frame(m, h - m - top, w - 2 * m, top, **pad), a, b], onPage=tint, autoNextPageTemplate="more"), PageTemplate("more", [later], onPage=tint)])
        doc.build(story(f["head"], w - 2 * m) + [FrameBreak()] + story(f["side"], s) + [FrameBreak()] + story(f["main"], w - 2 * m - s - 22))
    else:
        doc = BaseDocTemplate(str(target), pagesize=page, pageTemplates=[PageTemplate("one", [Frame(m, m, w - 2 * m, h - 2 * m, **pad)])])
        doc.build(story(f["head"] + f["main"], w - 2 * m))


def fpdf2(v, f, spec, target):
    """A simple program's output: one cell under the other."""
    from fpdf import FPDF
    face, size = spec["font"], spec.get("size", 10)
    p = FPDF(format=spec.get("paper", "letter"))
    for style, tail in (("", ""), ("B", " Bold"), ("I", " Italic")):
        p.add_font(face, style, str(FONTS / f"{face}{tail}.ttf"))
    p.set_margins(18, 16)
    p.set_auto_page_break(True, 16)
    p.add_page()
    lead = size * .48

    def put(text, style="", k=1.0, indent=0.0, align="L"):
        p.set_font(face, style, size * k)
        p.set_x(p.l_margin + indent)
        p.multi_cell(0, lead * k, text, align=align, new_x="LMARGIN", new_y="NEXT")
    for b in f["head"] + f["main"]:
        t = b["t"]
        if t == "name":
            put(b["text"], "B", 2, align=spec.get("align", "L"))
        elif t == "headline":
            put(b["text"], "I", 1.1, align=spec.get("align", "L"))
        elif t == "contact":
            put(spec.get("sep", " | ").join(x for _, x in b["items"]), align=spec.get("align", "L"))
        elif t == "h":
            p.ln(lead * .6)
            if spec.get("fill"):
                p.set_fill_color(*spec["fill"])
            p.set_font(face, "B", size * 1.15)
            p.cell(0, lead * 1.4, b["text"], fill=bool(spec.get("fill")), border=0 if spec.get("fill") else "B", new_x="LMARGIN", new_y="NEXT")
            p.ln(1)
        elif t == "b":
            y = p.get_y()
            if y + lead > p.page_break_trigger:
                p.add_page()
                y = p.get_y()
            p.set_font(face, "", size)
            p.set_x(p.l_margin + 2)
            p.cell(4, lead, spec.get("mark", "•"))
            put(b["text"], indent=6)
        elif t == "p":
            put(b["text"])
        elif t == "skills":
            put((b["label"] + ": " if b["label"] else "") + ", ".join(b["items"]))
        elif t == "gap":
            p.ln(lead * .5)
        else:
            left, right = "".join(x for x, _ in b["l"]), "".join(x for x, _ in b["r"])
            style = {"b": "B", "i": "I"}.get(b["l"][0][1], "")
            if right:
                p.set_font(face, "", size)
                rw = p.get_string_width(right) + 3
                y = p.get_y()
                if y + lead > p.page_break_trigger:
                    p.add_page()
                    y = p.get_y()
                p.set_xy(p.w - p.r_margin - rw, y)
                p.cell(rw, lead, right, align="R")
                p.set_xy(p.l_margin, y)
                p.set_font(face, style, size)
                p.multi_cell(p.epw - rw - 2, lead, left, new_x="LMARGIN", new_y="NEXT", align="L")
            else:
                put(left, style)
    p.output(str(target))


def cups(v, f, spec, target):
    """Typed text sent to a Mac's print system, so columns are nothing but spaces."""
    folder = Path(tempfile.mkdtemp())
    (folder / "resume.txt").write_text(plain.write(f, spec))
    r = subprocess.run(["/usr/sbin/cupsfilter", "-m", "application/pdf", "-o", f"cpi={spec.get('cpi', 12)}", "-o", f"lpi={spec.get('lpi', 7)}", str(folder / "resume.txt")], capture_output=True)
    if not r.stdout.startswith(b"%PDF"):
        raise RuntimeError(r.stderr.decode()[-400:])
    target.write_bytes(r.stdout)
    (folder / "resume.txt").unlink()
    folder.rmdir()


REPORTLAB = {
    "r-rule": dict(entry="title-org", font="Georgia", rule=True, align=1),
    "r-margin": dict(entry="margin", font="Verdana", size=8.8, ink="#0b5d4e"),
}
REPORTLABTWO = {
    "r-sidebar": dict(entry="stack", cols=True, font="Arial", size=9.5, side_width=150, tint="#eef1f4", contact_in="side", contact_lines=True, ink="#1c3d6e", margin=40),
}
FPDF = {
    "f-lines": dict(entry="pipe", font="Verdana", size=8.8, mark="-", align="C", paragraphs=True),
    "f-stack": dict(entry="stack", font="Times New Roman", size=11.5, paper="A4", sep="   "),
}
CUPS = {
    "c-upper": dict(entry="inline", wrap=True, width=84, upper=True, spread=True, centre=True, mark="o "),
}
CUPSTWO = {
    "c-space-right": dict(cols=True, entry="stack", columns=27, width=88, swap=True, colon=True, skills="list", side=("education", "skills", "interests"), mark="* "),
}
