"""Builds the resume corpus: python build.py plan.json out/ [id ...]

Each plan row is {id, career, layout, scan, seed}. A row always makes the same words and the same answers."""
import csv
import json
import random
import sys
import tempfile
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
    ext = dict(html="pdf", docx="docx", text=spec.get("ext", "txt")).get(spec["make"], "pdf")
    path = folder / f"{row['id']}.{ext}"
    target = Path(tempfile.mkdtemp()) / "clean.pdf" if row.get("scan") else path
    if spec["make"] == "html":
        page = browser.new_page()
        page.set_content(html_pages.page(f, dict(spec, lang=c["lang"])))
        page.pdf(path=str(target), prefer_css_page_size=True, print_background=True)
        page.close()
    elif spec["make"] == "docx":
        words_docx.write(f, spec, target)
    elif spec["make"] == "text":
        target.write_text(plain.write(f, spec), encoding=spec.get("encoding", "utf-8"))
    else:
        spec["make"](v, f, spec, target)
    answers = career.truth(v)
    if ext == "pdf":
        text, pages, off = check.pdf_text(target)
    else:
        text, pages, off = (check.docx_text(target) if ext == "docx" else target.read_text()), 0, []
    faults = [("off the page", off)] if off else []
    faults += check.missing(answers, text)
    lost = check.extra_letters(flow.words(f), text)[1] if spec.get("exact", True) else ""
    if lost:
        faults.append(("letters not drawn", lost))
    if row.get("scan"):
        import scan
        scan.scan(target, path, row["scan"], row["seed"])
        target.unlink()
        target.parent.rmdir()
    return path, answers, pages, faults


def main():
    plan, out, only = json.loads(Path(sys.argv[1]).read_text()), Path(sys.argv[2]), set(sys.argv[3:])
    out.mkdir(parents=True, exist_ok=True)
    held = out / "source"  # the hidden set brings its own careers and layouts
    people = careers([HERE / "careers"] + [held / "careers"])
    specs, bad = layouts(held), 0
    from playwright.sync_api import sync_playwright
    shell = sorted(Path.home().glob("Library/Caches/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell"))[-1]
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=str(shell))
        for row in plan:
            if only and row["id"] not in only or not row.get("career"):
                continue
            path, answers, pages, faults = draw(row, people[row["career"]], specs[row["layout"]], out, browser)
            path.with_suffix(".json").write_text(json.dumps(answers, ensure_ascii=False, indent=1) + "\n")
            row["pages"] = pages
            if faults:
                bad += 1
                print(row["id"], row["career"], row["layout"], faults[:4])
        browser.close()
    print(f"{len(plan)} planned, {bad} with faults")
    with open(out / "manifest.csv", "w", newline="") as h:
        w = csv.writer(h)
        w.writerow(["id", "file", "origin", "licence", "url", "layout_kind", "layout", "producer", "career", "career_kind", "language", "pages"])
        for row in plan:
            if not row.get("career"):
                w.writerow([row[k] for k in ("id", "file", "origin", "licence", "url", "layout_kind", "layout", "producer", "career", "career_kind", "language", "pages")])
                continue
            c, spec = people[row["career"]], specs[row["layout"]]
            file = next(p.name for p in out.glob(row["id"] + ".*") if p.suffix != ".json")
            w.writerow([row["id"], file, "made up for this corpus", "own work", "", "scan" if row.get("scan") else spec["kind"], row["layout"] + ("+" + row["scan"] if row.get("scan") else ""),
                        spec["producer"], row["career"], c["kind"], c["lang"], row.get("pages", "")])


if __name__ == "__main__":
    main()
