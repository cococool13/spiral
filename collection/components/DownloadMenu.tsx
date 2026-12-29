"use client";

import { useEffect, useId, useRef, useState } from "react";
import { apps } from "@/lib/apps";
import { brewCommandFor, offerFor } from "@/lib/downloadOffer";
import type { OS } from "@/lib/useOS";
import { AppleMark } from "./GlassPillCTA";

/**
 * Closed: one control for this machine. Open: every published binary it can run.
 * Names only — no taglines in the list.
 */
export default function DownloadMenu({ os }: { os: Exclude<OS, "windows"> }) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const panelId = useId();

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setOpen(false);
      button.current?.focus();
    };
    const onPointer = (e: PointerEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPointer);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPointer);
    };
  }, [open]);

  return (
    <div ref={wrap} className="relative">
      <button
        type="button"
        ref={button}
        aria-expanded={open}
        aria-controls={panelId}
        aria-label="Download Spiral"
        onClick={() => setOpen((v) => !v)}
        className="glass-pill glass-pill--nav"
      >
        {os === "mac" ? "Download for" : "Download"}
        {os === "mac" ? <AppleMark /> : null}
      </button>

      <div
        id={panelId}
        inert={!open}
        className={[
          "download-panel absolute top-full right-0 z-20 mt-2 w-[min(16rem,calc(100vw-2rem))] overflow-hidden bg-black/95 text-left shadow-2xl backdrop-blur",
          open ? "download-panel--open" : "",
        ].join(" ")}
      >
        <ul>
          {apps.map((app) => {
            const brew = brewCommandFor(app, os);
            return (
              <li key={app.slug} className="border-b border-paper/10 last:border-0">
                <a
                  href={offerFor(app, os).url}
                  className="flex min-h-11 items-center px-4 text-sm text-paper transition-colors hover:bg-paper/5 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-paper"
                >
                  {app.name}
                </a>
                <p className="px-4 pb-2 text-xs text-gray">macOS 14.4 or later</p>
                {brew ? (
                  <p className="px-4 pb-3 font-mono text-xs leading-relaxed text-gray [overflow-wrap:anywhere]">
                    {brew}
                  </p>
                ) : null}
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
