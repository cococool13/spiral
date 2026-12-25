import { nativeCapabilities } from "./boot";

/**
 * Features whose UI exists. False means the native half does not exist yet.
 * The browser mock (`src/dev/tauri-mock.ts`) sets `__SPIRAL_CAPS__` so those
 * screens can be reviewed; production builds never read that override.
 */
export interface Capabilities {
  /** Generative and video wallpapers drawn behind the desktop. */
  liveWallpaper: boolean;
  /** Pick a display for each wallpaper instead of all of them. */
  applyPerDisplay: boolean;
  /** Put back the wallpaper the person had before Spiral changed it. */
  restoreOriginal: boolean;
  /** Keep one still on every Space through Spiral Live. */
  pinAllSpaces: boolean;
}

const SHIPPING: Omit<Capabilities, "pinAllSpaces"> = {
  liveWallpaper: false,
  applyPerDisplay: false,
  // The control still hides where `wallpaper_history` says the desktop
  // cannot be read.
  restoreOriginal: true,
};

declare global {
  interface Window {
    __SPIRAL_CAPS__?: Partial<Capabilities>;
  }
}

export function capabilities(): Capabilities {
  const here = { ...SHIPPING, ...nativeCapabilities() };
  if (import.meta.env.DEV && typeof window !== "undefined" && window.__SPIRAL_CAPS__) {
    return { ...here, ...window.__SPIRAL_CAPS__ };
  }
  return here;
}

/** True when a parked screen is on only because the browser mock asked for it. */
export function previewing(): boolean {
  return import.meta.env.DEV && typeof window !== "undefined" && window.__SPIRAL_CAPS__ !== undefined;
}
