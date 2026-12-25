import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { after, test } from "node:test";

const script = fileURLToPath(new URL("./check-boundaries.mjs", import.meta.url));
const src = mkdtempSync(join(tmpdir(), "spiral-boundaries-"));
after(() => rmSync(src, { recursive: true, force: true }));

test("a module that imports another module's folder is caught", () => {
  for (const name of ["wallpaper", "resume"]) mkdirSync(join(src, "modules", name), { recursive: true });
  writeFileSync(join(src, "modules/types.ts"), "export {};\n");
  writeFileSync(join(src, "modules/wallpaper/index.tsx"), 'import "../types";\n');
  writeFileSync(join(src, "modules/resume/index.tsx"), 'import type { A } from "../types";\n');
  const check = () => spawnSync(process.execPath, [script, src], { encoding: "utf8" });
  assert.equal(check().status, 0);

  writeFileSync(join(src, "modules/resume/index.tsx"), 'import X from "../wallpaper";\n');
  const result = check();
  assert.equal(result.status, 1);
  assert.match(result.stderr, /modules\/resume\/index\.tsx imports modules\/wallpaper/);
});
