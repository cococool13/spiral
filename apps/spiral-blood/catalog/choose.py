"""Decides which of Commons' tens of millions of big pictures to look at first.

    choose.py some FILES.tsv.gz COUNT OUT.txt                                  any files at all, to learn from
    choose.py best FILES.tsv.gz QUALITY.jsonl BEAUTY.npz COUNT OUT.txt LIST.jsonl...

Looking at everything would take months. Who uploaded a picture and what its name says are
known without looking, and pictures already looked at teach which of those promise a good one.
"""
import gzip, itertools, json, multiprocessing, random, re, sys, zlib
import numpy as np

WORDS = 1 << 14
word = re.compile(r"[^\W\d_]{3,}")

def lines(files):
    # A list still being downloaded ends mid-file; what is there counts.
    with gzip.open(files, "rt", encoding="utf-8", errors="replace") as f:
        try:
            for l in f:
                if l.count("\t") == 4: yield l
        except EOFError: return

def chunks(files, n=200_000):
    a = lines(files)
    while c := list(itertools.islice(a, n)): yield c

def read(c):
    """Name, uploader, shape, and up to 12 words of each file."""
    names, who, shape = [], np.zeros(len(c), np.int64), np.zeros((len(c), 3), np.float32)
    w = np.full((len(c), 12), WORDS, np.int32)
    for n, l in enumerate(c):
        t, x, y, u, day = l.rstrip("\n").split("\t"); x, y = int(x), int(y)
        names.append(t); who[n] = int(u); shape[n] = np.log(x / y), np.log(x * y / 8.3e6), (int(day[:4]) - 2015) / 10
        for k, m in enumerate(sorted(set(word.findall(t.rsplit(".", 1)[0].lower())))[:12]): w[n, k] = zlib.crc32(m.encode()) % WORDS
    return names, who, shape, w

def some(files, count, out):
    random.seed(1); kept = []
    for n, l in enumerate(lines(files)):
        if n < count: kept.append(l)
        elif (k := random.randrange(n + 1)) < count: kept[k] = l
    open(out, "w").write("\n".join(l.split("\t")[0] for l in kept) + "\n")

def best(files, quality, beauty, count, out, *lists):
    b = np.load(beauty); score = dict(zip(b["ids"].tolist(), (b["b"] * 3).tolist()))
    rows = [r for f in lists for r in map(json.loads, open(f))]
    known = {r["title"].replace(" ", "_"): score.get(r["id"]) for r in rows}
    good = {json.loads(l)["title"].replace(" ", "_") for l in open(quality)}
    with multiprocessing.Pool(4) as pool: parts = list(pool.imap(read, chunks(files)))
    names = [t for p in parts for t in p[0]]; who, shape, w = (np.concatenate([p[n] for p in parts]) for n in (1, 2, 3)); del parts
    _, who = np.unique(who, return_inverse=True)
    q = np.fromiter((t in good for t in names), bool, len(names)).astype(np.float32)
    total, fine = np.bincount(who), np.bincount(who, q)
    y = np.fromiter((known.get(t) or np.nan if t in known else np.nan for t in names), np.float32, len(names)); at = np.flatnonzero(~np.isnan(y))
    mean = y[at].mean(); sums = np.bincount(who[at], y[at] - mean, len(total)); nums = np.bincount(who[at], minlength=len(total))
    print(len(names), "files,", len(total), "uploaders,", len(at), "already looked at", flush=True)

    def features(i, own):
        """`own` takes a picture's own part out of what its uploader is known for."""
        u = who[i]; f, s, n = fine[u], sums[u], nums[u].astype(float)
        if own is not None: f = f - q[i]; s = s - (own - mean); n = n - 1
        t = total[u]
        a = np.stack([np.log1p(f), f / (t + 20), np.log1p(t), s / (n + 4), np.minimum(n, 20) / 20, *shape[i].T, shape[i, 0] ** 2], 1)
        x = np.zeros((len(i), WORDS + 1), np.float32); x[np.arange(len(i))[:, None], w[i]] = 0.5
        return np.concatenate([a.astype(np.float32), x[:, :WORDS]], 1)

    x, t = features(at, y[at]), y[at]
    def fit(x, t, k=3):
        m = x.mean(0); a = x - m; return m, a.T @ np.linalg.solve(a @ a.T + k * np.eye(len(a), dtype=np.float32), t - t.mean()), t.mean()
    # Trust is measured on ordinary files only, held out, because those are what is left to choose from.
    pick = np.random.default_rng(0).permutation(len(at))[:12000]; x, t, plain = x[pick], t[pick], q[at][pick] == 0
    part = np.arange(len(t)) % 5; p = np.zeros(len(t))
    for n in range(5): m, c, z = fit(x[part != n], t[part != n]); p[part == n] = (x[part == n] - m) @ c + z
    for name, g in (("all", plain | True), ("ordinary", plain)):
        if g.sum() < 50: continue
        o = np.argsort(-p[g]); a = t[g] >= 1.6
        print(f"{name}: agrees {np.corrcoef(p[g], t[g])[0, 1]:.2f}; good: {a.mean():.1%} of all, " + ", ".join(f"{a[o[:int(len(o) * s)]].mean():.1%} of the best {s:.0%}" for s in (.02, .05, .1, .2)))
    m, c, z = fit(x, t); s = np.concatenate([(features(i, None) - m) @ c + z for i in np.array_split(np.arange(len(names)), len(names) // 50_000 + 1)])
    s[np.fromiter((t in known for t in names), bool, len(names))] = -9
    o = np.argsort(-s)[:count]; open(out, "w").write("\n".join(names[i] for i in o) + "\n")
    print(f"{len(o)} chosen, expected {s[o[0]]:.2f} down to {s[o[-1]]:.2f}")

if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "some": some(a[1], int(a[2]), a[3])
    else: best(a[1], a[2], a[3], int(a[4]), a[5], *a[6:])
