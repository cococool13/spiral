# Spiral

The desktop app: Wallpaper and Resume in one window, for Mac today.
What the words mean and how it behaves: [CONTEXT.md](CONTEXT.md).
Keys and grace: [docs/licensing.md](../../docs/licensing.md).

Needs Node 22+, pnpm and Rust (rustup). A release build also needs CMake.

```bash
pnpm install
pnpm tauri dev            # run the app
pnpm build                # colour, boundary, class and type checks, then the Vite build
pnpm test                 # UI and script tests
pnpm test:live            # Spiral Live's Swift tests
pnpm smoke                # end-to-end check on this Mac; restores your wallpaper

pnpm build-sidecar        # once, before the first release build: llama-server
pnpm tauri build --target universal-apple-darwin   # sign, notarize and staple the release
```

`pnpm tauri build` signs with the identity in `src-tauri/tauri.conf.json`, or
`APPLE_SIGNING_IDENTITY`. The universal build also sends the DMG to Apple with the
`AC_PASSWORD` notarytool keychain profile, or `NOTARYTOOL_PROFILE`.

`scripts/make-dmg-background.py` and `scripts/make-nsis-images.py` regenerate the
committed installer artwork (Python 3 + Pillow).
