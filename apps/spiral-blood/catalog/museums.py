"""Lists pictures of museums and observatories that are sharp on a 4K screen, as commons.py does for Commons.

    museums.py OUT.jsonl nga PUBLISHED_IMAGES.csv OBJECTS.csv   National Gallery of Art, Washington: its dump,
                                                                github.com/NationalGalleryOfArt/opendata
    museums.py OUT.jsonl fng OBJECTS.json.gz    Finnish National Gallery: kokoelma.kansallisgalleria.fi/api/v1/objects
    museums.py OUT.jsonl met METOBJECTS.csv     The Met: its dump says what, its API says where the picture is
    museums.py OUT.jsonl getty MANIFESTS.json   Getty Museum: getty.rq, answered by data.getty.edu, and its manifests
    museums.py OUT.jsonl ycba                   Yale Center for British Art: its list and manifests
    museums.py OUT.jsonl esa | eso              their picture feeds; ESA has one for Hubble and one for Webb

A line has what commons.py writes, and `source`. `title` is what the app works the addresses out from
(core/origins.blood) and `name` is what the picture is called. Goes on from what is in OUT and OUT.seen.
"""
import csv, gzip, io, json, os, re, sys, time, urllib.parse
from PIL import Image
from commons import AGENT, get, plain
from sources import PACE, number

CC0 = "https://creativecommons.org/publicdomain/zero/1.0/"
BY = "https://creativecommons.org/licenses/by/4.0/"
asked = 0.0

def ask(source, url, body=None):
    global asked
    time.sleep(max(0, asked + PACE[source] - time.time())); asked = time.time()
    return get(url, body)

def sharp(w, h): return min(w, h * 16 / 9) >= 3840 and 5 * h <= 4 * w <= 14 * h

def row(source, own, title, name, w, h, by, page, thumb, text="", cats="", free=("CC0", CC0)):
    if not sharp(w, h): return None
    return dict(id=number(source, own), source=source, title=title, name=plain(name), w=w, h=h, by=plain(by), licence=free[0], licence_url=free[1],
                page=page, text=plain(text)[:600], cats=cats, thumb=thumb)

def nga(seen, images, objects):
    about = {r["objectid"]: r for r in csv.DictReader(open(objects))}; out = []
    # Paintings first: they are asked for in this order, and slowly.
    kinds = ["Painting", "Photograph", "Drawing", "Print", "Index of American Design"]
    for r in csv.DictReader(open(images)):
        o = about.get(r["depictstmsobjectid"])
        if not o or r["openaccess"] != "1" or r["viewtype"] != "primary" or r["maxpixels"] or o["classification"] not in kinds: continue
        n = o["objectid"]; out.append((kinds.index(o["classification"]), n, row("nga", int(n), f"{r['uuid']} full {n}", o["title"], int(r["width"] or 0), int(r["height"] or 0),
            f"{o['attribution'] or 'Artist unknown'}, National Gallery of Art, Washington", f"https://www.nga.gov/artworks/{n}", f"{r['iiifurl']}/full/500,/0/default.jpg",
            " ".join((o["displaydate"], o["medium"], r["assistivetext"])), o["classification"])))
    for _, n, r in sorted(out, key=lambda p: p[0]): yield n, r

def fng(seen, objects):
    site = "https://kokoelma.kansallisgalleria.fi"
    said = lambda d: (d or {}).get("en") or (d or {}).get("fi") or (d or {}).get("sv") or ""
    for o in json.loads(gzip.open(objects).read()):
        kinds = [said(c) for c in o.get("classifications") or []]; m = (o.get("multimedia") or [None])[0]; n = o["objectId"]
        # Its other pictures are sketchbook pages, letters and views of the museum.
        if not m or m["license"] != "CC0" or not {"painting", "drawing", "graphic arts", "Photograph", "photograph"} & set(kinds): continue
        w, h = m.get("width") or 0, m.get("height") or 0
        if w > 4000: w, h = 4000, round(h * 4000 / w)  # its widest copy
        by = ", ".join(" ".join(filter(None, (p.get("firstName"), p.get("familyName")))) for p in o.get("people") or [] if said(p.get("role")) == "Artist")
        where = m["jpg"]["500"].split("/")[2]
        yield str(n), row("fng", n, f"{where} {m['id']} {n}", said(o.get("title")), w, h, f"{by or 'Artist unknown'}, Finnish National Gallery", f"{site}/en/object/{n}",
                          site + m["jpg"]["500"], " ".join(said(k) for k in o.get("keywords") or []), ", ".join(kinds))

def met(seen, objects):
    wide = re.compile(r"([\d.]+)\s*[x×]\s*([\d.]+)\s*cm")
    def rank(r):
        k, d = r["Classification"], r["Department"]
        # Asian and Indian paintings nearly all lie on mounts, which this source cannot cut off.
        if d in ("European Paintings", "The American Wing", "Robert Lehman Collection", "Modern and Contemporary Art") and (k.startswith("Paintings") or d == "European Paintings"): return 0
        if k.startswith("Paintings"): return 1
        if d == "Asian Art" and k.startswith("Prints"): return 1
        if k.startswith("Photographs"): return 2
        if d == "The American Wing" and k.startswith("Drawings"): return 3
        return 9
    todo = []
    for r in csv.DictReader(open(objects, encoding="utf-8-sig")):
        if r["Is Public Domain"] != "True" or rank(r) == 9: continue
        m = wide.search(r["Dimensions"])
        try: h, w = map(float, m.groups())
        except (AttributeError, ValueError): continue
        if 1.2 * h <= w <= 3.7 * h: todo.append((rank(r), r["Object ID"]))
    for _, n in sorted(todo, key=lambda p: p[0]):
        if n in seen: continue
        o = json.loads(ask("met", f"https://collectionapi.metmuseum.org/public/collection/v1/objects/{n}") or "{}")
        full = o.get("primaryImage") or ""; at = full.removeprefix("https://images.metmuseum.org/CRDImages/")
        if not o.get("isPublicDomain") or "/original/" not in at or not at.lower().endswith(".jpg"): yield n, None; continue
        dept, file = at.split("/original/"); file = urllib.parse.quote(file)
        w, h = size("met", f"https://images.metmuseum.org/CRDImages/{dept}/original/{file}")
        yield n, row("met", int(n), f"{dept} {file} {n}", o["title"], w, h, f"{o['artistDisplayName'] or o['culture'] or 'Artist unknown'}, The Metropolitan Museum of Art",
                     f"https://www.metmuseum.org/art/collection/search/{n}", f"https://images.metmuseum.org/CRDImages/{dept}/web-large/{file}",
                     " ".join((o["objectDate"], o["medium"], *(t["term"] for t in o.get("tags") or []))), o["classification"] or o["department"])

def size(source, url):
    """How big a JPEG is, from its first bytes."""
    global asked
    time.sleep(max(0, asked + PACE[source] - time.time())); asked = time.time()
    import urllib.request
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": AGENT["User-Agent"], "Range": "bytes=0-262143"}), timeout=40) as r: return Image.open(io.BytesIO(r.read(262144))).size
    except OSError: return 0, 0

def said(manifest, label):
    return next((" ".join(m["value"].get("en") or ["?"]) for m in manifest.get("metadata", []) if m["label"].get("en") == [label]), "")

def getty(seen, manifests):
    found = json.load(open(manifests))["results"]["bindings"]
    print(len(found), "to ask about", flush=True)
    for n in (b["m"]["value"] for b in found):
        if n in seen: continue
        m = json.loads(ask("getty", n) or "{}"); c = (m.get("items") or [None])[0]
        if not c or not m.get("homepage") or "publicdomain/zero" not in str(c.get("rights")): yield n, None; continue
        slug = m["homepage"][0]["id"].rsplit("/", 1)[1]; body = c["items"][0]["items"][0]["body"]; uuid = body["id"].split("/image/")[1].split("/")[0]
        by = re.sub(r"\s*\(.*", "", said(m, "Artist/Maker")) or "Artist unknown"
        yield n, row("getty", slug, f"{uuid} full {slug}", " ".join(m["label"].get("en") or [""]), body["width"], body["height"], f"{by}, Digital image courtesy of Getty’s Open Content Program",
                     m["homepage"][0]["id"], f"https://media.getty.edu/iiif/image/{uuid}/full/500,/0/default.jpg", " ".join((m.get("summary") or {}).get("en") or []), said(m, "Material"))

def ycba(seen):
    lists = "https://harvester-bl.britishart.yale.edu/oaicatmuseum/OAIHandler?verb=ListIdentifiers"; ids = []; token = "&metadataPrefix=lido&set=ycba:ps"
    while token:
        x = (ask("ycba", lists + token) or b"").decode(); ids += re.findall(r"<identifier>oai:tms\.ycba\.yale\.edu:(\d+)<", x)
        t = re.search(r"<resumptionToken[^>]*>([^<]+)<", x); token = t and "&resumptionToken=" + t[1]  # comes ready for an address
    print(len(ids), "to ask about", flush=True)
    for n in ids:
        if n in seen: continue
        m = json.loads(ask("ycba", f"https://manifests.collections.yale.edu/ycba/obj/{n}") or "{}")
        c = next((i for i in m.get("items") or [] if "cropped to image" in str(i["label"])), None)
        if not c or said(m, "Copyright Statement") != "Public Domain" or "publicdomain" not in m.get("rights", ""): yield n, None; continue
        uuid = c["items"][0]["items"][0]["body"]["id"].split("/ycba:")[1].split("/")[0]; by = said(m, "Creator").split(", ")[0] or "Artist unknown"
        yield n, row("ycba", int(n), f"{uuid} full {n}", said(m, "Title"), c["width"], c["height"], f"{by}, {said(m, 'Credit Line') or 'Yale Center for British Art'}",
                     f"https://collections.britishart.yale.edu/catalog/tms:{n}", f"https://images.collections.yale.edu/iiif/2/ycba:{uuid}/full/500,/0/default.jpg", said(m, "Medium"), "Painting")

SHOWN = 100  # how much of a credit the app shows (Shot.maker in strip/band.blood); these have to be shown whole
SKY = {"esa": [("https://esahubble.org/images", "https://cdn.esahubble.org/archives/images"), ("https://esawebb.org/images", "https://cdn.esawebb.org/archives/images")],
       "eso": [("https://www.eso.org/public/images", "https://cdn.eso.org/images")]}

def sky(source, seen, site, files):
    page, more = 1, True; whose = site.split("/")[2] + " " if source == "esa" else ""
    while more:
        b = ask(source, f"{site}/d2d/?page={page}")
        if not b: sys.exit(f"{site} stopped answering at page {page}; run this again to go on")
        d = json.loads(b); page += 1; more = d.get("Next")
        for c in d.get("Collections") or []:
            n = c["ID"]; subject = json.dumps(c.get("Subject")); credit = plain(c["Credit"]); r = {r["ResourceType"]: r for a in c["Assets"] for r in a["Resources"]}.get("Large")
            if n in seen or not r: continue
            w, h = map(int, r["Dimensions"])
            # Each page says how it may be used; people may not be used in something that is sold.
            if "Attribution 4.0" not in c["Rights"] or not 0 < len(credit) <= SHOWN or re.search(r"©|copyright|courtesy", credit, re.I) or "People" in subject or r["FileSize"] > 40e6 and w <= 4000: yield n, None; continue
            # No longer than 4000 is their copy for print, and else the file as it is.
            size = "large"
            if max(w, h) > 4000: size = "publicationjpg"; w, h = round(w * 4000 / max(w, h)), round(h * 4000 / max(w, h))
            yield n, row(source, n, f"{whose}{size} {n}", c["Title"], w, h, credit, f"{site}/{n}/", f"{files}/thumb700x/{n}.jpg", c["Description"], subject, ("CC BY 4.0", BY))

def main(out, source, *given):
    seen = set(open(out + ".seen").read().split()) if os.path.exists(out + ".seen") else set()
    ids = {json.loads(l)["id"]: 0 for l in open(out)} if os.path.exists(out) else {}
    find = globals()[source](seen, *given) if source not in SKY else (p for feed in SKY[source] for p in sky(source, seen, *feed)); asked_about = 0
    with open(out, "a") as f, open(out + ".seen", "a") as s:
        for n, r in find:
            if n in seen: continue
            asked_about += 1
            # Two names with one number: the second is left out.
            if r and r["id"] not in ids: ids[r["id"]] = 0; f.write(json.dumps(r, ensure_ascii=False) + "\n"); f.flush()
            s.write(n + "\n"); s.flush()
            if asked_about % 1000 == 0: print(asked_about, "asked about,", len(ids), "listed", flush=True)
    print(asked_about, "asked about,", len(ids), "listed")

if __name__ == "__main__": main(*sys.argv[1:])
