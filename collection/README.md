# /collection — the Spiral Collection website

The site that houses every Spiral app. Next.js App Router, React 19, strict
TypeScript, Tailwind v4. `output: 'export'` — a fully static build deployed
to Cloudflare Pages at **spiralcc.tech**
(`spiral-collection.pages.dev` remains the project hostname).

```bash
pnpm install
pnpm dev          # localhost:3000
pnpm build        # hex gate + static export into out/
pnpm check:hex    # reject colours outside brand/tokens.css
pnpm typecheck    # tsc --noEmit
pnpm lint         # biome check .  — lint + format, read-only
pnpm format       # biome check --write .  — apply fixes
pnpm sync-brand   # re-copy assets from /brand (runs automatically on dev/build)
```

Lint and format are **Biome 2**, not ESLint + Prettier — one tool, one pass,
config in `biome.json`.

CI runs `lint` → `typecheck` → `build` on every PR. Keep it green; `pnpm format`
fixes almost everything it flags.

---

## This surface plays by different rules than the apps

Read this before applying anything you learned in `apps/`. The two surfaces
share a brand; they do not share a performance charter.

An app is a tool someone keeps open. The website is a thing someone _looks at_
once and decides from. So the app's restraint is a feature, and copying it here
would be a mistake.

### Carries over — non-negotiable

- **Tokens.** Every colour, font, radius, and easing curve comes from `/brand`.
  No hex outside the token file. The site uses Identity 04 (Red Glass), at the
  end of `brand/tokens.css`.
- **The mark.** The original three-band helix. One colour at a time — red, ink,
  or paper. Never gradients, shadows, rotation, a stroke redraw, or other hues.
- **Red discipline.** Red is the mark, interaction, and warnings. If a screen is
  more than a few percent red, something is wrong. Red is never body text.
- **Voice.** State, never sell. Buttons say exactly what happens. Errors name
  the problem and the fix.

### Does _not_ carry over

| App rule                                                       | Why it doesn't apply here                                                                                                               |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| "A handful of glass controls per screen — we don't pay frames" | The app protects a 150 MB RAM budget on someone's desktop all day. A landing page is a few seconds of full attention. Spend the frames. |
| "Static only, no video"                                        | That is the wallpaper app's product scope, not a brand rule. Video belongs here.                                                        |
| Binary-size and idle-RAM budgets                               | Meaningless for a static site. The budgets that matter here are the ones below.                                                         |

Do not present illustrations as application screenshots; sample images say so.

Wallpaper and Resume are sections on the home page. `public/_redirects` sends
`/wallpaper/` and `/resume/` there. Clean and Slim are not offered.

Purchase goes to Stripe checkout. Downloads use the catalogue's platform-aware
offer. There is no Windows build, so Windows visitors see no buy or download button.

### The budgets that do apply

These exist so it stays fast.

- **`prefers-reduced-motion` is not optional.** Every animation needs a
  reduced path. This is an accessibility requirement, not a preference.
- **Nothing animates the LCP element on arrival.** The headline may enter, but
  it must not be what the browser is waiting on.
- **No video on the site today.** If one returns, it is muted, `playsinline`,
  `preload="none"`, behind a poster, and pauses off-screen.
- **Watch the first-load number.** Current baseline: **~138 kB** first load, ~102
  kB shared. If a change pushes that meaningfully, it should be buying something
  a visitor can see.
- **Animate `transform` and `opacity`.** Anything else risks layout thrash.
- **Touch targets stay ≥ 44×44px** at every breakpoint, however the motion moves
  them.

## Layout

| Path                                     | What                                                                                                                            |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `app/`                                   | App Router entry — `layout.tsx`, `page.tsx`, `globals.css` (the `@theme` token bridge and every section's styles)               |
| `components/`                            | Flat, one file per component. Not shadcn — no `ui/` subfolder.                                                                  |
| `lib/`                                   | `apps.ts` (the app catalogue — edit this to add an app), `checkout.ts` (checkout and lost-key URLs), `otherWork.ts`, `useOS.ts` |
| Root `scripts/sync-brand.mjs collection` | Copies `/brand` → `public/brand/` (gitignored); allowlist in `scripts/brand-manifest.mjs`                                       |
| `public/brand/`                          | **Generated. Never edit** — deleted and rewritten on every build.                                                               |

Tokens reach Tailwind through `@theme` in `app/globals.css`, which maps
`--spiral-*` custom properties to Tailwind colour names (`text-paper`,
`bg-black`, `text-ink`). There is no `tailwind.config` — v4 is config-less.

## Deploying

Nothing deploys automatically. Merging to `main` doesn't deploy, and pull requests don't either.

Only deploy from `main` after the change is merged. Don't deploy unreviewed branch work to production.

From the collection folder, run:

```bash
pnpm build && npx wrangler pages deploy out --project-name=spiral-collection --branch=main
```

`--branch=main` makes it a production deploy. If you leave `--branch` off, Wrangler uses the current git branch name. On `main`, that still deploys to production. For a preview, pass a non-production name like `--branch=preview`. A preview upload succeeds and prints a URL, but it doesn't move the live site.

`public/_headers` carries the cache and security headers; the static export
copies it to `out/_headers`, which is where Pages reads it. Wrangler uploads a
directory and never builds, so what ships is the export that already passed.
