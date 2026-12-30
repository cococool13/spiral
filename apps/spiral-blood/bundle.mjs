#!/usr/bin/env node
// Builds build/Spiral.app for Apple silicon and Intel.
//
//   node bundle.mjs
//
// Signs ad hoc unless APPLE_SIGNING_IDENTITY names a Developer ID certificate. It never notarizes or
// uploads. The disk image is one more command, and the app installs itself from it (install/):
//
//   mac-dmg build/Spiral.app build/Spiral.dmg --art art/art.jpg
//
// Blood keeps its store where BLOOD_DB says.

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const build = join(root, "build");
const art = join(root, "art");
const app = join(build, "Spiral.app");
const helper = join(app, "Contents/Library/LoginItems/Spiral Live.app");

const VERSION = readFileSync(join(root, "core/version.blood"), "utf8").match(/VERSION: str = "(\d+\.\d+\.\d+)"/)[1];
const MIN_MACOS = "14.4";
const SLICES = [
  { arch: "arm64", target: "macos-arm64" },
  { arch: "x86_64", target: "macos-x64" },
];
const JIT = ["allow-jit", "allow-unsigned-executable-memory", "disable-library-validation"].map((k) => `com.apple.security.cs.${k}`);

const run = (cmd, args, options = {}) => execFileSync(cmd, args, { cwd: root, stdio: "inherit", ...options });
const read = (cmd, args) => execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });

/** One release program with both slices. */
function blood(entry, to) {
  const slices = SLICES.map(({ arch, target }) => {
    const slice = join(build, "slices", `${entry}-${arch}`);
    run("blood", ["build", entry, "--release", "--target", target, "-o", slice], { env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: MIN_MACOS } });
    return slice;
  });
  run("lipo", ["-create", ...slices, "-output", to]);
}

/** llama.cpp's server, the offline model's engine: another project's program, built from its source
 *  once and kept in build/. Pinned, because words/llama.blood passes this version's flags. */
function llamaServer(to, license) {
  const tag = "b10375";
  const kept = join(build, `llama-${tag}`);
  const program = join(kept, "llama-server");
  if (!existsSync(program)) {
    rmSync(kept, { recursive: true, force: true });
    const source = join(kept, "source");
    run("git", ["clone", "--quiet", "--depth", "1", "--branch", tag, "https://github.com/ggml-org/llama.cpp.git", source]);
    const slices = SLICES.map(({ arch }) => {
      const out = join(kept, arch);
      run("cmake", [
        "-S", source, "-B", out,
        "-DCMAKE_BUILD_TYPE=Release",
        "-DBUILD_SHARED_LIBS=OFF",
        // Left on, it compiles for this Mac's own chip and stops on older ones.
        "-DGGML_NATIVE=OFF",
        // Reachable on this Mac only, so no TLS and no downloads.
        "-DLLAMA_CURL=OFF",
        "-DLLAMA_OPENSSL=OFF",
        "-DLLAMA_BUILD_TESTS=OFF",
        "-DLLAMA_BUILD_EXAMPLES=OFF",
        // Spiral only calls the API. The web page would be an unpinned download.
        "-DLLAMA_BUILD_UI=OFF",
        "-DLLAMA_USE_PREBUILT_UI=OFF",
        "-DGGML_METAL=ON",
        "-DGGML_METAL_EMBED_LIBRARY=ON",
        `-DCMAKE_OSX_ARCHITECTURES=${arch}`,
        `-DCMAKE_OSX_DEPLOYMENT_TARGET=${MIN_MACOS}`,
        // Marks a cross-compile, so build tools are made for this Mac and need no Rosetta.
        ...(arch === (process.arch === "x64" ? "x86_64" : process.arch) ? [] : ["-DCMAKE_SYSTEM_NAME=Darwin", `-DCMAKE_SYSTEM_PROCESSOR=${arch}`]),
      ]);
      run("cmake", ["--build", out, "--target", "llama-server", "-j", "8"]);
      return join(out, "bin/llama-server");
    });
    cpSync(join(source, "LICENSE"), join(kept, "LICENSE"));
    run("lipo", ["-create", ...slices, "-output", program]);
  }
  cpSync(program, to);
  cpSync(join(kept, "LICENSE"), license);
}

/** The living painting that ships with the app, made from the museum's scan once and kept in build/.
 *  The others `catalog/relief.py` makes are for fetching. */
function painting(name, to) {
  const made = join(build, "sun", name);
  if (!existsSync(join(made, "paint.avif"))) {
    run("uv", ["run", "--with", "numpy,opencv-python-headless,moderngl,DracoPy,imagecodecs", "catalog/relief.py", name]);
  }
  cpSync(made, to, { recursive: true });
}

/** The search model, the shelf and the first pictures, as `catalog/pack.py` left them in build/catalog. A
 *  newer shelf in the person's data folder wins over these. */
function catalog(to) {
  mkdirSync(to);
  for (const name of ["words.bin", "shelf.bin", "first"]) {
    const made = join(build, "catalog", name);
    if (!existsSync(made)) throw new Error(`${made} is missing. catalog/words.py and catalog/pack.py make it.`);
    cpSync(made, join(to, name), { recursive: true });
  }
}

function plist(at, values) {
  writeFileSync(at, JSON.stringify(values));
  run("plutil", ["-convert", "xml1", at]);
}

const shared = (name, id) => ({
  CFBundleDevelopmentRegion: "en",
  CFBundleDisplayName: name,
  CFBundleIconFile: "icon",
  CFBundleIdentifier: id,
  CFBundleInfoDictionaryVersion: "6.0",
  CFBundleName: name,
  CFBundlePackageType: "APPL",
  CFBundleShortVersionString: VERSION,
  CFBundleVersion: VERSION,
  LSMinimumSystemVersion: MIN_MACOS,
});

function assemble() {
  rmSync(app, { recursive: true, force: true });
  for (const bundle of [app, helper]) {
    mkdirSync(join(bundle, "Contents/MacOS"), { recursive: true });
    mkdirSync(join(bundle, "Contents/Resources"));
    cpSync(join(art, "icon.icns"), join(bundle, "Contents/Resources/icon.icns"));
  }
  mkdirSync(join(build, "slices"), { recursive: true });
  run("node", ["brand.mjs"]);
  blood("app.main", join(app, "Contents/MacOS/spiral-wallpaper"));
  blood("live.main", join(helper, "Contents/MacOS/Spiral Live"));

  const resources = join(app, "Contents/Resources");
  cpSync(join(root, "paper/fonts"), join(resources, "fonts"), { recursive: true });
  cpSync(join(root, "prefs/art"), join(resources, "art"), { recursive: true });
  painting("wheat-field", join(resources, "paintings/wheat-field"));
  catalog(join(resources, "catalog"));
  mkdirSync(join(resources, "licenses"));
  llamaServer(join(app, "Contents/MacOS/llama-server"), join(resources, "licenses/llama.cpp.txt"));

  plist(join(app, "Contents/Info.plist"), {
    ...shared("Spiral", "app.spiral.wallpaper"),
    CFBundleExecutable: "spiral-wallpaper",
    NSHighResolutionCapable: true,
    // The offline model answers on http://127.0.0.1.
    NSAppTransportSecurity: { NSAllowsLocalNetworking: true },
  });
  plist(join(helper, "Contents/Info.plist"), {
    ...shared("Spiral Live", "app.spiral.wallpaper.live"),
    CFBundleExecutable: "Spiral Live",
    LSUIElement: true,
    NSHumanReadableCopyright: "Spiral. Keeps your wallpaper on every Space and hangs a living painting. No network.",
  });
}

/** Inside out, because a bundle's signature seals what is in it. Only llama-server gets entitlements.
 *  An ad hoc signature names each slice by its hash, so the installer, which holds a copy to the
 *  running slice's rule, would refuse the other one. There the bundle id is the rule instead. */
function sign() {
  const identity = process.env.APPLE_SIGNING_IDENTITY || "-";
  const one = (path, entitlements, rule = []) =>
    run("codesign", [
      "--force", "--options", "runtime", "--sign", identity,
      ...(identity === "-" ? [] : ["--timestamp"]),
      "--entitlements", join(art, `${entitlements}.plist`), ...rule, path,
    ]);
  one(join(app, "Contents/MacOS/llama-server"), "llama-server");
  one(helper, "empty");
  one(app, "empty", identity === "-" ? ["-r=designated => identifier \"app.spiral.wallpaper\""] : []);
}

function check() {
  run("codesign", ["--verify", "--deep", "--strict", app]);
  const main = join(app, "Contents/MacOS/spiral-wallpaper");
  const live = join(helper, "Contents/MacOS/Spiral Live");
  const llama = join(app, "Contents/MacOS/llama-server");
  for (const program of [main, live, llama]) {
    const arches = read("lipo", ["-archs", program]).trim().split(" ").sort().join(" ");
    const floors = [...read("vtool", ["-show-build", program]).matchAll(/minos (\S+)/g)].map((m) => m[1]);
    if (arches !== "arm64 x86_64" || floors.length !== 2 || floors.some((f) => f !== MIN_MACOS)) throw new Error(`${program}: ${arches}, macOS ${floors}`);
    const granted = JIT.filter((key) => read("codesign", ["-d", "--entitlements", "-", "--xml", program]).includes(key)).length;
    if (granted !== (program === llama ? JIT.length : 0)) throw new Error(`${program} has ${granted} of llama-server's entitlements`);
  }
  // Without these mac-dmg would quietly make an image that cannot install itself.
  const bytes = readFileSync(main);
  if (!["mac-dmg-self-install", "--self-install-check"].every((name) => bytes.includes(name))) {
    console.warn("bundle: app.main does not call install.run() yet, so the disk image will ask to be dragged");
  }
  console.log(`bundle: ${app} ${VERSION}, ${readdirSync(join(app, "Contents/MacOS")).join(", ")}`);
}

assemble();
sign();
check();
