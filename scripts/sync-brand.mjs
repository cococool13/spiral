#!/usr/bin/env node
// Copy allowlisted paths from /brand into a surface's gitignored destinations.
//
//   node scripts/sync-brand.mjs collection
//   node scripts/sync-brand.mjs --all
import { copyFileSync, cpSync, existsSync, mkdirSync, rmSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SURFACES } from "./brand-manifest.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const brandSrc = path.join(ROOT, "brand");

const die = (message) => {
  console.error(`sync-brand: ${message}`);
  process.exit(1);
};

function wipe(pkgRoot, dirs) {
  for (const rel of dirs) {
    const abs = path.join(pkgRoot, rel);
    rmSync(abs, { recursive: true, force: true });
  }
}

function copyEntry(pkgRoot, entry) {
  const from = path.join(brandSrc, entry.from);

  if (entry.mode === "tree") {
    const to = path.join(pkgRoot, entry.destRoot, entry.to);
    mkdirSync(path.dirname(to), { recursive: true });
    cpSync(from, to, { recursive: true });
    return;
  }

  if (entry.mode === "file") {
    const to = path.join(pkgRoot, entry.to);
    mkdirSync(path.dirname(to), { recursive: true });
    copyFileSync(from, to);
    return;
  }

  die(`unknown entry mode: ${entry.mode}`);
}

function syncSurface(id) {
  const surface = SURFACES[id];
  if (!surface) die(`unknown surface "${id}". Known: ${Object.keys(SURFACES).join(", ")}.`);

  const pkgRoot = path.join(ROOT, surface.root);
  if (!existsSync(brandSrc)) {
    die(`${brandSrc} not found. /brand must exist at the repo root.`);
  }

  // Collection needs destRoot on every tree entry.
  const entries = surface.entries.map((e) =>
    e.mode === "tree" ? { ...e, destRoot: surface.destRoot } : e,
  );

  // Validate every source before wiping destinations — otherwise a missing
  // mark leaves public/brand/ half-deleted and the surface unbuildable.
  const missing = [];
  for (const entry of entries) {
    const from = path.join(brandSrc, entry.from);
    if (!existsSync(from)) missing.push(`/brand/${entry.from}`);
  }
  if (missing.length) {
    die(`missing sources:\n  ${missing.join("\n  ")}`);
  }

  wipe(pkgRoot, surface.wipeDirs);

  for (const entry of entries) copyEntry(pkgRoot, entry);
  console.log(`sync-brand[${id}]: copied ${entries.length} entries`);
}

const args = process.argv.slice(2);
if (args.includes("--all")) {
  for (const id of Object.keys(SURFACES)) syncSurface(id);
  process.exit(0);
}

const id = args[0];
if (!id) {
  die(`usage: node scripts/sync-brand.mjs <${Object.keys(SURFACES).join("|")}|--all>`);
}
syncSurface(id);
