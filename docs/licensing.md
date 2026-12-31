# Licensing

Spiral Collection is sold once ($15) through Stripe Checkout, with Stripe
Managed Payments as merchant of record. One license key covers Spiral. Source stays public; shipped binaries stay locked without a key.

Keys are issued, stored and checked by the shared licensing Worker in
`~/src/licensing` (one Worker and one D1 database for every Cohen Mac app;
Spiral is the row `app_id = spiral`). Stripe only tells that Worker a payment
happened.

## Buy

The links live in `collection/lib/checkout.ts` for the site and
`apps/spiral-blood/prefs/state.blood` for the app. `node scripts/check-checkout.mjs`
fails when they differ.

| Constant | Use |
| --- | --- |
| `CHECKOUT_URL` | `…/buy/spiral` — the Worker opens a Stripe Checkout Session |
| `RESEND_URL` | `…/resend` — buyer enters an email, keys are re-sent (rate-limited, never says whether the email exists) |

After paying, the buyer lands on the Worker's `/thanks` page, which shows the key
and links to `https://spiralcc.tech/thanks` for downloads. The key is also emailed.

## Keys

`LIC1.<payload>.<signature>`: a base64url JSON payload (`app`, license id, email
hash, issue time, key id) signed with Ed25519. The app carries only public keys
(`apps/spiral-blood/guard/key.blood`), so a launch verifies offline and a forged or
edited key never unlocks.

## When it is asked

Spiral opens on the pictures. Trying one on the desktop needs no license; the first click to keep one opens
**Activate**, and so do Resume and Settings. There is no trial. The clicked picture is kept once a license is
there, and the old wallpaper stays when the person goes back, closes or quits.

## Activate

1. Buyer pastes the key on **Activate**.
2. The app verifies the signature offline, then POSTs `{ key, app: "spiral", device }`
   to `https://licensing.cohencool.workers.dev/activate`. `device` is a SHA-256 of the
   machine id, so one computer counts once (limit 3).
3. The key is stored in the OS keychain. Builds through Wallpaper 1.0.4 and
   Resume 0.1.2 did not persist it on macOS or Windows. That was fixed 2026-10-22.
4. Launches verify offline. About once a week the app asks the server again; a
   refund, dispute or revocation locks it then, and it stays locked until the server
   says yes again. If the server cannot be reached, the app keeps working for 30 days
   after the last good check.

Override the server at dev time with `SPIRAL_LICENSE_URL` (full URL including `/activate`).

## Activate with email

No account and no password. The key stays the default and the fallback.

1. On **Activate**, the buyer picks **Email** and enters the email they paid with.
2. The app POSTs `{ app: "spiral", email }` to `<validator>/request`. The server
   always answers the same way, so it never says whether the email bought a license.
   It emails a 6-digit code when it did.
3. The buyer enters the code. The app POSTs `{ app: "spiral", email, code, device_id }`
   to `<validator>/verify`. `device_id` is the same machine hash as key activation.
4. The server returns the signed key, exactly like `/activate`. The app verifies it
   offline and stores it, so launches and weekly checks work the same as with a pasted key.

`<validator>` is the `/activate` URL above, so `SPIRAL_LICENSE_URL` moves all three
endpoints. The app trims and lowercases the email and requires exactly six digits
before it calls the server. It never logs the email or the code. A rate limit
(`429` or `rate_limited`) shows "Too many tries"; it does not count as an outage.

## Earlier keys

Keys that start with `mem_` no longer work: the Worker refuses them. One left in the
keychain by an older build opens the **Activate** screen.

## Code

`apps/spiral-blood/guard/` holds it: `key.blood` verifies, `license.blood` asks the
server, `vault.blood` stores the key in the Keychain.

## Privacy

License checks are a named network call to Spiral's licensing server: on
activation and about once a week. They send the key, a hash of the machine id, and
the product name. Email unlock also sends the email the buyer types and the code. It is not telemetry. Payment happens on Stripe's hosted page;
no payment data touches Spiral's servers.
