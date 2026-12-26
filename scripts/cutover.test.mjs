import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { after, test } from "node:test";
import assert from "node:assert/strict";

import { MIRRORS } from "./sync-checkout.mjs";
import { rewriteCatalogue } from "./update-catalogue.mjs";
import { SURFACES } from "./brand-manifest.mjs";
import { APPS } from "./apps.manifest.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const { version: currentVersion } = JSON.parse(
  readFileSync(join(ROOT, APPS.spiral.dir, "package.json"), "utf8"),
);
const scratch = mkdtempSync(join(tmpdir(), "spiral-cutover-"));
after(() => rmSync(scratch, { recursive: true, force: true }));

function run(args, { cwd = ROOT, env = process.env } = {}) {
  return spawnSync(process.execPath, args, { encoding: "utf8", cwd, env });
}

/** A throwaway repo holding the scripts and the named files. */
function copyOf(name, files) {
  const root = join(scratch, name);
  for (const file of ["scripts", ...files]) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    cpSync(join(ROOT, file), join(root, file), { recursive: true });
  }
  return root;
}

test("a v2 tag is checked against the live files", () => {
  const tag = APPS.spiral.tag(currentVersion);
  const ok = run(["scripts/version.mjs", "tag", tag]);
  assert.equal(ok.status, 0, ok.stderr);
  assert.equal(ok.stdout, `${tag}: spiral ${currentVersion} — all four files agree\n`);

  const [major, minor, patch] = currentVersion.split(".").map(Number);
  const nextTag = APPS.spiral.tag(`${major}.${minor}.${patch + 1}`);
  const ahead = run(["scripts/version.mjs", "tag", nextTag]);
  assert.equal(ahead.status, 1);
  assert.ok(ahead.stderr.includes(`but all four files say ${currentVersion}.`));
});

test("release.mjs refuses an unknown id before it touches git", () => {
  const result = run(["scripts/release.mjs", "clean", "0.1.0"]);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /usage: node scripts\/release\.mjs/);
  assert.equal(result.stdout, "");
});

test("checkout has one mirror and brand has the spiral surface", () => {
  assert.deepEqual(MIRRORS, ["apps/spiral/src/lib/checkout.ts"]);
  assert.deepEqual(Object.keys(SURFACES).sort(), ["collection", "spiral"]);
});

test("a future catalogue bump writes Spiral asset names", () => {
  const src = readFileSync(join(ROOT, "collection/lib/apps.ts"), "utf8");
  const next = rewriteCatalogue(src, "spiral", "9.8.7");
  assert.match(next, /Spiral_9\.8\.7_universal\.dmg/);
  assert.match(next, /releases\/download\/v9\.8\.7/);
  assert.match(next, /version: "9\.8\.7"/);
});

test("a bumped catalogue passes its check, and a second bump says it is already there", () => {
  const root = copyOf("catalogue", ["collection/lib/apps.ts"]);
  run(["scripts/update-catalogue.mjs", "spiral", "9.8.7"], { cwd: root });
  const again = run(["scripts/update-catalogue.mjs", "spiral", "9.8.7"], { cwd: root });
  assert.match(again.stdout, /already at 9\.8\.7/);
  const check = () => run(["scripts/downloads.mjs", "check"], { cwd: root });
  assert.equal(check().status, 0, check().stderr);

  const catalogue = join(root, "collection/lib/apps.ts");
  writeFileSync(catalogue, readFileSync(catalogue, "utf8").replace("Spiral_9.8.7_", "Spiral_9.8.6_"));
  assert.equal(check().status, 1);
});

test("without cargo, every workspace crate in Cargo.lock moves together", () => {
  const tauri = `${APPS.spiral.dir}/src-tauri`;
  const root = copyOf("version", [
    `${APPS.spiral.dir}/package.json`,
    `${tauri}/tauri.conf.json`,
    `${tauri}/Cargo.toml`,
    `${tauri}/Cargo.lock`,
  ]);
  const lockPath = join(root, tauri, "Cargo.lock");
  const before = readFileSync(lockPath, "utf8");
  const result = run(["scripts/version.mjs", "set", "spiral", "9.8.7"], { cwd: root, env: { PATH: "" } });
  assert.equal(result.status, 0, result.stderr);
  const moved = readFileSync(lockPath, "utf8")
    .split("[[package]]")
    .filter((entry) => entry.includes('version = "9.8.7"'));
  assert.deepEqual(
    moved.map((entry) => entry.match(/name = "([^"]+)"/)[1]),
    ["resume-core", "resume-proto", "spiral-resume-engine", "spiral-wallpaper"],
  );
  assert.equal(moved.some((entry) => /^source/m.test(entry)), false);
  assert.equal(readFileSync(lockPath, "utf8").length, before.length);
});

test("the release docs step updates the README and succeeds", () => {
  const root = copyOf("docs", ["README.md", "AGENTS.md"]);
  const result = run(["scripts/update-release-docs.mjs", "--version", "9.8.7"], { cwd: root });
  assert.equal(result.status, 0, result.stderr);
  const readme = join(root, "README.md");
  assert.match(readFileSync(readme, "utf8"), /Spiral \*\*v9\.8\.7\*\*/);

  writeFileSync(readme, "reworded\n");
  assert.notEqual(run(["scripts/update-release-docs.mjs", "--version", "9.8.7"], { cwd: root }).status, 0);
});

test("a missing scan root fails the hex check", () => {
  const root = copyOf("hex", []);
  for (const dir of SURFACES.collection.hex.scan) mkdirSync(join(root, "collection", dir), { recursive: true });
  assert.equal(run(["scripts/check-hex.mjs", "collection"], { cwd: root }).status, 0);
  renameSync(join(root, "collection/components"), join(root, "collection/ui"));
  const result = run(["scripts/check-hex.mjs", "collection"], { cwd: root });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /missing scan root components/);
});

test("a copy-only fix can say why it has no rule", () => {
  const guard = (body) =>
    spawnSync("bash", ["scripts/guardrails/check-bug-then-rule.sh", "fix: typo", "-", "-"], {
      cwd: ROOT,
      env: { ...process.env, PR_BODY: body, CHANGED_FILES: "README.md" },
    }).status;
  assert.equal(guard("Rule: none (typo)"), 0);
  assert.equal(guard("Rule: none"), 1);
});
