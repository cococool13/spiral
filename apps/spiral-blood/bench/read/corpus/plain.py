"""Layouts typed as plain text, Markdown, and columns made with spaces."""
import textwrap


def lines(bs, spec, width, centre=False):
    out, md = [], spec.get("md")
    wrap = spec.get("wrap")
    mark = spec.get("mark", "- ")

    def put(text, first="", rest=""):
        if not wrap and not spec.get("columns"):
            out.append(first + text)
        else:
            out.extend(textwrap.wrap(text, width, initial_indent=first, subsequent_indent=rest, break_long_words=False, break_on_hyphens=False) or [""])
    for b in bs:
        t = b["t"]
        if t == "name":
            x = f"# {b['text']}" if md else b["text"].upper() if spec.get("caps") else b["text"]
            out.append(x.center(width).rstrip() if centre else x)
        elif t == "headline":
            out.append(b["text"].center(width).rstrip() if centre else f"*{b['text']}*" if md else b["text"])
        elif t == "contact":
            names = b["labels"]
            xs = [f"{names[['email', 'phone', 'location', 'link'].index(k)]}: {x}" if spec.get("contact") == "labels" else x for k, x in b["items"]]
            if spec.get("contact_lines") or spec.get("contact_in") == "side":
                out += xs
            else:
                out.append(spec.get("sep", " | ").join(xs).center(width).rstrip() if centre else spec.get("sep", " | ").join(xs))
        elif t == "h":
            x = b["text"].upper() if spec.get("upper") else b["text"]
            if spec.get("spread"):
                x = " ".join(x.upper())
            out.append("")
            out.append(f"## {x}" if md else f"[ {x} ]" if spec.get("brackets") else x + (":" if spec.get("colon") else ""))
            if spec.get("under"):
                out.append(spec["under"] * (len(x) if spec.get("under_short") else width))
        elif t == "row":
            bold = lambda rs: "".join(f"**{x}**" if md and s == "b" else f"*{x}*" if md and s == "i" else x for x, s in rs).replace("\t", " " * 18 if not b["l"][0][0].strip() else "   ")
            left, right = bold(b["l"]), bold(b["r"])
            if spec["entry"] == "margin":
                left = f"{b['m']:<21}" + left
            if not right:
                out.append(left)
            elif spec.get("right"):
                out.append(left + " " * max(3, width - len(left) - len(right)) + right)
            else:
                out += [left + (" (" + right + ")" if spec.get("parens") else ("  \n" if md else "\n") + right)]
        elif t == "b":
            pad = " " * spec.get("indent", 0)
            put(b["text"], pad + mark, pad + " " * len(mark))
        elif t == "p":
            put(b["text"])
        elif t == "skills":
            if spec.get("skills") == "list":
                if b["label"]:
                    out.append(b["label"])
                out += [mark + x for x in b["items"]]
            else:
                put((f"**{b['label']}:** " if md else f"{b['label']}: ") * bool(b["label"]) + spec.get("comma", ", ").join(b["items"]))
        elif t == "gap":
            if out and out[-1]:
                out.append("")
    return out


def write(f, spec):
    width = spec.get("width", 78)
    centre = spec.get("centre")
    top = [spec["title"], ""] if spec.get("title") else []
    top += lines(f["head"], spec, width, centre)
    if not spec.get("columns"):
        return "\n".join(top + lines(f["main"], spec, width)).strip() + "\n"
    a = spec["columns"]
    left = "\n".join(lines(f["side"], spec, a)).strip("\n").split("\n")
    right = "\n".join(lines(f["main"], spec, width - a - 4)).strip("\n").split("\n")
    n = max(len(left), len(right))
    left, right = left + [""] * (n - len(left)), right + [""] * (n - len(right))
    if spec.get("swap"):
        w = max(map(len, right)) + 4
        rows = [f"{r:<{w}}{l}" for l, r in zip(left, right)]
    else:
        w = max(max(map(len, left)), a) + 4
        rows = [f"{l:<{w}}{r}" for l, r in zip(left, right)]
    return "\n".join(top + [""] + [r.rstrip() for r in rows]).strip() + "\n"


TEXT = {
    "t-ruled": dict(entry="inline", under="=", right=True, wrap=True, width=80),
    "t-markdown": dict(entry="title-org", md=True, ext="md", sep=" · "),
    "t-wrapped": dict(entry="dash", wrap=True, width=68, mark="* ", indent=2, under="-", under_short=True),
    "t-no-marks": dict(entry="stack", mark="", colon=True, contact="labels", contact_lines=True),
    "t-centred": dict(entry="org-title", centre=True, caps=True, right=True, spread=True, width=76, wrap=True, mark="• "),
    "t-paste": dict(entry="pipe", paragraphs=True, contact_lines=True, sep="\n"),
    "t-odd": dict(entry="at", odd=True, brackets=True, mark="+ ", contact="labels", contact_lines=True, at_words=True),
    "t-columns": dict(cols=True, entry="stack", columns=30, width=100, contact_in="side", upper=True, skills="list", side=("skills", "interests")),
}
