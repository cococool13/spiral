// Draws a resume with JavaScript libraries: node draw.mjs < {tool, flow, spec, target}. Modules come from NODE_PATH.
import { createRequire } from 'node:module';
import { createWriteStream, readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const need = createRequire(`${process.env.NODE_PATH}/x.js`);
const { tool, flow, spec, target } = JSON.parse(readFileSync(0, 'utf8'));
const words = (rs) => rs.map(([t]) => t).join('');
const contact = (b) => b.items.map(([, x]) => x);
const skills = (b) => (b.label ? `${b.label}: ` : '') + b.items.join(', ');

async function pdfkit() {
  const PDF = need('pdfkit');
  const doc = new PDF({ size: spec.paper || 'LETTER', margin: spec.margin || 50 });
  const done = new Promise((r) => doc.pipe(createWriteStream(target)).on('finish', r));
  const F = '/System/Library/Fonts/Supplemental/';
  const face = { '': `${F}${spec.font}.ttf`, b: `${F}${spec.font} Bold.ttf`, i: `${F}${spec.font} Italic.ttf` };
  const size = spec.size || 10;
  const draw = (blocks, x, width) => {
    for (const b of blocks) {
      const put = (t, f = '', k = 1, o = {}) => doc.font(face[f]).fontSize(size * k).text(t, x + (o.in || 0), doc.y, { width: width - (o.in || 0), align: o.align });
      if (b.t === 'name') put(b.text, 'b', 2.2, { align: spec.align });
      else if (b.t === 'headline') put(b.text, '', 1.15, { align: spec.align });
      else if (b.t === 'contact') spec.contact_lines ? contact(b).forEach((c) => put(c)) : put(contact(b).join('  •  '), '', 1, { align: spec.align });
      else if (b.t === 'h') {
        doc.moveDown(0.7).fillColor(spec.ink || '#000');
        put(spec.upper ? b.text.toUpperCase() : b.text, 'b', 1.15);
        doc.fillColor('#000').moveDown(0.15);
      } else if (b.t === 'b') {
        if (doc.y + size * 1.3 > doc.page.maxY()) doc.addPage();
        const y = doc.y;
        put(spec.mark || '•', '', 1, { in: 3 });
        doc.y = y;
        put(b.text, '', 1, { in: 14 });
      } else if (b.t === 'p') put(b.text);
      else if (b.t === 'skills') put(skills(b));
      else if (b.t === 'gap') doc.moveDown(0.35);
      else {
        if (doc.y + size * 1.3 > doc.page.maxY()) doc.addPage();
        const y = doc.y, right = words(b.r);
        const w = right ? doc.font(face['']).fontSize(size).widthOfString(right) + 2 : 0;
        if (right) doc.text(right, x + width - w, y, { width: w + 2, lineBreak: false });
        doc.y = y;
        doc.font(face[{ b: 'b', i: 'i' }[b.l[0][1]] || '']).fontSize(size).text(words(b.l), x, y, { width: width - w - (w ? 12 : 0) });
      }
    }
  };
  const m = spec.margin || 50, w = doc.page.width - 2 * m;
  draw(flow.head, m, w);
  if (spec.cols) {
    const top = doc.y + 6, s = spec.side_width, g = 24;
    draw(flow.side, spec.right ? m + w - s : m, s);
    doc.y = top;
    draw(flow.main, spec.right ? m : m + s + g, w - s - g);
  } else draw(flow.main, m, w);
  doc.end();
  await done;
}

async function react() {
  const R = need('react'), h = R.createElement;
  const { Document, Page, View, Text, Font, renderToFile } = await import(pathToFileURL(need.resolve('@react-pdf/renderer')).href);
  const F = '/System/Library/Fonts/Supplemental/';
  Font.register({ family: 'X', fonts: [{ src: `${F}${spec.font}.ttf` }, { src: `${F}${spec.font} Bold.ttf`, fontWeight: 700 }, { src: `${F}${spec.font} Italic.ttf`, fontStyle: 'italic' }] });
  Font.registerHyphenationCallback((w) => [w]);
  const form = { b: { fontWeight: 700 }, i: { fontStyle: 'italic' }, s: { fontSize: 8 }, '': {} };
  const runs = (rs) => rs.map(([t, s], i) => h(Text, { key: i, style: form[s] }, t));
  const one = (b, key) => {
    if (b.t === 'name') return h(Text, { key, style: { fontSize: 24, lineHeight: 1.2, marginBottom: 4, fontWeight: 700 } }, b.text);
    if (b.t === 'headline') return h(Text, { key, style: { fontSize: 12, color: '#555' } }, b.text);
    if (b.t === 'contact') return h(View, { key, style: { flexDirection: spec.contact_lines ? 'column' : 'row', flexWrap: 'wrap', gap: spec.contact_lines ? 2 : 10, marginTop: 4 } }, contact(b).map((c, i) => h(Text, { key: i }, c)));
    if (b.t === 'h') return h(Text, { key, minPresenceAhead: 40, style: { fontSize: 12, fontWeight: 700, color: spec.ink, marginTop: 11, marginBottom: 3, letterSpacing: spec.track || 0 } }, spec.upper ? b.text.toUpperCase() : b.text);
    if (b.t === 'b') return h(View, { key, style: { flexDirection: 'row' } }, h(Text, { style: { width: 11 } }, '•'), h(Text, { style: { flex: 1 } }, b.text));
    if (b.t === 'p') return h(Text, { key }, b.text);
    if (b.t === 'skills' && spec.skills === 'tags') return h(View, { key, style: { flexDirection: 'row', flexWrap: 'wrap', gap: 3, marginBottom: 3 } }, [b.label, ...b.items].filter(Boolean).map((t, i) => h(Text, { key: i, style: i || !b.label ? { backgroundColor: '#e4e7eb', padding: '2 5', borderRadius: 3 } : { fontWeight: 700, width: '100%' } }, t)));
    if (b.t === 'skills') return h(Text, { key }, skills(b));
    if (b.t === 'gap') return h(View, { key, style: { height: 5 } });
    return h(View, { key, style: { flexDirection: 'row', justifyContent: 'space-between', gap: 10 }, wrap: false }, h(Text, { style: { flex: 1 } }, runs(b.l)), b.r.length ? h(Text, {}, runs(b.r)) : null);
  };
  const main = h(View, { style: { flex: 1 } }, flow.main.map(one)), side = h(View, { style: { width: spec.side_width, padding: spec.tint ? 10 : 0, backgroundColor: spec.tint } }, flow.side.map(one));
  await renderToFile(h(Document, {}, h(Page, { size: spec.paper || 'LETTER', style: { fontFamily: 'X', fontSize: spec.size || 10, padding: 42, lineHeight: 1.3 } }, h(View, { style: { marginBottom: 6 } }, flow.head.map(one)),
    spec.cols ? h(View, { style: { flexDirection: 'row', gap: 18 } }, spec.right ? [main, side] : [side, main]) : main)), target);
}

async function docx() {
  const D = need('docx');
  const { Document, Packer, Paragraph, TextRun, TabStopType, Table, TableRow, TableCell, WidthType, BorderStyle, HeadingLevel, AlignmentType, Header, Footer, PageNumber, Column } = D;
  const size = (spec.size || 10.5) * 2, end = 10080;
  const text = (t, o = {}) => new TextRun({ text: t, size, font: spec.font, ...o });
  const runs = (rs) => rs.map(([t, s]) => text(t, { bold: s === 'b', italics: s === 'i', size: s === 's' ? size - 3 : size }));
  const plain = (children, o = {}) => new Paragraph({ children, spacing: { after: 0 }, ...o });
  const bullet = spec.numbered ? { numbering: { reference: 'mine', level: 0 } } : { bullet: { level: 0 } };
  const paras = (bs, tab = end) => bs.flatMap((b) => {
    if (b.t === 'name') return [new Paragraph({ heading: HeadingLevel.TITLE, alignment: spec.align, children: [text(b.text, { bold: true, size: size * 2 })] })];
    if (b.t === 'headline') return [plain([text(b.text, { italics: true })], { alignment: spec.align })];
    if (b.t === 'contact') return spec.contact_lines ? contact(b).map((c) => plain([text(c)])) : [plain([text(contact(b).join(' | '))], { alignment: spec.align })];
    if (b.t === 'h') return [new Paragraph({ heading: HeadingLevel.HEADING_1, spacing: { before: 200, after: 60 }, border: spec.rule ? { bottom: { style: BorderStyle.SINGLE, size: 6, color: spec.ink || '444444' } } : undefined, children: [text(b.text, { bold: true, size: size + 4, color: spec.ink, allCaps: spec.caps })] })];
    if (b.t === 'b') return [plain([text(b.text)], bullet)];
    if (b.t === 'p') return [plain([text(b.text)])];
    if (b.t === 'skills') return [plain([...(b.label ? [text(`${b.label}: `, { bold: true })] : []), text(b.items.join(', '))])];
    if (b.t === 'gap') return [plain([], { spacing: { after: 0, line: 120, lineRule: 'exact' } })];
    if (spec.entry === 'margin') return [plain([text(b.m), text('\t'), ...runs(b.l)], { tabStops: [{ type: TabStopType.LEFT, position: 2500 }] })];
    return [plain([...runs(b.l), ...(b.r.length ? [text('\t'), ...runs(b.r)] : [])], { tabStops: [{ type: TabStopType.RIGHT, position: tab }] })];
  });
  const none = { style: BorderStyle.NONE, size: 0, color: 'FFFFFF' }, borders = { top: none, bottom: none, left: none, right: none };
  const cell = (bs, width, fill) => new TableCell({ borders, width: { size: width, type: WidthType.DXA }, shading: fill ? { fill } : undefined, margins: { left: 120, right: 120, top: 80 }, children: paras(bs, width - 240) });
  let children = paras(flow.head);
  if (spec.cols === true && !spec.sections) {
    const a = spec.side_width, cells = [cell(flow.side, a, spec.tint), cell(flow.main, end - a)];
    children.push(new Table({ width: { size: end, type: WidthType.DXA }, columnWidths: spec.right ? [end - a, a] : [a, end - a], rows: [new TableRow({ children: spec.right ? cells.reverse() : cells })] }), plain([]));
  } else if (!spec.sections) children.push(...paras(flow.main));
  const page = { page: { size: { width: 12240, height: 15840 }, margin: { top: 1080, bottom: 1080, left: 1080, right: 1080 } } };
  const sections = [{ properties: page, children, footers: spec.footer ? { default: new Footer({ children: [new Paragraph({ alignment: AlignmentType.CENTER, children: [new TextRun({ children: [PageNumber.CURRENT, ' / ', PageNumber.TOTAL_PAGES] })] })] }) } : undefined }];
  if (spec.sections) sections.push({ properties: { ...page, type: 'continuous', column: { count: 2, space: 500, equalWidth: false, children: [new Column({ width: spec.side_width, space: 500 }), new Column({ width: end - 500 - spec.side_width })] } }, children: [...paras(flow.side, spec.side_width), new Paragraph({ children: [new D.ColumnBreak()] }), ...paras(flow.main, end - 500 - spec.side_width)] });
  const doc = new Document({ numbering: { config: [{ reference: 'mine', levels: [{ level: 0, format: spec.numbered || 'bullet', text: spec.numbered === 'decimal' ? '%1.' : '›', alignment: 'left', style: { paragraph: { indent: { left: 400, hanging: 260 } } } }] }] }, sections });
  writeFileSync(target, await Packer.toBuffer(doc));
}

await { pdfkit, react, docx }[tool]();
