"use client";

import { apps } from "@/lib/apps";
import { CHECKOUT_URL, RESEND_URL } from "@/lib/checkout";
import { useOS } from "@/lib/useOS";
import DownloadMenu from "./DownloadMenu";

const product = apps[0];

/** Every kind of request the app makes. app/privacy/page.tsx names the hosts. */
const LOG = [
  [
    "09:41",
    "Checked your license with Spiral’s server. If you activate by email, that sends your email and a code",
  ],
  ["09:41", "Asked GitHub once for a newer build. Turn this off in Settings"],
  ["09:42", "Searched and downloaded wallpapers from the source you picked"],
  ["10:03", "Sent an anonymous usage count. Turn this off in Settings"],
  ["10:10", "Sent resume bullets to a model, only if you added your own key"],
  ["10:12", "Downloaded an offline model from Hugging Face, only if you asked for one"],
] as const;

export default function PriceBand() {
  const { os } = useOS();
  return (
    <section className="paper" id="price" aria-labelledby="price-title">
      <div className="paper-grid">
        <h2 className="price" id="price-title">
          $15
          <small>once. One license covers Wallpaper and Resume.</small>
        </h2>
        <div id="privacy">
          <ul className="nos">
            <li>No account</li>
            <li>No subscription</li>
            <li>No watermark</li>
            <li>Quits when you close it</li>
          </ul>
          <div className="log">
            <h3>Everything Spiral sends</h3>
            <ol>
              {LOG.map(([t, line]) => (
                <li key={line}>
                  <time>{t}</time>
                  <span>{line}</span>
                </li>
              ))}
            </ol>
          </div>
          {os === "windows" ? null : (
            <div className="actions">
              <a className="glass-btn" href={CHECKOUT_URL} rel="noopener noreferrer">
                Buy Spiral, $15
              </a>
              <DownloadMenu os={os} />
            </div>
          )}
          <p className="note">
            Spiral is for Mac today. There is no Windows version. The download is Spiral{" "}
            {product.version}, notarized by Apple, with Wallpaper and Resume on the same
            key.{" "}
            <a href={RESEND_URL} rel="noopener noreferrer">
              Lost your key?
            </a>
          </p>
        </div>
      </div>
    </section>
  );
}
