import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const tauri = join(here, "..", "src-tauri");
const binaries = join(tauri, "binaries");

export const bundleConfig = "src-tauri/tauri.bundle.conf.json";
export const llamaEntitlements = join(tauri, "entitlements", "llama-server.plist");

const JIT = [
  "com.apple.security.cs.allow-jit",
  "com.apple.security.cs.allow-unsigned-executable-memory",
  "com.apple.security.cs.disable-library-validation",
];

// Tauri signs every externalBin with the app's own entitlements, which are
// none. On macOS llama-server needs three, so stageLlamaServer signs it and
// tauri.bundle.conf.json copies it in as a plain file, which Tauri seals but
// does not sign again. Windows has no such step and takes it as externalBin.
const windowsConfig = JSON.stringify({
  bundle: { externalBin: ["binaries/spiral-resume-engine", "binaries/llama-server"] },
});

export function tauriBuildArgs(argv, platform = process.platform) {
  const buildEngine = argv[0] === "build";
  if (!buildEngine) return { buildEngine, args: [...argv] };
  // First, so a --config on the command line merges over these.
  const configs = ["--config", bundleConfig];
  if (platform === "win32") configs.push("--config", windowsConfig);
  return { buildEngine, args: ["build", ...configs, ...argv.slice(1)] };
}

// Run the CLI's own JS entry with this node. Spawning "tauri" by name fails on
// Windows, where the shim on PATH is tauri.cmd and execFileSync uses no shell.
export function tauriCommand(args) {
  const cli = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
  return { file: process.execPath, args: [cli, ...args] };
}

/** The identity Tauri will sign with, or "" for an ad-hoc build. */
export function signingIdentity(argv, env = process.env) {
  if (argv.includes("--no-sign")) return "";
  const conf = JSON.parse(readFileSync(join(tauri, "tauri.conf.json"), "utf8"));
  const identity = env.APPLE_SIGNING_IDENTITY || conf.bundle.macOS.signingIdentity;
  return identity === "-" ? "" : identity;
}

export function signLlamaServer(file, identity) {
  const args = ["--force", "--options", "runtime", "--sign", identity || "-"];
  if (identity) args.push("--timestamp");
  args.push("--entitlements", llamaEntitlements, file);
  execFileSync("codesign", args, { stdio: "pipe" });
}

/** Puts a signed llama-server where tauri.bundle.conf.json picks it up. */
export function stageLlamaServer(target, identity) {
  const source = join(binaries, `llama-server-${target}`);
  if (!existsSync(source)) {
    throw new Error(`${source} is missing. Run \`pnpm build-sidecar\` first.`);
  }
  const staged = join(binaries, "llama-server");
  copyFileSync(source, staged);
  chmodSync(staged, 0o755);
  signLlamaServer(staged, identity);
}

function entitlementKeys(file) {
  let xml = "";
  try {
    xml = execFileSync("codesign", ["-d", "--entitlements", ":-", file], {
      encoding: "utf8",
      stdio: "pipe",
    });
  } catch (err) {
    xml = `${err.stdout ?? ""}${err.stderr ?? ""}`;
  }
  return [...xml.matchAll(/<key>([^<]+)<\/key>/g)].map((match) => match[1]);
}

export function assertHelperEntitlements(app) {
  const mac = join(app, "Contents", "MacOS");
  for (const name of ["spiral-wallpaper", "spiral-resume-engine"]) {
    const hit = entitlementKeys(join(mac, name)).filter((key) => JIT.includes(key));
    if (hit.length !== 0) {
      throw new Error(`${name} has ${hit.join(", ")}`);
    }
  }
  const llama = entitlementKeys(join(mac, "llama-server"));
  if (llama.length !== JIT.length || JIT.some((key) => !llama.includes(key))) {
    throw new Error(`llama-server entitlements are ${llama.join(", ") || "empty"}`);
  }
}

/** Checks the signed app, then notarizes and staples the image that holds it.
 *  The image's ticket covers the app inside, so the app is stapled too. */
export function notarizeRelease(app, dmg, exec = (file, args) => execFileSync(file, args, { stdio: "inherit" })) {
  exec("codesign", ["--verify", "--deep", "--strict", app]);
  assertHelperEntitlements(app);
  const profile = process.env.NOTARYTOOL_PROFILE || "AC_PASSWORD";
  exec("xcrun", ["notarytool", "submit", dmg, "--wait", "--keychain-profile", profile]);
  exec("xcrun", ["stapler", "staple", dmg]);
  exec("xcrun", ["stapler", "staple", app]);
}
