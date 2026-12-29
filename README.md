# Spiral

Set wallpapers and turn a resume into a typeset PDF or Word document. Spiral is for Mac today and runs on macOS 14.4 or later.

## Install

Published download is Spiral **v3.0.0** on macOS. [Download the DMG](https://github.com/cococool13/spiral/releases/latest), open it, and double-click Spiral to install it. The Mac build is signed and notarized.

With Homebrew, the `spiral-wallpaper` cask installs both Wallpaper and Resume.

```sh
brew install --cask cococool13/tap/spiral-wallpaper
```

There is no Windows version. Each release includes `SHA256SUMS.txt` to verify downloads.

## Licensing

[Buy a Spiral license](https://spiralcc.tech) and enter your key on the Activate screen. No account is required. You can turn off anonymous usage stats in Settings. See [how licensing works](docs/licensing.md).

## Build it yourself

Install Blood 0.0.25, Node 22+, CMake and the Xcode command line tools.

```sh
cd apps/spiral-blood
blood test          # every test
node bundle.mjs     # build/Spiral.app, for Apple silicon and Intel
```

- [Desktop app](apps/spiral-blood/) — Blood
- [Spiral 2](apps/spiral/) — the React, Rust and Tauri app this replaced
- [Website](collection/) — Next.js on Cloudflare Pages
- [Brand](brand/) — shared fonts, colors, and marks
- [AGENTS.md](AGENTS.md) — setup, checks, and maintainer instructions

## Cutting a release

Follow [the release instructions in AGENTS.md](AGENTS.md). After publishing a Mac build, update the [Homebrew cask](https://github.com/cococool13/homebrew-tap) with the version and checksum from that release.

[MIT license](LICENSE). Wallpapers from [Wallhaven](https://wallhaven.cc). Spiral is independent of Wallhaven.
