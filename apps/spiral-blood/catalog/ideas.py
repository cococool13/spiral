"""Finds the pictures for each idea in ideas.txt, by what is in them, and draws some to be judged by eye.

    ideas.py LOOK_FOLDER SHELF.bin OUT.json SHEETS_FOLDER      OUT gets every idea's 200 closest pictures, closest first

An idea is a name and a few ways to say what its pictures look like, split by bars.
"""
import glob, json, os, random, sys
import numpy as np, torch
from PIL import Image, ImageDraw, ImageOps
from transformers import AutoTokenizer, SiglipTextModel
from copies import ids_on

MODEL, MANY, SHOWN, ROWS = "google/siglip2-so400m-patch16-256", 200, 32, 9

def main(look, shelf, out, sheets):
    ideas = [l.rstrip("\n").split("|") for l in open(os.path.join(os.path.dirname(__file__), "ideas.txt")) if l.strip()]
    files = [np.load(f) for f in sorted(glob.glob(look + "/[0-9]*.npz"))]; ids = np.concatenate([f["ids"] for f in files]); v = np.concatenate([f["v"] for f in files]).astype(np.float32)
    on = np.isin(ids, ids_on(shelf)); ids, at = np.unique(ids[on], return_index=True); v = v[on][at] - v.mean(0)
    words = AutoTokenizer.from_pretrained(MODEL); model = SiglipTextModel.from_pretrained(MODEL, dtype=torch.float16).to("mps").eval()
    def way(says):
        t = words(says, padding="max_length", max_length=64, truncation=True, return_tensors="pt")["input_ids"].to("mps")
        with torch.no_grad(): e = model(input_ids=t).pooler_output.float().cpu().numpy()
        return e / np.linalg.norm(e, axis=1, keepdims=True)
    found = {}; pick = random.Random(1)
    for name, *says in ideas:
        s = (v @ way([x.lower() for x in says]).T).max(1); o = np.argsort(-s)[:MANY]; found[name] = [int(i) for i in ids[o]]
        print(f"{s[o[0]]:.3f} {s[o[99]]:.3f} {s[o[-1]]:.3f}  {name}")
    json.dump(found, open(out, "w")); os.makedirs(sheets, exist_ok=True); W, H = 116, 76
    for n in range(0, len(ideas), ROWS):
        page = Image.new("RGB", (16 * W, ROWS * (2 * H + 14))); d = ImageDraw.Draw(page)
        for r, (name, *_) in enumerate(ideas[n:n + ROWS]):
            y = r * (2 * H + 14); d.text((3, y + 1), f"{n + r} {name}", fill="white")
            for k, i in enumerate(pick.sample(found[name], SHOWN)):
                try: page.paste(ImageOps.fit(Image.open(f"{look}/small/{i}.jpg").convert("RGB"), (W - 2, H - 2)), (k % 16 * W, y + 13 + k // 16 * H))
                except OSError: pass
        page.save(f"{sheets}/{n // ROWS}.jpg", quality=85)

if __name__ == "__main__": main(*sys.argv[1:5])
