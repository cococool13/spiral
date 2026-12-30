# Reading bench

`score.py ANSWERS OUTPUTS` marks what the app read out of a resume. `test_score.py` breaks outputs on purpose and checks the marks.
The corpus is not in git: `~/.t3/scratch/spiral-resume-corpus/open` (400 to work with) and `hidden` (100, never opened by whoever builds the reader).

What the answers hold, where a page could be read two ways:

- An output is a `resume.Doc`, or `{"doc": Doc, "flags": ["experience.0.title", ...]}`. A flag on a parent covers what is beneath it.
- Text is as printed. A date's `raw` is the printed words; year and month are only there when the page says them. "Since 2019" is a start of 2019 and an end with `present` and no `raw`.
- One date alone counts at either end.
- Two jobs under one company name each carry that company and its place.
- A job told as a paragraph has one bullet. A heading like Certifications, Languages, Publications or Volunteering is an extra, under its own title. Awards and Leadership are not.
- `headline` is filled when the page has one and counted apart, because `resume.Doc` says it is never parsed.
- "ada (at) example (dot) com" scores the same as the address.

`corpus/` makes the files: `career.py` (made-up people and dates), `flow.py` (the page as blocks), one module per producer, `scan.py`, `check.py` (every answer must be readable in the file, and every drawn letter present), `build.py PLAN OUT`.
