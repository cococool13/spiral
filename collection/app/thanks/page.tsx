import type { Metadata } from "next";
import Footer from "@/components/Footer";
import GlassPillCTA from "@/components/GlassPillCTA";
import PageHeader from "@/components/PageHeader";
import { apps } from "@/lib/apps";
import { RESEND_URL } from "@/lib/checkout";
import { OPEN_GRAPH } from "@/lib/openGraph";

export const metadata: Metadata = {
  title: "You are in. Spiral",
  robots: { index: false, follow: false },
  description: "Download Spiral. Paste your license key on the Activate screen.",
  alternates: { canonical: "/thanks/" },
  openGraph: { ...OPEN_GRAPH, url: "/thanks/" },
};

const product = apps[0];

export default function ThanksPage() {
  return (
    <>
      <PageHeader />
      <main id="content" className="page">
        <div className="page-in">
          <h1>You are in.</h1>
          <p className="lede">
            One $15 key covers Spiral. Open the app and paste the key from your purchase
            email on Activate. The key stays in the keychain.
          </p>

          <section>
            <h2>Download</h2>
            <div>
              <p>
                {product.name} {product.version} for macOS 14.4 or later. Wallpaper and
                Resume are both in it.
              </p>
              <p style={{ marginTop: 20 }}>
                <GlassPillCTA app={product} />
              </p>
            </div>
          </section>

          <section>
            <h2>Install</h2>
            <ol>
              <li>Download Spiral on your Mac.</li>
              <li>
                Open the download and double-click Spiral. It installs itself and opens.
              </li>
              <li>
                On Activate, paste the license key from your purchase email. It starts
                with LIC1.
              </li>
            </ol>
          </section>

          <section>
            <h2>Lost the key?</h2>
            <p>
              <a href={RESEND_URL} rel="noopener noreferrer">
                Send it again
              </a>{" "}
              to the email you paid with. Stuck? Email{" "}
              <a href="mailto:cohenbcoolidge@gmail.com">cohenbcoolidge@gmail.com</a> from
              the receipt.
            </p>
          </section>
        </div>
      </main>
      <Footer />
    </>
  );
}
