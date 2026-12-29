/**
 * JSON-LD for the home page. Every string is already on the site.
 * No ratings, review counts, or other figures we do not have.
 */
import { apps } from "@/lib/apps";
import { CHECKOUT_URL } from "@/lib/checkout";

const SITE = "https://spiralcc.tech";

export const DESCRIPTION =
  "Spiral. Wallpaper and Resume. One $15 license. Anonymous, privacy-safe usage stats only: no personal data or content, IP discarded, and you can turn it off in Settings. The app quits when you close the window. For Mac.";

const OFFER = {
  "@type": "Offer",
  name: "Spiral license",
  description: "One $15 license for Spiral. It covers Wallpaper and Resume.",
  price: "15.00",
  priceCurrency: "USD",
  url: CHECKOUT_URL,
  availability: "https://schema.org/InStock",
};

export function homeJsonLd(): Record<string, unknown> {
  const product = apps[0];

  return {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "WebSite",
        "@id": `${SITE}/#website`,
        url: `${SITE}/`,
        name: "Spiral",
        description: DESCRIPTION,
        publisher: { "@id": `${SITE}/#org` },
      },
      {
        "@type": "Organization",
        "@id": `${SITE}/#org`,
        name: "Spiral",
        url: `${SITE}/`,
        email: "cohenbcoolidge@gmail.com",
      },
      {
        "@type": "SoftwareApplication",
        "@id": `${SITE}/#spiral`,
        name: "Spiral",
        url: `${SITE}/`,
        description: DESCRIPTION,
        applicationCategory: "DesktopApplication",
        operatingSystem: "macOS 14.4 or later",
        softwareVersion: product.version,
        downloadUrl: product.downloads.mac.url,
        offers: OFFER,
        featureList: [
          "Wallpaper",
          "Resume",
          "One $15 license",
          "Anonymous usage stats you can turn off",
          "Nothing to sign in to",
        ],
        publisher: { "@id": `${SITE}/#org` },
      },
      {
        "@type": "ItemList",
        "@id": `${SITE}/#apps`,
        name: "Spiral",
        numberOfItems: product.sections.length,
        itemListElement: product.sections.map((section, i) => ({
          "@type": "ListItem",
          position: i + 1,
          name: section.name,
          url: `${SITE}/#${section.id}`,
        })),
      },
    ],
  };
}
