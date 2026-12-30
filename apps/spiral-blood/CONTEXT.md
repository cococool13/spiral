# Words this app is built from

Where a term names code, the file is given. Keep the two in step. Limits and hosts live in the code only.

## Product

| Term | Meaning |
| --- | --- |
| **The errand** | What a session is: open, browse, click, done, in under a minute. Anything that makes it a workflow is out of scope, which is why there are no favourites, no sync and no account. |
| **Closing the window quits** | Always. Only **Spiral Live** can stay, and it always shows in the menu bar. |
| **Spiral Live** | The helper in `live/`, shipped at `Contents/Library/LoginItems/Spiral Live.app` as `app.spiral.wallpaper.live`. No network. It polls nothing; its one timer is the living painting's, set for when the light will look different. It reads `live/job.json`, writes `live/status.json`, and exits when it has nothing to do. |
| **Living painting** | A museum's scan of real paint, lit by the person's own sun (`sun/`). Spiral Live hangs it over the desktop, so the wallpaper setting never changes and the old wallpaper shows once it is down. `guard.Pin.hang`, `take_down` and `hanging` are the app's side. It comes back after log-in only if it was hanging. |
| **A painting's folder** | `card.json`, `paint.avif` and `relief.avif`, made by `catalog/relief.py`. The Wheat Field ships in `Resources/paintings`; a fetched one goes in `<root>/paintings`. The first time one is hung, a short-lived run of the helper unpacks it into `<root>/paint-cache` (20 MB) as textures the graphics chip reads; they go when it comes down. |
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

## Network and disk

| Term | Meaning |
| --- | --- |
| **One way out** | All source traffic goes through `engine/net.blood`: allowed hosts only, redirects too, with a rate limit per host and a short-lived answer cache. |
| **Activity** | `activity.jsonl`: every request and change, on this Mac only, shown in the Activity drawer. |
| **Error code** | The engine returns a code such as `offline`; `core/catalog.blood` turns it into a sentence. |
| **Checked as an image** | Bytes must start like an image before they are saved or shown to macOS. The file type comes from the bytes, never the URL. |
| **Stated before it happens** | A network call, a cache limit or an update check is on screen before it runs. |
