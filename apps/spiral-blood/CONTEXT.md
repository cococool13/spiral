# Words this app is built from

Where a term names code, the file is given. Keep the two in step. Limits and hosts live in the code only.

## Product

| Term | Meaning |
| --- | --- |
| **The errand** | What a session is: open, browse, click, done, in under a minute. Anything that makes it a workflow is out of scope, which is why there are no favourites, no sync and no account. |
| **Closing the window quits** | Always. Only **Spiral Live** can stay, and it always shows in the menu bar. |
| **Spiral Live** | The helper in `live/`, shipped at `Contents/Library/LoginItems/Spiral Live.app` as `app.spiral.wallpaper.live`. No network, no timers. It reads `live/job.json`, writes `live/status.json`, and exits when it has nothing to do. |
| **Pin wallpaper to all Spaces** | Off by default. macOS sets only the Space in front, so Spiral Live sets the picture again each time a Space comes forward. |
| **License** | One purchase unlocks both tools. See [`docs/licensing.md`](../../docs/licensing.md). |

## Wallpaper

| Term | Meaning |
| --- | --- |
| **Source** | A site wallpapers come from, listed in `core/sources.blood`: Wallhaven, NASA, ESA, Wikimedia Commons, Art Institute of Chicago, Cleveland Museum of Art, Bing daily, Smithsonian, Rijksmuseum. Each has a recorded-answer test. |
| **Adding a source** | A product decision, not a coding one. Unsplash and Pexels were removed; Pexels forbids wallpaper apps. |
| **Wallhaven** | The default. Safe-for-work search only: no key and no other category, by decision. |
| **Source filter** | The chips above the grid. A group asks its sources at once and names any that did not answer. |
| **Source intro** | Shown before a source's first request: who is asked and what they see. |
| **Own key** | Smithsonian only, optional, kept in `sources.json` and sent only to them. |
| **Credit** | The line, licence and page a source gives each picture. Shown in quick look. |
| **Prefixed id** | Every id starts with its source's letter (`w-`, `n-`…), so two sources never collide. |

## Resume

| Term | Meaning |
| --- | --- |
| **The record** | Everything the person's files said and everything they typed since, kept in one save on this Mac. The page shows some of it. Nothing leaves the record because it left the page. |
| **Page** | What is on screen and what both files hold. `page/` is the live page, `desk/` the room around it. |
| **Press** | `press/`: six styles, line breaking and fitting, and the PDF and Word files, all from one layout. |
| **Reader** | `paper/` takes words and their places out of a PDF, Word file, text or picture. `resume/` decides what each line is. |
| **Doubt** | A line the reader was not sure of. Marked on the page until the person says it is right or changes it. |
| **Question** | Hand-written, picked by what a line lacks (`resume/ask.blood`). The answer is the person's own words, put in their line. |
| **Tidying** | The short fixed list of edits in `resume/tidy.blood`. `resume/trace.blood` proves each fact still comes from the person. |
| **Fit to a job** | Orders and picks the person's lines by a pasted job. It never adds the job's words and never gives a score. |
| **Cut** | One page made from the record: style, accent and height. |
| **Paper** | Letter or A4, taken from the Mac's region. A cut made on one opens as the same length on the other. |

## Network and disk

| Term | Meaning |
| --- | --- |
| **One way out** | All source traffic goes through `engine/net.blood`: allowed hosts only, redirects too, with a rate limit per host and a short-lived answer cache. |
| **Activity** | `activity.jsonl`: every request and change, on this Mac only, shown in the Activity drawer. |
| **Error code** | The engine returns a code such as `offline`; `core/catalog.blood` turns it into a sentence. |
| **Checked as an image** | Bytes must start like an image before they are saved or shown to macOS. The file type comes from the bytes, never the URL. |
| **Stated before it happens** | A network call, a cache limit or an update check is on screen before it runs. |
