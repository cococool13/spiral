"""Layouts written as Word files with python-docx: real numbering, tabs, tables, text boxes, columns, headers."""
from docx import Document
from docx.enum.text import WD_ALIGN_PARAGRAPH as AL, WD_TAB_ALIGNMENT as TA
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import nsdecls, qn
from docx.shared import Inches, Pt, RGBColor

WP = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:v="urn:schemas-microsoft-com:vml"'


class Writer:
    def __init__(self, doc, spec):
        self.doc, self.spec, self.numbers = doc, spec, {}

    def numbering(self, glyph, font, fmt="bullet"):
        """A list definition of its own, as Word makes when someone picks a bullet."""
        if (glyph, fmt) not in self.numbers:
            root = self.doc.part.numbering_part.element
            aid = 90 + len(self.numbers)
            fonts = f'<w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:hint="default"/></w:rPr>' if font else ""
            root.insert(0, parse_xml(f'<w:abstractNum {nsdecls("w")} w:abstractNumId="{aid}"><w:multiLevelType w:val="hybridMultilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/>'
                                     f'<w:lvlText w:val="{glyph}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="270"/></w:pPr>{fonts}</w:lvl></w:abstractNum>'))
            root.append(parse_xml(f'<w:num {nsdecls("w")} w:numId="{aid}"><w:abstractNumId w:val="{aid}"/></w:num>'))
            self.numbers[glyph, fmt] = aid
        return self.numbers[glyph, fmt]

    def para(self, box, style=None):
        first = box.paragraphs[0] if hasattr(box, "paragraphs") and len(box.paragraphs) == 1 and not box.paragraphs[0].runs and getattr(box, "_tc", None) is not None else None
        p = first or box.add_paragraph()
        if style:
            p.style = self.doc.styles[style]
        p.paragraph_format.space_after = Pt(self.spec.get("after", 1))
        p.paragraph_format.space_before = Pt(0)
        return p

    def runs(self, p, rs):
        for text, s in rs:
            r = p.add_run(text)
            r.bold, r.italic = s == "b" or None, s == "i" or None

    def bullet(self, box, text):
        kind = self.spec.get("bullets", "style")
        if kind == "typed":
            p = self.para(box)
            p.add_run(self.spec.get("mark", "• ") + text)
        elif kind == "none":
            self.para(box).add_run(text)
        elif kind == "style":
            self.para(box, "List Bullet").add_run(text)
        else:
            p = self.para(box)
            glyph, font, fmt = dict(symbol=("\uf0b7", "Symbol", "bullet"), wing=("\uf0a7", "Wingdings", "bullet"), courier=("o", "Courier New", "bullet"), number=("%1.", "", "decimal"), dash=("–", "Calibri", "bullet"))[kind]
            p._p.get_or_add_pPr().append(parse_xml(f'<w:numPr {nsdecls("w")}><w:ilvl w:val="0"/><w:numId w:val="{self.numbering(glyph, font, fmt)}"/></w:numPr>'))
            p.add_run(text)

    def contact(self, box, b, align=None):
        spec, items = self.spec, b["items"]
        names = b["labels"]
        text = [f"{names[['email', 'phone', 'location', 'link'].index(k)]}: {x}" if spec.get("contact") == "labels" else x for k, x in items]
        if spec.get("contact_lines") or spec.get("contact_in") == "side":
            for x in text:
                p = self.para(box)
                p.add_run(x)
                p.alignment = align
        else:
            p = self.para(box)
            p.alignment = align
            if spec.get("breaks"):
                for i, x in enumerate(text):
                    r = p.add_run(x)
                    if i + 1 < len(text):
                        r.add_break()
            else:
                p.add_run(spec.get("sep", " | ").join(text))

    def write(self, box, bs, width, align=None):
        spec = self.spec
        for b in bs:
            t = b["t"]
            if t == "name":
                p = self.para(box, "Title" if spec.get("styles") else None)
                r = p.add_run(b["text"])
                r.font.size = Pt(spec.get("name_size", 22))
                r.bold = True
                p.alignment = align
            elif t == "headline":
                p = self.para(box)
                p.add_run(b["text"]).italic = True
                p.alignment = align
            elif t == "contact":
                self.contact(box, b, align)
            elif t == "h":
                if spec.get("styles"):
                    p = self.para(box, "Heading 1")
                    r = p.add_run(b["text"])
                else:
                    p = self.para(box)
                    r = p.add_run(b["text"].upper() if spec.get("upper") else b["text"])
                    r.bold = True
                    r.font.size = Pt(spec.get("h_size", 12))
                    r.font.all_caps = spec.get("caps")
                    if spec.get("spread"):
                        r._r.get_or_add_rPr().append(parse_xml(f'<w:spacing {nsdecls("w")} w:val="{spec["spread"]}"/>'))
                    if spec.get("colour"):
                        r.font.color.rgb = RGBColor.from_string(spec["colour"])
                p.paragraph_format.space_before = Pt(9)
                p.paragraph_format.keep_with_next = True
                if spec.get("rule"):
                    p._p.get_or_add_pPr().append(parse_xml(f'<w:pBdr {nsdecls("w")}><w:bottom w:val="single" w:sz="6" w:space="1" w:color="444444"/></w:pBdr>'))
            elif t == "row":
                if b["m"] or spec["entry"] == "margin":
                    self.date_row(box, b, width)
                    continue
                p = self.para(box)
                if spec["entry"] == "tabbed":
                    p.paragraph_format.tab_stops.add_tab_stop(Inches(1.6))
                self.runs(p, b["l"])
                if b["r"]:
                    p.paragraph_format.tab_stops.add_tab_stop(Inches(width), TA.RIGHT)
                    if spec.get("spaces"):
                        p.add_run(" " * max(4, 90 - sum(len(x) for x, _ in b["l"] + b["r"])))
                    else:
                        p.add_run("\t")
                    self.runs(p, b["r"])
            elif t == "b":
                self.bullet(box, b["text"])
            elif t == "p":
                self.para(box).add_run(b["text"])
            elif t == "skills":
                self.skills(box, b)
            elif t == "gap":
                if spec.get("blank_lines"):
                    self.para(box)

    def date_row(self, box, b, width):
        """Entries as a table of dates and text; the second line of an entry goes in the same row."""
        if b["m"] or not getattr(self, "cell", None):
            t = box.add_table(rows=1, cols=2)
            t.autofit = False
            t.columns[0].width = t.cell(0, 0).width = Inches(1.6)
            t.columns[1].width = t.cell(0, 1).width = Inches(width - 1.6)
            t.cell(0, 0).paragraphs[0].add_run(b["m"])
            self.cell = t.cell(0, 1)
            p = self.cell.paragraphs[0]
        else:
            p = self.cell.add_paragraph()
        self.runs(p, b["l"])

    def skills(self, box, b):
        kind = self.spec.get("skills", "comma")
        if kind == "list":
            if b["label"]:
                self.para(box).add_run(b["label"]).bold = True
            for x in b["items"]:
                self.bullet(box, x)
        elif kind == "grid":
            if b["label"]:
                self.para(box).add_run(b["label"]).bold = True
            n = (len(b["items"]) + 2) // 3
            t = box.add_table(rows=n, cols=3)
            for i, x in enumerate(b["items"]):
                t.cell(i // 3, i % 3).paragraphs[0].add_run(x)
        else:
            p = self.para(box)
            if b["label"]:
                p.add_run(b["label"] + ": ").bold = True
            p.add_run({"comma": ", ", "dots": " • ", "pipes": " | ", "semi": "; "}[kind].join(b["items"]))


def text_box(doc, inches, height, fill):
    """An anchored text box, with the older picture form Word writes beside it. Returns where its paragraphs go."""
    x = f'''<w:r {WP}><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="2" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>{int(.4*914400)}</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>{int(.6*914400)}</wp:posOffset></wp:positionV><wp:extent cx="{int(inches*914400)}" cy="{int(height*914400)}"/><wp:wrapSquare wrapText="bothSides"/><wp:docPr id="5" name="Text Box 5"/><wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{int(inches*914400)}" cy="{int(height*914400)}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{fill}"/></a:solidFill></wps:spPr><wps:txbx><w:txbxContent/></wps:txbx><wps:bodyPr wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720"/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice><mc:Fallback><w:pict><v:shape style="position:absolute;width:{inches*72}pt;height:{height*72}pt"><v:textbox><w:txbxContent/></v:textbox></v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r>'''
    r = parse_xml(x)
    return r, [n for n in r.iter(qn("w:txbxContent"))]


def write(f, spec, path):
    import copy
    doc = Document()
    s = doc.sections[0]
    s.page_width, s.page_height = (Inches(8.27), Inches(11.69)) if spec.get("paper") == "A4" else (Inches(8.5), Inches(11))
    m = spec.get("margin", .8)
    s.left_margin = s.right_margin = Inches(m)
    s.top_margin = s.bottom_margin = Inches(min(m, .8))
    width = s.page_width.inches - 2 * m
    st = doc.styles["Normal"]
    st.font.name, st.font.size = spec.get("font", "Calibri"), Pt(spec.get("size", 10.5))
    st.element.rPr.rFonts.set(qn("w:eastAsia"), spec.get("font", "Calibri"))
    w = Writer(doc, spec)
    align = AL.CENTER if spec.get("centre") else None
    shape = spec.get("shape", "single")
    if spec.get("title"):
        doc.add_paragraph(spec["title"]).alignment = AL.CENTER
    if spec.get("page_numbers") or spec.get("running"):
        s.different_first_page_header_footer = bool(spec.get("running"))
        p = (s.header if spec.get("running") else s.footer).paragraphs[0]
        p.add_run(spec.get("running", "Page ").format(name=f["head"][0]["text"]))
        for kind, text in (("begin", ""), ("", " PAGE "), ("end", "")):
            e = OxmlElement("w:fldChar") if kind else OxmlElement("w:instrText")
            if kind:
                e.set(qn("w:fldCharType"), kind)
            else:
                e.text = text
            p.add_run()._r.append(e)
    if spec.get("in_header"):
        w.write(s.header, f["head"], width, align)
        w.write(doc, f["main"], width)
    elif shape == "single":
        w.write(doc, f["head"], width, align)
        w.write(doc, f["main"], width)
    elif shape == "table":
        w.write(doc, f["head"], width, align)
        t = doc.add_table(rows=1, cols=2)
        t.autofit = False
        a, order = spec.get("side_width", 2.1), (0, 1) if not spec.get("right") else (1, 0)
        for i, wide in zip(order, (a, width - a)):
            t.columns[i].width = t.cell(0, i).width = Inches(wide)
        if spec.get("fill"):
            t.cell(0, order[0])._tc.get_or_add_tcPr().append(parse_xml(f'<w:shd {nsdecls("w")} w:val="clear" w:color="auto" w:fill="{spec["fill"]}"/>'))
        w.write(t.cell(0, order[0]), f["side"], a - .2)
        w.write(t.cell(0, order[1]), f["main"], width - a - .2)
    elif shape == "columns":
        w.write(doc, f["head"], width, align)
        from docx.enum.section import WD_SECTION
        n = doc.add_section(WD_SECTION.CONTINUOUS)
        cols = n._sectPr.find(qn("w:cols"))
        if cols is None:
            cols = OxmlElement("w:cols")
            n._sectPr.append(cols)
        cols.set(qn("w:num"), "2")
        cols.set(qn("w:space"), "360")
        first = doc.sections[0]._sectPr.find(qn("w:cols"))
        if first is not None:
            first.attrib.pop(qn("w:num"), None)
        w.write(doc, f["side"] + f["main"], width / 2 - .2)
    elif shape == "textbox":
        s.left_margin = Inches(3.1)
        width = s.page_width.inches - 3.1 - m
        run, boxes = text_box(doc, 2.4, 9.6, spec.get("fill", "E8EEF4"))
        scratch = Document()
        for p in list(scratch.element.body):
            if p.tag != qn("w:sectPr"):
                scratch.element.body.remove(p)
        sw = Writer(scratch, dict(spec, bullets="typed" if spec.get("bullets") not in ("none",) else "none"))
        sw.write(scratch, f["side"], 2.2)
        for box in boxes:
            for p in scratch.element.body:
                if p.tag != qn("w:sectPr"):
                    box.append(copy.deepcopy(p))
        w.write(doc, f["head"], width, align)
        doc.paragraphs[0]._p.append(run)
        w.write(doc, f["main"], width)
    doc.core_properties.author = ""
    doc.core_properties.title = spec.get("doc_title", "")
    doc.save(path)


DOCX = {
    "w-list-style": dict(entry="title-org", styles=True),
    "w-header": dict(entry="title-org", bullets="wing", in_header=True, font="Arial", size=10, page_numbers=True, caps=True),
    "w-typed": dict(entry="inline", bullets="typed", mark="- ", font="Courier New", size=10, spaces=True, blank_lines=True),
    "w-numbered": dict(entry="at", bullets="number", font="Verdana", size=9.5, skills="list"),
    "w-tabbed": dict(entry="tabbed", bullets="courier", font="Cambria", size=11, title="Curriculum Vitae", paper="A4"),
    "w-breaks": dict(entry="stack", bullets="symbol", breaks=True, font="Georgia", size=10, rule=True, skills="dots"),
    "w-no-bullets": dict(entry="org-title", bullets="none", font="Calibri", blank_lines=True, caps=True),
    "w-paragraphs": dict(entry="pipe", paragraphs=True, font="Book Antiqua", size=11, styles=True),
    "w-spread": dict(entry="inline", bullets="symbol", font="Century Gothic", size=10, spread=60, upper=True, centre=True, skills="pipes"),
    "w-odd": dict(entry="datefirst", odd=True, bullets="wing", font="Gill Sans MT", size=11, colour="A0522D", skills="grid"),
    "w-sidebar-table": dict(cols=True, shape="table", entry="title-org", contact_in="side", contact_lines=True, skills="list", bullets="symbol", fill="E7ECEF", side=("skills", "interests", "extra", "awards")),
    "w-right-table": dict(cols=True, shape="table", right=True, entry="stack", bullets="style", font="Arial", size=10, rule=True, side=("education", "skills", "interests")),
    "w-textbox": dict(cols=True, shape="textbox", entry="title-org", bullets="symbol", contact_in="side", skills="list", margin=.6, side=("skills", "interests", "awards")),
}
