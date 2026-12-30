"""readback.py PAGES TOOLS [WORST]: reads every page's two files back with other people's programs and scores
the facts that come out in the right place. TOOLS holds what README.md says to fetch. Nothing gets online."""
import collections, json, logging, re, subprocess, sys
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path
import docx, docx2txt, pypdf
from pdfminer.high_level import extract_text
import linear, plain
pages_dir, tools = Path(sys.argv[1]), Path(sys.argv[2])
worst = int(sys.argv[3]) if len(sys.argv) > 3 else 0
QUIET = ["sandbox-exec", "-p", "(version 1)(allow default)(deny network*)"]
def run(*a):
    r = subprocess.run([*QUIET, *map(str, a)], capture_output=True, text=True)
    if r.returncode: sys.exit(f"{a[0]} {a[1]}: {r.stderr[-1500:]}")
    return r.stdout
pages = {p.stem: json.loads(p.read_text()) for p in sorted(pages_dir.glob("*.json"))}
base = pages_dir.parent / "plain"; base.mkdir(exist_ok=True)

def clean(t):
    t = t.translate({0x2019: "'", 0x201C: "\"", 0x201D: "\""})  # a printed quote is the typed one
    t = re.sub(r"(?<=[-/–])\s*\n\s*", "", t)  # a word broken after its own hyphen is whole
    return re.sub(r"\s+", " ", t).strip()
def bare(t): return re.sub(r"[\W_]+", "", t).lower()

def read_one(f):
    """Every reader that takes one file at a time."""
    logging.disable(logging.ERROR)
    if f.suffix == ".pdf":
        return f.stem, {"poppler": run("pdftotext", f, "-"), "poppler, layout order": run("pdftotext", "-layout", f, "-"), "pdfminer": extract_text(f),
                        "pypdf": "\n".join(p.extract_text() for p in pypdf.PdfReader(f).pages)}
    return f.stem, {"python-docx": "\n".join(p.text for p in docx.Document(f).paragraphs), "docx2txt": docx2txt.process(f), "textutil": run("textutil", "-convert", "txt", "-stdout", f)}

def split(files, n=3): return [files[i::n] for i in range(n)]
def rows(script, *a): return [json.loads(l) for l in run("node", Path(__file__).with_name(script), *a).splitlines()]

def texts(at, files, crowd):
    """Starts everything at once and gathers it: {reader: {page: text}}, and what the two parsers made of it."""
    pdfs, docs, out = sorted(at.glob("*.pdf")), sorted(at.glob("*.docx")), {}
    keep = lambda who, stem, t: out.setdefault(who, {}).__setitem__(stem, t)
    def tika(kind):
        got = at.parent / f"tika-{at.name}-{kind}"
        subprocess.run(["rm", "-rf", got])
        run("java", "-jar", tools / "tika-app.jar", "-t", "-i", at, "-o", got, "-includeFilePat", rf".*\.{kind}$")
        return got
    opened = [crowd.submit(rows, "openresume.mjs", tools / "open-resume", tools / "node_modules", *part) for part in split(pdfs)]
    tikas = {kind: crowd.submit(tika, kind) for kind in ("pdf", "docx")}
    for stem, found in files.map(read_one, pdfs + docs, chunksize=8):
        for who, t in found.items(): keep(who, stem, t)
    raw = at.parent / f"txt-{at.name}"; raw.mkdir(exist_ok=True)
    for stem, t in out["poppler"].items(): (raw / f"{stem}.txt").write_text(t)
    simple = {(r["kind"], r["stem"]): r for part in [crowd.submit(rows, "node_readers.cjs", tools / "node_modules", *x) for x in split(docs + [raw / f"{p.stem}.txt" for p in pdfs])] for r in part.result()}
    for (kind, stem), r in simple.items():
        if kind == "docx": keep("mammoth", stem, r["text"])
    open_resume = {}
    for r in (r for part in opened for r in part.result()): keep("pdf.js", r["stem"], r["text"]); open_resume[r["stem"]] = r["resume"]
    for kind, who in (("pdf", "Tika (PDF)"), ("docx", "Tika (Word)")):
        for f in tikas[kind].result().glob("*.txt"): keep(who, f.name.split(".")[0], f.read_text())
    return out, open_resume, {k: r["parts"] for k, r in simple.items()}

def entries(page):
    held = collections.OrderedDict()
    for f in page["facts"]:
        m = re.match(r"((?:exp|edu|proj|lead|more)-\d+)(?:\.(\w+)|-b-\d+)$", f["spot"])
        if m:
            e = held.setdefault(m[1], {"lines": []})
            if m[2]: e[m[2]] = f["text"]
            else: e["lines"].append(f["text"])
    return held

def told(tally, kind, ok, note):
    tally[kind][0] += ok; tally[kind][1] += 1
    look = tally["styles"].setdefault(note.split("-")[1], [0, 0]); look[0] += ok; look[1] += 1
    if not ok: tally["missed"].append((kind, note))

def score_text(page, text, tally, stem):
    """Our half of the bargain: every fact whole, in order, and each date beside its own job."""
    t = clean(text); low = t.lower()
    for f in page["facts"]: told(tally, "whole", clean(f["text"]).lower() in low, f"{stem} {f['spot']}: {f['text'][:70]}")
    at = 0
    for key, e in entries(page).items():
        spots = {k: low.find(clean(v).lower(), max(0, at - (90 if k in ("start", "end") else 0))) for k, v in e.items() if k != "lines" and v}
        head = [spots[k] for k in ("who", "what", "place") if spots.get(k, -1) >= 0]
        lines = [low.find(clean(l).lower(), at) for l in e["lines"]]
        if not head: continue
        for k in ("start", "end"):
            if k in spots:
                p = spots[k]
                between = [l for l in lines if min(p, head[0]) < l < max(p, head[0])]
                told(tally, "date by its job", p >= 0 and not between and abs(p - head[0]) < 260, f"{stem} {key}.{k}: {t[max(0, head[0] - 30):head[0] + 120]!r}")
        if lines: told(tally, "lines in order", lines == sorted(lines) and lines[0] > head[0], f"{stem} {key}")
        at = max([at, *head, *lines])

def same(a, b): return bool(a) and bool(b) and (bare(a) == bare(b))
def within(a, b): return bool(bare(a)) and bare(a) in bare(b or "")

def score_entries(tally, want, got, stem):
    got = list(got)
    for key, e in want.items():
        def fit(g): return sum((within(e.get("who", ""), g["who"]), within(e.get("what", ""), g["what"]), within(e.get("start", ""), g["dates"]), within(e.get("who", ""), g["what"]), any(within(l, g["lines"]) for l in e["lines"])))
        g = max(got, key=fit, default=None)
        if g is None or not fit(g): g = {"who": "", "what": "", "dates": "", "place": None, "lines": ""}
        else: got.remove(g)
        for k, name in (("who", "employer or school"), ("what", "title or degree")):
            if e.get(k): told(tally, name, within(e[k], g[k]) and len(bare(g[k])) <= len(bare(e[k])) + 30, f"{stem} {key}: {e[k]!r} read as {g[k]!r}")
        for k in ("start", "end"):
            if e.get(k): told(tally, "dates", within(e[k], g["dates"]), f"{stem} {key}: {e[k]!r} read as {g['dates']!r}")
        for l in e["lines"]: told(tally, "lines", within(l, g["lines"]), f"{stem} {key}: {l[:60]!r}")

def score_contact(tally, page, got, stem):
    f = {x["spot"]: x["text"] for x in page["facts"]}
    for k in ("name", "email", "phone", "location"):
        if k in got and f.get(k): told(tally, k, within(f[k], got[k]) and len(got[k]) < len(f[k]) + 40 if k != "location" else within(f[k], got[k]), f"{stem}: {f[k]!r} read as {got[k][:60]!r}")
    if "skills" in got:
        for k, v in f.items():
            if re.match(r"skills-\d+-\d+$", k): told(tally, "skills", within(v, got["skills"]), f"{stem}: {v}")

def fields(page, got, tally, stem):
    want = entries(page)
    score_contact(tally, page, got, stem)
    for part in ("exp", "edu", "proj"):
        if part in got: score_entries(tally, {k: e for k, e in want.items() if k.startswith(part)}, got[part], stem)

def from_linear(r):
    e = lambda x: {"who": x["who"], "what": x["what"], "dates": f"{x['start']} {x['end']}", "lines": " ".join(x["lines"])}
    return {"name": r["name"], "email": r["email"], "phone": r["phone"], "location": r["top"], "skills": r["skills"], **{k: [e(x) for x in r[k]] for k in ("exp", "edu", "proj")}}
def from_open(r):
    p = r["profile"]
    return {"name": p["name"], "email": p["email"], "phone": p["phone"], "location": p["location"], "skills": " ".join(r["skills"]["descriptions"]),
            "exp": [{"who": x["company"], "what": x["jobTitle"], "dates": x["date"], "lines": " ".join(x["descriptions"])} for x in r["workExperiences"]],
            "edu": [{"who": x["school"], "what": x["degree"], "dates": x["date"], "lines": " ".join(x["descriptions"])} for x in r["educations"]]}
def from_simple(page, r, tally, stem):
    score_contact(tally, page, {"name": r.get("name", ""), "email": r.get("email", ""), "phone": r.get("phone", ""), **({"skills": r.get("skills", "")})}, stem)
    for key, e in entries(page).items():
        part = {"exp": "experience", "edu": "education", "proj": "projects"}.get(key.split("-")[0])
        if part:
            for v in [e.get(k) for k in ("who", "what", "start", "end")] + e["lines"]:
                if v: told(tally, f"in {part}", within(v, r.get(part, "")), f"{stem} {key}: {v[:60]!r}")

def tallies(at, files, crowd):
    out = collections.OrderedDict(); new = lambda: collections.defaultdict(lambda: [0, 0], {"missed": [], "styles": {}})
    read, open_resume, simple = texts(at, files, crowd)
    for who, by in read.items():
        a, b = out.setdefault(("text", who), new()), out.setdefault(("fields", f"linear reader on {who}"), new())
        for stem, t in by.items():
            score_text(pages[stem], t, a, stem); fields(pages[stem], from_linear(linear.read(t)), b, stem)
    t = out.setdefault(("fields", "OpenResume (PDF)"), new())
    for stem, r in open_resume.items(): fields(pages[stem], from_open(r), t, stem)
    for kind, name in (("txt", "PDF"), ("docx", "Word")):
        t = out.setdefault(("fields", f"simple-resume-parser ({name})"), new())
        for (k, stem), r in simple.items():
            if k == kind: from_simple(pages[stem], r, t, stem)
    return out

EXTRA = ("missed", "styles")
def share(t):
    good = sum(v[0] for k, v in t.items() if k not in EXTRA); of = sum(v[1] for k, v in t.items() if k not in EXTRA)
    return f"{100 * good / max(of, 1):5.1f}% of {of}"

if __name__ == "__main__":
    for stem, page in pages.items(): plain.write(page, base / stem)
    with ProcessPoolExecutor(6) as files, ThreadPoolExecutor(8) as crowd, ThreadPoolExecutor(2) as both:
        ours, simplest = both.map(lambda at: tallies(at, files, crowd), (pages_dir, base))
    for kind, title in (("text", "Facts whole and in order"), ("fields", "Facts in the right field")):
        print(f"\n{title}: ours, then the same facts set plainly")
        for (k, who), t in ours.items():
            if k != kind: continue
            p = simplest[k, who]
            print(f"  {who:36} {share(t):>18}   {share(p):>18}   " + "  ".join(f"{n} {100 * v[0] / v[1]:.1f}/{100 * p[n][0] / max(p[n][1], 1):.1f}" for n, v in t.items() if n not in EXTRA and v[1]))
            print(" " * 6 + "  ".join(f"{n} {100 * v[0] / v[1]:.1f}/{100 * p['styles'][n][0] / p['styles'][n][1]:.1f}" for n, v in sorted(t["styles"].items())))
    if worst:
        for (k, who), t in ours.items():
            print(f"\n== {who}: {len(t['missed'])} missed"); print("\n".join(f"  {a}: {b}" for a, b in t["missed"][:worst]))
