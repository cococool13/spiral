"""Layouts drawn as HTML and printed by headless Chromium."""
from html import escape

from flow import ICONS

SVG = dict(email='<path d="M1 3h14v10H1z M1 3l7 6 7-6"/>', phone='<path d="M3 1h3l1 4-2 1c1 2 3 4 5 5l1-2 4 1v3c-6 2-14-6-12-12z"/>',
           location='<path d="M8 15C4 10 3 8 3 6a5 5 0 0110 0c0 2-1 4-5 9z"/><circle cx="8" cy="6" r="2"/>', link='<circle cx="8" cy="8" r="7"/><path d="M1 8h14M8 1c4 4 4 10 0 14M8 1c-4 4-4 10 0 14"/>')


def run(rs):
    tag = dict(b="b", i="em", s="small")
    return "".join(f"<{tag[s]}>{escape(t)}</{tag[s]}>" if s else escape(t) for t, s in rs)


def contact(b, spec):
    kind = spec.get("contact", "bar")
    out = []
    for k, x in b["items"]:
        t = escape(x)
        if kind == "icons":
            t = f'<span class=ci><svg class=ic viewBox="0 0 16 16">{SVG[k]}</svg><span>{t}</span></span>'
        elif kind == "glyphs":
            t = f"<span class=ci>{ICONS[k]} {t}</span>"
        elif kind == "labels":
            t = f"<span class=ci><b>{b['labels'][['email', 'phone', 'location', 'link'].index(k)]}:</b> {t}</span>"
        else:
            t = f"<span class=ci>{t}</span>"
        out.append(t)
    sep = spec.get("sep", " | ") if kind in ("bar", "glyphs") and not spec.get("contact_lines") else " "
    return f'<div class="contact{" lines" if spec.get("contact_lines") else ""}">{escape(sep).join(out)}</div>'


def skills(b, spec):
    kind, items = spec.get("skills", "comma"), [escape(x) for x in b["items"]]
    label = escape(b["label"])
    if kind == "tags":
        return (f"<h3>{label}</h3>" if label else "") + "<div class=tags>" + " ".join(f"<span>{x}</span>" for x in items) + "</div>"
    if kind in ("list", "grid"):
        return (f"<h3>{label}</h3>" if label else "") + f"<ul class={kind}>" + "".join(f"<li>{x}</li>" for x in items) + "</ul>"
    if kind == "bars":
        return (f"<h3>{label}</h3>" if label else "") + "".join(f"<div class=bar>{x}<i><u style='width:{55 + len(x) * 7 % 45}%'></u></i></div>" for x in items)
    if kind == "table":
        return f"<div class=kv><b>{label}</b><span>{', '.join(items)}</span></div>"
    joiner = {"comma": ", ", "dots": " • ", "pipes": " | ", "semi": "; "}[kind]
    return f"<p class=sk>{f'<b>{label}:</b> ' if label else ''}{joiner.join(items)}</p>"


def body(bs, spec):
    out, listing = [], False
    mark = spec.get("mark", "•")
    for b in bs:
        if listing and b["t"] != "b":
            out.append("</ul>")
            listing = False
        t = b["t"]
        if t == "b":
            if not listing:
                out.append("<ul class=bl>")
                listing = True
            out.append(f"<li>{'<span class=mk>' + mark + ' </span>' if spec.get('typed_marks') else ''}{escape(b['text'])}</li>")
        elif t == "p":
            out.append(f"<p>{escape(b['text'])}</p>")
        elif t == "h":
            out.append(f"<h2><span>{escape(b['text'])}</span></h2>")
        elif t == "name":
            out.append(f"<h1>{escape(b['text'])}</h1>")
        elif t == "headline":
            out.append(f"<div class=headline>{escape(b['text'])}</div>")
        elif t == "contact":
            out.append(contact(b, spec))
        elif t == "skills":
            out.append(skills(b, spec))
        elif t == "gap":
            out.append("<div class=gap></div>")
        elif t == "row":
            m = f"<div class=m>{escape(b['m'])}</div>" if spec["entry"] == "margin" else ""
            r = f"<div class=r>{run(b['r'])}</div>" if b["r"] else ""
            out.append(f"<div class='row{' first' if b['m'] else ''}'>{m}<div class=l>{run(b['l'])}</div>{r}</div>")
    if listing:
        out.append("</ul>")
    return "\n".join(out)


BASE = """@page{size:%(paper)s;margin:%(margin)s}*{box-sizing:border-box}html{-webkit-print-color-adjust:exact}
body{margin:0;font:%(size)s/%(lead)s %(font)s;color:#1b1b1b;font-variant-ligatures:%(liga)s;hyphens:manual}
h1{font-size:2.2em;margin:0;line-height:1.15}h2{font-size:1.15em;margin:1.1em 0 .35em;break-after:avoid}h3{font-size:1em;margin:.5em 0 .1em}
p{margin:.2em 0}.row{display:flex;justify-content:space-between;gap:1em;break-inside:avoid}.r{text-align:right;flex:none;max-width:45%%}.m{flex:0 0 9.5em}
.gap{height:.5em}ul{margin:.15em 0;padding-left:1.3em}li{margin:.08em 0}.contact.lines .ci{display:block;overflow-wrap:anywhere}.ci{white-space:%(wrap)s}
.ic{width:.95em;height:.95em;fill:none;stroke:currentColor;stroke-width:1.4;vertical-align:-.12em;margin-right:.35em}.ci+.ci .ic{margin-left:.6em}.lines .ic{margin-left:0!important}
.tags span{display:inline-block;border:1px solid #999;border-radius:9px;padding:0 .6em;margin:.12em .1em}.list{list-style:none;padding:0}.grid{columns:3;list-style:square}
.bar{margin:.25em 0}.bar i{display:block;height:4px;background:#ddd}.bar u{display:block;height:4px;background:#567}.kv{display:flex}.kv b{flex:0 0 8em}
.mk{float:left;margin-left:-1.1em}"""


def page(f, spec):
    css = BASE % dict(paper=spec.get("paper", "Letter"), margin=spec.get("margin", ".7in"), size=spec.get("size", "10.5pt"), lead=spec.get("lead", 1.35),
                      font=spec.get("font", "Helvetica, Arial, sans-serif"), liga=spec.get("liga", "normal"), wrap="normal" if spec.get("cols") else "nowrap")
    if spec.get("typed_marks"):
        css += ".bl{list-style:none}"
    if spec["entry"] == "margin":
        css += ".bl{margin-left:10.5em}.l{flex:1}"
    css += spec.get("css", "")
    head, side, main = (body(f[k], spec) for k in ("head", "side", "main"))
    shape = spec.get("shape", "single")
    before = f"<div class=doc>{escape(spec['title'])}</div>" if spec.get("title") else ""
    if shape == "single":
        inner = f"{before}<header>{head}</header><main>{main}</main>"
    elif shape == "grid":  # the sidebar comes first in the file, whichever side it is on
        inner = f"{before}<header>{head}</header><div class=grid2><aside>{side}</aside><main>{main}</main></div>"
    elif shape == "main-first":
        inner = f"{before}<header>{head}</header><div class=grid2><main>{main}</main><aside>{side}</aside></div>"
    elif shape == "head-in-side":
        inner = f"<div class=grid2><aside><header>{head}</header>{side}</aside><main>{main}</main></div>"
    elif shape == "head-in-main":
        inner = f"<div class=grid2><aside>{side}</aside><main><header>{head}</header>{main}</main></div>"
    elif shape == "table":
        inner = f"<header>{head}</header><table class=t><tr><td class=side>{side}</td><td class=main>{main}</td></tr></table>"
    elif shape == "newspaper":
        inner = f"{before}<header>{head}</header><div class=news>{side}{main}</div>"
    return f"<!doctype html><html lang={spec.get('lang', 'en')}><meta charset=utf-8><title>{escape(spec.get('doc_title', 'Resume'))}</title><style>{css}</style><body>{inner}</body></html>"


def running(v, spec):
    """The name and page number some people print at the foot of every page."""
    if not spec.get("running"):
        return {}
    text = escape(spec["running"].format(name=v["name"])).replace("#", "<span class=pageNumber></span>").replace("~", "<span class=totalPages></span>")
    return dict(display_header_footer=True, header_template="<span></span>", footer_template=f"<div style='font:8px Helvetica;width:100%;text-align:center'>{text}</div>")


def two(width, gap="1.6em", order="aside", more=""):
    cols = f"{width} 1fr" if order == "aside" else f"1fr {width}"
    place = "" if order == "aside" else ".grid2>aside{order:2}"
    return f".grid2{{display:grid;grid-template-columns:{cols};gap:{gap}}}{place}aside{{overflow-wrap:anywhere}}{more}"


SERIF, SANS = "Georgia, serif", "'Helvetica Neue', Helvetica, sans-serif"
SINGLE = {
    "h-plain": dict(entry="title-org"),
    "h-letterspaced": dict(entry="inline", font="'Avenir Next'", css="h2{letter-spacing:.42em;text-transform:uppercase;font-weight:500;font-size:.95em}h1{letter-spacing:.2em;text-transform:uppercase;font-weight:400}"),
    "h-margin-dates": dict(entry="margin", contact="icons", font="'Gill Sans'", size="11.5pt", css="h2{color:#0a6;border-top:2px solid #0a6;padding-top:.3em}"),
    "h-baskerville": dict(entry="dash", font="Baskerville", size="11.5pt", contact="labels", contact_lines=True, paper="A4", margin="22mm", liga="common-ligatures"),
    "h-band": dict(entry="stack", contact="icons", margin="0", skills="tags", font="Avenir", css="header{background:#23395b;color:#fff;padding:.5in .7in}main{padding:.1in .7in .5in}h2{color:#23395b}@page{margin:.4in 0}@page:first{margin-top:0}"),
    "h-caps": dict(entry="pipe", sep=" / ", font="Arial", css="*{text-transform:uppercase}", size="9.5pt"),
    "h-odd-headings": dict(entry="at", odd=True, font="Optima", size="11.5pt", skills="dots", css="h2{font-style:italic;font-weight:400;font-size:1.4em;color:#a33}"),
    "h-no-headings": dict(entry="title-org", no_headings=True, font="Palatino", size="11pt"),
    "h-paragraphs": dict(entry="org-title", paragraphs=True, font="Hoefler Text", size="11.5pt", liga="common-ligatures"),
    "h-typewriter": dict(entry="inline", font="'American Typewriter'", title="CURRICULUM VITAE", contact="labels", css=".doc{text-align:center;letter-spacing:.2em}"),
    "h-side-headings": dict(entry="title-org", font=SANS, css="main{display:block;padding-left:1.7in}h2{height:0;margin:1em 0 0 -1.7in;width:1.55in;font-size:1em;text-align:right;font-weight:600;color:#666}h2+.gap{height:0}h2+*{margin-top:0}"),
    "h-at-words": dict(entry="at", at_words=True, font="Trebuchet MS", contact_lines=True),
    "h-boxed": dict(entry="title-org", skills="grid", font="Rockwell", css="h2{background:#eee;padding:.2em .5em}header{border:2px solid #222;padding:.8em;text-align:center}", sep=" · "),
    "h-tiny": dict(entry="inline", size="7.6pt", margin=".4in", font="Arial", lead=1.2, skills="pipes"),
    "h-huge": dict(entry="stack", size="14pt", margin="1in", font="Times", lead=1.5),
}
DARK = "aside{background:#26323f;color:#eef;padding:.5in .3in}main{padding:.5in .45in}.tags span{border-color:#89a}.bar i{background:#456}.bar u{background:#9cf}"
FULL = "html,body,.grid2{height:100%}@page{margin:0}"
DOUBLE = {
    "h2-left-dark": dict(shape="head-in-side", contact="icons", contact_lines=True, contact_in="side", entry="title-org", skills="list", margin="0", side=("skills", "interests", "extra", "awards"),
                         css=two("2.5in", "0") + DARK + ".grid2{min-height:11in}"),
    "h2-right-light": dict(shape="main-first", entry="title-org", skills="tags", css=two("2.1in", order="main") + "aside{border-left:1px solid #bbb;padding-left:1.2em}"),
    "h2-side-first-right": dict(shape="grid", entry="stack", font="'Avenir Next'", size="10pt", skills="list", css=two("2.2in", order="main") + "h2{color:#7a3}"),
    "h2-half": dict(shape="grid", entry="stack", font=SERIF, side=("education", "skills", "projects", "awards", "leadership", "interests", "extra"), css=two("1fr") + "header{text-align:center;border-bottom:3px double #333;padding-bottom:.5em}"),
    "h2-table": dict(shape="table", entry="at", font="Arial", contact_in="side", contact_lines=True, css=".t{border-collapse:collapse;width:100%}td{vertical-align:top}.side{width:30%;padding-right:1.2em;overflow-wrap:anywhere}.main{border-left:1px solid #444;padding-left:1.2em}"),
    "h2-newspaper": dict(shape="newspaper", entry="stack", font="'Times New Roman'", size="10.5pt", css=".news{columns:2;column-gap:2em;column-rule:1px solid #aaa}header{text-align:center}"),
    "h2-icons-right": dict(shape="main-first", entry="datefirst", contact="icons", contact_in="side", contact_lines=True, contact_heading="", skills="list", font="Optima", size="11pt", css=two("2.2in", order="main") + "h1{color:#b03a2e}h2{color:#b03a2e;border-bottom:1px solid}"),
    "h2-narrow-left": dict(shape="grid", entry="inline", font="'Avenir Next Condensed'", size="11pt", skills="list", paper="A4", side=("skills", "interests"), css=two("1.35in", "1em") + "aside{text-align:right;border-right:1px solid #999;padding-right:1em}"),
    "h2-caps-letterspaced": dict(shape="grid", entry="title-org", skills="list", font="Futura", size="9.5pt", contact_in="side", contact_lines=True, css=two("2.2in") + "h2{letter-spacing:.35em;text-transform:uppercase;font-size:.9em}h1{text-transform:uppercase;letter-spacing:.3em;font-weight:400}header{margin-bottom:1em}"),
    "h2-colour-right": dict(shape="main-first", margin="0", entry="stack", contact="glyphs", contact_in="side", contact_lines=True, skills="tags", side=("skills", "education", "interests"), css=two("2.6in", "0", "main") + "aside{background:#f3e3d3;padding:.4in .3in}main{padding:.2in .4in}header{padding:.45in .4in 0}.grid2{min-height:9.4in}"),
    "h2-foot-side": dict(shape="grid", entry="pipe", font="Charter", contact_in="side", contact="labels", contact_lines=True, skills="table", side=("skills", "awards", "extra"), css=two("2.4in") + ".kv{display:block}.kv b{display:block}"),
}
