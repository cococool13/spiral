import type { Metadata, Viewport } from "next";
import { DESCRIPTION } from "@/lib/jsonLd";
import { OPEN_GRAPH } from "@/lib/openGraph";
import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://spiralcc.tech"),
  title: "Spiral. Wallpaper and Resume.",
  description: DESCRIPTION,
  alternates: { canonical: "/" },
  icons: {
    icon: [{ url: "/icon.png", type: "image/png", sizes: "32x32" }],
    apple: [{ url: "/apple-icon.png", sizes: "256x256" }],
  },
  openGraph: { ...OPEN_GRAPH, url: "/" },
};

// The hero's top edge: --glass-400 from brand/tokens.css. Metadata cannot read CSS.
export const viewport: Viewport = {
  themeColor: "rgb(195 56 63)",
};

export default function RootLayout({
  children,
}: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en">
      <head>
        <link
          rel="preload"
          href="/brand/fonts/familjen-grotesk-var.woff2"
          as="font"
          type="font/woff2"
          crossOrigin="anonymous"
        />
      </head>
      <body>
        <a className="skip-link" href="#content">
          Skip to content
        </a>
        {children}
      </body>
    </html>
  );
}
