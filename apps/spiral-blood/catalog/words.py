"""Trains the small model that reads a search on the Mac.

    words.py teach OUT.npz N          reads N captions with the big model (SigLIP 2, Apache 2.0)
    words.py train TAUGHT.npz LOOK_FOLDER OUT.bin

The small model learns to answer as the big one does, in the pictures' own strongest directions.
Captions: Conceptual Captions, "may be freely used for any purpose" (Google LLC).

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

def directions(folder, k):
    v = np.concatenate([np.load(f)["v"] for f in sorted(glob.glob(folder + "/[0-9]*.npz"))]).astype(np.float32)
    mean = v.mean(0); _, _, d = np.linalg.svd((v - mean)[np.random.default_rng(1).permutation(len(v))[:20000]], full_matrices=False)
    return v, mean, d[:k]

def train(taught, folder, out, dims=192, steps=24000, size=512):
    d = np.load(taught); texts, t = d["t"], d["v"].astype(np.float32)
    pictures, mean, way = directions(folder, dims)
    want = t @ way.T; want /= np.linalg.norm(want, axis=1, keepdims=True)
    x = torch.tensor(read(texts)); want = torch.tensor(want); held = 4000
    m = Small(dims).to("mps"); o = torch.optim.AdamW(m.parameters(), lr=1.5e-3, weight_decay=0.01, betas=(0.9, 0.98))
    s = torch.optim.lr_scheduler.OneCycleLR(o, 1.5e-3, total_steps=steps, pct_start=0.05)
    gen = torch.Generator().manual_seed(3); start = time.time()
    for n in range(steps):
        i = torch.randint(held, len(x), (size,), generator=gen); a, b = x[i].to("mps"), want[i].to("mps")
        # Drop a letter run now and then, so no single one carries a word.
        a = a * (torch.rand(a.shape, device="mps") > 0.1)
        y = m(a); near = 1 - (y * b).sum(-1).mean()
        # The same sentences must stand in the same order to each other.
        order = F.kl_div(F.log_softmax(y @ b.T * 20, -1), F.softmax(b @ b.T * 20, -1), reduction="batchmean")
        (near + order).backward(); nn.utils.clip_grad_norm_(m.parameters(), 1.0); o.step(); s.step(); o.zero_grad()
        if n % 4000 == 0: print(n, round(near.item(), 4), round(order.item(), 4), f"{time.time()-start:.0f} s", flush=True)
    m.eval()
    with torch.no_grad(): y = torch.cat([m(x[i:i + 500].to("mps")) for i in range(0, held, 500)]).cpu().numpy()
    small = (pictures - mean) @ way.T
    full, cut, mine = (np.argsort(-q @ p.T, 1)[:, :50] for q, p in ((t[:held], pictures), (want[:held].numpy(), small), (y, small)))
    share = lambda a, b, k, w: np.mean([len(set(a[i, :k]) & set(b[i, :w])) / k for i in range(held)])
    print("same direction", (y * want[:held].numpy()).sum(1).mean(), "| the big model's best 5 found in our best 5, 20, 50:",
          "cut", [round(share(full, cut, 5, w), 3) for w in (5, 20, 50)], "small", [round(share(full, mine, 5, w), 3) for w in (5, 20, 50)])
    write(m.cpu(), out); np.savez(out + ".way.npz", mean=mean, way=way); torch.save(m.state_dict(), out + ".pt")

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
    else: train(*sys.argv[2:5])
