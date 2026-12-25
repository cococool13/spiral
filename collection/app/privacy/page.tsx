import type { Metadata } from "next";
import Footer from "@/components/Footer";
import PageHeader from "@/components/PageHeader";
import { OPEN_GRAPH } from "@/lib/openGraph";

export const metadata: Metadata = {
  title: "Privacy, Spiral",
  description:
    "Spiral does not make an account and does not upload your files. Anonymous, privacy-safe usage stats only: no personal data or content, IP discarded, and you can turn it off in Settings.",
  alternates: { canonical: "/privacy/" },
  openGraph: { ...OPEN_GRAPH, url: "/privacy/" },
};

const SOURCES = [
  ["Wallhaven", "wallhaven.cc"],
  ["NASA", "images-api.nasa.gov, images-assets.nasa.gov"],
  ["ESA", "esawebb.org, esahubble.org"],
  [
    "Wikimedia Commons",
    "commons.wikimedia.org, upload.wikimedia.org, thumb.wikimedia.org",
  ],
  ["Art Institute of Chicago", "api.artic.edu, www.artic.edu"],
  [
    "Cleveland Museum of Art",
    "openaccess-api.clevelandart.org, openaccess-cdn.clevelandart.org",
  ],
  ["Rijksmuseum", "data.rijksmuseum.nl, id.rijksmuseum.nl, iiif.micr.io"],
  ["Smithsonian", "api.si.edu, ids.si.edu"],
  ["Bing daily", "www.bing.com"],
] as const;

export default function PrivacyPage() {
  return (
    <>
      <PageHeader />
      <main id="content" className="page">
        <div className="page-in">
          <h1>Privacy</h1>
          <p className="lede">
            Spiral does not make an account and does not upload your files. This page
            names every host the app talks to, when, and what it sends. Closing the window
            quits Spiral. One small helper stays in the menu bar only if you pin a
            wallpaper to every Space. It is off by default and never goes online.
          </p>

          <section>
            <h2>Wallpaper</h2>
            <div>
              <p>
                Spiral asks a picture source when you browse, search, preview or apply.
                Wallhaven, safe-for-work only, is the one it opens with. The others are
                asked only after you pick them. Each source sees your IP address and your
                search words.
              </p>
              <ul className="my-5">
                {SOURCES.map(([name, hosts]) => (
                  <li key={name}>
                    {name}: <code>{hosts}</code>
                  </li>
                ))}
              </ul>
              <p>
                Spiral checks that a download is an image before it saves or applies it.
                Thumbnails stay on your disk behind a cap you can see in Settings.
              </p>
            </div>
          </section>

          <section>
            <h2>Resume</h2>
            <p>
              The free pass never opens a connection. A model runs only if you add your
              own API key or download one to disk, and the app names which engine did the
              work. With your own key, the text of your resume bullets goes to the host
              you chose, never the rest of the resume: <code>api.anthropic.com</code>,{" "}
              <code>api.openai.com</code>, or the address you typed in. Offline models are
              downloaded from <code>huggingface.co</code> when you press Download, and
              then run on your computer. Every rewrite is checked, and one that moves a
              fact is discarded.
            </p>
          </section>

          <section>
            <h2>License check</h2>
            <p>
              Spiral checks your license with its server at{" "}
              <code>licensing.cohencool.workers.dev</code> when you activate and then
              about once a week. It sends your license key, a hash of a machine
              identifier, and the product name. If you activate by email instead, it sends
              the email address you type, then the 6-digit code from that email with the
              same hash and product name. The key is signed, so launches between checks
              happen offline. If the server is unreachable, Spiral keeps working for up to
              30 days after the last good check.
            </p>
          </section>

          <section>
            <h2>Updates</h2>
            <p>
              When it opens, Spiral asks <code>github.com</code> once whether a newer
              build exists. You can turn that off in Settings. An update downloads from
              GitHub only when you choose to install it.
            </p>
          </section>

          <section>
            <h2>Usage stats</h2>
            <p>
              When Share anonymous usage stats is on, the app sends events to PostHog in
              the US, at <code>us.i.posthog.com</code>. They say which tool you chose,
              which screen you were on, and when you first set a wallpaper or export a
              resume, with the app version, Mac or Windows, and a random ID. They carry no
              personal data and no content. PostHog discards IP addresses. If you press
              Buy in the app, the checkout link carries the same random ID. Turn all of
              this off in Settings.
            </p>
          </section>

          <section>
            <h2>This site</h2>
            <p>
              spiralcc.tech is a static site. Fonts and images are served from the same
              host. Checkout runs on Stripe&apos;s hosted page; payment details go to
              Stripe and Link, never to Spiral&apos;s servers. The site loads no
              analytics.
            </p>
          </section>

          <p className="ask">
            Questions:{" "}
            <a href="mailto:cohenbcoolidge@gmail.com">cohenbcoolidge@gmail.com</a>
          </p>
        </div>
      </main>
      <Footer />
    </>
  );
}
