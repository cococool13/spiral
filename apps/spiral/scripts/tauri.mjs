import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { hostTriple, readTarget, targetDir } from "./build-engine.mjs";
import {
  notarizeRelease,
  signingIdentity,
  stageLlamaServer,
  tauriBuildArgs,
  tauriCommand,
} from "./sign-helpers.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const mac = process.platform === "darwin";
const argv = process.argv.slice(2);
const { buildEngine, args } = tauriBuildArgs(argv);
const target = readTarget(argv);
const identity = buildEngine && mac ? signingIdentity(argv) : "";
if (buildEngine) {
  const engineArgs = target ? ["--target", target] : [];
  execFileSync(process.execPath, [join(here, "build-engine.mjs"), ...engineArgs], {
    stdio: "inherit",
  });
  if (mac) stageLlamaServer(target || hostTriple(), identity);
}
// Spiral Live (the pin-to-all-Spaces helper) is nested in the bundle, so it
// must exist before `tauri build` copies it. Dev builds it for this arch only.
if (mac && (buildEngine || argv[0] === "dev")) {
  const liveArgs = buildEngine ? [] : ["--dev"];
  execFileSync(process.execPath, [join(here, "build-live.mjs"), ...liveArgs], {
    stdio: "inherit",
    env: buildEngine ? { ...process.env, APPLE_SIGNING_IDENTITY: identity } : process.env,
  });
}
const started = Date.now();
const tauri = tauriCommand(args);
execFileSync(tauri.file, tauri.args, { stdio: "inherit" });

// Tauri signs the disk image but never notarizes it. The universal build is
// the one that ships, so it alone goes to Apple.
if (identity && target === "universal-apple-darwin") {
  const { version } = JSON.parse(readFileSync(join(here, "../package.json"), "utf8"));
  const bundle = join(targetDir, target, "release/bundle");
  const app = join(bundle, "macos/Spiral.app");
  const dmg = join(bundle, `dmg/Spiral_${version}_universal.dmg`);
  const built = statSync(dmg, { throwIfNoEntry: false })?.mtimeMs >= started;
  if (built && existsSync(app)) {
    // Tauri's own image can only be dragged. mac-dmg's installs with a double-click.
    const art = join(here, "../src-tauri/dmg/art.jpg");
    execFileSync("mac-dmg", [app, dmg, "--art", art], { stdio: "inherit" });
    execFileSync("codesign", ["--force", "--timestamp", "--sign", identity, dmg], { stdio: "inherit" });
    notarizeRelease(app, dmg);
  }
}
