# Words this app is built from

Where a term names code, the file is given. Keep the two in step. Limits and hosts live in the code only.

## Product

| Term | Meaning |
| --- | --- |
| **The errand** | What a session is: open, rest, click, in under a minute. Anything that makes it a workflow is out of scope, which is why there is no sync and no account. |
| **Closing the window quits** | Always. The strip has no window to close: Command+Q ends Spiral from there. Only **Spiral Live** can stay, and it always shows in the menu bar. |
| **Spiral Live** | The helper in `live/`, shipped at `Contents/Library/LoginItems/Spiral Live.app` as `app.spiral.wallpaper.live`. No network. It polls nothing; its one timer is the living painting's, set for when the light will look different. It reads `live/job.json`, writes `live/status.json`, and exits when it has nothing to do. |
| **Living painting** | A museum's scan of real paint, lit by the person's own sun (`sun/`). Spiral Live hangs it over the desktop, so the wallpaper setting never changes and the old wallpaper shows once it is down. **Living painting** on the glass hangs it, with a license; a picture that is kept, or Put back, takes it down (`strip.Easel`, `guard.Pin.hang` and `take_down`). It comes back after log-in only if it was hanging. |
| **A painting's folder** | `card.json`, `paint.avif` and `relief.avif`, made by `catalog/relief.py`. The Wheat Field ships in `Resources/paintings`; a fetched one goes in `<root>/paintings`. The first time one is hung, a short-lived run of the helper unpacks it into `<root>/paint-cache` (20 MB) as textures the graphics chip reads; they go when it comes down. |
| **Pin wallpaper to all Spaces** | Off by default. macOS sets only the Space in front, so Spiral Live sets the picture again each time a Space comes forward, and saves what that Space showed first. **Put back** ends the pin and gives every Space its own wallpaper back. |
| **License** | One purchase unlocks both tools. Looking at wallpapers needs none; keeping one, Resume and Settings do. See [`docs/licensing.md`](../../docs/licensing.md). |

## Wallpaper

| Term | Meaning |
| --- | --- |
| **The strip** | `strip/`: the band of pictures along the bottom of the real desktop, on the screen with the pointer, in place of the big window while Wallpaper is open. With nothing to show for a search, the last pictures stay and the glass says why. |
| **Look** | Rest on a picture and the desktop is it. Nothing macOS keeps has changed, so moving away, or a crash, brings the old one back. See `stage/`. |
| **Keep** | Click: it stays and the strip goes. Without a license the click waits on the glass, over the unchanged wallpaper, while the license screen is open: a license keeps it, anything else lets it go (`Strip.heed`). When only a small copy is here it goes up first, and the sharp one takes its place once it comes, as the same step back (`strip/keep.blood`, `unfinished.json`). **Put back**, or Command+Z on the strip, returns the desktop from before, for the Space in front; a click still being saved is cancelled. |
| **The way back** | Each picture on a screen is a file of its own, `wallpapers/<change>-<screen>/`, with `<picture>.before` beside it: what that screen showed, macOS's whole list then (`choices/`) and a copy of the person's file (`own/`). The picture names its own way back, so Spaces never have to be told apart. `history.json` is what 3.0 left, only read. See `stage/past.blood`. |
| **The parting** | After a click, Put back and the picture's credit stay for five seconds, longer while pointed at. It never takes the keyboard, so Command+Z then belongs to the app in front. See `strip/parting.blood`. |
| **The edge** | Resting the pointer on the bottom of the screen brings the strip back. A Dock that hides there comes out first and keeps the part it covers, unless the pointer stays a second longer. When the strip went while the pointer was there, the pointer has to leave first. |
| **The glass** | The red piece over the pictures: search, Put back, Living painting, Settings. Put back shows when there is something to undo, and Living painting while none hangs. Resume is a tab beside Settings, or Command+2. It fades while someone browses. |
| **Shelf** | `shelf.bin` and `words.bin`: every picture, what it shows and which group its small copy is in, searched on this Mac. They ship in `Resources/catalog`, out of the file `catalog/stock.sha256` names; a pair in `catalog/` under Spiral's data (`engine.catalog`) goes first. See `find/`. |
| **First pictures** | 96 small copies in `Resources/catalog/first`, so the strip opens full with no network. |
| **Group** | Eight small copies that look alike, in one file named by what is in it. A search fetches the few groups its answers are in, so the host sees a group's name and never the search or the picture. Checked against its name, then kept as separate pictures. Made by `catalog/groups.py`, fetched by `engine/groups.blood`, hosted as `catalog/HOSTING.md` says. When the host does not answer, each picture's own source is asked. |
| **Credit** | Title, maker, licence and page, over the picture being looked at. The licences require it. |
| **Address from a title** | Commons files are never looked up: `core/commons.blood` works their address out from the name. A picture that is not there is left out. For the other sources `core/origins.blood` does the same. When a source does not answer, its pictures wait, it is asked again later and later, and the others go on (`strip/calls.blood`). |
| **Source** | Where pictures come from: Wikimedia Commons and the seven in `core/origins.blood`, and nothing to pick. One number names every picture: below 2^31 a page on Commons, above it five bits for the source and 26 for its own number there (`catalog/sources.py`). `core/sources.blood` holds their names and hosts. |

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
| **One way out** | All source traffic goes through `engine/net.blood`: allowed hosts only, redirects too. A host that says it is busy is left alone for as long as it asks. Groups come from their one address, with no cookies and nothing about the person. |
| **Activity** | `activity.jsonl`: every request and change, on this Mac only. No screen shows it since the gallery went. |
| **Error code** | The engine returns a code such as `offline`; `strip/calls.blood` turns it into the glass's few words. |
| **Checked as an image** | Bytes must start like an image before they are saved or shown to macOS. The file type comes from the bytes, never the URL. |
| **Stated before it happens** | A network call, a cache limit or an update check is on screen before it runs. |
