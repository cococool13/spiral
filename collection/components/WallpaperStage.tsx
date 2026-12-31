"use client";

import { useState } from "react";

const STILLS = [
  {
    id: "tower",
    label: "Tower, painted",
    alt: "A painted stone tower on a red cliff above the sea.",
  },
  {
    id: "galaxy",
    label: "Spiral galaxy",
    alt: "A spiral galaxy, its arms full of blue stars.",
  },
  { id: "dunes", label: "Dunes", alt: "Red desert dunes in low evening light." },
  {
    id: "lake",
    label: "Lake, painted",
    alt: "An impressionist lake with lilies and a footbridge.",
  },
  {
    id: "coast",
    label: "Coast from above",
    alt: "Turquoise water breaking on dark rocks, seen from above.",
  },
  {
    id: "alley",
    label: "Alley in the rain",
    alt: "A wet alley at night lit by red lanterns.",
  },
] as const;

export default function WallpaperStage() {
  const [still, setStill] = useState(0);

  return (
    <div className="panel-grid">
      <div>
        <div className="screen">
          {STILLS.map((s, i) => (
            <picture key={s.id}>
              <source srcSet={`/stills/${s.id}.avif`} type="image/avif" />
              <img
                src={`/stills/${s.id}.webp`}
                alt={i === still ? s.alt : ""}
                width={960}
                height={540}
                loading={i === 0 ? "eager" : "lazy"}
                decoding="async"
                style={{ opacity: i === still ? 1 : 0 }}
              />
            </picture>
          ))}
          <div className="mbar">
            <div className="mbar-l">
              <b>Spiral</b>
              <span>File</span>
              <span>Edit</span>
              <span>View</span>
              <span>Window</span>
            </div>
            <div className="mbar-r">
              <span>Sun 23:07</span>
            </div>
          </div>
          <p className="chip-state" aria-live="polite">
            <i aria-hidden="true" />
            Set on Display 1: {STILLS[still].label}
          </p>
          <span className="chip-tag">Sample still</span>
        </div>
      </div>

      <ul className="ledger">
        <li>Rest on a picture and your desktop shows it. Click to keep it.</li>
        <li>Command+Z puts your old wallpaper back.</li>
        <li>
          One click hangs Van Gogh&rsquo;s Wheat Field with Cypresses, lit by the sun in
          your part of the world.
        </li>
        <li>
          More than 60,000 free pictures from Wikimedia Commons, museums and
          observatories, each with its credit. Search happens on your Mac.
        </li>
        <li>Click a picture and Spiral gets out of the way.</li>
      </ul>

      <ul className="strip" aria-label="Sample stills">
        {STILLS.map((s, i) => (
          <li key={s.id}>
            <button type="button" aria-pressed={still === i} onClick={() => setStill(i)}>
              <picture>
                <source srcSet={`/stills/${s.id}.avif`} type="image/avif" />
                <img
                  src={`/stills/${s.id}.webp`}
                  alt=""
                  width={960}
                  height={540}
                  loading="lazy"
                  decoding="async"
                />
              </picture>
              <span className="strip-cap">{s.label}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
