#!/usr/bin/env node
// Cut a release without being able to get it wrong.
//
//   node scripts/release.mjs spiral 2.0.3          bump, commit, tag — no push
//   node scripts/release.mjs spiral 2.0.3 --push   ...and push it
//
// It bumps and tags the same commit, so a tag always matches the version files.
import { spawnSync } from "node:child_process";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { APPS } from "./apps.manifest.mjs";
import { updateCatalogue } from "./update-catalogue.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const SEMVER = /^\d+\.\d+\.\d+$/;

const die = (message) => {
  process.stderr.write(`\nrelease: ${message}\n\n`);
  process.exit(1);
};

const say = (message) => process.stdout.write(`${message}\n`);

/** Run a command, returning trimmed stdout. Throws on failure by default. */
function run(command, args, { allowFailure = false } = {}) {
  const result = spawnSync(command, args, { cwd: ROOT, encoding: "utf8" });
  if (result.error) die(`could not run ${command}: ${result.error.message}`);
  if (result.status !== 0 && !allowFailure) {
    die(`${command} ${args.join(" ")} failed:\n${(result.stderr || result.stdout || "").trim()}`);
  }
  return { ok: result.status === 0, out: (result.stdout || "").trim() };
}

const [app, version, ...flags] = process.argv.slice(2);
const push = flags.includes("--push");

if (!APPS[app] || !version) {
  die(`usage: node scripts/release.mjs <app> <x.y.z> [--push]
apps: ${Object.keys(APPS).join(", ")}`);
}
if (!SEMVER.test(version)) die(`"${version}" is not a three-part version like 1.0.3.`);

const { tag: tagFor, name, builds } = APPS[app];
const tag = tagFor(version);

// ---------------------------------------------------------------------------
// Preflight. Every one of these has cost a real release or nearly has.
// ---------------------------------------------------------------------------

say(`\nReleasing ${name} ${version}  ->  ${tag}  (${builds})\n`);

// A dirty tree means the tagged commit would contain whatever you had open,
// and a release is the worst place to discover that.
if (run("git", ["status", "--porcelain"]).out) {
  die("the working tree has uncommitted changes. Commit or stash them first.");
}

const branch = run("git", ["rev-parse", "--abbrev-ref", "HEAD"]).out;
if (branch !== "main") {
  die(`you are on "${branch}". Releases are cut from main, so the tag points at what shipped.`);
}

// Behind origin means tagging a commit the rest of the world does not have as
// the tip — the release would omit whatever landed since.
run("git", ["fetch", "origin", "--quiet", "--tags"]);
const behind = run("git", ["rev-list", "--count", "HEAD..origin/main"]).out;
if (behind !== "0") {
  die(`main is ${behind} commit(s) behind origin. Pull first, or the release omits them.`);
}

// An existing tag is either a re-release (which needs a deliberate force) or a
// typo. Neither should be resolved silently.
if (run("git", ["rev-parse", "-q", "--verify", `refs/tags/${tag}`], { allowFailure: true }).ok) {
  die(`tag ${tag} already exists locally. Pick another version, or delete it deliberately.`);
}
if (run("git", ["ls-remote", "--tags", "origin", tag]).out) {
  die(`tag ${tag} already exists on origin. That version has been cut before.`);
}

// Going backwards produces an "update" that installs an older build than the
// one already running — the failure an updater cannot recover from.
//
// Equal is the first-release case: the files already carry 0.1.0 because
// that is the version the app was built at, and no tag exists yet. Bumping
// to 0.1.1 just to satisfy this check would ship the wrong number. Skip the
// bump and tag this commit.
const current = run("node", ["scripts/version.mjs", "check", app]).out.match(/(\d+\.\d+\.\d+)/)[1];
const rank = (v) => v.split(".").reduce((total, part) => total * 1e3 + Number(part), 0);
if (rank(version) < rank(current)) {
  die(`${app} is already ${current}. ${version} is not newer, so this would ship a downgrade.`);
}
const bump = version !== current;
say(bump ? `  ${current}  ->  ${version}` : `  ${current} already in the files — first tag, no bump`);

// ---------------------------------------------------------------------------
// Write, verify, commit, tag. In that order, which is the whole point.
// ---------------------------------------------------------------------------

if (bump) {
  say("\nWriting the four version files…");
  run("node", ["scripts/version.mjs", "set", app, version]);

  // Belt and braces: `set` just wrote them, and this proves it, so a tag is
  // never created over files that only *should* be right.
  say("Checking they agree…");
  say(`  ${run("node", ["scripts/version.mjs", "check", app]).out}`);

  say("Updating the site catalogue…");
  updateCatalogue(app, version);
  say(`  ${run("node", ["scripts/downloads.mjs", "check"]).out.split("\n").filter(Boolean).join("\n  ")}`);

  const changed = run("git", ["status", "--porcelain"]).out;
  say(`\nCommitting ${changed.split("\n").length} file(s)…`);
  run("git", ["commit", "-aqm", `chore: release ${name} ${version}`]);
} else {
  // First-tag path: files already carry this version, but the site may still
  // be on an older number — rewrite the catalogue into this same commit tree
  // only if it actually changes (otherwise leave HEAD alone).
  updateCatalogue(app, version);
  const siteChanged = run("git", ["status", "--porcelain", "--", "collection/lib"]).out;
  if (siteChanged) {
    say("Committing the site catalogue to match…");
    run("git", ["add", "collection/lib"]);
    run("git", ["commit", "-aqm", `chore: point the catalogue at ${name} ${version}`]);
  }
}

// HEAD now carries this version, bumped or not.
run("git", ["tag", "-a", tag, "-m", `${name} ${version}`]);
say(`Tagged ${tag} on ${run("git", ["rev-parse", "--short", "HEAD"]).out}`);

// Final proof, against the tree as it now stands.
run("node", ["scripts/version.mjs", "tag", tag]);
say(`Verified ${tag} against the version files.`);

if (!push) {
  say(`
Nothing has been pushed. Publishing is a separate, deliberate act:

  git push origin main ${tag}

GitHub Actions is off, so pushing the tag does not build or publish anything. Build, sign, notarize and publish by hand.
`);
  process.exit(0);
}

say("\nPushing main and the tag…");
run("git", ["push", "origin", "main", tag]);
say("Pushed.");

say(`
Nothing builds on push (GitHub Actions is off). Build, sign, notarize and
publish ${tag} by hand, then check it with:

  gh release view ${tag}
`);
