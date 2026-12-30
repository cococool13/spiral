"""The producers beyond Chromium and python-docx, each with its own table of layouts."""
import pdfs
import tex
import tools
import typ

ONE, TWO = "single-column", "two-column"
TABLES = [
    (tex, "LATEX", tex.make, ONE, "LaTeX (XeTeX)"), (tex, "LATEXTWO", tex.make, TWO, "LaTeX (XeTeX)"),
    (typ, "TYPST", typ.make, ONE, "Typst"), (typ, "TYPSTTWO", typ.make, TWO, "Typst"),
    (pdfs, "REPORTLAB", pdfs.reportlab, ONE, "ReportLab"), (pdfs, "REPORTLABTWO", pdfs.reportlab, TWO, "ReportLab"),
    (pdfs, "FPDF", pdfs.fpdf2, ONE, "fpdf2"),
    (pdfs, "CUPS", pdfs.cups, ONE, "macOS print filter"), (pdfs, "CUPSTWO", pdfs.cups, TWO, "macOS print filter"),
    (tools, "PDFKIT", tools.node("pdfkit"), ONE, "PDFKit"), (tools, "PDFKITTWO", tools.node("pdfkit"), TWO, "PDFKit"),
    (tools, "REACTPDF", tools.node("react"), ONE, "react-pdf"), (tools, "REACTPDFTWO", tools.node("react"), TWO, "react-pdf"),
    (tools, "QUARTZ", tools.coretext, ONE, "Quartz (Core Text)"), (tools, "QUARTZTWO", tools.coretext, TWO, "Quartz (Core Text)"),
    (tools, "WORDJS", tools.node("docx"), "word", "docx.js"), (tools, "COCOA", tools.textutil, "word", "Cocoa (textutil)"),
]


def layouts():
    return {name: dict(spec, make=make, kind=kind, producer=producer) for module, table, make, kind, producer in TABLES for name, spec in getattr(module, table).items()}
