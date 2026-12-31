# Reading bench

`score.py ANSWERS OUTPUTS` marks what the app read out of a resume. `test_score.py` breaks outputs on purpose and checks the marks.

`read_folder IN OUT` makes the outputs: from `apps/spiral-blood`, `blood build bench/read -o /tmp/reader`, then `/tmp/reader ANSWERS OUTPUTS`. The first scan a new build reads waits about half a minute while the Mac prepares its text model. Run one at a time when there are scans: the model refuses when it is busy.
The corpus is not in git: `~/.t3/scratch/spiral-resume-corpus/open` (400 to work with) and `hidden` (100, never opened by whoever builds the reader).

What the answers hold, where a page could be read two ways:

- An output is a `resume.Doc`, or `{"doc": Doc, "flags": ["experience.0.title", ...]}`. A flag on a parent covers what is beneath it.
- Text is as printed. A date's `raw` is the printed words; year and month are only there when the page says them. "Since 2019" is a start of 2019 and an end with `present` and no `raw`.
- One date alone counts at either end.
- Two jobs under one company name each carry that company and its place.
- A job told as a paragraph has one bullet. A heading like Certifications, Languages, Publications or Volunteering is an extra, under its own title. Awards and Leadership are not.
- `headline` is filled when the page has one and counted apart, because `resume.Doc` says it is never parsed.
- "ada (at) example (dot) com" scores the same as the address.

- Not in the answers: page numbers, "References available on request", initials in a picture, "last updated" lines, and labels such as "Email:".
- Skills under a heading of another name ("Tools & Methods") are skills.

`corpus/` makes the files, 430 of the 500 from made-up people and 70 from openly licensed templates:

- `career.py` holds the notation, dates and headings; `careers/` the people. `flow.py` turns one into page blocks.
- `html_pages.py`, `words_docx.py` and `plain.py` draw them. `more.py` lists the other producers: `tex.py` (tectonic), `typ.py`, `pdfs.py`, and `tools.py` with `draw.mjs` and `draw.swift`. `scan.py` ages a page.
- `published.py` reads the answers for published templates from `published/`, taking the long text from the file itself.
- `check.py` fails a file when an answer cannot be read in it, a drawn letter is gone, or words run off the page or over each other.
- `plan.py` deals careers to layouts for both sets, and `build.py PLAN OUT` makes the files.
- A new set needs only `SET/source/careers/*.txt` and `SET/source/layouts.py` (its layouts, headings, and entry styles added to `flow.STYLES`): `plan.py SET SIZE SEED`, then `build.py SET/source/plan.json SET`. It takes nothing from the careers and layouts here.

The hidden careers, layouts and answers are only in `hidden/source`, never in git.
It needs Python 3.12 with pillow, numpy, python-docx, pymupdf, reportlab, fpdf2, typst and playwright; `TECTONIC`; and `NODE_PATH` to pdfkit, docx, react and @react-pdf/renderer.
