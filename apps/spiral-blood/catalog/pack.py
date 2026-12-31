"""Packs what was looked at into the one file the Mac searches.

    pack.py LOOK_FOLDER WORDS.bin.way.npz BEAUTY.npz FIT.npz COPIES GROUPS OUT.bin LIST.jsonl...

Only pictures someone would want on a desktop go in, and each only once. Those with a small copy in COPIES
(copies.py) go into the files in GROUPS (groups.py), and the first of them beside OUT.bin in `first`, which
ships inside the app. The app asks the picture's own source for the rest.

SPSHELF3, u32 count, u32 dims, u32 groups, u32 length of the painters at the end, padding to 64, then for every picture, best first: its direction
as i8, its beauty as u8, where its line starts as u32 (one more at the end), its group as u32 or all ones,
then every group's name in 16 bytes, and the lines themselves: source, id, file title, author, licence,
width, height, name, the subject's place across and down and how much of every side to cut off, in thousandths, split by tabs.
"""
import glob, json, os, re, shutil, struct, sys, unicodedata
from concurrent.futures import ProcessPoolExecutor
import numpy as np
import edges, groups, same
from PIL import Image
from names import name
from sources import item, of

LEAST = 1.6 / 3  # of what beauty.py gives; 2 of 3 is good, and the rule is shy of its ends
SHIPPED = 96     # two screenfuls on the widest screen, several on a laptop: 3 MB
SAME = 0.965     # how alike two pictures are when they are one, or two shots of one moment
WIDE = 3840      # what fills a large screen; a museum's own file has to be this wide

def alike(pair): return same.same(*pair)

def rim(ask):
    """How much of every side the app has to cut off, or None when what is around the picture is too much for that."""
    path, paper = ask
    try: image = Image.open(path)
    except OSError: return 0
    box = edges.inside(image)
    if box: return max(box[0], box[1], 1 - box[2], 1 - box[3])
    return None if paper or edges.mounted(image) else 0

def once(v, wide, ids, folder):
    """Which of `v`, best first, are not like a better one. Of two that are alike, the file that fills a screen stands in."""
    n = len(v); first = np.arange(n); at = np.arange(n); wide = np.minimum(wide, WIDE); near = []
    for a in range(0, n, 1024):
        like = v[a:a + 1024] @ v[:a + 1024].T
        for k in range(a, min(a + 1024, n)):
            l = like[k - a, :k]
            # The same work from two places is less alike than SAME, so those that come close get a closer look.
            some = np.flatnonzero(l > same.NEAR); some = some[np.argsort(-l[some])][:40]
            near += [(k, int(j), l[j] > SAME) for j in some]
    # What was seen before is not looked at again: that is most of an hour's work each time.
    told = os.path.join(os.path.dirname(folder), "same.tsv"); seen = {}
    if os.path.exists(told):
        for x in open(told): i, j, yes = x.split(); seen[int(i), int(j)] = yes == "1"
    key = lambda k, j: (min(ids[k], ids[j]), max(ids[k], ids[j])); path = lambda i: f"{folder}/small/{i}.jpg"
    todo = list({key(k, j) for k, j, sure in near if not sure} - seen.keys()); print(len(todo), "pairs to look at", flush=True)
    todo.sort()
    with ProcessPoolExecutor(6) as pool, open(told, "a") as f:
        for p, yes in zip(todo, pool.map(alike, [(path(i), path(j)) for i, j in todo], chunksize=200)): seen[p] = yes; f.write(f"{p[0]}\t{p[1]}\t{int(yes)}\n")
    for k, j, sure in near:
        if first[k] == k and (sure or seen[key(k, j)]):
            first[k] = j = first[j]
            if wide[k] > wide[at[j]]: at[j] = k
    return at[first == np.arange(n)]

def inner(r, box):
    """The row for the part of the picture inside its paper, canvas edge or mount. IIIF cuts it out for us."""
    l, t, right, b = (float(x) for x in box); w, h = r["w"], r["h"]
    if (l, t, right, b) == (0, 0, 1, 1): return r
    file, _, own = r["title"].split()
    x, y = round(l * w), round(t * h); r = dict(r, w=round(right * w) - x, h=round(b * h) - y)
    return dict(r, title=f"{file} {x},{y},{r['w']},{r['h']} {own}")

def makers(rows, art):
    """A line for every famous painter with pictures here: what a search has to say to mean them, and which are theirs.
    The model knows Monet, but takes Constable for a policeman and Cézanne for a place."""
    plain = lambda t: "".join(c for c in unicodedata.normalize("NFKD", t.lower()) if not unicodedata.combining(c)); words = lambda t: re.findall(r"[^\W_]+", t)
    by = [set(words(plain(r["by"]))) for r in rows]; called = [set(words(plain(f"{r['title']} {r.get('name') or ''}"))) for r in rows]; out = []
    famous = [w.lower().split(" ") for w in open(os.path.join(os.path.dirname(__file__), "famous.txt")).readline().strip().split("|")]
    for who in famous:
        first, last = plain(who[0]), set(words(plain(who[-1])))
        # The David of Caspar David Friedrich is not Jacques-Louis.
        others = [set(words(plain(o[-1]))) for o in famous if o != who and last <= set(words(plain(" ".join(o[:-1]))))]
        theirs = [k for k in range(len(rows)) if art[k] and (last <= by[k] and not any(o <= by[k] for o in others) or last | {first} <= called[k])]
        # "church" alone means a church.
        alone = sum(last <= c for c in called) - sum(last <= called[k] for k in theirs) < len(theirs)
        if not theirs or not alone and len(who) == 1: continue
        key = " ".join(words(who[-1] if alone else f"{who[0]} {who[-1]}"))
        for k in {key, plain(key)}: out.append("\t".join([k, *map(str, theirs)]))
    return "\n".join(out).encode()

def main(folder, way, beauty, fit, copies, packed, out, *lists):
    # What is taller than this loses its subject on every screen but a turned one.
    rows = {r["id"]: r for f in lists for r in map(json.loads, open(f)) if r["w"] >= 1.2 * r["h"]}
    files = [np.load(f) for f in sorted(glob.glob(folder + "/[0-9]*.npz"))]
    ids = np.concatenate([f["ids"] for f in files]); v = np.concatenate([f["v"] for f in files]).astype(np.float32)
    for f in files:
        for i, box in zip(f["ids"].tolist(), f["box"]) if "box" in f else ():
            if i in rows: rows[i] = inner(rows[i], box)
    big = lambda r, i: of(i) == "commons" or min(r["w"], r["h"] * 16 / 9) >= WIDE
    keep = np.array([i in rows and big(rows[i], i) for i in ids.tolist()]); ids, v = ids[keep], v[keep]
    w = np.load(way); d = (v - w["mean"]) @ w["way"].T
    f = np.load(fit); spot = {i: (x, y) for i, x, y, ok in zip(f["ids"].tolist(), f["x"], f["y"], f["fit"]) if ok}
    keep = np.array([i in spot for i in ids.tolist()]); ids, v, d = ids[keep], v[keep], d[keep]
    b = np.load(beauty); s = np.clip((v @ b["way"] + b["off"]) / 3, 0, 1)
    order = np.argsort(-s, kind="stable"); order = order[s[order] >= LEAST]; good = len(order)
    # Commons cannot cut a picture for us, as museums do.
    paper, art = (dict(zip(f["ids"].tolist(), f[k].tolist())) for k in ("paper", "art")); theirs = [i for i in ids[order].tolist() if of(i) == "commons"]
    with ProcessPoolExecutor(6) as pool: rims = dict(zip(theirs, pool.map(rim, [(f"{folder}/small/{i}.jpg", paper[i]) for i in theirs], chunksize=200)))
    order = order[[rims.get(i, 0) is not None for i in ids[order].tolist()]]; print(good - len(order), "on a mount,", sum(bool(x) for x in rims.values()), "with a rim to cut off"); good = len(order)
    order = order[once(v[order], np.array([rows[i]["w"] for i in ids[order].tolist()]), ids[order].tolist(), folder)]
    print(len(ids), "to choose from,", good, "good,", good - len(order), "of them again")
    ids, d, s = ids[order], d[order], s[order]
    clip = np.quantile(np.abs(d), 0.9995); q = np.clip(np.round(d / clip * 127), -127, 127).astype(np.int8)
    clean = lambda t: str(t).replace("\t", " ").replace("\n", " ")
    called = lambda r: r.get("name") or name(r["title"], r["text"])
    lines = ["\t".join(map(clean, (of(i), i, rows[i]["title"], rows[i]["by"], rows[i]["licence"], rows[i]["w"], rows[i]["h"],
             called(rows[i]), *(round(float(k) * 1000) for k in (*spot[i], rims.get(i, 0)))))).encode() for i in ids.tolist()]
    def credit(i):
        r = rows[i]; return "\t".join(map(clean, (r["title"] if of(i) == "commons" else called(r), r["by"], r["licence"], r.get("licence_url") or "", r["page"])))
    # `fits` in strip/band.blood.
    fits = [r["w"] >= 1920 and 5 * r["h"] <= 4 * r["w"] <= 14 * r["h"] and (of(i) != "commons" or r["title"].lower().endswith((".jpg", ".jpeg", ".png", ".webp"))) for i, r in ((i, rows[i]) for i in ids.tolist())]
    front = groups.opening([rows[i]["by"] for i in ids.tolist()], fits)
    names, home = groups.main(packed, copies, ids.tolist(), d, front, credit)
    first = [i for i in ids[front].tolist() if os.path.exists(f"{copies}/{i}.webp")][:SHIPPED]; small = os.path.join(os.path.dirname(out), "first")
    os.makedirs(small, exist_ok=True)
    for f in glob.glob(small + "/?-*.webp"): os.remove(f)
    for i in first: shutil.copy(f"{copies}/{i}.webp", f"{small}/{item(i)}.lg.webp")
    with open(small + "/NOTICE.txt", "w") as f: f.write(groups.NOTICE + "\n" + "".join(f"{item(i)}.lg.webp\t{credit(i)}\n" for i in first))
    at = np.concatenate([[0], np.cumsum([len(l) for l in lines])]).astype("<u4")
    who = makers([rows[i] for i in ids.tolist()], [art[i] for i in ids.tolist()]); print(who.count(b"\n") + 1, "names of painters")
    pad = -(len(q) * (q.shape[1] + 1)) % 4
    with open(out, "wb") as f:
        f.write(b"SPSHELF3" + struct.pack("<4I", len(q), q.shape[1], len(names), len(who)) + b"\0" * 40)
        f.write(q.tobytes()); f.write(np.clip(np.round(s * 255), 0, 255).astype(np.uint8).tobytes()); f.write(b"\0" * pad)
        f.write(at.tobytes()); f.write(np.array(home, "<u4").tobytes()); f.write(bytes.fromhex("".join(names))); f.write(b"".join(lines)); f.write(who)
    print(len(q), "pictures")

if __name__ == "__main__": main(*sys.argv[1:])
