"""Lists pictures on Wikimedia Commons that are sharp on a 4K screen, with licence and credit.

    commons.py "Quality images" OUT.jsonl     everything in a category
    commons.py TITLES.txt OUT.jsonl           the files named, one a line

Keeps to Wikimedia's robot policy: one list request at a time and under 200 a minute and it waits whenever Commons asks it to.
"""
import gzip, html, json, os, re, sys, threading, time, urllib.error, urllib.parse, urllib.request

API = "https://commons.wikimedia.org/w/api.php"
AGENT = {"User-Agent": "SpiralCatalog/1.0 (+https://spiralcc.tech)", "Accept-Encoding": "gzip"}
FREE = re.compile(r"^(cc0|cc-zero|pd|public domain|cc[- ]by(-sa)?[- ]\d)", re.I)
asked = 0.0
gate = threading.Event(); gate.set()

def get(url, body=None, tries=6):
    for n in range(tries):
        gate.wait()
        try:
            with urllib.request.urlopen(urllib.request.Request(url, body, AGENT), timeout=40) as r:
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

def pages(which, extra):
    q = dict(action="query", format="json", formatversion=2, maxlag=5, **which, prop="imageinfo", iiprop="size|mime|sha1|url|extmetadata", iiurlwidth=500,
             iiextmetadatafilter="LicenseShortName|LicenseUrl|Artist|ImageDescription|Restrictions|Categories", iiextmetadatalanguage="en", **extra)
    global asked
    time.sleep(max(0, asked + 0.35 - time.time())); asked = time.time()
    raw = get(API, urllib.parse.urlencode(q).encode())  # fifty long names do not fit in an address
    d = json.loads(raw) if raw else {}
    if d.get("error", {}).get("code") == "maxlag": time.sleep(5); return pages(which, extra)
    return d

def main(src, out):
    if src.endswith(".txt"):
        names = open(src).read().splitlines()
        # "at" is ours: it counts the names already asked about.
        ask = lambda at: pages({"titles": "|".join("File:" + n for n in names[at:at + 50])}, {})
        more = lambda d, at: at + 50 if at + 50 < len(names) else None
        first = 0
    else:
        ask = lambda extra: pages(dict(generator="categorymembers", gcmtitle="Category:" + src, gcmtype="file", gcmlimit=50), extra)
        more = lambda d, extra: d.get("continue")
        first = {}
    seen = kept = 0; start = time.time()
    ids = {json.loads(l)["id"] for l in open(out)} if os.path.exists(out) else set()
    # Where the last run stopped.
    mark = out + ".next"
    extra = json.load(open(mark)) if os.path.exists(mark) else first
    with open(out, "a") as f:
        while extra is not None:
            d = ask(extra)
            if not d: sys.exit("Commons stopped answering; run this again to go on")
            for p in d.get("query", {}).get("pages", []):
                seen += 1; r = row(p)
                if r and r["id"] not in ids: ids.add(r["id"]); kept += 1; f.write(json.dumps(r, ensure_ascii=False) + "\n")
            f.flush(); extra = more(d, extra)
            with open(mark, "w") as m: json.dump(extra, m)
    print(f"{seen} seen, {kept} kept in {time.time()-start:.0f} s")

if __name__ == "__main__": main(*sys.argv[1:3])
