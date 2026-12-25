/** @type {Record<string, object>} */
export const APPS = {
  spiral: {
    name: "Spiral",
    builds: "macOS only",
    tag: (v) => `v${v}`,
    dir: "apps/spiral",
    crate: "spiral-wallpaper",
    site: {
      slug: "spiral",
      releaseConst: "RELEASE",
      owner: "cococool13",
      repo: "spiral",
      asset: (v) => `Spiral_${v}_universal.dmg`,
    },
  },
};

/** `v2.0.1` -> `{ app: "spiral", version: "2.0.1" }`, or null. */
export function parseTag(tag) {
  const version = /^v(\d+\.\d+\.\d+)$/.exec(tag)?.[1];
  return version ? { app: "spiral", version } : null;
}
