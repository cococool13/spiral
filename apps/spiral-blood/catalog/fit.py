"""Decides, for every good picture, whether it belongs on a desktop anyone may see, and where its subject is.

    fit.py LOOK_FOLDER BEAUTY.npz OUT.npz      ids, fit, x, y, paper, art; goes on from an OUT.npz that is there

`x` and `y` are where the model that looks at pictures looks, from 0 to 1, so that a crop keeps it.
"""
import glob, os, sys
import numpy as np, torch
from PIL import Image
from transformers import AutoImageProcessor, AutoTokenizer, SiglipModel

MODEL = "google/siglip2-so400m-patch16-256"
GOOD = 1.5 / 3
PAPER = "an old print or drawing on a sheet of paper"  # its margins show more often than not; pack.py looks closer
# How much more than most pictures one may look like these.
NOT_HERE = {0.10: ["a nude person", "a naked woman", "a painting of a nude woman"],
            0.11: ["a dead animal", "a bloody wound", "a corpse"],
            0.125: ["a close-up of a spider", "a close-up of an insect face", "a cockroach"],
            0.13: ["a framed painting hanging on a wall", "a painting in an ornate gold frame"]}

def main(folder, beauty, out):
    b = np.load(beauty)
    f = [np.load(p) for p in sorted(glob.glob(folder + "/[0-9]*.npz"))]
    ids = np.concatenate([p["ids"] for p in f]); v = np.concatenate([p["v"] for p in f]).astype(np.float32)
    keep = v @ b["way"] + b["off"] >= GOOD * 3; ids, v = ids[keep], v[keep]
    model = SiglipModel.from_pretrained(MODEL, dtype=torch.float16, attn_implementation="eager").to("mps").eval()
    words, prepare = AutoTokenizer.from_pretrained(MODEL), AutoImageProcessor.from_pretrained(MODEL)
    fit = np.ones(len(ids), bool)
    def like(*says):
        t = words(list(says), padding="max_length", max_length=64, truncation=True, return_tensors="pt")["input_ids"].to("mps")
        with torch.no_grad(): e = model.text_model(input_ids=t).pooler_output.float(); e = (e / e.norm(dim=-1, keepdim=True)).cpu().numpy()
        return ((v - v.mean(0)) @ e.T).max(1)
    paper = like(PAPER) >= 0.04
    # Painted or drawn. Every painter's own scored above 0.044 but a few, and a namesake's photographs below 0.02.
    art = like("a painting", "an old print or drawing", "a watercolour") - like("a photograph") >= 0.035
    for most, says in NOT_HERE.items():
        near = like(*says); fit &= near < most; print(f"{(near >= most).sum()} like {says[0]}")
    old = dict(np.load(out)) if os.path.exists(out) else {"ids": np.zeros(0, int), "x": np.zeros(0), "y": np.zeros(0)}
    at = {i: r for i, *r in zip(old["ids"].tolist(), old["x"], old["y"])}
    todo = [i for i in ids.tolist() if i not in at and os.path.exists(f"{folder}/small/{i}.jpg")]
    head = model.vision_model.head; grid = (torch.arange(16) + 0.5) / 16
    for n in range(0, len(todo), 64):
        some = todo[n:n + 64]; x = prepare(images=[Image.open(f"{folder}/small/{i}.jpg") for i in some], return_tensors="pt")["pixel_values"].to("mps", torch.float16)
        with torch.no_grad():
            h = model.vision_model(pixel_values=x).last_hidden_state
            a = head.attention(head.probe.repeat(len(some), 1, 1), h, h)[1].float().cpu().reshape(len(some), 16, 16)
        # A few patches with nothing in them always draw the eye of such a model: none counts for more than the 95th in a hundred.
        a = torch.minimum(a, a.flatten(1).quantile(0.95, dim=1)[:, None, None]); a = (a - a.flatten(1).median(dim=1).values[:, None, None]).clamp(min=0)
        a = a / a.sum((1, 2), keepdim=True).clamp(min=1e-9)
        for i, m in zip(some, a): at[i] = (float((m.sum(0) * grid).sum()), float((m.sum(1) * grid).sum()))
    xy = np.array([at.get(i, (0.5, 0.5)) for i in ids.tolist()], np.float32)
    np.savez(out, ids=ids, fit=fit, paper=paper, art=art, x=xy[:, 0], y=xy[:, 1]); print(len(ids), "good,", (~fit).sum(), "not for everyone;", len(todo), "subjects found")

if __name__ == "__main__": main(*sys.argv[1:4])
