# Design decisions

## Site: Red Glass (spiralcc.tech, 2026-10-26)

Cohen picked prototype **B. Red Glass**. This section covers `collection/` only.
Screenshots: `docs/design/2026-10-26/before/site-home-*.png` and
`docs/design/2026-10-26/after/site-{home,privacy,thanks,work}-{1440,1024,768,390}.png`.

**Mood:** Crisp native Mac pushed to a material extreme. One red glass slab under studio
light, paper for the price, nothing else.

**Signature:** the app's own toolbar is the hero. It is a recessed red-glass pill with two
raised capsules (Wallpaper, Resume) and a dome that buys. The capsules switch the page with a
spring (CSS `linear()` curve, about 8% overshoot, 500 ms; only `transform` animates). As you
scroll, the same element rises and shrinks into the docked nav (one rAF transform, smoothstep,
driven only by scroll). Inner pages use the same object at compact scale. Under reduced
motion the capsule snaps and nothing moves on its own.

**Other moments:** a live WebGL spiral in the "Live" preview (30 fps, half resolution, pauses
off-screen, on hidden tabs and on the inactive panel, one still frame under reduced motion);
the footer's embossed red-glass SPIRAL, cropped by the left and bottom edges, lit by an SVG
point light that eases toward the pointer (hover devices only); one ASCII render of the mark,
rasterised from its own paths, turning at 12 fps (still under reduced motion).

**Refs:** inspora "Liquid glass" crops (material), elaya 12 Relay (toolbar as object),
footer.design "Nothin'" (cropped giant wordmark).

**Grammar:** hero (what it is, the one action) → stage (the product, switchable, with an
honest ledger) → paper band ($15 once, the four "no"s, the named network log, buy and
download) → footer. Inner pages: compact toolbar header, one reading column.

**Honesty rules applied:** the version comes from `lib/apps.ts`. Live wallpapers and the new sources are labelled
"Coming in 2.1" and the live preview is tagged "2.1 preview". Stills are AI images from the
prototype, captioned by subject and tagged "Sample still", never credited to NASA or a museum.
"No device ID" was cut because the licence sends a machine hash. The network log lists only
calls from `docs/PRODUCT.md`.

### What makes this unmistakably Spiral?

The site's hero is the app's own toolbar, in Spiral red glass, and it does the app's job: you
switch tools with it, and you buy with its dome. Then the page shows the real product
honestly, with every network call named and the unshipped parts labelled. No other site
starts with its own app's chrome as the main object.

## App: Nocturnal (Spiral for Mac, 2026-10-26)

Supersedes Proof Plate for the app shell. Built on branch `redesign/red-glass-nocturnal` from prototype C.

**Mood.** A dark room lit by the wallpaper. The chrome is one deep-red glass object; everything else gets out of the picture's way.

**Signature.** One red glass pill at the top: recessed icon wells, a raised capsule that springs (280 ms, `linear()` spring) to the chosen tool, and a round glass dome beside it for the one main action (Wallpaper: Surprise me. Resume: Open a resume). No sidebar, no toolbar, no status bar.

**Base layer.** Apple HIG: traffic-light inset and a drag strip behind the pill, system font for UI, Bodoni Moda only for display moments (drop title, quick-look size, editor heading). Glyphs are the app's own 22 px strokes, not Lucide.

**What shipped (frontend).**
- Wallpaper: keyboard grid (arrows, Home/End, Return sets, Space quick look, Esc, `/` search, `[` `]` recent), quick look, "Fits W × H" filter, recent row in local storage, plain-language activity drawer, undo to the previous Spiral-set wallpaper, toast.
- Resume: one drop zone (file, paste, scratch), first result with no model setup, optional setup card after the first page, two-pane editor with template strip (⌘1–9), ⌘O, ⌘E, parse flags with one-click fixes that move focus and never type a value, Facts locked diff, Plain text tab, one Export (PDF then DOCX).
- Native-only work sits behind `src/capabilities.ts`, all off in production. `?caps=on` in the dev mock shows it tagged Preview: live/generative gallery (WebGL), apply-to per display, colour swatches, extra sources.

**Screens.** `2026-10-26/after/app-*.png` (grid, quick look, activity, parked preview, drop, editor, facts, plain).

**Finishing pass (2026-10-26).**
- Room colours: the old Proof Plate names (`--ink`, `--rule`, `--stock`) had light values inside the dark room, so Resume text failed contrast in light appearance. Resume now reads only `--room-*` tokens. `--red-text` is mixed from glass and paper in `.window` until `brand/` ships `--room-red-text`.
- Motion: one ease-out curve for entrances (search, toast, quick look, picker). The `linear()` spring stays only on the capsule and the toggle. The capsule moves by transform only; tabs are equal width, so no width animation.
- Wallpaper never shows an internal id. Captions say the size; quick look and the activity log say `wallhaven.cc/w/<id>`, the page you can open.
- Resume: the page fits the pane (container query, US Letter ratio). The selected template gets a glass ring and a lift, visible on white thumbnails. Name and Email span the column; Contact has its own heading. The dev mock now typesets the real facts per template and accent, so screenshots show a believable page.
- Label rule: sentence case in the UI face; labels and table heads are 12 px, weight 600, `--room-mute`; mono only for keys, times, paths and license keys.

**What makes this unmistakably Spiral?** The red glass pill and dome: one material, one object, with a capsule that springs to the tool you chose, sitting over whatever picture you chose. Everything below it is the picture or the page, and every network call is said in plain words.
