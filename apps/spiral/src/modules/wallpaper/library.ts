import type { GalleryItem } from "./types";

/** Pure helpers behind the grid: fit, recent and surprise. No React, no IPC. */

export interface DisplayPixels {
  width: number;
  height: number;
}

/** The screen this window is on, used until the native display answers. */
export function displayPixels(): DisplayPixels {
  const ratio = window.devicePixelRatio || 1;
  return {
    width: Math.round(window.screen.width * ratio),
    height: Math.round(window.screen.height * ratio),
  };
}

export function fitsDisplay(resolution: string, display: DisplayPixels): boolean {
  const [width, height] = resolution.split("x").map(Number);
  if (!width || !height) return false;
  return width >= display.width && height >= display.height;
}

export function sizeLabel(resolution: string): string {
  const [width, height] = resolution.split("x");
  return width && height ? `${width} × ${height}` : resolution;
}

/** Where the wallpaper lives on Wallhaven, as a person would type it. Spiral's
 *  own ids carry a `w-` prefix that means nothing outside the app. */
export function wallhavenPage(id: string): string {
  return `wallhaven.cc/w/${id.replace(/^w-/, "")}`;
}

/** How the activity log and quick look name an item: its page for Wallhaven
 *  and for sources that give one, else its title. */
export function itemPage(item: GalleryItem): string {
  if (item.id.startsWith("w-")) return wallhavenPage(item.id);
  return item.credit?.page ?? item.title ?? item.credit?.line ?? "this picture";
}

export const RECENT_LIMIT = 12;

export function addRecent(list: GalleryItem[], item: GalleryItem): GalleryItem[] {
  return [item, ...list.filter((entry) => entry.id !== item.id)].slice(0, RECENT_LIMIT);
}

/** `[` steps back to an older wallpaper, `]` forward to a newer one. */
export function stepRecent(list: GalleryItem[], currentId: string | null, key: "[" | "]"): GalleryItem | null {
  if (list.length === 0) return null;
  const index = currentId ? list.findIndex((entry) => entry.id === currentId) : -1;
  if (index < 0) return key === "[" ? (list[1] ?? list[0]) : list[0];
  const next = key === "[" ? index + 1 : index - 1;
  return list[(next + list.length) % list.length] ?? null;
}

export function pickSurprise(
  items: GalleryItem[],
  currentId: string | null,
  random: () => number = Math.random,
): GalleryItem | null {
  const pool = items.filter((item) => item.id !== currentId);
  if (pool.length === 0) return items[0] ?? null;
  return pool[Math.floor(random() * pool.length)] ?? null;
}

/** True while the person types, so single-key shortcuts stay out of the way. */
export function typing(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName))
  );
}
