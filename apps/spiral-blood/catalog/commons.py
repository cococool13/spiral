"""Lists Wikimedia Commons Quality pictures that are sharp on a 4K screen, with licence and credit.

    commons.py list OUT.jsonl [--sample N]

Keeps to Wikimedia's robot policy: one list request at a time and under 200 a minute and it waits whenever Commons asks it to.
"""
import gzip, html, json, os, random, re, sys, threading, time, urllib.error, urllib.parse, urllib.request

API = "https://commons.wikimedia.org/w/api.php"
AGENT = {"User-Agent": "SpiralCatalog/1.0 (+https://spiralcc.tech)", "Accept-Encoding": "gzip"}
FREE = re.compile(r"^(cc0|cc-zero|pd|public domain|cc[- ]by(-sa)?[- ]\d)", re.I)
asked = 0.0
gate = threading.Event(); gate.set()

def get(url, tries=6):
    for n in range(tries):
        gate.wait()
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=40) as r:
                b = r.read()
                return gzip.decompress(b) if r.headers.get('Content-Encoding') == 'gzip' else b
        except urllib.error.HTTPError as e:
            if e.code not in (429, 500, 502, 503, 504): return None
            wait = e.headers.get("Retry-After", "")
            gate.clear(); time.sleep(int(wait) if wait.isdigit() else 5 * 2 ** n); gate.set()
        except OSError:
            time.sleep(2 ** n)
    return None

def plain(s): return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", s or ""))).strip()

def row(p):
    i = (p.get("imageinfo") or [None])[0]
    if not i or i["mime"] not in ("image/jpeg", "image/png", "image/webp"): return None
    w, h = i["width"], i["height"]
    # Sharp on 4K: a 16:9 cut has at least 3840 real pixels across.
    if min(w, h * 16 / 9) < 3840: return None
    m = {k: v["value"] for k, v in i.get("extmetadata", {}).items()}
    licence = plain(m.get("LicenseShortName"))
    if not FREE.match(licence): return None
    by = plain(m.get("Artist"))
    if not by: return None
    # A picture under personality or trademark limits is not ours to hang.
    if plain(m.get("Restrictions")): return None
    return dict(id=p["pageid"], title=p["title"][5:], w=w, h=h, sha1=i["sha1"], by=by[:200], licence=licence,
                licence_url=m.get("LicenseUrl", ""), page=i["descriptionurl"], text=plain(m.get("ImageDescription"))[:600],
                cats=m.get("Categories", ""), thumb=i.get("thumburl"))

def pages(extra):
    q = dict(action="query", format="json", formatversion=2, maxlag=5, generator="categorymembers", gcmtitle="Category:Quality images",
             gcmtype="file", gcmlimit=50, prop="imageinfo", iiprop="size|mime|sha1|url|extmetadata", iiurlwidth=500,
             iiextmetadatafilter="LicenseShortName|LicenseUrl|Artist|ImageDescription|Restrictions|Categories", iiextmetadatalanguage="en", **extra)
    global asked
    time.sleep(max(0, asked + 0.35 - time.time())); asked = time.time()
    raw = get(API + "?" + urllib.parse.urlencode(q))
    d = json.loads(raw) if raw else {}
    if d.get("error", {}).get("code") == "maxlag": time.sleep(5); return pages(extra)
    return d

def list_(out, sample):
    seen = kept = 0; start = time.time()
    ids = {json.loads(l)["id"] for l in open(out)} if os.path.exists(out) else set()
    with open(out, "a") as f:
        # Where the last run stopped.
        mark = out + ".next"
        extra = json.load(open(mark)) if os.path.exists(mark) and not sample else {}
        while True:
            if sample: extra = {"gcmsort": "timestamp", "gcmdir": "desc", "gcmstart": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(random.uniform(1.25e9, 1.79e9)))}
            d = pages(extra)
            for p in d.get("query", {}).get("pages", []):
                seen += 1; r = row(p)
                if r and r["id"] not in ids: ids.add(r["id"]); kept += 1; f.write(json.dumps(r, ensure_ascii=False) + "\n")
            f.flush()
            if sample and kept >= sample: break
            if not sample:
                if not d: sys.exit("Commons stopped answering; run this again to go on")
                if "continue" not in d: break
                extra = d["continue"]
                with open(mark, "w") as m: json.dump(extra, m)
    print(f"looked at {seen}, kept {kept} in {time.time()-start:.0f} s")

if __name__ == "__main__":
    a = sys.argv
    list_(a[2], int(a[4]) if len(a) > 4 else 0)
