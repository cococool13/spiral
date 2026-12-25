#!/usr/bin/env node
// Points README.md at a release that now exists.
//
//   node scripts/update-release-docs.mjs --version 1.0.2
//
// Run it after publishing, never before: a README promising a build nobody can
// download is worse than one a release behind.
import { readFileSync, writeFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const README = resolve(dirname(fileURLToPath(import.meta.url)), "../README.md");
const PHRASE = /(Published download is Spiral \*\*v)\d+\.\d+\.\d+(\*\*)/;

const version = process.argv[process.argv.indexOf("--version") + 1];
if (!process.argv.includes("--version") || !/^\d+\.\d+\.\d+$/.test(version ?? "")) {
  throw new Error("usage: node scripts/update-release-docs.mjs --version <x.y.z>");
}

const text = readFileSync(README, "utf8");
if (!PHRASE.test(text)) {
  throw new Error(`README.md no longer says "Published download is Spiral **vX.Y.Z**". Fix PHRASE to match the new wording.`);
}
writeFileSync(README, text.replace(PHRASE, `$1${version}$2`));
process.stdout.write(`README.md -> v${version}\n`);
