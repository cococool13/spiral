# Spiral Collection

The Spiral desktop app (`apps/spiral-blood`, in Blood), `spiralcc.tech` (`collection/`), `brand/` and the license crate. Read `collection/README.md` before `collection/` work. There is no root workspace.
In `apps/spiral-blood`, `./smoke.sh` runs a visit in the real window and `node bundle.mjs` builds the app. `apps/spiral` is Spiral 2, kept until Spiral 3 is proven; it still lends the bundle its icon, entitlements and disk image art.

- Brand values live only in `brand/`; synced copies are wiped on build.
- No resume fact may ever change (`apps/spiral-blood/resume`). New fields must update both the PDF and DOCX halves.
- Approved wallpaper sources only. Wallhaven stays SFW; never Pexels or another app's library.
- Cut releases with `node scripts/release.mjs spiral <x.y.z>`, never a bare `git tag`. Each needs a `changelog.md` entry. `ship` then builds and publishes with `apps/spiral-blood/package.mjs`.
- GitHub Actions only signs updates (`sign-update.yml`). The updater key exists nowhere else: never delete or replace that secret.
- `latest.json` feeds Spiral 2, which cannot check the macOS version. Keep it on 2.0.2 unless leaving macOS 11 to 14.3 behind is intended.
