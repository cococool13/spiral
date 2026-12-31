"""Fetches the small copy of every listed picture, for look.py: one connection to each source, at its own pace.

    bring.py RAW LIST.jsonl...      RAW gets ID.jpg; goes on from what is there

A source that fails six times in a row, or says to wait for more than ten minutes, is left alone until the
next run, and the others go on. With a nearly full disk all wait until there is room.
"""
import http.client, io, json, os, shutil, sys, threading, time, urllib.parse
from PIL import Image
from commons import AGENT
from sources import PACE

KEEP = 8e9  # bytes left free on the disk
ROOM = 5e8  # and so much more before it goes on

def one(source, rows, raw):
    line, bad, got, at = {}, 0, 0, 0.0; pace = PACE[source]
    for r in rows:
        to = f"{raw}/{r['id']}.jpg"
        if os.path.exists(to) or os.path.exists(to + ".gone"): continue
        if shutil.disk_usage(raw).free < KEEP:
            print(source, "waits: the disk is nearly full", flush=True)
            while shutil.disk_usage(raw).free < KEEP + ROOM: time.sleep(60)
        u = urllib.parse.urlsplit(r["thumb"]); time.sleep(max(0, at + pace - time.time())); at = time.time()
        try:
            for _ in range(3):  # the Met keeps its small copies on a second host
                c = line.get(u.netloc) or line.setdefault(u.netloc, http.client.HTTPSConnection(u.netloc, timeout=40))
                c.request("GET", u.path + ("?" + u.query if u.query else ""), headers={"User-Agent": AGENT["User-Agent"]}); a = c.getresponse(); b = a.read()
                if a.status not in (301, 302, 307, 308): break
                u = urllib.parse.urlsplit(urllib.parse.urljoin(u.geturl(), a.headers.get("Location", "")))
                if u.scheme != "https": break
        except (OSError, http.client.HTTPException): line.pop(u.netloc, None); a = None
        if a and a.status == 200:
            try:
                i = Image.open(io.BytesIO(b)); i.load(); i = i.convert("RGB"); i.thumbnail((720, 720)) if i.width > 720 else None
                i.save(to + ".part", "JPEG", quality=88); os.replace(to + ".part", to); bad = 0; got += 1
            except (OSError, ValueError): open(to + ".gone", "w").close()
        elif a and a.status in (400, 403, 404, 410, 501) and bad < 5: open(to + ".gone", "w").close(); bad += 1
        else:
            bad += 1; wait = a.headers.get("Retry-After", "") if a else ""; wait = int(wait) if wait.isdigit() else 5 * 2 ** bad
            if bad >= 6 or wait > 600: print(source, "stops:", a.status if a else "no answer", flush=True); break
            at = time.time() + wait
        if got and got % 500 == 0: print(source, got, flush=True)
    print(source, got, "fetched", flush=True)

def main(raw, *lists):
    os.makedirs(raw, exist_ok=True); rows = {}
    for f in lists:
        for r in map(json.loads, open(f)): rows.setdefault(r["source"], []).append(r)
    ts = [threading.Thread(target=one, args=(s, r, raw)) for s, r in rows.items()]
    for t in ts: t.start()
    for t in ts: t.join()

if __name__ == "__main__": main(*sys.argv[1:])
