import type { SpiralApp } from "./apps";
import type { OS } from "./useOS";

/** The one place that decides what a visitor is offered. Spiral has no Windows
 *  build, so a Windows visitor gets a plain line instead of an offer. */
export function offerFor(
  app: SpiralApp,
  os: Exclude<OS, "windows">,
): { url: string; label: string } {
  return os === "mac"
    ? app.downloads.mac
    : { url: app.downloads.all, label: "All downloads" };
}

/** Homebrew is a macOS path. It is never the primary action, and never shown
 *  to a visitor who cannot run it. */
export function brewCommandFor(app: SpiralApp, os: OS): string | null {
  return os === "mac" ? `brew install --cask cococool13/spiral/${app.brewCask}` : null;
}
