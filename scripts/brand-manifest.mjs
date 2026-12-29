// Per-surface allowlists for brand sync and hex checks.
// Surfaces call: node scripts/sync-brand.mjs <surface>
//                 node scripts/check-hex.mjs <surface>

/** @type {Record<string, object>} */
export const SURFACES = {
  collection: {
    root: "collection",
    destRoot: "public/brand",
    wipeDirs: ["public/brand"],
    entries: [
      { from: "tokens.css", to: "tokens.css", mode: "tree" },
      { from: "fonts", to: "fonts", mode: "tree" },
      { from: "hero/og-card.png", to: "hero/og-card.png", mode: "tree" },
    ],
    hex: { scan: ["app", "components", "lib"] },
  },
};
