"""Packs what was looked at into the one file the Mac searches.

    pack.py LOOK_FOLDER WORDS.bin.way.npz BEAUTY.npz FIT.npz OUT.bin LIST.jsonl...

Only pictures someone would want on a desktop go in, and each only once.

SPSHELF2, u32 count, u32 dims, padding to 64, then for every picture, best first: its direction as i8,
its beauty as u8, where its line starts as u32 (one more at the end), and the lines themselves:
source, id, file title, author, licence, width, height, name, and the subject's place across and down in
thousandths, split by tabs.
"""
import glob, json, struct, sys
import numpy as np
from names import name

LEAST = 1.6 / 3  # of what beauty.py gives; 2 of 3 is good, and the rule is shy of its ends
SAME = 0.965     # how alike two pictures are when they are one, or two shots of one moment

def once(v):
    """Which of `v`, best first, are not like a better one."""
    keep = np.ones(len(v), bool)
    for a in range(0, len(v), 1024):
        near = v[a:a + 1024] @ v[:a + 1024].T
        for n in range(len(near)):
            k = a + n; keep[k] = not (near[n, :k] * keep[:k] > SAME).any()
    return keep

def main(folder, way, beauty, fit, out, *lists):
    # What is taller than this loses its subject on every screen but a turned one.
    rows = {r["id"]: r for f in lists for r in map(json.loads, open(f)) if r["w"] >= 1.2 * r["h"]}
    files = [np.load(f) for f in sorted(glob.glob(folder + "/[0-9]*.npz"))]
    ids = np.concatenate([f["ids"] for f in files]); v = np.concatenate([f["v"] for f in files]).astype(np.float32)
    keep = np.array([i in rows for i in ids]); ids, v = ids[keep], v[keep]
    w = np.load(way); d = (v - w["mean"]) @ w["way"].T
    f = np.load(fit); spot = {i: (x, y) for i, x, y, ok in zip(f["ids"].tolist(), f["x"], f["y"], f["fit"]) if ok}
    keep = np.array([i in spot for i in ids.tolist()]); ids, v, d = ids[keep], v[keep], d[keep]
    b = np.load(beauty); score = dict(zip(b["ids"].tolist(), b["b"].tolist())); s = np.array([score.get(i, 0) for i in ids.tolist()])
    order = np.argsort(-s, kind="stable"); order = order[s[order] >= LEAST]; good = len(order); order = order[once(v[order])]
    print(len(ids), "to choose from,", good, "good,", good - len(order), "of them again")
    ids, d, s = ids[order], d[order], s[order]
    clip = np.quantile(np.abs(d), 0.9995); q = np.clip(np.round(d / clip * 127), -127, 127).astype(np.int8)
    clean = lambda t: str(t).replace("\t", " ").replace("\n", " ")
    lines = ["\t".join(map(clean, ("commons", i, rows[i]["title"], rows[i]["by"], rows[i]["licence"], rows[i]["w"], rows[i]["h"],
             name(rows[i]["title"], rows[i]["text"]), *(round(float(k) * 1000) for k in spot[i])))).encode() for i in ids.tolist()]
    at = np.concatenate([[0], np.cumsum([len(l) for l in lines])]).astype("<u4")
    pad = -(len(q) * (q.shape[1] + 1)) % 4
    with open(out, "wb") as f:
        f.write(b"SPSHELF2" + struct.pack("<2I", len(q), q.shape[1]) + b"\0" * 48)
        f.write(q.tobytes()); f.write(np.clip(np.round(s * 255), 0, 255).astype(np.uint8).tobytes()); f.write(b"\0" * pad)
        f.write(at.tobytes()); f.write(b"".join(lines))
    print(len(q), "pictures")

main(*sys.argv[1:])
