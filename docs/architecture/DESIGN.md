# Spiral — Live Architecture Reference

## Live boundaries
- **Desktop app:** `apps/spiral-blood`, one Blood program. `llama-server` is the only outside program, run while the offline model is in use.
- **Helper:** Spiral Live (`apps/spiral-blood/live`) ships nested at `Contents/Library/LoginItems/Spiral Live.app` and makes no network calls.
- **Signing & release:** `apps/spiral-blood/package.mjs` builds, signs and notarizes on this Mac. Only the update signature is made in GitHub Actions, where its key lives. Actions is off between releases (see `AGENTS.md`).
- **Windows:** There is no Windows version.
