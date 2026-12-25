#!/usr/bin/env node
// Does the download page still describe reality?
//
//   node scripts/downloads.mjs check      offline: the file agrees with itself
//   node scripts/downloads.mjs latest     online: it agrees with what shipped
//
// `latest` calls the GitHub API, so run it by hand rather than in ci.
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const SOURCE = "collection/lib/apps.ts";

let failed = false;
const bad = (message) => {
  process.stderr.write(`downloads: ${message}\n`);
  failed = true;
};
const say = (message) => process.stdout.write(`${message}\n`);

/**
 * The apps, read with regexes so this check needs no TypeScript toolchain.
 * Anything it cannot parse is reported, never skipped.
 */
function parse() {
  const text = readFileSync(resolve(ROOT, SOURCE), "utf8");

  // `const RELEASE = "https://…/releases/download/v1.0.3";`
  const consts = Object.fromEntries(
    [...text.matchAll(/const\s+([A-Z_]+)\s*=\s*"([^"]+)"/g)].map((m) => [m[1], m[2]]),
  );
  const expand = (url) => url.replace(/\$\{([A-Z_]+)\}/g, (_, name) => consts[name] ?? `\${${name}}`);

  // Split on `slug:` so each app's fields cannot be read from its neighbour.
  const blocks = text.split(/\n\s*slug:\s*"/).slice(1);
  return blocks.map((block) => {
    const slug = block.slice(0, block.indexOf('"'));
    const field = (name) => block.match(new RegExp(`${name}:\\s*"([^"]+)"`))?.[1];
    const urls = [...block.matchAll(/url:\s*[`"]([^`"]+)[`"]/g)].map((m) => expand(m[1]));
    return { slug, status: field("status"), version: field("version"), urls };
  });
}

/** `https://github.com/owner/repo/releases/download/v1.0.3/x.dmg` -> parts. */
function dissect(url) {
  const m = url.match(/github\.com\/([^/]+)\/([^/]+)\/releases\/download\/([^/]+)\/(.+)$/);
  return m ? { owner: m[1], repo: m[2], tag: m[3], file: m[4] } : null;
}

const versionOf = (tag) => tag.match(/(\d+\.\d+\.\d+)/)?.[1];

// ---------------------------------------------------------------------------
// Offline: the file agrees with itself
// ---------------------------------------------------------------------------

function check() {
  const apps = parse();
  if (!apps.length) bad(`could not read any apps out of ${SOURCE}`);

  for (const { slug, status, version, urls } of apps) {
    if (!status) {
      bad(`${slug}: no status`);
      continue;
    }
    if (status === "coming-soon") {
      // Nothing to be stale about, and offering a download would be the bug.
      if (urls.length) bad(`${slug}: is "coming-soon" but still carries ${urls.length} download URL(s)`);
      continue;
    }
    if (!version) {
      bad(`${slug}: is "${status}" but declares no version`);
      continue;
    }

    for (const url of urls) {
      const parts = dissect(url);
      if (!parts?.file.endsWith(".dmg")) continue;

      const tagVersion = versionOf(parts.tag);
      if (tagVersion && tagVersion !== version) {
        bad(`${slug}: says ${version} but links at tag ${parts.tag}\n    ${url}`);
      }
      // `Spiral.Wallpaper_1.0.2_universal.dmg` under a v1.0.3 tag is the
      // half-done bump — the constant was updated and the filename was not.
      const fileVersion = parts.file.match(/_(\d+\.\d+\.\d+)_/)?.[1];
      if (fileVersion && fileVersion !== version) {
        bad(`${slug}: says ${version} but the filename says ${fileVersion}\n    ${url}`);
      }
    }
    if (!failed) say(`  ${slug}: ${status} ${version} — links agree`);
  }
}

// ---------------------------------------------------------------------------
// Online: the file agrees with what actually shipped
// ---------------------------------------------------------------------------

async function latest() {
  const apps = parse();

  async function listReleases(owner, repo) {
    const api = `https://api.github.com/repos/${owner}/${repo}/releases?per_page=100`;
    const headers = { accept: "application/vnd.github+json" };
    if (process.env.GITHUB_TOKEN) headers.authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
    const response = await fetch(api, { headers });
    if (!response.ok) throw new Error(`GitHub said ${response.status} for ${owner}/${repo}`);
    return response.json();
  }

  for (const { slug, status, version, urls } of apps) {
    if (status === "coming-soon") {
      say(`  ${slug}: coming soon — nothing published to compare against`);
      continue;
    }
    // The repository is taken from the URL rather than from a table here, so
    // there is no second mapping to drift. An app that publishes from another
    // repository is checked there without being told.
    const parts = urls.map(dissect).find(Boolean);
    if (!parts) {
      say(`  ${slug}: no release URL to check`);
      continue;
    }

    let published;
    try {
      // The repo also carries old resume-v, clean-v and slim-v releases.
      const releases = (await listReleases(parts.owner, parts.repo)).filter(
        (release) => !release.draft && !release.prerelease && /^v\d/.test(release.tag_name),
      );
      published = versionOf(releases[0]?.tag_name ?? "");
    } catch (error) {
      bad(`${slug}: could not reach GitHub: ${error.message}`);
      continue;
    }

    if (!published) {
      bad(`${slug}: no published v* release on ${parts.owner}/${parts.repo}`);
    } else if (published !== version) {
      bad(
        `${slug}: the site offers ${version}, but ${parts.owner}/${parts.repo} has published ${published}.\n` +
          `    Update ${SOURCE} — visitors are being handed the older build.`,
      );
    } else {
      say(`  ${slug}: ${version} — matches the latest release of ${parts.owner}/${parts.repo}`);
    }
  }
}

const [command] = process.argv.slice(2);

if (command === "check") {
  say(`Checking ${SOURCE} against itself…`);
  check();
} else if (command === "latest") {
  say(`Checking ${SOURCE} against published releases…`);
  await latest();
} else {
  process.stderr.write(`usage:
  node scripts/downloads.mjs check     the file agrees with itself (no network)
  node scripts/downloads.mjs latest    the file agrees with what shipped
`);
  process.exit(1);
}

process.exit(failed ? 1 : 0);
