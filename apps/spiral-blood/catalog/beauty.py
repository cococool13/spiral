"""Learns, from pictures judged by eye, how much someone would want each one on their desktop.

    beauty.py LOOK_FOLDER OUT.npz

`judged.json` maps a picture's id to 0 (nobody wants it), 1 (dull), 2 (good) or 3 (lovely).
"""
import glob, json, os, sys
import numpy as np

def fit(x, y, k):
    m, c = x.mean(0), y.mean(); a = x - m
    return m, c, a.T @ np.linalg.solve(a @ a.T + k * np.eye(len(a)), y - c)

def main(folder, out):
    f = [np.load(p) for p in sorted(glob.glob(folder + "/[0-9]*.npz"))]
    ids = np.concatenate([p["ids"] for p in f]); v = np.concatenate([p["v"] for p in f]).astype(np.float32)
    at = {i: n for n, i in enumerate(ids.tolist())}
    j = {int(i): s for i, s in json.load(open(os.path.join(os.path.dirname(__file__), "judged.json"))).items() if int(i) in at}
    x = v[[at[i] for i in j]]; y = np.array(list(j.values()), float)
    # Judge each picture with a rule that never saw it, to know how far to trust the rule.
    part = np.random.default_rng(0).permutation(len(y)) % 8
    for k in (0.3, 1, 3, 10):
        p = np.zeros(len(y))
        for n in range(8): m, c, w = fit(x[part != n], y[part != n], k); p[part == n] = (x[part == n] - m) @ w + c
        top = np.argsort(-p)[:len(y) // 5]
        print(f"k {k}: agrees {np.corrcoef(p, y)[0, 1]:.2f}; best fifth: {np.mean(y[top] >= 2):.0%} good, {np.mean(y[top] == 0):.0%} junk (of all: {np.mean(y >= 2):.0%}, {np.mean(y == 0):.0%})")
    m, c, w = fit(x, y, 1); b = (v - m) @ w + c
    np.savez(out, ids=ids, b=np.clip(b / 3, 0, 1), way=w, off=c - m @ w); print(len(b), "scored;", f"{np.mean(b >= 1.6):.1%} at 1.6 or more, {np.mean(b >= 2.2):.1%} at 2.2 or more")

main(*sys.argv[1:3])
