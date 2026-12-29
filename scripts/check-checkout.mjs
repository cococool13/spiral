#!/usr/bin/env node
// The app's Buy and lost-key links must match the site's, collection/lib/checkout.ts.
//
//   node scripts/check-checkout.mjs
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const APP = "apps/spiral-blood/prefs/state.blood";
const SITE = "collection/lib/checkout.ts";
const app = read(APP);
const site = read(SITE);

for (const [ours, theirs] of [["BUY_URL", "CHECKOUT_URL"], ["RESEND_URL", "RESEND_URL"]]) {
  const inApp = app.match(new RegExp(`const ${ours}: str = "([^"]+)"`))?.[1];
  const onSite = site.match(new RegExp(`const ${theirs} = "([^"]+)"`))?.[1];
  if (!inApp || inApp !== onSite) {
    console.error(`check-checkout: ${APP} ${ours} is ${inApp}, but ${SITE} ${theirs} is ${onSite}`);
    process.exit(1);
  }
}
console.log("check-checkout: the app and the site open the same links");
