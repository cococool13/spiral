"""Gets the small copy of every picture on the shelf that the app shows, ready for groups.py.

    copies.py SHELF.bin LOOK_FOLDER OUT LIST.jsonl...      goes on from what is in OUT

The band is 168 points high, so on a sharp screen a picture needs 336 pixels: 500 across for most, which is
what Commons makes. Copies of 288 across, kept for judging by eye, look soft there. One of 448 is close
enough to use without asking. WebP at 60 is as true to the picture as AVIF or a third smaller than JPEG,
and decodes in half AVIF's time.
"""
import io, json, os, queue, shutil, struct, sys, threading
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageCms

SHARP = 448

def ids_on(shelf):
    b = open(shelf, "rb").read(); n, d = struct.unpack("<2I", b[8:16]); at = 64 + (n * (d + 1) + 3) // 4 * 4; more = 0
    if b[:8] == b"SPSHELF3": files = struct.unpack("<I", b[16:20])[0]; more = n * 4 + files * 16
    o = struct.unpack(f"<{n + 1}I", b[at:at + 4 * n + 4]); t = at + 4 * n + 4 + more
    return [int(b[t + a:t + z].split(b"\t", 2)[1]) for a, z in zip(o, o[1:])]

def save(image, to):
    # The profile goes, so the colours have to be sRGB's.
    if p := image.info.get("icc_profile"):
        try: image = ImageCms.profileToProfile(image, ImageCms.ImageCmsProfile(io.BytesIO(p)), ImageCms.createProfile("sRGB"))
        except (ImageCms.PyCMSError, OSError): pass  # a damaged profile, or a grey one on what is now RGB
    image.info.clear(); image.save(to + ".part", "WEBP", quality=60, method=4); os.replace(to + ".part", to)

def main(shelf, look, out, *lists):
    os.makedirs(out, exist_ok=True); want = [i for i in ids_on(shelf) if not os.path.exists(f"{out}/{i}.webp")]; ask = []
    def local(i):
        try: image = Image.open(f"{look}/small/{i}.jpg")
        except OSError: return ask.append(i)
        if max(image.size) < SHARP: return ask.append(i)
        save(image.convert("RGB"), f"{out}/{i}.webp")
    with ThreadPoolExecutor(6) as pool: list(pool.map(local, want))
    print(f"{len(want)} wanted, {len(want) - len(ask)} were here, {len(ask)} to ask Commons for", flush=True)
    if away := [i for i in ask if i >> 31]: print(len(away), "are not from Commons: look.py --raw makes those"); ask = [i for i in ask if not i >> 31]
    if not ask or "--here" in sys.argv: return
    from look import alone, fetch
    alone()
    ask = set(ask); todo, done = queue.Queue(), queue.Queue(64); ended = got = 0
    for f in lists:
        for r in map(json.loads, open(f)):
            if r["id"] in ask and r["thumb"]: ask.discard(r["id"]); todo.put(r)
    todo.put(None); todo.put(None)
    for _ in range(2): threading.Thread(target=fetch, args=(todo, done), daemon=True).start()
    while ended < 2:
        d = done.get()
        if d is None: ended += 1; continue
        if d[1] is None: continue
        save(d[1], f"{out}/{d[0]['id']}.webp"); got += 1
        if got % 1000 == 0:
            print(got, "fetched", flush=True)
            if shutil.disk_usage(out).free < 8e9: sys.exit("The disk is nearly full; run this again to go on")
    print(got, "fetched")

if __name__ == "__main__": main(*(a for a in sys.argv[1:] if a != "--here"))
