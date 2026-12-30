"""Layouts set in Typst."""
import json

import typst


def q(text):
    return json.dumps(text, ensure_ascii=False)


def run(rs):
    form = {"b": "strong(%s)", "i": "emph(%s)", "s": "text(size: 0.88em, %s)", "": "text(%s)"}
    return " + ".join(form[s] % q(t) for t, s in rs) or "[]"


def body(bs, spec):
    """Typst code, one call for each block. Bullets that follow each other share a list."""
    out, items = [], []

    def close():
        if items:
            out.append(f"list(marker: text({q(spec.get('mark', '•'))}), {', '.join(items)})")
            items.clear()
    for b in bs:
        t = b["t"]
        if t == "b":
            items.append(f"text({q(b['text'])})")
            continue
        close()
        if t in ("name", "headline"):
            out.append(f"{t}line({q(b['text'])})")
        elif t == "contact":
            xs = []
            for k, x in b["items"]:
                label = b["labels"][["email", "phone", "location", "link"].index(k)]
                xs.append(f"strong({q(label + ' ')}) + text({q(x)})" if spec.get("contact") == "labels" else f"text({q(x)})" if spec.get("contact_lines") else f"box(text({q(x)}))")
            out.append(f"block(({', '.join(xs)},).join({'linebreak()' if spec.get('contact_lines') else q(spec.get('sep', '  |  '))}))")
        elif t == "h":
            out.append(f"section({q(b['text'])})")
        elif t == "p":
            out.append(f"par(text({q(b['text'])}))")
        elif t == "skills":
            if spec.get("skills") == "tags":
                out.append((f"strong({q(b['label'])}) + linebreak() + " if b["label"] else "") + "(" + "".join(f"box(fill: luma(228), inset: (x: 4pt, y: 1.5pt), radius: 3pt, text({q(x)}))," for x in b["items"]) + ").join(h(4pt))")
            else:
                out.append("block(" + (f"strong({q(b['label'] + ': ')}) + " if b["label"] else "") + f"text({q(', '.join(b['items']))}))")
        elif t == "gap":
            out.append("v(3pt)")
        elif spec["entry"] == "margin":
            out.append(f"grid(columns: (3.6cm, 1fr), text({q(b['m'])}), {run(b['l'])})")
        elif b["r"]:
            out.append(f"grid(columns: (1fr, auto), column-gutter: 1em, {run(b['l'])}, align(right, {run(b['r'])}))")
        else:
            out.append(f"block({run(b['l'])})")
    close()
    return "{\n" + "\n".join(out) + "\n}"


def make(v, f, spec, target):
    font = spec.get("font", "Libertinus Serif")
    src = [f"#set page(paper: {q(spec.get('paper', 'us-letter'))}, margin: {spec.get('margin', '1.8cm')}{', numbering: ' + q('1 / 1') if spec.get('numbered') else ''})",
           f"#set text(font: {q(font)}, size: {spec.get('size', '10pt')}, lang: {q(v['lang'])}, ligatures: {str(spec.get('liga', True)).lower()}, hyphenate: {str(spec.get('hyphens', False)).lower()})",
           f"#set par(leading: 0.55em, spacing: 0.65em, justify: {str(spec.get('justify', False)).lower()})\n#set block(spacing: 0.6em)\n#set list(spacing: 0.5em)",
           "#let nameline(x) = " + spec.get("name", "block(text(size: 2.2em, weight: 700, x))"), "#let headlineline(x) = block(text(size: 1.1em, x))",
           "#let section(x) = " + spec.get("section", "block(above: 1.1em, below: 0.6em, width: 100%, inset: (bottom: 3pt), stroke: (bottom: 0.5pt), text(size: 1.2em, weight: 700, x))")]
    head = body(f["head"], spec)
    if spec.get("centre"):
        head = f"align(center, {head})"
    if spec.get("cols"):
        side, main = body(f["side"], spec), body(f["main"], spec)
        fill = f"block(fill: {spec['tint']}, inset: 10pt, width: 100%, {side})" if spec.get("tint") else side
        cells = (main, fill) if spec.get("right") else (fill, main)
        inner = f"grid(columns: ({'1fr, ' + spec['side_width'] if spec.get('right') else spec['side_width'] + ', 1fr'}), column-gutter: 16pt, {cells[0]}, {cells[1]})"
    elif spec.get("newspaper"):
        inner = f"columns(2, gutter: 14pt, {body(f['main'], spec)})"
    else:
        inner = body(f["main"], spec)
    src += ["#" + head, "#" + inner]
    typst.compile("\n".join(src).encode(), output=str(target))


TYPST = {
    "y-inline": dict(entry="inline", font="New Computer Modern", section="block(above: 1.2em, smallcaps(text(size: 1.2em, x)))", mark="–", numbered=True, paper="a4"),
    "y-margin": dict(entry="margin", font="Helvetica Neue", size="9.5pt", section="block(above: 1.4em, text(fill: rgb(\"#b3261e\"), weight: 700, upper(x)))", contact="labels", contact_lines=True),
    "y-pipe": dict(entry="pipe", font="Charter", section="block(width: 100%, fill: luma(225), inset: 4pt, strong(x))", mark="▪", name="block(text(size: 1.8em, tracking: 3pt, upper(x)))"),
    "y-datefirst": dict(entry="datefirst", font="Iowan Old Style", odd=True, section="block(above: 1.3em, emph(text(size: 1.3em, x)))", skills="tags"),
}
TYPSTTWO = {
    "y-sidebar": dict(entry="title-org", cols=True, side_width="5.4cm", tint="rgb(\"#e6eef0\")", contact_in="side", contact_lines=True, font="Helvetica Neue", size="9.5pt", skills="tags"),
    "y-right": dict(entry="org-title", cols=True, side_width="32%", right=True, font="Charter", side=("skills", "awards", "interests", "extra")),
}
