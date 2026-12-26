import type { Metadata } from "next";

/** Next replaces the root openGraph object with a page's own, so every page spreads
 *  this one. Titles, descriptions and the Twitter card are filled in from it.
 *  The card is the live hero, rendered by scripts/render-og.mjs (brand/hero/HERO.md). */
export const OPEN_GRAPH: Metadata["openGraph"] = {
  type: "website",
  siteName: "Spiral",
  images: [
    {
      url: "/brand/hero/og-card.png",
      width: 1200,
      height: 630,
      type: "image/png",
      alt: "Spiral: the red glass toolbar with Wallpaper selected, a Resume tab and a buy button. Buy Spiral, $15 once. For Mac.",
    },
  ],
};
