"""Builds the resume corpus: python build.py plan.json out/ [id ...]

Each plan row is {id, career, layout, scan, seed}, or a published file with where it is `from`. A row always makes the same words and the same answers."""
import csv
import json
import random
import shutil
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import career
import check
import flow
import html_pages
import plain
import words_docx

HERE = Path(__file__).parent


def layouts(held=None):
    """Every layout by name. `held` is a folder with a layouts.py of ones kept out of the open set."""
    if held and (held / "layouts.py").exists():
        import importlib
        import runpy
        for module, table, make in runpy.run_path(str(held / "layouts.py"))["TABLES"]:
            m = importlib.import_module(module)
            getattr(m, table).update(make(*(getattr(html_pages, k) for k in ("DARK", "FULL", "SANS", "SERIF", "two"))))
    out = {}
    for name, spec in html_pages.SINGLE.items():
        out[name] = dict(spec, make="html", kind="single-column", producer="Chromium")
    for name, spec in html_pages.DOUBLE.items():
        out[name] = dict(spec, make="html", kind="two-column", producer="Chromium", cols=True)
    for name, spec in words_docx.DOCX.items():
        out[name] = dict(spec, make="docx", kind="word", producer="python-docx")
    for name, spec in plain.TEXT.items():
        out[name] = dict(spec, make="text", kind="plain-text", producer="typed text")
    try:
        import more
        out.update(more.layouts())
    except ImportError:
        pass
    return out


def careers(folders):
    return {c["id"]: c for d in folders for p in sorted(Path(d).glob("*.txt")) for c in career.parse(p.read_text())}


def draw(row, c, spec, folder, browser):
    """Writes the file. Returns its path and its answers, or None when the words on the page do not match."""
    rng = random.Random(row["seed"])
    v = career.view(c, rng, dict(spec, whole=row.get("whole", False)))
    f = flow.flow(v, spec)
    ext = spec.get("ext", "txt") if spec["make"] == "text" else "docx" if spec["kind"] == "word" else "pdf"
    path = folder / f"{row['id']}.{ext}"
    target = Path(tempfile.mkdtemp()) / "clean.pdf" if row.get("scan") else path
    if spec["make"] == "html":
        page = browser.new_page()
        page.set_content(html_pages.page(f, dict(spec, lang=c["lang"])))
        page.pdf(path=str(target), prefer_css_page_size=True, print_background=True, **html_pages.running(v, spec))
        page.close()
    elif spec["make"] == "docx":
        words_docx.write(f, spec, target)
    elif spec["make"] == "text":
        target.write_text(plain.write(f, spec), encoding=spec.get("encoding", "utf-8"))
    else:
        spec["make"](v, f, spec, target)
    answers = career.truth(v)
    if ext == "pdf":
        text, off = check.pdf_text(target)
    else:
        text, off = (check.docx_text(target) if ext == "docx" else target.read_text()), []
    faults = [("off the page or on other words", off)] if off else []
    faults += check.missing(answers, text)
    lost = check.extra_letters(flow.words(f), text)[1] if spec.get("exact", True) else ""
    if lost:
        faults.append(("letters not drawn", lost))
    if row.get("scan"):
        import scan
        scan.scan(target, path, row["scan"], row["seed"])
        target.unlink()
        target.parent.rmdir()
    return path, answers, faults


def batch(rows, out):
    """Makes some of the files with a browser of its own. Returns the faults."""
    people, specs, bad = careers([HERE / "careers", out / "source" / "careers"]), layouts(out / "source"), []
    from playwright.sync_api import sync_playwright
    shell = sorted(Path.home().glob("Library/Caches/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell"))[-1]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(shell))
        for row in rows:
            path, answers, faults = draw(row, people[row["career"]], specs[row["layout"]], out, browser)
            path.with_suffix(".json").write_text(json.dumps(answers, ensure_ascii=False, indent=1) + "\n")
            if faults:
                bad.append((row["id"], row["career"], row["layout"], faults[:4]))
        browser.close()
    return bad


def pages(path):
    if path.suffix != ".pdf":
        return ""
    import pymupdf
    with pymupdf.open(path) as d:
        return len(d)


def main():
    plan, out, only = json.loads(Path(sys.argv[1]).read_text()), Path(sys.argv[2]), set(sys.argv[3:])
    out.mkdir(parents=True, exist_ok=True)
    todo = [r for r in plan if not only or r["id"] in only]
    for row in todo:  # a published file comes with its answers, from published.py
        if "from" in row and Path(row["from"]).exists():
            for tail in (Path(row["file"]).suffix, ".json"):
                shutil.copyfile(Path(row["from"]).with_suffix(tail), out / (row["id"] + tail))
    made = [r for r in todo if "from" not in r]
    n = min(6, len(made) or 1)
    with ProcessPoolExecutor(n) as pool:
        bad = [x for b in pool.map(batch, [made[i::n] for i in range(n)], [out] * n) for x in b]
    for x in bad:
        print(*x)
    print(f"{len(todo)} files, {len(bad)} with faults")
    people, specs = careers([HERE / "careers", out / "source" / "careers"]), layouts(out / "source")  # the hidden set brings its own
    with open(out / "manifest.csv", "w", newline="") as h:
        w = csv.DictWriter(h, "id file origin licence url layout_kind layout producer career career_kind language pages".split(), extrasaction="ignore")
        w.writeheader()
        for row in plan:
            file = next((p for p in out.glob(row["id"] + ".*") if p.suffix != ".json"), None)
            if not file:
                continue
            if "from" not in row:
                c, spec, scan = people[row["career"]], specs[row["layout"]], row.get("scan")
                row = dict(row, origin="made up for this corpus", licence="own work", url="", layout_kind="scan" if scan else spec["kind"],
                           layout=row["layout"] + ("+" + scan if scan else ""), producer=spec["producer"], career_kind=c["kind"], language=c["lang"])
            w.writerow(dict(row, file=file.name, pages=pages(file)))


if __name__ == "__main__":
    main()
