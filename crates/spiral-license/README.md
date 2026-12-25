# spiral-license

License checks for the Spiral desktop app.

Keys are signed (`LIC1.…`, Ed25519) by the shared licensing Worker
(`~/src/licensing`). The crate verifies them offline with the public keys it
carries, asks the Worker about once a week, and keeps working for 30 days when the
Worker cannot be reached. Keys live in the OS keychain. The signing key never ships
in an app.

The app calls `migrate` with a platform store: `macos::MacStore` or
`windows::WinStore`. Tests use `vault::MemoryStore`.

Default server: `https://licensing.cohencool.workers.dev/activate`.

See [`docs/licensing.md`](../../docs/licensing.md).
