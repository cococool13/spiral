# Spiral Collection

Spiral desktop app (`apps/spiral`), `spiralcc.tech` (`collection/`), `brand/` and the license crate. Read `collection/README.md` before `collection/` work. There is no root workspace.
`apps/spiral-blood` is the Blood rewrite of the app. It replaces `apps/spiral` once it is released. `./smoke.sh` runs a visit in the real window; `node bundle.mjs` builds the app.

- Brand values live only in `brand/`; synced copies are wiped on build.
- No resume fact may ever change (`resume-core/src/gate.rs`). New fields must update both the Typst and DOCX halves plus `FACTS`.
- Approved wallpaper sources only. Wallhaven stays SFW; never Pexels or another app's library.
- Cut releases with `node scripts/release.mjs spiral <x.y.z>`, never a bare `git tag`.
