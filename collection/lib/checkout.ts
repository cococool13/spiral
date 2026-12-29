/** Spiral Collection checkout ($15 one-time) and lost-key page, served by the licensing Worker.
 *  The app has its own copy in apps/spiral-blood/prefs/state.blood; `node scripts/check-checkout.mjs` compares them. */
export const CHECKOUT_URL = "https://licensing.cohencool.workers.dev/buy/spiral";
export const RESEND_URL = "https://licensing.cohencool.workers.dev/resend";
