import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

import { engineFile, engineLayout, readTarget } from "./build-engine.mjs";

test("a universal target builds both slices and the lipo Tauri looks up", () => {
  assert.deepEqual(engineLayout("universal-apple-darwin"), {
    slices: ["aarch64-apple-darwin", "x86_64-apple-darwin"],
    lipo: engineFile("universal-apple-darwin"),
  });
  assert.equal(engineFile("universal-apple-darwin", "darwin"), "spiral-resume-engine-universal-apple-darwin");
});

test("one target keeps that triple, including the Windows suffix", () => {
  assert.deepEqual(engineLayout("aarch64-apple-darwin"), { slices: ["aarch64-apple-darwin"], lipo: null });
  assert.equal(engineFile("aarch64-apple-darwin", "darwin"), "spiral-resume-engine-aarch64-apple-darwin");
  assert.equal(
    engineFile("x86_64-pc-windows-msvc", "win32"),
    "spiral-resume-engine-x86_64-pc-windows-msvc.exe",
  );
});

test("the target comes from --target or TAURI_ENV_TARGET_TRIPLE", () => {
  assert.equal(readTarget(["--target", "universal-apple-darwin"], {}), "universal-apple-darwin");
  assert.equal(readTarget(["--target=x86_64-apple-darwin"], {}), "x86_64-apple-darwin");
  assert.equal(readTarget([], { TAURI_ENV_TARGET_TRIPLE: "aarch64-apple-darwin" }), "aarch64-apple-darwin");
  assert.equal(readTarget(["--target", "universal-apple-darwin"], { TAURI_ENV_TARGET_TRIPLE: "aarch64-apple-darwin" }), "universal-apple-darwin");
  assert.equal(readTarget([], {}), "");
});

test("no script or Rust source names one machine's home directory", () => {
  const app = fileURLToPath(new URL("..", import.meta.url));
  const roots = ["scripts", "src", "src-tauri/src", "src-tauri/engine", "src-tauri/crates"];
  const skip = new Set(["node_modules", "target", "binaries", "dist"]);
  // The home running this test, this Mac's old one, and the agents folder.
  // Made-up homes in fixtures (/Users/ada) are fine.
  const homes = [homedir(), ["", "Users", "cococool"].join("/")].map((home) =>
    home.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"),
  );
  const machinePath = new RegExp(`(?:${homes.join("|")})(?![\\w-])|[.]agents/`);
  const hits = [];
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (skip.has(entry.name)) continue;
      const path = join(dir, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (/\.(mjs|js|ts|tsx|rs)$/.test(entry.name)) {
        const text = readFileSync(path, "utf8");
        if (machinePath.test(text)) hits.push(path.slice(app.length));
      }
    }
  };
  for (const root of roots) walk(join(app, root));
  assert.deepEqual(hits, []);
});
