import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const ENTRY_GZIP_BUDGET = 90_000;

const dist = join(dirname(fileURLToPath(import.meta.url)), "../dist");
const modulePath = /\/src\/modules\/(?:wallpaper|resume)\//;

function fail(message) {
  process.stderr.write(`check-chunks: ${message}\n`);
  process.exit(1);
}

function readBuildFile(name) {
  const path = join(dist, ".vite", name);
  if (!existsSync(path)) fail(`dist/.vite/${name} is missing. Run the production build first.`);
  return JSON.parse(readFileSync(path, "utf8"));
}

/** The entry and every chunk it imports statically. */
function entryChunks(manifest) {
  const chunks = new Set();
  function visit(chunk) {
    if (chunks.has(chunk)) return;
    chunks.add(chunk);
    for (const next of chunk.imports ?? []) visit(manifest[next]);
  }
  for (const chunk of Object.values(manifest)) if (chunk.isEntry) visit(chunk);
  if (chunks.size === 0) fail("the Vite manifest has no entry.");
  return [...chunks];
}

const { staticIds } = readBuildFile("static-modules.json");
const chunks = entryChunks(readBuildFile("manifest.json"));

const hits = [...staticIds, ...chunks.map((chunk) => `/${chunk.src ?? ""}`)].filter((id) => modulePath.test(id));
if (hits.length > 0) fail(`the entry static graph includes a module:\n${hits.join("\n")}`);
console.log("check-chunks: the entry static graph leaves Wallpaper and Resume out");

const gzip = chunks
  .flatMap((chunk) => [chunk.file, ...(chunk.css ?? [])])
  .reduce((total, file) => total + gzipSync(readFileSync(join(dist, file))).length, 0);
if (gzip > ENTRY_GZIP_BUDGET) fail(`entry gzip is ${gzip} bytes. The budget is ${ENTRY_GZIP_BUDGET}.`);
console.log(`check-chunks: entry gzip ${gzip} bytes, budget ${ENTRY_GZIP_BUDGET}`);
