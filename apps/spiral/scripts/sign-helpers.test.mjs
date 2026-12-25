import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { after, test } from "node:test";
import assert from "node:assert/strict";

import {
  assertHelperEntitlements,
  bundleConfig,
  notarizeRelease,
  signingIdentity,
  signLlamaServer,
  tauriBuildArgs,
  tauriCommand,
} from "./sign-helpers.mjs";

const scratch = mkdtempSync(join(tmpdir(), "spiral-sign-helpers-"));
after(() => rmSync(scratch, { recursive: true, force: true }));

test("the license crate points at the spiral workspace", () => {
  const text = readFileSync(
    new URL("../../../crates/spiral-license/Cargo.toml", import.meta.url),
    "utf8",
  );
  assert.match(text, /workspace = "\.\.\/\.\.\/apps\/spiral\/src-tauri"/);
});

test("pnpm tauri build passes the helper bundle config and builds the engine first", () => {
  const pkg = JSON.parse(
    readFileSync(new URL("../package.json", import.meta.url), "utf8"),
  );
  assert.equal(pkg.scripts.tauri, "node scripts/tauri.mjs");
  assert.deepEqual(tauriBuildArgs(["build", "--debug"], "darwin"), {
    buildEngine: true,
    args: ["build", "--config", bundleConfig, "--debug"],
  });
  assert.deepEqual(tauriBuildArgs(["dev"], "darwin"), { buildEngine: false, args: ["dev"] });
});

test("a custom --config merges over the helper bundle config instead of replacing it", () => {
  const { args } = tauriBuildArgs(["build", "--config", "mine.json"], "darwin");
  assert.deepEqual(args, ["build", "--config", bundleConfig, "--config", "mine.json"]);
});

test("both helpers are bundled, and on macOS Tauri does not sign llama-server", () => {
  const { bundle } = JSON.parse(
    readFileSync(new URL(`../${bundleConfig}`, import.meta.url), "utf8"),
  );
  assert.deepEqual(bundle.externalBin, ["binaries/spiral-resume-engine"]);
  assert.equal(bundle.macOS.files["MacOS/llama-server"], "binaries/llama-server");

  const windows = tauriBuildArgs(["build"], "win32").args;
  assert.deepEqual(JSON.parse(windows.at(-1)).bundle.externalBin, [
    "binaries/spiral-resume-engine",
    "binaries/llama-server",
  ]);
});

test("the helpers get the identity Tauri signs the app with", () => {
  const conf = JSON.parse(
    readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
  );
  assert.equal(signingIdentity(["build"], {}), conf.bundle.macOS.signingIdentity);
  assert.equal(signingIdentity(["build"], { APPLE_SIGNING_IDENTITY: "Someone" }), "Someone");
  assert.equal(signingIdentity(["build"], { APPLE_SIGNING_IDENTITY: "-" }), "");
  assert.equal(signingIdentity(["build", "--no-sign"], {}), "");
});

const seal = (file) =>
  execFileSync("codesign", ["--force", "-s", "-", "--options", "runtime", file], { stdio: "pipe" });

function fixtureApp(name) {
  const app = join(scratch, name);
  const mac = join(app, "Contents", "MacOS");
  mkdirSync(mac, { recursive: true });
  writeFileSync(
    join(app, "Contents", "Info.plist"),
    '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>app.spiral.fixture</string><key>CFBundleExecutable</key><string>spiral-wallpaper</string></dict></plist>',
  );
  const source = join(scratch, "main.c");
  writeFileSync(source, "int main(void) { return 0; }\n");
  for (const binary of ["spiral-wallpaper", "spiral-resume-engine", "llama-server"]) {
    execFileSync("cc", ["-o", join(mac, binary), source], { stdio: "pipe" });
  }
  return { app, mac };
}

test("llama-server keeps its three keys after the app is sealed, and then it is notarized", { skip: process.platform !== "darwin" }, () => {
  const { app, mac } = fixtureApp("Good.app");
  signLlamaServer(join(mac, "llama-server"), "");
  for (const file of [join(mac, "spiral-resume-engine"), join(mac, "spiral-wallpaper"), app]) seal(file);

  const calls = [];
  notarizeRelease(app, "Spiral.dmg", (file, args) => {
    calls.push([file, args[0], args.at(-1)]);
    if (file === "codesign") execFileSync(file, args, { stdio: "pipe" });
  });
  assert.deepEqual(calls.map(([file, first]) => `${file} ${first}`), [
    "codesign --verify",
    "xcrun notarytool",
    "xcrun stapler",
    "xcrun stapler",
  ]);
  assert.deepEqual(calls.slice(2).map((call) => call[2]), ["Spiral.dmg", app]);
});

test("nothing is sent to Apple when a helper has the wrong entitlements", { skip: process.platform !== "darwin" }, () => {
  const { app, mac } = fixtureApp("Bad.app");
  for (const file of ["llama-server", "spiral-resume-engine", "spiral-wallpaper"]) seal(join(mac, file));
  const calls = [];
  assert.throws(() => notarizeRelease(app, "Spiral.dmg", (file) => calls.push(file)), /llama-server/);
  assert.deepEqual(calls, ["codesign"]);

  signLlamaServer(join(mac, "llama-server"), "");
  signLlamaServer(join(mac, "spiral-wallpaper"), "");
  assert.throws(() => assertHelperEntitlements(app), /spiral-wallpaper/);
});

test("the tauri CLI runs through node, so Windows needs no .cmd shim", () => {
  const { file, args } = tauriCommand(["build", "--config", bundleConfig]);
  assert.equal(file, process.execPath);
  assert.equal(basename(args[0]), "tauri.js");
  assert.equal(existsSync(args[0]), true);
  assert.deepEqual(args.slice(1), ["build", "--config", bundleConfig]);
  const source = readFileSync(new URL("./tauri.mjs", import.meta.url), "utf8");
  assert.equal(source.includes('execFileSync("tauri"'), false);
});
