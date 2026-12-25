import assert from "node:assert/strict";
import { test } from "node:test";

import config from "../vite.config.ts";

test("a build without src/main.tsx fails instead of writing an empty graph", () => {
  const plugin = config.plugins.flat().find((entry) => entry.name === "spiral-chunk-graph");
  const build = {
    getModuleIds: () => ["/app/src/renamed.tsx"],
    error: (message) => {
      throw new Error(message);
    },
  };
  assert.throws(() => plugin.generateBundle.call(build), /src\/main\.tsx/);
});
