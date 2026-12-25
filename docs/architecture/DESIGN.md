# Spiral — Live Architecture Reference

## Live boundaries
- **Single desktop shell:** `apps/spiral` (Tauri 2 + React/Vite/TS) hosting Wallpaper and Resume modules via `src/modules/registry.ts` (enforced by `scripts/check-boundaries.mjs`).
- **Helper processes:** Resume typesetter/model runner runs out-of-process; **Spiral Live** (`apps/spiral/live`, Swift) ships nested at `Contents/Library/LoginItems/Spiral Live.app` and makes no network calls.
- **Signing & release:** `pnpm tauri build` signs `llama-server` (its own entitlements) and Spiral Live first, then Tauri signs the engine and the app around them. The universal build then notarizes and staples the DMG (`apps/spiral/scripts/sign-helpers.mjs`). GitHub Actions is disabled; releases are cut locally via `node scripts/release.mjs spiral <x.y.z>` (see `AGENTS.md`).
- **Windows:** Not released. The installer hooks must first be rehearsed on a real PC. Check in that rehearsal: `hooks.nsh` writes the launch-at-login Run value in quotes, and the autostart plugin later rewrites it without them, which may break a path with spaces.
