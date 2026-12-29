#!/usr/bin/env node
// The app's version lives in one file, which the app and its bundle follow.
//
//   node scripts/version.mjs check              print it
//   node scripts/version.mjs set spiral 3.0.1   write it
//   node scripts/version.mjs tag v3.0.0         does that tag match?
import { readFileSync, writeFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { APPS, parseTag } from "./apps.manifest.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const LINE = /(VERSION: str = ")(\d+\.\d+\.\d+)(")/;

const fail = (message) => {
  process.stderr.write(`version: ${message}\n`);
  process.exit(1);
};

const pathOf = (app) => resolve(ROOT, APPS[app]?.version ?? fail(`unknown app "${app}". Known: ${Object.keys(APPS).join(", ")}`));
const versionOf = (app) => readFileSync(pathOf(app), "utf8").match(LINE)?.[2] ?? fail(`no version in ${APPS[app].version}`);

const [command, ...rest] = process.argv.slice(2);
if (command === "check") {
  for (const app of rest.length ? rest : Object.keys(APPS)) process.stdout.write(`${app}: ${versionOf(app)}\n`);
} else if (command === "set" && rest.length === 2) {
  const [app, version] = rest;
  if (!/^\d+\.\d+\.\d+$/.test(version)) fail(`"${version}" is not a bare x.y.z version`);
  const path = pathOf(app);
  versionOf(app);
  writeFileSync(path, readFileSync(path, "utf8").replace(LINE, `$1${version}$3`));
  process.stdout.write(`${app}: set to ${version}\n`);
} else if (command === "tag" && rest.length === 1) {
  const parsed = parseTag(rest[0]);
  if (!parsed) fail(`"${rest[0]}" is not a release tag this repo understands. Expected v<x.y.z>.`);
  const found = versionOf(parsed.app);
  if (found !== parsed.version) fail(`tag ${rest[0]} says ${parsed.app} is ${parsed.version}, but ${APPS[parsed.app].version} says ${found}.`);
  process.stdout.write(`${rest[0]}: ${parsed.app} ${found}\n`);
} else fail("usage: check [app] | set <app> <x.y.z> | tag <tag>");
