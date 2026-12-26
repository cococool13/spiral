# /brand — the single source of truth

Every colour, font, and mark used anywhere in this repo originates here.
Nothing in `apps/` or `collection/` may define its own brand values.

Materials are Identity 04, red glass and a dark room: see [`docs/DESIGN.md`](../docs/DESIGN.md).
The mark is the original filled helix — three bands, not a stroke redraw.

## What's here

| Path | What | Who consumes it |
| --- | --- | --- |
| `tokens.css` | Design tokens as CSS custom properties. **The only file allowed to contain hex values.** | `collection/` imports it; apps copy it via sync-brand |
| `fonts/` | Self-hosted woff2: Familjen Grotesk, Bodoni Moda, Host Grotesk | site, app, and `guide.html` with the installer artwork scripts, in that order — no CDN at runtime |
| `logo/mark.svg` | Original helix, three filled bands, `currentColor`, viewBox `337 154 352 566` | apps + reference |
| `logo/mark-red.svg` | Mark in helix red | apps |
| `logo/png/mark-{16..1024}.png` | Icon-pipeline sources (tall helix) | Tauri icon generation |
| `hero/og-card.png` | 1200 × 630 social card, rendered from the live hero by `scripts/render-og.mjs` (see `hero/HERO.md`) | Open Graph + Twitter card (synced to `/brand/hero/`) |
| `guide.html` | Full brand reference | humans |

## How surfaces consume it

Nothing here is imported across folder boundaries at runtime. Each surface
copies what it needs at build time, into a **gitignored** destination, via the
**one** root script:

```bash
node scripts/sync-brand.mjs <collection|spiral>
node scripts/sync-brand.mjs --all
node scripts/check-hex.mjs <collection|spiral>
```

Allowlists live in `scripts/brand-manifest.mjs`. Package scripts call those
with a surface id — do not reintroduce per-app copies of the sync logic.

| Surface | Destinations |
| --- | --- |
| `collection/` | `collection/public/brand/` (served at `/brand/…`) |
| `apps/spiral/` | red mark + `src/styles/tokens.css` + Bodoni Moda |

All run on `predev` and `prebuild`.

**Never edit a synced copy** — it is deleted and rewritten on every build.
Edit the file here instead.

## The rules that outlive any one file

- Red is for the mark, the glass and warnings. Never body text.
- The mark is three filled bands, one colour at a time — red, paper, or ink. Never gradients, shadows, rotation, or other hues. Do not redraw it as a stroke.
