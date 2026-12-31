"""Packs what was looked at into the one file the Mac searches.

    pack.py LOOK_FOLDER WORDS.bin.way.npz BEAUTY.npz FIT.npz COPIES GROUPS OUT.bin LIST.jsonl...

Only pictures someone would want on a desktop go in, and each only once. Those with a small copy in COPIES
(copies.py) go into the files in GROUPS (groups.py), and the first of them beside OUT.bin in `first`, which
ships inside the app. The app asks the picture's own source for the rest.

SPSHELF3, u32 count, u32 dims, u32 groups, padding to 64, then for every picture, best first: its direction
as i8, its beauty as u8, where its line starts as u32 (one more at the end), its group as u32 or all ones,
then every group's name in 16 bytes, and the lines themselves: source, id, file title, author, licence,
width, height, name, and the subject's place across and down in thousandths, split by tabs.
"""
import glob, json, os, shutil, struct, sys
import numpy as np
import groups, same
from names import name
from sources import item, of

LEAST = 1.6 / 3  # of what beauty.py gives; 2 of 3 is good, and the rule is shy of its ends
SHIPPED = 96     # two screenfuls on the widest screen, several on a laptop: 3 MB
SAME = 0.965     # how alike two pictures are when they are one, or two shots of one moment
WIDE = 3840      # what fills a large screen; a museum's own file has to be this wide

def once(v, wide, ids, folder):
    """Which of `v`, best first, are not like a better one. Of two that are alike, the file that fills a screen stands in."""
    keep = np.ones(len(v), bool); at = np.arange(len(v)); wide = np.minimum(wide, WIDE); new = np.array([of(i) != "commons" for i in ids])
    path = lambda n: f"{folder}/small/{ids[n]}.jpg"
    for a in range(0, len(v), 1024):
        near = v[a:a + 1024] @ v[:a + 1024].T
        for n in range(len(near)):
            k = a + n; like = near[n, :k] * keep[:k]
            if not k: continue
            j = int(like.argmax())
            if like[j] <= SAME:
                # The same work from two places is less alike than that, so a museum's picture gets a closer look.
                some = np.flatnonzero((like > same.NEAR) & (new[k] | new[:k])); some = some[np.argsort(-like[some])][:40]
                j = next((int(x) for x in some if same.same(path(at[x]), path(k))), None)
                if j is None: continue
            keep[k] = False
            if wide[k] > wide[at[j]]: at[j] = k
    return at[keep]

def inner(r, box):
    """The row for the part of the picture inside its paper, canvas edge or mount. IIIF cuts it out for us."""
    l, t, right, b = (float(x) for x in box); w, h = r["w"], r["h"]
    if (l, t, right, b) == (0, 0, 1, 1): return r
    file, _, own = r["title"].split()
    x, y = round(l * w), round(t * h); r = dict(r, w=round(right * w) - x, h=round(b * h) - y)
    return dict(r, title=f"{file} {x},{y},{r['w']},{r['h']} {own}")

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
    order = np.argsort(-s, kind="stable"); order = order[s[order] >= LEAST]; good = len(order); order = order[once(v[order], np.array([rows[i]["w"] for i in ids[order].tolist()]), ids[order].tolist(), folder)]
    print(len(ids), "to choose from,", good, "good,", good - len(order), "of them again")
    ids, d, s = ids[order], d[order], s[order]
    clip = np.quantile(np.abs(d), 0.9995); q = np.clip(np.round(d / clip * 127), -127, 127).astype(np.int8)
    clean = lambda t: str(t).replace("\t", " ").replace("\n", " ")
    called = lambda r: r.get("name") or name(r["title"], r["text"])
    lines = ["\t".join(map(clean, (of(i), i, rows[i]["title"], rows[i]["by"], rows[i]["licence"], rows[i]["w"], rows[i]["h"],
             called(rows[i]), *(round(float(k) * 1000) for k in spot[i])))).encode() for i in ids.tolist()]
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
    pad = -(len(q) * (q.shape[1] + 1)) % 4
    with open(out, "wb") as f:
        f.write(b"SPSHELF3" + struct.pack("<3I", len(q), q.shape[1], len(names)) + b"\0" * 44)
        f.write(q.tobytes()); f.write(np.clip(np.round(s * 255), 0, 255).astype(np.uint8).tobytes()); f.write(b"\0" * pad)
        f.write(at.tobytes()); f.write(np.array(home, "<u4").tobytes()); f.write(bytes.fromhex("".join(names))); f.write(b"".join(lines))
    print(len(q), "pictures")

main(*sys.argv[1:])
