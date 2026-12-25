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

  spiral: {
    root: "apps/spiral",
    wipeDirs: ["src/assets/brand", "src/assets/fonts"],
    entries: [
      { from: "logo/mark-red.svg", to: "src/assets/brand/mark-red.svg", mode: "file" },
      { from: "tokens.css", to: "src/styles/tokens.css", mode: "file" },
      ...["bodoni-moda-var.woff2", "bodoni-moda-italic-var.woff2"].map((name) => ({
        from: `fonts/${name}`,
        to: `src/assets/fonts/${name}`,
        mode: "file",
      })),
    ],
    hex: {
      scan: ["src", "index.html"],
      allow: ["src/styles/tokens.css"],
    },
  },
};
