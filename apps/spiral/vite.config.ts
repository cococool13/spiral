import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const appRoot = dirname(fileURLToPath(import.meta.url));

function spiralChunkGraph() {
  return {
    name: "spiral-chunk-graph",
    generateBundle() {
      const entry = [...this.getModuleIds()].find((id) => id.replaceAll("\\", "/").endsWith("/src/main.tsx"));
      if (!entry) this.error("src/main.tsx is not in the build, so scripts/check-chunks.mjs would check nothing");
      const staticIds = [];
      const seen = new Set();
      const visit = (id) => {
        if (seen.has(id)) return;
        seen.add(id);
        staticIds.push(id);
        const info = this.getModuleInfo(id);
        for (const next of info?.importedIds ?? []) visit(next);
      };
      visit(entry);
      const out = join(appRoot, "dist/.vite");
      mkdirSync(out, { recursive: true });
      writeFileSync(join(out, "static-modules.json"), JSON.stringify({ staticIds }));
    },
  };
}

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react(), spiralChunkGraph()],

  build: {
    assetsInlineLimit: 0,
    manifest: true,
  },

  // Vite clearing the screen would hide Rust errors in `tauri dev`.
  clearScreen: false,
  server: {
    // Tauri loads this exact port.
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});
