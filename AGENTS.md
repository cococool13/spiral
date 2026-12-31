# Spiral Collection

The Spiral desktop app (`apps/spiral-blood`, in Blood), `spiralcc.tech` (`collection/`) and `brand/`. Read `collection/README.md` before `collection/` work. There is no root workspace.
In `apps/spiral-blood`, `./smoke.sh` runs a visit in the real window and `node bundle.mjs` builds the app.

- Brand values live only in `brand/`; synced copies are wiped on build.
- No resume fact may ever change (`apps/spiral-blood/resume`). New fields must update both the PDF and DOCX halves.
- Approved wallpaper sources only (`apps/spiral-blood/core/sources.blood`). Never Wallhaven, Pexels or another app's library.
- What the app ships besides code comes from `pictures.spiralcc.tech` (`apps/spiral-blood/catalog/HOSTING.md`). Never delete a file there; older apps still ask for it.
- Cut releases with `node scripts/release.mjs spiral <x.y.z>`, never a bare `git tag`. Each needs a `changelog.md` entry. `ship` then builds and publishes with `apps/spiral-blood/package.mjs`.
- GitHub Actions is off, by Cohen's decision. Releasing needs it on to sign the update (`sign-update.yml`), so ask first and turn it off after. The updater key exists only as that Actions secret: never delete or replace it.
- `latest.json` feeds Spiral 2, which cannot check the macOS version. Keep it on 2.0.2 unless leaving macOS 11 to 14.3 behind is intended.
