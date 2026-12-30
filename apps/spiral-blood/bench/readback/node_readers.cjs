// node node_readers.cjs MODULES FILE...: mammoth's text of each .docx, and simple-resume-parser's reading of
// each file's text, as JSON lines. Run it with the network off: that parser downloads profile links.
const { createRequire } = require("node:module");
const { basename, extname, join } = require("node:path");
const [modules, ...files] = process.argv.slice(2);
const need = createRequire(join(modules, "x.js"));
const parser = need("simple-resume-parser/src/utils/libs/parser.js"), mammoth = need("mammoth");
const { readFileSync } = require("node:fs");
const log = console.log;
console.log = () => {};
(async () => {
  await Promise.all(files.map(async (f) => {
    const kind = extname(f), stem = basename(f, kind);
    // FILE.txt is text another reader already took out of the PDF.
    const raw = kind === ".docx" ? (await mammoth.extractRawText({ path: f })).value.replace(/\n\n/g, "\n") : readFileSync(f, "utf8");
    const parts = await new Promise((done) => parser.parse({ raw: raw + "\n{end}", name: stem }, (r) => done(r.parts)));
    log(JSON.stringify({ stem, kind: kind.slice(1), text: raw, parts }));
  }));
  process.exit(0);
})();
