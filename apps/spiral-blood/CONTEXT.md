# Words this app is built from

Where a term names code, the file is given. Keep the two in step. Limits and hosts live in the code only.

## Product

| Term | Meaning |
| --- | --- |
| **The errand** | What a session is: open, rest, click, in under a minute. Anything that makes it a workflow is out of scope, which is why there are no favourites, no sync and no account. |
| **Closing the window quits** | Always. The strip has no window to close: Command+Q ends Spiral from there. Only **Spiral Live** can stay, and it always shows in the menu bar. |
| **Spiral Live** | The helper in `live/`, shipped at `Contents/Library/LoginItems/Spiral Live.app` as `app.spiral.wallpaper.live`. No network. It polls nothing; its one timer is the living painting's, set for when the light will look different. It reads `live/job.json`, writes `live/status.json`, and exits when it has nothing to do. |
| **Living painting** | A museum's scan of real paint, lit by the person's own sun (`sun/`). Spiral Live hangs it over the desktop, so the wallpaper setting never changes and the old wallpaper shows once it is down. `guard.Pin.hang`, `take_down` and `hanging` are the app's side. It comes back after log-in only if it was hanging. |
| **A painting's folder** | `card.json`, `paint.avif` and `relief.avif`, made by `catalog/relief.py`. The Wheat Field ships in `Resources/paintings`; a fetched one goes in `<root>/paintings`. The first time one is hung, a short-lived run of the helper unpacks it into `<root>/paint-cache` (20 MB) as textures the graphics chip reads; they go when it comes down. |
| **Pin wallpaper to all Spaces** | Off by default. macOS sets only the Space in front, so Spiral Live sets the picture again each time a Space comes forward, and saves what that Space showed first. **Put back** ends the pin and gives every Space its own wallpaper back. |
| **License** | One purchase unlocks both tools. See [`docs/licensing.md`](../../docs/licensing.md). |

## Wallpaper

| Term | Meaning |
| --- | --- |
| **The strip** | `strip/`: the band of pictures along the bottom of the real desktop, on the screen with the pointer, in place of the big window while Wallpaper is open. |
| **Look** | Rest on a picture and the desktop is it. Nothing macOS keeps has changed, so moving away, or a crash, brings the old one back. See `stage/`. |
| **Keep** | Click: it stays and the strip goes. **Put back**, or Command+Z, returns the desktop from before, for the Space in front; a click still being saved is cancelled. |
| **The way back** | Each picture on a screen is a file of its own, `wallpapers/<change>-<screen>/`, with `<picture>.before` beside it: what that screen showed, macOS's whole list then (`choices/`) and a copy of the person's file (`own/`). The picture names its own way back, so Spaces never have to be told apart. `history.json` is what 3.0 left, only read. See `stage/past.blood`. |
| **The edge** | Resting the pointer on the bottom of the screen brings the strip back. A Dock that hides there comes out first and keeps the part it covers, unless the pointer stays a second longer. |
| **The glass** | The red piece over the pictures: search, Put back, Resume, Settings. It fades while someone browses. |
| **Shelf** | `shelf.bin` and `words.bin` in `catalog/` under Spiral's data (`engine.catalog`): every picture and what it shows, searched on this Mac. See `find/`. |
| **Credit** | Title, maker, licence and page, over the picture being looked at. The licences require it. |
| **Address from a title** | Commons files are never looked up: `core/commons.blood` works their address out from the name. A picture that does not answer is left out. |
| **Source** | The sites the old gallery in `wall/` asked, in `core/sources.blood`. Not shown any more. |

## Network and disk

| Term | Meaning |
| --- | --- |
| **One way out** | All source traffic goes through `engine/net.blood`: allowed hosts only, redirects too, with a rate limit per host and a short-lived answer cache. |
| **Activity** | `activity.jsonl`: every request and change, on this Mac only, shown in the Activity drawer. |
| **Error code** | The engine returns a code such as `offline`; `core/catalog.blood` turns it into a sentence. |
| **Checked as an image** | Bytes must start like an image before they are saved or shown to macOS. The file type comes from the bytes, never the URL. |
| **Stated before it happens** | A network call, a cache limit or an update check is on screen before it runs. |
