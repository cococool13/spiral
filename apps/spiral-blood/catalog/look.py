"""Looks at every listed picture once: fetches its small copy, turns it into numbers a search can
compare, and keeps a smaller copy of the promising ones for judging by eye.

    look.py IN.jsonl FOLDER BEAUTY.npz [--follow | --raw RAW]     FOLDER gets NNNN.npz (ids, vectors), small/ID.jpg
                                               and, for the good ones, copies/ID.webp for the app

With --raw it asks nobody: bring.py and reads.swift have filled RAW, and what is around a picture is cut off
(edges.py) or the picture left out. NNNN.npz then says in `box` which part was kept.

Two pictures at a time, as Wikimedia asks. Stop it and start it whenever: it goes on from where it was. It
stops by itself when the disk is nearly full.
"""
import collections, fcntl, glob, http.client, io, json, os, queue, shutil, sys, threading, time, urllib.parse
import numpy as np, torch
from PIL import Image
from transformers import AutoImageProcessor, SiglipVisionModel
sys.path.insert(0, os.path.dirname(__file__))
import edges
from commons import AGENT
from copies import save as copy
from sources import PARTS, SKY

MODEL = "google/siglip2-so400m-patch16-256"
SIDE, BATCH, SHARD = 288, 32, 1024
hold = [0.0]

def alone():
    """Waits until nothing else here is fetching pictures. The two connections are for all of us together."""
    global turn
    turn = open(os.path.join(os.path.dirname(__file__), "../build/catalog/fetching"), "w"); fcntl.flock(turn, fcntl.LOCK_EX)

def fetch(todo, done):
    lines = {}
    while (r := todo.get()) is not None:
        u = urllib.parse.urlsplit(r["thumb"]); image = None
        for n in range(6):
            time.sleep(max(0, hold[0] - time.time()))
            try:
                c = lines.get(u.netloc) or lines.setdefault(u.netloc, http.client.HTTPSConnection(u.netloc, timeout=30))
                c.request("GET", u.path, headers={"User-Agent": AGENT["User-Agent"]}); a = c.getresponse(); b = a.read()
                if a.status == 200: image = Image.open(io.BytesIO(b)).convert("RGB"); break
                if a.status not in (429, 500, 502, 503, 504): break
                wait = a.headers.get("Retry-After", ""); hold[0] = time.time() + (int(wait) if wait.isdigit() else 5 * 2 ** n)
            except Exception: lines.pop(u.netloc, None); time.sleep(1 + n)
        done.put((r, image))
    done.put(None)

def words(raw):
    """What reads.swift found written in each picture in RAW. One it has not read yet is not in here."""
    return {int(os.path.basename(p).split(".")[0]): w.strip() for p, _, w in (l.partition("\t") for l in open(raw + "/words.tsv"))}

def load(todo, done, raw, said, out):
    while (r := todo.get()) is not None:
        i = r["id"]
        if i not in said: continue
        if said[i]: out["words"] += 1; continue
        try: image = Image.open(f"{raw}/{i}.jpg").convert("RGB")
        except OSError: out["damaged"] += 1; continue
        if r["source"] in SKY: box = (0, 0, 1, 1) if edges.whole(image) else None
        else: box = edges.inside(image)
        if box and r["source"] in PARTS: box = (box[0] + edges.RIM, box[1] + edges.RIM, box[2] - edges.RIM, box[3] - edges.RIM)
        elif box and (box != (0, 0, 1, 1) or r["source"] not in SKY and edges.rough(image)): box = None
        if not box: out["edges"] += 1; continue
        w, h = image.size; r["box"] = box; done.put((r, image.crop((round(box[0] * w), round(box[1] * h), round(box[2] * w), round(box[3] * h)))))
    done.put(None)

def main(src, folder, beauty, follow, raw=None):
    out = collections.Counter(); alone() if not raw else None; taste = dict(np.load(beauty))
    for d in ("small", "copies"): os.makedirs(f"{folder}/{d}", exist_ok=True)
    seen = {int(i) for f in glob.glob(folder + "/[0-9]*.npz") for i in np.load(f)["ids"]}
    model = SiglipVisionModel.from_pretrained(MODEL, dtype=torch.float16).to("mps").eval(); prepare = AutoImageProcessor.from_pretrained(MODEL)
    todo, done = queue.Queue(256), queue.Queue(256)
    def feed():
        with open(src) as f:
            while True:
                at = f.tell(); l = f.readline()
                if l.endswith("\n"):
                    r = json.loads(l)
                    if r["id"] not in seen and r["thumb"]: seen.add(r["id"]); todo.put(r)
                elif follow and time.time() - os.path.getmtime(src) < 900: f.seek(at); time.sleep(2)
                else: break
        todo.put(None); todo.put(None)
    work = (load, (todo, done, raw, words(raw), out)) if raw else (fetch, (todo, done))
    for f, a in ((feed, ()), work, work): threading.Thread(target=f, args=a, daemon=True).start()
    ids, vs, boxes, batch, ended, start, total, lost = [], [], [], [], 0, time.time(), 0, 0
    shard = len(glob.glob(folder + "/[0-9]*.npz"))
    def flush():
        if not batch: return
        with torch.no_grad():
            x = prepare(images=[i for _, i in batch], return_tensors="pt")["pixel_values"].to("mps", torch.float16)
            o = model(pixel_values=x).pooler_output.float(); o = (o / o.norm(dim=-1, keepdim=True)).cpu().numpy()
        vs.append(o.astype(np.float16)); ids.extend(r["id"] for r, _ in batch); boxes.extend(r.get("box", (0, 0, 1, 1)) for r, _ in batch)
        for (r, i), worth in zip(batch, o @ taste["way"] + taste["off"]):
            if worth < 1.2: continue
            if worth >= 1.5: copy(i, f"{folder}/copies/{r['id']}.webp")
            i.thumbnail((SIDE, SIDE)); i.save(f"{folder}/small/{r['id']}.jpg", quality=72)
        batch.clear()
    def save():
        nonlocal shard
        if ids: np.savez(f"{folder}/{shard:04d}.npz", ids=np.array(ids), v=np.concatenate(vs), box=np.array(boxes, np.float32)); shard += 1; ids.clear(); vs.clear(); boxes.clear()
    while ended < 2:
        try: d = done.get(timeout=20)
        except queue.Empty: continue
        if d is None: ended += 1; continue
        if d[1] is None: lost += 1; continue
        batch.append(d); total += 1
        if len(batch) == BATCH: flush()
        if len(ids) >= SHARD:
            save()
            if shutil.disk_usage(folder).free < 4e9: sys.exit("The disk is nearly full; run this again to go on")
        if total % 1000 == 0: print(f"{total} looked at, {lost} lost, {total/(time.time()-start):.1f} a second", flush=True)
    flush(); save(); print(f"{total} looked at, {lost} lost, {total/(time.time()-start):.1f} a second", dict(out))

if __name__ == "__main__": main(*sys.argv[1:4], "--follow" in sys.argv, sys.argv[-1] if "--raw" in sys.argv else None)
