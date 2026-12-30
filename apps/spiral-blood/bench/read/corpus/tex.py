"""Layouts set in LaTeX and made into PDFs by tectonic (XeTeX)."""
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

SPECIAL = {"ʻ": r"{\fontspec{Times New Roman}ʻ}", "\\": r"\textbackslash{}", "~": r"\textasciitilde{}", "^": r"\textasciicircum{}", **{c: "\\" + c for c in "&%$#_{}"}}


def esc(text):
    return re.sub(r"[ʻ\\~^&%$#_{}]", lambda m: SPECIAL[m.group()], text)


def run(rs):
    form = {"b": r"\textbf{%s}", "i": r"\textit{%s}", "s": r"{\small %s}", "": "%s"}
    return "".join(form[s] % esc(t) for t, s in rs)


def body(bs, spec):
    out, listing = [], False
    for b in bs:
        t = b["t"]
        if listing and t != "b":
            out.append(r"\end{itemize}")
            listing = False
        if t == "b":
            if not listing:
                out.append(r"\begin{itemize}")
                listing = True
            out.append(r"\item " + "{}" + esc(b["text"]))
        elif t == "name":
            out.append(r"\NAME{%s}\par" % esc(b["text"]))
        elif t == "headline":
            out.append(r"{\large %s}\par" % esc(b["text"]))
        elif t == "contact":
            items = [esc(x) for _, x in b["items"]]
            if spec.get("contact") == "labels":
                items = [rf"\textbf{{{b['labels'][['email', 'phone', 'location', 'link'].index(k)]}:}} {esc(x)}" for k, x in b["items"]]
            out.append((r"\par " if spec.get("contact_lines") else spec.get("sep", r" $\cdot$ ")).join(r"\mbox{%s}" % x for x in items) + r"\par\medskip")
        elif t == "h":
            out.append(r"\SEC{%s}" % esc(b["text"]))
        elif t == "p":
            out.append(esc(b["text"]) + r"\par")
        elif t == "skills":
            out.append((r"\textbf{%s:} " % esc(b["label"]) if b["label"] else "") + ", ".join(map(esc, b["items"])) + r"\par")
        elif t == "gap":
            out.append(r"\smallskip")
        elif spec["entry"] == "margin":
            out.append(r"\noindent\parbox[t]{3.7cm}{\raggedright %s}\hspace{0.2cm}\parbox[t]{\dimexpr\linewidth-3.9cm}{%s}\par" % (esc(b["m"]), run(b["l"])))
        elif b["r"]:
            out.append(r"\noindent\begin{tabularx}{\linewidth}{@{}Xr@{}}%s & %s\end{tabularx}\par" % (run(b["l"]), run(b["r"])))
        else:
            out.append(r"\noindent %s\par" % run(b["l"]))
    if listing:
        out.append(r"\end{itemize}")
    return "\n".join(out)


ARTICLE = r"""\documentclass[%(size)s,%(paper)s]{article}
\usepackage[margin=%(margin)s]{geometry}\usepackage{fontspec,tabularx,enumitem,xcolor,paracol,multicol}
%(font)s
\pagestyle{%(pages)s}\setlength{\parindent}{0pt}\setlist{leftmargin=1.3em,nosep,topsep=1pt,label={%(mark)s}}
\newcommand{\NAME}[1]{%(name)s}\newcommand{\SEC}[1]{\par\medskip\noindent %(sec)s\par\nopagebreak\smallskip}
\definecolor{ink}{HTML}{%(ink)s}\definecolor{tint}{HTML}{%(tint)s}
\begin{document}\raggedbottom
"""


def article(v, f, spec):
    top = ARTICLE % dict(dict(size="10pt", paper="letterpaper", margin="0.8in", font="", pages="empty", mark=r"\textbullet", name=r"{\Huge\bfseries #1}",
                              sec=r"{\large\bfseries #1}\par\nopagebreak\vspace{2pt}\hrule\vspace{1pt}", ink="1F3A5F", tint="E8EDF2"), **{k: x for k, x in spec.items() if isinstance(x, str)})
    head = r"{\raggedright " + body(f["head"], spec) + "}"
    if spec.get("centre"):
        head = r"\begin{center}" + head + r"\end{center}"
    if spec.get("cols"):
        head += r"\bigskip"
        w, right = spec["cols_at"], spec.get("right")
        parts = [body(f["side"], spec), body(f["main"], spec)]
        if spec.get("tinted"):
            top += r"\backgroundcolor{c[%d](8pt,0pt)(8pt,2in)}{tint}" % (1 if right else 0)
        inner = r"\columnratio{%s}\setlength{\columnsep}{24pt}\begin{paracol}{2}\raggedright %s\switchcolumn %s\end{paracol}" % (1 - w if right else w, *(parts[::-1] if right else parts))
    elif spec.get("newspaper"):
        inner = r"\begin{multicols}{2}\raggedright " + body(f["main"], spec) + r"\end{multicols}"
    else:
        inner = body(f["main"], spec)
    return top + head + inner + r"\end{document}"


def moderncv(v, f, spec):
    """The moderncv class, given what the career says and not our page blocks."""
    first, _, last = v["name"].rpartition(" ")
    c = [r"\documentclass[11pt,%s,sans]{moderncv}\moderncvstyle{%s}\moderncvcolor{%s}\usepackage[scale=0.78]{geometry}" % (spec.get("paper", "a4paper"), spec["style"], spec["colour"]),
         r"\name{%s}{%s}" % (esc(first), esc(last))]
    for key, form in (("headline", r"\title{%s}"), ("location", r"\address{%s}{}{}"), ("phone", r"\phone[mobile]{%s}"), ("email", r"\email{%s}")):
        if v[key]:
            c.append(form % esc(v[key]))
    if v["links"]:
        c.append(r"\extrainfo{%s}" % r" \textbar{} ".join(map(esc, v["links"])))
    c.append(r"\begin{document}\makecvtitle")

    def entries(es):
        for e in es:
            text = r"\begin{itemize}%s\end{itemize}" % "".join(r"\item {}" + esc(x) for x in e["bullets"]) if e["bullets"] else ""
            c.append(r"\cventry{%s}{%s}{%s}{%s}{}{%s}" % (*(esc(x) for x in (v["dates"].span(e["start"], e["end"])[0], e["title"], e["org"], e["location"])), text))
    for key, title, x in v["sections"]:
        c.append(r"\section{%s}" % esc(title))
        if key == "summary":
            c.append(r"\cvitem{}{%s}" % esc(x))
        elif key == "skills":
            c += [r"\cvitem{%s}{%s}" % (esc(k), ", ".join(map(esc, items))) for k, items in x]
        elif key == "interests":
            c.append(r"\cvitem{}{%s}" % ", ".join(map(esc, x)))
        elif key == "awards":
            c += [r"\cvlistitem{%s}" % esc(a) for a in x]
        elif key == "extra":
            c += [r"\cvlistitem{%s}" % esc(a) for a in x["lines"]]
            entries(x["entries"])
        else:
            entries(x)
    return "\n".join(c) + r"\end{document}"


def make(v, f, spec, target):
    tool = os.environ.get("TECTONIC") or shutil.which("tectonic")
    source = (moderncv if spec.get("style") else article)(v, f, spec)
    folder = Path(tempfile.mkdtemp())
    (folder / "resume.tex").write_text(source)
    r = subprocess.run([tool, "-X", "compile", "--untrusted", "resume.tex"], cwd=folder, capture_output=True, text=True)
    if r.returncode:
        raise RuntimeError(r.stderr[-900:])
    shutil.move(folder / "resume.pdf", target)
    shutil.rmtree(folder)


LATEX = {
    "l-article": dict(entry="title-org", centre=True),
    "l-termes": dict(entry="inline", font=r"\setmainfont{texgyretermes-regular.otf}[BoldFont=texgyretermes-bold.otf,ItalicFont=texgyretermes-italic.otf]", mark="--", pages="plain", paper="a4paper", margin="2.2cm"),
    "l-margin": dict(entry="margin", font=r"\setmainfont{texgyrepagella-regular.otf}[BoldFont=texgyrepagella-bold.otf,ItalicFont=texgyrepagella-italic.otf]", sec=r"{\color{ink}\large\bfseries #1}", contact="labels", contact_lines=True, size="11pt"),
    "l-paragraphs": dict(entry="dash", paragraphs=True, sec=r"\textbf{\textit{#1}}", size="12pt", margin="1.1in", odd=True),
    "l-moderncv-classic": dict(entry="margin", style="classic", colour="blue"),
    "l-moderncv-banking": dict(entry="inline", style="banking", colour="red", paper="letterpaper"),
    "l-moderncv-casual": dict(entry="margin", style="casual", colour="green"),
}
LATEXTWO = {
    "l-right-tint": dict(entry="at", cols_at=.31, cols=True, right=True, tinted=True, margin="0.65in", sec=r"{\color{ink}\large\bfseries #1}", font=r"\setmainfont{texgyreheros-regular.otf}[BoldFont=texgyreheros-bold.otf,ItalicFont=texgyreheros-italic.otf]"),
    "l-left-tint": dict(entry="stack", cols_at=.34, cols=True, tinted=True, margin="0.65in", tint="F3E9DC", ink="7A3B12", contact_in="side", contact_lines=True, sec=r"{\color{ink}\bfseries\MakeUppercase{#1}}", side=("skills", "interests", "education", "extra")),
    "l-newspaper": dict(entry="stack", newspaper=True, margin="0.7in", centre=True, size="10pt"),
}
