"""A resume as the blocks a page is made of, so every producer draws the same words its own way.

Blocks: name, headline, contact(items), h(text), row(l, r, m), b(text), p(text), skills(label, items).
A row's sides are runs of (text, style); m is text for the date margin."""

ICONS = dict(email="✉", phone="☎", location="⌂", link="↗")
LABELS = {"en": ("Email", "Phone", "Address", "Web"), "de": ("E-Mail", "Telefon", "Adresse", "Web"), "fr": ("Courriel", "Tél.", "Adresse", "Web"),
          "es": ("Correo", "Teléfono", "Dirección", "Web"), "pt": ("E-mail", "Telefone", "Endereço", "Web"), "it": ("E-mail", "Telefono", "Indirizzo", "Web"),
          "nl": ("E-mail", "Telefoon", "Adres", "Web"), "sv": ("E-post", "Telefon", "Adress", "Web"), "pl": ("E-mail", "Telefon", "Adres", "Web")}


def contact_items(v):
    out = [("location", v["location"]), ("phone", v["phone"]), ("email", v["email"])] + [("link", x) for x in v["links"]]
    return [(k, x) for k, x in out if x]


def runs(*parts):
    """Runs with a joiner between the ones that are not empty: (text, style), joiner, (text, style)..."""
    out, joiner = [], ""
    for p in parts:
        if isinstance(p, str):
            joiner = joiner or p
        elif p[0]:
            if out and joiner:
                out.append((joiner, ""))
            out.append(p)
            joiner = ""
    return out


STYLES = {}  # entry styles a set brings in its layouts.py: name -> (entry, its dates, section, its place among the jobs at one employer, those jobs, view) -> rows


def row(l, r=(), m=""):
    return dict(t="row", l=list(l), r=list(r), m=m)


def entry(e, v, style, key, peers):
    school, leads = key == "education", key in ("education", "projects")  # a school or a project is named before the rest
    dates = v["dates"].span(e["start"], e["end"])[0]
    title, org, loc = e["title"], e["org"], e["location"]
    if style in STYLES:
        rows = STYLES[style](e, dates, key, peers.index(e), peers, v)
    elif style == "title-org":
        rows = [row([(title, "b")], runs((dates, ""))), row(runs((org, "i")), runs((loc, "i")))]
    elif style == "org-title":
        if leads or not org:
            title, org = org, title
        rows = [] if peers.index(e) else [row(runs((org, "b")), runs((loc, "")))]
        rows.append(row(runs((title, "i")), runs((dates, "i"))))
    elif style == "inline":
        rows = [row(runs((title, "b"), ", ", (org, ""), ", ", (loc, "")), runs((dates, "")))]
    elif style == "dash":
        rows = [row(runs((title if leads else org or title, "b"), " — ", (org if leads else title if org else "", ""), " — ", (loc, "")) + ([(f" ({dates})", "")] if dates else []))]
    elif style == "margin":
        rows = [row([(title, "b")], m=dates), row(runs((org, ""), ", ", (loc, "")))]
    elif style == "stack":
        rows = [row([(title, "b")]), row(runs((org, ""))), row(runs((dates, "i"), " | ", (loc, "i")))]
    elif style == "at":
        first = runs((org, "b"), ", ", (title, "")) if school else runs((title, "b"), " at " if v["lang"] == "en" else ", ", (org, "b"))
        rows = [row(first), row(runs((dates, "s"), " · ", (loc, "s")))]
    elif style == "pipe":
        rows = [row(runs((title, "b"), " | ", (org, ""), " | ", (loc, ""), " | ", (dates, "")))]
    elif style == "datefirst":
        rows = [row(runs((dates, "s"))), row(runs((title, "b"), " · ", (org, ""), " · ", (loc, "")))]
    elif style == "tabbed":
        rows = [row([(dates, ""), ("\t", ""), (title, "b")] if dates else [("\t", ""), (title, "b")]), row([("\t", "")] + runs((org, ""), ", ", (loc, "")))]
    else:
        raise ValueError(style)
    return [r for r in rows if r["l"] or r["r"] or r["m"]]


def peers_of(entries, key):
    """For each entry, the run of neighbours at the same employer. Schools and projects stand alone."""
    out = []
    for e in entries:
        joins = out and key not in ("education", "projects") and e["org"] and (e["org"], e["location"]) == (out[-1][0]["org"], out[-1][0]["location"])
        if joins:
            out[-1].append(e)
        out.append(out[-1] if joins else [e])
    return out


def skill_blocks(groups, form):
    """Skills as a list of their own, or as the lines and bullets people type instead."""
    for label, items in groups:
        if not form or (form != "each" and not label):
            yield dict(t="skills", label=label, items=items)
        elif form == "each":
            yield from [dict(t="p", text=label)] * bool(label) + [dict(t="b", text=x) for x in items]
        else:
            text = {"dash": "{} – {}", "bullet": "{}: {}", "paren": "{} ({})"}[form].format(label, ", ".join(items))
            yield dict(t="b" if form == "bullet" else "p", text=text)


def blocks(v, sections, spec, side=False):
    out = []
    style = spec["entry"]
    if side and (style in STYLES or style in ("title-org", "margin", "tabbed", "inline", "org-title")):
        style = spec.get("side_entry", "stack")
    for key, title, body in sections:
        if not v["no_headings"] and not (key == "summary" and spec.get("bare_summary")):
            out.append(dict(t="h", text=title, key=key))
        if key == "summary":
            out.append(dict(t="p", text=body))
        elif key == "skills":
            out += skill_blocks(body, spec.get("skill_lines"))
        elif key == "awards":
            out += [dict(t="b", text=x) for x in body]
        elif key == "interests":
            out.append(dict(t="p", text=spec.get("comma", ", ").join(body)))
        else:
            if key == "extra":
                out += [dict(t="b" if len(body["lines"]) > 1 else "p", text=x) for x in body["lines"]]
            entries = body["entries"] if key == "extra" else body
            for e, peers in zip(entries, peers_of(entries, key)):
                out.append(dict(t="gap"))
                out += entry(e, v, style, key, peers)
                out += [dict(t="p" if spec.get("paragraphs") else "b", text=x) for x in e["bullets"]]
    return out


SIDE = ("skills", "interests", "awards", "education")


def flow(v, spec):
    """The head of the page, its side column and its main column."""
    head = [dict(t="name", text=v["name"])]
    if v["headline"]:
        head.append(dict(t="headline", text=v["headline"]))
    items = contact_items(v)
    contact = [dict(t="contact", items=xs, labels=LABELS[v["lang"]]) for xs in ([x for kind in line for x in items if x[0] == kind] for line in spec.get("contact_rows", [("location", "phone", "email", "link")])) if xs]
    side, main = [], v["sections"]
    if spec.get("cols"):
        take = spec.get("side", SIDE)
        in_side = lambda s: s[0] in take or (s[0] == "extra" and not s[2]["entries"] and "extra" in take and max(map(len, s[2]["lines"])) < 60)
        side = blocks(v, [s for s in main if in_side(s)], spec, side=True)
        main = [s for s in main if not in_side(s)]
    if spec.get("contact_in") == "side":
        heading = spec.get("contact_heading", "Contact")
        heading = heading.get(v["lang"], "Contact") if isinstance(heading, dict) else heading
        side = ([dict(t="h", text=heading, key="contact")] if heading else []) + contact + side
    elif spec.get("contact_in") == "foot":
        return dict(head=head, side=side, main=blocks(v, main, spec) + [dict(t="gap")] + contact)
    else:
        head += contact
    return dict(head=head, side=side, main=blocks(v, main, spec))


def words(f):
    """Everything a flow prints, but for bullets, icons and labels."""
    out = []
    for part in ("head", "side", "main"):
        for b in f[part]:
            if b["t"] == "contact":
                out += [x for _, x in b["items"]]
            elif b["t"] == "row":
                out += [b["m"]] + [x for x, _ in b["l"] + b["r"]]
            elif b["t"] == "skills":
                out += [b["label"]] + b["items"]
            elif b["t"] != "gap":
                out.append(b["text"])
    return " ".join(out)
