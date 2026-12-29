#!/usr/bin/env node
// Builds the `llama-server` sidecar into src-tauri/binaries/.
//
// Why build rather than download: llama.cpp's own macOS release binaries are
// dynamically linked against ten `@rpath` dylibs. The app bundles a
// single file, so those releases cannot be used without also shipping and
// signing every dylib. Built with BUILD_SHARED_LIBS=OFF the result is one
// self-contained executable, which is also what notarisation makes cheap.
//
// The output is gitignored, like every other build-time copy in this repo.
// Run it once before `pnpm tauri build`.

import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** Pinned. A different llama.cpp may change `llama-server`'s flags, and
 *  `model_host.rs` in resume-core passes the ones this app relies on. */
const TAG = "b10375";
const REPO = "https://github.com/ggml-org/llama.cpp.git";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..");
const work = join(root, "src-tauri", "target", "sidecar-src");
const out = join(root, "src-tauri", "binaries");

/** Tauri appends the target triple itself; the files must carry it. */
const MAC_TARGETS = [
  { arch: "arm64", triple: "aarch64-apple-darwin" },
  { arch: "x86_64", triple: "x86_64-apple-darwin" },
];

const hostArch = process.arch === "x64" ? "x86_64" : process.arch;

const run = (cmd, args, cwd) =>
  execFileSync(cmd, args, { cwd, stdio: "inherit" });

// A native compile, not a cross-compile: each platform builds its own.
const platform = process.platform;
if (platform !== "darwin" && platform !== "win32") {
  console.error(`build-sidecar: ${platform} is not a platform this app ships.`);
  process.exit(1);
}

// The checkout lives under target/, so a clean can leave it half gone, and a
// TAG bump leaves it at the old pin. Re-clone unless it is whole and at TAG.
const checkedOutTag = () => {
  try {
    return execFileSync("git", ["-C", work, "describe", "--tags", "--exact-match"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    }).trim();
  } catch {
    return null;
  }
};
if (!existsSync(join(work, "CMakeLists.txt")) || checkedOutTag() !== TAG) {
  rmSync(work, { recursive: true, force: true, maxRetries: 3 });
  mkdirSync(dirname(work), { recursive: true });
  run("git", ["clone", "--depth", "1", "--branch", TAG, REPO, work]);
}

mkdirSync(out, { recursive: true });

/** Flags every platform shares, and the reason each one is here. */
const COMMON = [
  "-DCMAKE_BUILD_TYPE=Release",
  "-DBUILD_SHARED_LIBS=OFF",
  // Left on, ggml compiles for *this* machine (`-mcpu=apple-m4`): illegal on
  // an M1, and unable to cross-compile to x86_64 at all.
  "-DGGML_NATIVE=OFF",
  "-DLLAMA_CURL=OFF",
  // No HTTPS: the sidecar is reachable on loopback only. Leaving it on links
  // an OpenSSL that does not exist on anyone else's machine.
  "-DLLAMA_OPENSSL=OFF",
  "-DLLAMA_BUILD_TESTS=OFF",
  "-DLLAMA_BUILD_EXAMPLES=OFF",
  // The app only calls the API. The web page would be an unpinned download.
  "-DLLAMA_BUILD_UI=OFF",
  "-DLLAMA_USE_PREBUILT_UI=OFF",
];

if (platform === "win32") {
  // One target, because that is what the app ships: Tauri's Windows bundle is
  // x86_64, and an ARM Windows build has never been asked for. CPU only — a
  // Vulkan or CUDA build would need an SDK on the runner and would fail on
  // machines without the matching driver, which is the opposite of what a
  // bundled fallback engine is for.
  const build = join(work, "build-windows");
  run("cmake", ["-B", build, ...COMMON, "-A", "x64"], work);
  run("cmake", ["--build", build, "--config", "Release", "--target", "llama-server"], work);

  copyFileSync(
    join(build, "bin", "Release", "llama-server.exe"),
    join(out, "llama-server-x86_64-pc-windows-msvc.exe"),
  );
  console.log("build-sidecar: x86_64-pc-windows-msvc");
} else {
  const slices = MAC_TARGETS.map(buildMacSlice);
  // `tauri build --target universal-apple-darwin` looks for this triple, not
  // the two slices. The slices stay: live sidecar tests resolve the host one.
  const universal = join(out, "llama-server-universal-apple-darwin");
  run("lipo", ["-create", ...slices, "-output", universal]);
  chmodSync(universal, 0o755);
  console.log("build-sidecar: universal-apple-darwin");
}
console.log("build-sidecar: done. `pnpm tauri build` can now bundle it.");

function buildMacSlice({ arch, triple }) {
  const build = join(work, `build-${arch}`);
  run("cmake", [
    "-B", build,
    ...COMMON,
    "-DGGML_METAL=ON",
    "-DGGML_METAL_EMBED_LIBRARY=ON",
    `-DCMAKE_OSX_ARCHITECTURES=${arch}`,
    // Marks a cross-compile, so build tools are made for this Mac, not `arch`.
    // Without it the Intel slice needs Rosetta.
    ...(arch === hostArch
      ? []
      : ["-DCMAKE_SYSTEM_NAME=Darwin", `-DCMAKE_SYSTEM_PROCESSOR=${arch}`]),
    "-DCMAKE_OSX_DEPLOYMENT_TARGET=11.0",
  ], work);
  run("cmake", ["--build", build, "--target", "llama-server", "-j", "8"], work);

  const built = join(build, "bin", "llama-server");
  const destination = join(out, `llama-server-${triple}`);
  copyFileSync(built, destination);
  chmodSync(destination, 0o755);
  console.log(`build-sidecar: ${triple}`);
  return destination;
}
