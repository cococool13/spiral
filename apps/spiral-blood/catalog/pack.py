"""Packs what was looked at into the one file the Mac searches.

    pack.py LIST.jsonl LOOK_FOLDER WORDS.bin.way.npz [BEAUTY.npz] OUT.bin

SPSHELF1, u32 count, u32 dims, padding to 64, then for every picture, best first: its direction as i8,
its beauty as u8, where its line starts as u32 (one more at the end), and the lines themselves:
source, id, title, author, licence, width, height, split by tabs.
"""
import glob, json, struct, sys
import numpy as np

def main(src, folder, way, beauty, out):
    rows = {r["id"]: r for r in map(json.loads, open(src))}
    files = [np.load(f) for f in sorted(glob.glob(folder + "/[0-9]*.npz"))]
    ids = np.concatenate([f["ids"] for f in files]); v = np.concatenate([f["v"] for f in files]).astype(np.float32)
    keep = np.array([i in rows for i in ids]); ids, v = ids[keep], v[keep]
    w = np.load(way); d = (v - w["mean"]) @ w["way"].T
    # The same picture uploaded twice points the same way; the first one stays.
    if beauty:
        b = np.load(beauty); score = dict(zip(b["ids"].tolist(), b["b"].tolist())); s = np.array([score[i] for i in ids.tolist()])
    else: s = np.zeros(len(ids))
    order = np.argsort(-s, kind="stable"); ids, d, s = ids[order], d[order], s[order]
    clip = np.quantile(np.abs(d), 0.9995); q = np.clip(np.round(d / clip * 127), -127, 127).astype(np.int8)
    clean = lambda t: str(t).replace("\t", " ").replace("\n", " ")
    lines = ["\t".join(map(clean, ("commons", i, rows[i]["title"], rows[i]["by"], rows[i]["licence"], rows[i]["w"], rows[i]["h"]))).encode() for i in ids.tolist()]
    at = np.concatenate([[0], np.cumsum([len(l) for l in lines])]).astype("<u4")
    pad = -(len(q) * (q.shape[1] + 1)) % 4
    with open(out, "wb") as f:
        f.write(b"SPSHELF1" + struct.pack("<2I", len(q), q.shape[1]) + b"\0" * 48)
        f.write(q.tobytes()); f.write(np.clip(np.round(s * 255), 0, 255).astype(np.uint8).tobytes()); f.write(b"\0" * pad)
        f.write(at.tobytes()); f.write(b"".join(lines))
    print(len(q), "pictures")

a = sys.argv[1:]
main(a[0], a[1], a[2], a[3] if len(a) == 5 else None, a[-1])
