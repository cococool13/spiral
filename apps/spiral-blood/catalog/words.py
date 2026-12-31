"""Trains the small model that reads a search on the Mac.

    words.py teach OUT.npz N                  reads N captions with the big model (SigLIP 2, Apache 2.0)
    words.py teach-names OUT.npz LIST.jsonl...  reads what Commons calls places, artists and things, and famous.txt
    words.py train TAUGHT.npz,TAUGHT.npz... LOOK_FOLDER FIT.npz OUT.bin

The small model learns to put the good pictures (FIT.npz has their ids) in the order the big one does, in
their own strongest directions.
Captions: Conceptual Captions, "may be freely used for any purpose" (Google LLC). They have every proper name
taken out, so names are taught apart.

It has no word list. A word is the sum of what its letters hash to, so it reads misspellings and
words it never saw, and Blood can run it with nothing but arithmetic.
"""
import glob, json, re, struct, sys, time
import numpy as np, torch, torch.nn as nn, torch.nn.functional as F

BIG = "google/siglip2-so400m-patch16-256"
BUCKETS, WIDE, HEADS, DEEP, LONG, PARTS = 32768, 256, 4, 3, 24, 16

def fnv(b):
    h = 2166136261
    for x in b: h = (h ^ x) * 16777619 & 0xFFFFFFFF
    return h

def words(text): return re.findall(r"[^\W_]+", text.lower())[:LONG]

def parts(word):
    """The word itself, then its runs of three and four letters."""
    b = b"<" + word.encode()[:40] + b">"
    out = [b] + [b[i:i + 3] for i in range(len(b) - 2)] + [b[i:i + 4] for i in range(len(b) - 3)]
    return [fnv(p) % (BUCKETS - 1) + 1 for p in out[:PARTS]]

def read(texts):
    x = np.zeros((len(texts), LONG, PARTS), np.int32)
    memo = {}
    for i, t in enumerate(texts):
        for j, w in enumerate(words(t)):
            p = memo.get(w)
            if p is None: p = memo[w] = parts(w)
            x[i, j, :len(p)] = p
    return x

class Small(nn.Module):
    def __init__(s, out):
        super().__init__()
        s.parts = nn.Embedding(BUCKETS, WIDE, padding_idx=0); nn.init.normal_(s.parts.weight, std=0.05)
        s.place = nn.Parameter(torch.zeros(LONG, WIDE))
        s.a = nn.ModuleList([nn.LayerNorm(WIDE) for _ in range(DEEP)]); s.b = nn.ModuleList([nn.LayerNorm(WIDE) for _ in range(DEEP)])
        s.qkv = nn.ModuleList([nn.Linear(WIDE, WIDE * 3) for _ in range(DEEP)]); s.mix = nn.ModuleList([nn.Linear(WIDE, WIDE) for _ in range(DEEP)])
        s.up = nn.ModuleList([nn.Linear(WIDE, WIDE * 4) for _ in range(DEEP)]); s.down = nn.ModuleList([nn.Linear(WIDE * 4, WIDE) for _ in range(DEEP)])
        s.last = nn.LayerNorm(WIDE); s.out = nn.Linear(WIDE, out)
    def forward(s, x):
        with torch.no_grad(): s.parts.weight[0] = 0
        n = (x > 0).sum(-1, keepdim=True); there = n[..., 0] > 0
        h = s.parts(x).sum(2) / n.clamp(min=1).sqrt() + s.place
        B, T, _ = h.shape; mask = there[:, None, None, :]
        for i in range(DEEP):
            q, k, v = s.qkv[i](s.a[i](h)).view(B, T, 3, HEADS, WIDE // HEADS).permute(2, 0, 3, 1, 4)
            h = h + s.mix[i](F.scaled_dot_product_attention(q, k, v, attn_mask=mask).transpose(1, 2).reshape(B, T, WIDE))
            h = h + s.down[i](F.relu(s.up[i](s.b[i](h))))
        h = s.last(h) * there[..., None]
        return F.normalize(s.out(h.sum(1) / there.sum(1, keepdim=True).clamp(min=1)), dim=-1)

def big():
    from transformers import AutoTokenizer, SiglipTextModel
    m = SiglipTextModel.from_pretrained(BIG, dtype=torch.float16).to("mps").eval(); t = AutoTokenizer.from_pretrained(BIG)
    def ask(texts):
        with torch.no_grad():
            o = m(input_ids=t([x.lower() for x in texts], padding="max_length", truncation=True, max_length=64, return_tensors="pt")["input_ids"].to("mps")).pooler_output.float()
            return F.normalize(o, dim=-1).cpu().numpy().astype(np.float16)
    return ask

def teach(out, n):
    import pyarrow.parquet as pq
    c = pq.read_table("build/catalog/cc.parquet", columns=["caption"])["caption"].to_pylist()
    rng = np.random.default_rng(7); rng.shuffle(c)
    c = [re.sub(r"\s+([.,'!?])", r"\1", t).strip(" .") for t in c[:n]]
    # People type two or three words as often as a sentence.
    for i in range(0, len(c), 3):
        w = c[i].split(); k = int(rng.integers(1, 6)); a = int(rng.integers(0, max(1, len(w) - k + 1))); c[i] = " ".join(w[a:a + k])
    ask = big(); v = []; start = time.time()
    for i in range(0, len(c), 256):
        v.append(ask(c[i:i + 256]))
        if i % 25600 == 0: print(i, f"{i/(time.time()-start):.0f} a second", flush=True)
    np.savez(out, t=np.array(c), v=np.concatenate(v))

KEEPING = re.compile(r"(?i)\d{3}|^(cc|pd|gfdl|self|files?|images?|media|photos? |pictures? |taken|quality|featured|valued|author|pages|with |all |creative|exif|public domain|iso |f-number|lens|canon|nikon|sony)|wiki|flickr|licen[cs]e|template|upload|taken with|by user|photographs by|needing|metadata|geograph|cropped|unsplash|unidentified|commons|bot\b")

def slip(rng, t):
    """A slip of the finger: a letter lost, doubled, swapped with the next, or wrong."""
    at = [i for i in range(1, len(t) - 1) if t[i].isalpha()]
    if len(at) < 3: return t
    i = int(rng.choice(at)); k = rng.integers(4)
    return t[:i] + (t[i + 1:], t[i] + t[i:], t[i + 1] + t[i] + t[i + 2:], chr(97 + rng.integers(26)) + t[i + 1:])[k]

def teach_names(out, *lists):
    from collections import Counter
    rng = np.random.default_rng(11); count = Counter()
    for f in lists:
        for r in map(json.loads, open(f)):
            for c in {c.strip() for c in r["cats"].split("|")}:
                if not c or len(c) > 70 or KEEPING.search(c): continue
                count[c] += 1
                # "Boulders in Yosemite National Park" also names the park.
                for part in re.split(r" (?:in|of|by|at|from|on|near) (?:the )?| \(|\)", c)[1:]:
                    if len(part) > 3: count[part] += 1
    said = [c for c, n in count.most_common(260000) if n > 1]
    famous = [n for l in open(__file__.replace("words.py", "famous.txt")).read().splitlines() for n in l.split("|")]
    ways = ["{}", "{}", "{} at night", "{} in autumn", "{} in winter", "{} in the rain", "{} in fog", "{} at sunrise", "{} at sunset", "a painting of {}", "a painting by {}", "{} painting", "in the style of {}", "{} from above", "a quiet morning in {}", "{} wallpaper", "old {}", "{} landscape", "{} in spring", "{} skyline"]
    meant = said + [w.format(n) for n in famous for w in ways] * 4
    meant += [w.format(n) for n in (said[i] for i in rng.integers(0, 20000, 60000)) for w in (ways[rng.integers(2, len(ways))],)]
    typed = list(meant)
    for i in rng.permutation(len(meant))[:len(meant) // 5]: typed[i] = slip(rng, meant[i])
    # What was meant is what the big model reads; what was typed is what the small one sees.
    once = sorted(set(meant)); place = {t: i for i, t in enumerate(once)}; ask = big(); v = []; start = time.time()
    for i in range(0, len(once), 256):
        v.append(ask(once[i:i + 256]))
        if i % 51200 == 0: print(i, len(once), f"{i/(time.time()-start):.0f} a second", flush=True)
    np.savez(out, t=np.array(typed), v=np.concatenate(v)[[place[m] for m in meant]])

def directions(folder, fit, k):
    f = [np.load(p) for p in sorted(glob.glob(folder + "/[0-9]*.npz"))]; good = np.load(fit)["ids"]
    v = np.concatenate([p["v"][np.isin(p["ids"], good)] for p in f]).astype(np.float32)
    mean = v.mean(0); _, _, d = np.linalg.svd((v - mean)[np.random.default_rng(1).permutation(len(v))[:20000]], full_matrices=False)
    return v, mean, d[:k]

def train(taught, folder, fit, out, dims=384, steps=60000, size=512):
    d = [np.load(f) for f in taught.split(",")]; texts = np.concatenate([f["t"] for f in d]); t = np.concatenate([f["v"] for f in d]).astype(np.float32)
    pictures, mean, way = directions(folder, fit, dims); small = (pictures - mean) @ way.T
    want = t @ way.T; want /= np.linalg.norm(want, axis=1, keepdims=True)
    x = torch.tensor(read(texts)); goal = torch.tensor(want); held = 4000
    # Whole vectors to learn from, cut ones to answer with. How far apart scores lie differs between the two, so each is measured in its own spread.
    whole, cut = torch.tensor(pictures - mean).to("mps"), torch.tensor(small).to("mps"); told = torch.tensor(t)
    m = Small(dims).to("mps"); o = torch.optim.AdamW(m.parameters(), lr=1.5e-3, weight_decay=0.01, betas=(0.9, 0.98))
    s = torch.optim.lr_scheduler.OneCycleLR(o, 1.5e-3, total_steps=steps, pct_start=0.05)
    gen = torch.Generator().manual_seed(3); start = time.time()
    apart = lambda z: (z - z.mean(1, keepdim=True)) / z.std(1, keepdim=True)
    for n in range(steps):
        i = torch.randint(held, len(x), (size,), generator=gen); a, b = x[i].to("mps"), goal[i].to("mps")
        # Drop a letter run now and then, so no single one carries a word.
        a = a * (torch.rand(a.shape, device="mps") > 0.1)
        y = m(a); near = 1 - (y * b).sum(-1).mean()
        some = torch.randint(len(cut), (4096,), device="mps")
        order = F.kl_div(F.log_softmax(apart(y @ cut[some].T) * 2.5, -1), F.softmax(apart(told[i].to("mps") @ whole[some].T) * 2.5, -1), reduction="batchmean")
        (near + order).backward(); nn.utils.clip_grad_norm_(m.parameters(), 1.0); o.step(); s.step(); o.zero_grad()
        if n % 4000 == 0: print(n, round(near.item(), 4), round(order.item(), 4), f"{time.time()-start:.0f} s", flush=True)
    m.eval()
    with torch.no_grad(): y = torch.cat([m(x[i:i + 500].to("mps")) for i in range(0, held, 500)]).cpu().numpy()
    print(judge(t[:held], pictures, small, {"cut": want[:held], "small": y}))
    write(m.cpu(), out); np.savez(out + ".way.npz", mean=mean, way=way); torch.save(m.state_dict(), out + ".pt")

def judge(t, pictures, small, answers):
    """How well the first five answers fit a search, by the big model's own marks: 1 is as well as its own five, 0 as five taken blindly."""
    marks = t @ pictures.T; most = np.sort(marks, 1)[:, -5:].mean(1); any_ = marks.mean(1); out = {}
    for name, q in answers.items():
        five = np.argpartition(-(q @ small.T), 5, axis=1)[:, :5]; got = (np.take_along_axis(marks, five, 1).mean(1) - any_) / (most - any_)
        out[name] = {"fit": round(float(got.mean()), 3), "worst tenth": round(float(np.quantile(got, 0.1)), 3)}
    return out

def write(m, out):
    """SPWORDS1, six u32 sizes, the table's scale, the table as i8, padding to 4, then f32 weights in the order they are used."""
    table = m.parts.weight.detach().numpy().copy(); table[0] = 0; scale = np.abs(table).max() / 127
    with open(out, "wb") as f:
        f.write(b"SPWORDS1" + struct.pack("<6If", BUCKETS, WIDE, HEADS, DEEP, LONG, m.out.out_features, scale) + b"\0" * 28)
        f.write(np.round(table / scale).astype(np.int8).tobytes())
        def put(*ts):
            for t in ts: f.write(t.detach().numpy().astype("<f4").tobytes())
        put(m.place)
        for i in range(DEEP): put(m.a[i].weight, m.a[i].bias, m.qkv[i].weight, m.qkv[i].bias, m.mix[i].weight, m.mix[i].bias, m.b[i].weight, m.b[i].bias, m.up[i].weight, m.up[i].bias, m.down[i].weight, m.down[i].bias)
        put(m.last.weight, m.last.bias, m.out.weight, m.out.bias)

if __name__ == "__main__":
    if sys.argv[1] == "teach": teach(sys.argv[2], int(sys.argv[3]))
    elif sys.argv[1] == "teach-names": teach_names(*sys.argv[2:])
    else: train(*sys.argv[2:6])
