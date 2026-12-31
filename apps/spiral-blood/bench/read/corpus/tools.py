"""Layouts drawn by programs outside Python: Node libraries (draw.mjs), the Mac's text system (draw.swift) and textutil."""
import json
import os
import subprocess
import tempfile
from pathlib import Path

import html_pages

HERE = Path(__file__).parent
CORETEXT = Path(tempfile.gettempdir()) / "spiral-corpus-draw"


def feed(command, f, spec, target, **more):
    keep = {k: x for k, x in spec.items() if not callable(x)}
    r = subprocess.run(command, input=json.dumps(dict(flow=f, spec=keep, target=str(target), **more)), capture_output=True, text=True, env=os.environ)
    if r.returncode or not target.exists():
        raise RuntimeError(r.stderr[-900:])


def node(tool):
    return lambda v, f, spec, target: feed(["node", str(HERE / "draw.mjs")], f, spec, target, tool=tool)


def coretext(v, f, spec, target):
    source = HERE / "draw.swift"
    if not CORETEXT.exists() or CORETEXT.stat().st_mtime < source.stat().st_mtime:
        fresh = CORETEXT.with_suffix(f".{os.getpid()}")
        subprocess.run(["swiftc", "-O", str(source), "-o", str(fresh)], check=True, capture_output=True)
        fresh.rename(CORETEXT)
    feed([str(CORETEXT)], f, spec, target)


def textutil(v, f, spec, target):
    """A web page saved as a Word file by macOS, as TextEdit does."""
    page = Path(tempfile.mkdtemp()) / "resume.html"
    page.write_text(html_pages.page(f, dict(spec, lang=v["lang"])))
    subprocess.run(["textutil", "-convert", "docx", "-output", str(target), str(page)], check=True, capture_output=True)
    page.unlink()
    page.parent.rmdir()


PDFKIT = {
    "k-dash": dict(entry="dash", font="Arial", size=10.5, upper=True, mark="–", odd=True),
}
PDFKITTWO = {
    "k-right": dict(entry="at", cols=True, right=True, font="Trebuchet MS", size=9.5, side_width=170, ink="#9b2226", side=("skills", "interests", "awards", "extra")),
}
REACTPDF = {
    "p-plain": dict(entry="org-title", font="Arial", upper=True, track=1.5, ink="#334e68"),
}
REACTPDFTWO = {
    "p-side": dict(entry="title-org", cols=True, font="Arial", size=9.5, side_width=165, tint="#eef2f6", contact_in="side", contact_lines=True, skills="tags"),
}
QUARTZ = {
    "q-helvetica": dict(entry="title-org", font="Helvetica Neue", size=10),
    "q-stack": dict(entry="stack", font="Avenir Next", contact_lines=True, paragraphs=True),
}
QUARTZTWO = {
    "q-side": dict(entry="stack", cols=True, font="Avenir Next", size=9.5, side_width=160, contact_in="side", contact_lines=True),
}
WORDJS = {
    "j-tabs": dict(entry="title-org", font="Calibri", rule=True, align="center"),
    "j-margin": dict(entry="margin", font="Garamond", size=11.5, numbered="bullet", footer=True, ink="1F4E79"),
    "j-decimal": dict(entry="org-title", font="Arial", numbered="decimal", caps=True),
    "j-table": dict(entry="stack", cols=True, font="Calibri", side_width=3200, tint="DDE6ED", contact_in="side", contact_lines=True, side=("skills", "interests", "education", "awards")),
    "j-right-table": dict(entry="title-org", cols=True, right=True, font="Georgia", size=9.5, side_width=3000, rule=True, side=("skills", "interests", "awards", "extra")),
    "j-columns": dict(entry="at", cols=True, sections=True, font="Verdana", size=9, side_width=3000, side=("education", "skills", "interests")),
}
COCOA = {
    "u-textedit": dict(entry="dash", font="Helvetica", contact_lines=True),
    "u-pasted": dict(entry="stack", font="Times", size="12pt", skills="list", contact="labels", contact_lines=True),
}
