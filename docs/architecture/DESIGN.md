# Spiral — Live Architecture Reference

## Live boundaries
- **Desktop app:** `apps/spiral-blood`, one Blood program. `llama-server` is the only outside program, run while the offline model is in use. `apps/spiral` is Spiral 2.
- **Helper:** Spiral Live (`apps/spiral-blood/live`) ships nested at `Contents/Library/LoginItems/Spiral Live.app` and makes no network calls.
- **Signing & release:** `apps/spiral-blood/package.mjs` builds, signs and notarizes on this Mac. Only the update signature is made in GitHub Actions, where its key lives (see `AGENTS.md`).
- **Windows:** Not released. The installer hooks must first be rehearsed on a real PC. Check in that rehearsal: `hooks.nsh` writes the launch-at-login Run value in quotes, and the autostart plugin later rewrites it without them, which may break a path with spaces.
