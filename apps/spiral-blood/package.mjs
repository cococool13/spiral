#!/usr/bin/env node
// Makes a release of the version in core/version.blood: builds, signs and notarizes the app and its disk
// image, has GitHub sign the update, and leaves everything in dist/ and in a draft release. `ship` publishes it.
//
//   node apps/spiral-blood/package.mjs
//
// Two update feeds go out. Spiral 3 reads spiral-3.json. Spiral 2 reads latest.json, installs whatever it names
// in one click and cannot tell which macOS that needs, so latest.json keeps naming the last version that runs on
// macOS 11. Point it at a newer one only when leaving those Macs behind is intended.

import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");
const dist = join(root, "dist");
const REPO = "cococool13/spiral";
const IDENTITY = process.env.APPLE_SIGNING_IDENTITY || "Developer ID Application";
const TAR = "Spiral.app.tar.gz";

const run = (cmd, args, options = {}) => execFileSync(cmd, args, { cwd: dist, stdio: "inherit", ...options });
const read = (cmd, args) => execFileSync(cmd, args, { cwd: root, encoding: "utf8" }).trim();
const sha256 = (file) => createHash("sha256").update(readFileSync(join(dist, file))).digest("hex");

const version = readFileSync(join(here, "core/version.blood"), "utf8").match(/VERSION: str = "(\d+\.\d+\.\d+)"/)[1];
const tag = `v${version}`;
const dmg = `Spiral_${version}_universal.dmg`;
const notes = readFileSync(join(root, "changelog.md"), "utf8").match(new RegExp(`^## .*Spiral ${version.replaceAll(".", "\\.")}\\n\\n(.+)$`, "m"))?.[1];
if (!notes) throw new Error(`changelog.md has no "Spiral ${version}" entry`);
if (JSON.parse(read("gh", ["release", "list", "--repo", REPO, "--limit", "50", "--json", "tagName"])).some((r) => r.tagName === tag)) {
  throw new Error(`${tag} already exists. Raise the version, or delete the draft if it never went out.`);
}

// Only GitHub holds the updater key, so with Actions off the update cannot be signed. Found out here, not after notarizing.
if (read("gh", ["api", `repos/${REPO}/actions/permissions`, "--jq", ".enabled"]) !== "true") {
  throw new Error(`GitHub Actions is off for ${REPO}, and only it can sign the update. Ask Cohen before turning it on, and turn it off after.`);
}

function notarize(file) {
  const answer = JSON.parse(read("asc", ["notarization", "submit", "--file", join(dist, file), "--wait", "--timeout", "30m"]));
  if (answer.data.attributes.status !== "Accepted") throw new Error(`Apple said ${answer.data.attributes.status} for ${file}: ${answer.data.id}`);
}

/** Checks the signature GitHub made against the key every shipped Spiral trusts (minisign, prehashed). */
function checkSignature(signature) {
  const lines = (text) => Buffer.from(text, "base64").toString().split("\n");
  const trusted = readFileSync(join(here, "guard/update.blood"), "utf8").match(/key: "([^"]+)"/)[1];
  const key = Buffer.from(lines(trusted)[1], "base64");
  const signed = Buffer.from(lines(signature)[1], "base64");
  const spki = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.subarray(10)]);
  const hash = createHash("blake2b512").update(readFileSync(join(dist, TAR))).digest();
  const ok = signed.subarray(0, 2).toString() === "ED" && signed.subarray(2, 10).equals(key.subarray(2, 10))
    && verify(null, hash, createPublicKey({ key: spki, format: "der", type: "spki" }), signed.subarray(10));
  if (!ok) throw new Error("GitHub's signature does not match the key shipped apps trust");
}

mkdirSync(dist);
run("node", ["bundle.mjs"], { cwd: here, env: { ...process.env, APPLE_SIGNING_IDENTITY: IDENTITY } });
const app = join(here, "build/Spiral.app");
run("mac-dmg", [app, dmg, "--art", join(here, "art/art.jpg")]);
run("codesign", ["--force", "--timestamp", "--sign", IDENTITY, dmg]);
notarize(dmg);
for (const file of [dmg, app]) run("xcrun", ["stapler", "staple", file]);
run("spctl", ["--assess", "--type", "execute", app]);
// AppleDouble files would break the seal once an update unpacks them.
run("tar", ["--no-mac-metadata", "--no-xattrs", "-czf", TAR, "-C", dirname(app), "Spiral.app"], { env: { ...process.env, COPYFILE_DISABLE: "1" } });

run("gh", ["release", "create", tag, "--repo", REPO, "--draft", "--target", read("git", ["rev-parse", "HEAD"]), "--title", `Spiral ${version}`, "--notes", notes, dmg, TAR]);
const started = read("gh", ["workflow", "run", "sign-update.yml", "--repo", REPO, "--ref", "main", "-f", `tag=${tag}`, "-f", `sha256=${sha256(TAR)}`]);
const job = started.match(/runs\/(\d+)/)?.[1];
if (!job) throw new Error(`GitHub did not say which run signs the update: ${started}`);
run("gh", ["run", "watch", job, "--repo", REPO, "--exit-status", "--interval", "5"], { stdio: ["ignore", "ignore", "inherit"] });
run("gh", ["release", "download", tag, "--repo", REPO, "--pattern", `${TAR}.sig`]);
const signature = readFileSync(join(dist, `${TAR}.sig`), "utf8").trim();
checkSignature(signature);

const url = `https://github.com/${REPO}/releases/download/${tag}/${TAR}`;
writeFileSync(join(dist, "spiral-3.json"), `${JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms: { "darwin-aarch64": { signature, url } } }, null, 2)}\n`);
run("gh", ["release", "download", "--repo", REPO, "--pattern", "latest.json"]);
writeFileSync(join(dist, "SHA256SUMS.txt"), [dmg, TAR].map((file) => `${sha256(file)}  ${file}\n`).join(""));
run("gh", ["release", "upload", tag, "--repo", REPO, "spiral-3.json", "latest.json", "SHA256SUMS.txt"]);
console.log(`${tag} is ready in dist/ and as a draft release`);
