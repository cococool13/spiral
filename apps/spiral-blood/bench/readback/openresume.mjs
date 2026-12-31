// node openresume.mjs REPO MODULES FILE.pdf...: what OpenResume's parser makes of each PDF, as JSON lines.
// Its own reader imports a browser worker, so this repeats readPdf() around the same pdf.js; the rest is theirs.
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { basename, join } from "node:path";
import { tmpdir } from "node:os";
import Module, { createRequire } from "node:module";
const [repo, modules, ...files] = process.argv.slice(2);
const need = createRequire(join(modules, "x.js"));
const work = mkdtempSync(join(tmpdir(), "or-"));
const at = "lib/parse-resume-from-pdf";
writeFileSync(join(work, "in.ts"), `export { groupTextItemsIntoLines } from "${at}/group-text-items-into-lines";export { groupLinesIntoSections } from "${at}/group-lines-into-sections";export { extractResumeFromSections } from "${at}/extract-resume-from-sections";`);
// The skills reader takes one constant from the app's store.
writeFileSync(join(work, "store.js"), "export const createSlice = () => ({ actions: {}, reducer: {} });");
need("esbuild").buildSync({ entryPoints: [join(work, "in.ts")], bundle: true, format: "cjs", platform: "node", outfile: join(work, "out.cjs"), alias: { lib: join(repo, "src/app/lib"), "@reduxjs/toolkit": join(work, "store.js") }, logLevel: "error", tsconfigRaw: {} });
const theirs = createRequire(import.meta.url)(join(work, "out.cjs"));
// pdf.js only wants a canvas for drawing, and nothing is drawn here.
const load = Module._load;
Module._load = (name, ...rest) => (name === "canvas" ? { DOMMatrix: class {} } : load(name, ...rest));
const pdfjs = need("pdfjs-dist/legacy/build/pdf.js");
for (const f of files) {
  const pdf = await pdfjs.getDocument({ data: new Uint8Array(readFileSync(f)), verbosity: 0 }).promise;
  let items = [], text = "";
  for (let i = 1; i <= pdf.numPages; i++) {
    const page = await pdf.getPage(i), content = await page.getTextContent();
    await page.getOperatorList();
    for (const { str, dir, transform, fontName, ...rest } of content.items) {
      items.push({ ...rest, fontName: page.commonObjs.get(fontName).name, text: str.replace(/-\u00AD\u2010/g, "-"), x: transform[4], y: transform[5] });
      text += str + (rest.hasEOL ? "\n" : "");
    }
    text += "\n";
  }
  items = items.filter((t) => t.hasEOL || t.text.trim());
  const resume = theirs.extractResumeFromSections(theirs.groupLinesIntoSections(theirs.groupTextItemsIntoLines(items)));
  console.log(JSON.stringify({ stem: basename(f, ".pdf"), text, resume }));
}
