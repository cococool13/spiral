"""Puts the group files a shelf names on our host, those that are not there yet. Run it before the shelf ships.

    upload.py SHELF.bin GROUPS      goes on from what is there; nothing on the host is changed or deleted

Uses the `cf` tool and whoever is signed in to it. Cloudflare takes 1,200 requests in five minutes from the
whole account and one `cf` call can be two, so this stays at about half and leaves the rest to other projects.
"""
import json, struct, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor

BUCKET, A_SECOND = "spiral-pictures", 1.2
gate, next_at = threading.Lock(), [0.0]

def cf(*args):
    with gate: at = max(time.time(), next_at[0]); next_at[0] = at + 1 / A_SECOND
    time.sleep(max(0, at - time.time()))
    return subprocess.run(["cf", "r2", "objects", *args, "--bucket-name", BUCKET, "--quiet"], capture_output=True, text=True)

def named(shelf):
    b = open(shelf, "rb").read(); assert b[:8] == b"SPSHELF3"
    n, d, files = struct.unpack("<3I", b[8:20]); at = 64 + (n * (d + 1) + 3) // 4 * 4 + (n + 1) * 4 + n * 4
    return [b[at + k * 16:at + k * 16 + 16].hex() for k in range(files)]

def there():
    out, last = set(), []
    while True:
        r = cf("list", "--per-page", "1000", *(["--start-after", last[-1]] if last else []))
        if r.returncode: sys.exit(r.stderr or r.stdout)
        last = [o["key"] for o in json.loads(r.stdout)]; out.update(last)
        if len(last) < 1000: return out

def main(shelf, folder):
    have = there(); todo = [n for n in named(shelf) if n not in have]; failed = []
    print(f"{len(have)} on the host, {len(todo)} to send", flush=True)
    def put(name):
        kind = "text/plain; charset=utf-8" if name == "NOTICE.txt" else "application/octet-stream"
        for wait in (10, 60, 300, 0):
            r = cf("put", name, "--file", f"{folder}/{name}", "--content-type", kind)
            if r.returncode == 0: return
            if wait: print(name, (r.stderr or r.stdout).strip()[:200], flush=True); time.sleep(wait)
        failed.append((name, (r.stderr or r.stdout)[:200]))
    with ThreadPoolExecutor(20) as pool:
        for k, _ in enumerate(pool.map(put, ["NOTICE.txt", *todo]), 1):
            if k % 500 == 0: print(k, "sent", flush=True)
    print(f"{len(todo) - len(failed)} sent, {len(failed)} failed"); [print(*f) for f in failed[:5]]
    sys.exit(bool(failed))

if __name__ == "__main__": main(*sys.argv[1:3])
