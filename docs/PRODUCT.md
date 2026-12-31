# Product

<!-- impeccable:product-schema 1 -->

What Spiral is. Wallpaper and Resume are modules of that one app.

**This file is not the authority on a screen.** Scope and decisions live in
`docs/architecture/DESIGN.md` and `apps/spiral-blood/CONTEXT.md`. When this file and
those disagree, those are right and this file is stale.

## Platform

Desktop, for Mac. The website under `collection/` is a separate product.

## Users

People on a Mac who want a small tool to do one job and then get out
of the way. No accounts, no configuration appetite, no interest in a workflow.
Some are privacy-conscious and chose Spiral because it makes no hidden network calls.

| Module | Who, specifically |
| --- | --- |
| Wallpaper | People who want a desktop wallpaper without ceremony. They are in a 30-second errand: open, browse, click, done. |
| Resume | People with years of work behind them and an old resume that undersells it. They come once, and Spiral remembers what they told it. |

## Product purpose

Small tools. No bloat. Your data stays yours. Spiral is one window. Closing the
window ends it. Nothing keeps running.

Success: the person finishes the errand, trusts what happened because it was
stated on screen, and has nothing still running afterwards.

| Module | What it is for |
| --- | --- |
| Wallpaper | A band of pictures along the bottom of the real desktop, from Wikimedia Commons, museums and observatories. Rest on one to see it on the desktop, click to keep it, Put back for the old one. Looking is free; keeping needs a license. |
| Resume | A resume goes in: PDF, Word, text, or a photo of one. A finished page is on screen at once, and it is the whole tool: click a line to change it, answer a question to make it stronger, drag the bottom edge to make it any length. PDF and Word files match it. No fact is allowed to change. Built-in rules do it: no AI, no model and no key. |

## Positioning

A neighbouring wallpaper or resume tool can copy a feature list. None of them
can truthfully copy this: **no account, every network host named on
screen, and anonymous usage stats you can turn off**. Usage stats are
privacy-safe: no personal data or content, IP discarded, and you can turn
them off in Settings. In Resume, nothing rewrites a fact.

The website is a separate product with a separate charter. It may use motion
and video. The app may not import that ambition, and the site may not import
app restraint. See [`collection/README.md`](../collection/README.md).

## Operating context

Spiral is a desktop window on macOS. `apps/spiral-blood` and `collection` are
separate projects, not a root workspace. Closing the window quits.
There is no tray. Nothing runs in the background except Spiral Live, always shown in the menu bar: while Pin wallpaper to all Spaces is on (a switch, off by default).

Work happens on the person's machine, on their files. Homebrew casks in
`cococool13/homebrew-tap` are how macOS installs stay current. Releases are
cut with `node scripts/release.mjs spiral <x.y.z>`, never a bare git tag.

Resume marks each line it was not sure it read, on the page, and shows the original words. Wallpaper's
Settings names the thumbnail cache cap.

## Capabilities and constraints

Shared, and not treated as gaps:

- No account.
- Anonymous, privacy-safe usage stats only, sent to `us.i.posthog.com`: no personal data or content, IP discarded, and you can turn it off in Settings.
- Where Spiral talks to the internet, it names the host and talks to nothing else.
- Nothing is uploaded for processing.
- No undisclosed background process.
- **One license** ($15, Stripe checkout) covers Spiral. Keys are signed and
  verify offline. Spiral's licensing Worker is asked about once a week
  (30-day grace). Checkout URLs live in `collection/lib/checkout.ts`. See
  [`licensing.md`](licensing.md).

Per module:

- Wallpaper searches on the Mac. Small pictures come from `pictures.spiralcc.tech`, a few to a
  file, and the full one from its own source; both are described in
  [`CONTEXT.md`](../apps/spiral-blood/CONTEXT.md). It validates an image before
  writing or applying it, and caches thumbnails locally with a cap the person
  can see. On open the app checks its license, asking Spiral's licensing Worker
  about once a week, and the updater may ask GitHub once whether a newer build
  exists. Closing the window quits.
- Resume never opens a connection and has no AI. Tidying is a short list of
  built-in rules, and every number, name and date on the page traces to the person's file
  or something they typed. "Fit to copied job ad" puts their own lines that fit first. It never adds
  a word from the job.

Out of Resume, recorded so later work does not add them: AI of any kind, cover letters,
ATS or match scores, a bundled CJK face.

## Brand commitments

Name: Spiral. Wallpaper and Resume are modules, not separate products.

Voice states, never sells. "No account needed." Errors name the problem and a
next step. Not "Oops! Something went wrong."

Personality, already binding: "Complex but simple." Modern industrial. A
concrete warehouse. Three pillars: privacy, ease of use, super lightweight.

Identity lives in `brand/`. No brand value is defined outside it. Surfaces copy
what they need at build time. Editing a synced copy is always wrong.

Anti-references, already binding: Electron-weight apps. Warm editorial softness.
Upsells, account gates, and background services nobody asked for.

Visual recipes live in [`DESIGN.md`](DESIGN.md), not here.

## Evidence on hand

- Brand system: [`brand/`](../brand/), including `brand/guide.html` and
  `brand/tokens.css`.
- Published downloads: `collection/lib/apps.ts`. The Mac build is signed and
  notarized. Checksums ship as `SHA256SUMS.txt`.

Do not fabricate testimonials, download counts, employer placements, ATS pass
rates, or "users say" copy. This repo does not contain those numbers.

## Product principles

1. **State every material action** before it happens. Trust is the product.
2. **One window, then quit.** Nothing keeps running.
3. **The person's data stays on the machine.** A network call is an exception
   that must name its host.
4. **The architecture spec beats this file** when they disagree.
5. **Lightweight is a feature.**

**The website plays by different rules.** Decorative motion is wanted there, and
video belongs there. See [`collection/README.md`](../collection/README.md)
before working in `collection/`.

## Accessibility and inclusion

WCAG AA. The visual and keyboard rules are in [`DESIGN.md`](DESIGN.md).
