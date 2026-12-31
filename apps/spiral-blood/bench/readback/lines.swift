// swiftc -O lines.swift -o lines; lines FLAT FONTS [HOW MANY TO PRINT] [PICTURES]: sets the Word text of
// flatten.py with TextKit, the engine in TextEdit and Pages, and compares every line's words and place
// with the screen's.
import AppKit
struct Row: Decodable { let sheet: Int, x, y, width, size, height: Double, beside: Bool, text: String }
struct Page: Decodable { let height: Double, sheets: Int, rows: [Row] }
let args = CommandLine.arguments, dir = URL(fileURLWithPath: args[1])
let list = { (at: URL, kind: String) in try! FileManager.default.contentsOfDirectory(at: at, includingPropertiesForKeys: nil).filter { $0.pathExtension == kind }.sorted { $0.path < $1.path } }
var faces: [String: [Int: String]] = [:]
for f in list(URL(fileURLWithPath: args[2]), "ttf") {
  CTFontManagerRegisterFontsForURL(f as CFURL, .process, nil)
  // Word finds a face by the first family name in the file, and by its bold and italic bits.
  let d = (CTFontManagerCreateFontDescriptorsFromURL(f as CFURL) as! [CTFontDescriptor])[0], font = CTFontCreateWithFontDescriptor(d, 10, nil)
  let table = CTFontCopyTable(font, CTFontTableTag(kCTFontTableName), [])! as Data
  let n = { (at: Int) in Int(table[at]) << 8 | Int(table[at + 1]) }
  for i in 0..<n(2) where n(6 + i * 12) == 3 && n(12 + i * 12) == 1 {
    let at = n(4) + n(16 + i * 12), family = String(data: table[at..<at + n(14 + i * 12)], encoding: .utf16BigEndian)!
    let os = CTFontCopyTable(font, CTFontTableTag(kCTFontTableOS2), [])! as Data, bits = Int(os[63])
    faces[family, default: [:]][(bits & 32 != 0 ? 2 : 0) + (bits & 1)] = CTFontCopyPostScriptName(font) as String
  }
}
let say = args.count > 3 ? Int(args[3])! : 25
let plain = { (s: String) in s.filter { !$0.isWhitespace } }
var files = 0, lines = 0, differ = 0, moved = 0, told = 0, pages = 0, wrongPages = 0, over = 0, framed = 0, across: [Double] = [], down: [Double] = []
func note(_ s: String) { if told < say { print(s); told += 1 } }
extension XMLElement {
  func one(_ n: String) -> XMLElement? { elements(forName: "w:" + n).first }
  func at(_ n: String) -> Double? { attribute(forName: "w:" + n)?.stringValue.flatMap(Double.init) }
}
for file in list(dir, "xml") {
  files += 1
  let stem = file.deletingPathExtension(), name = stem.lastPathComponent
  let want = try! JSONDecoder().decode(Page.self, from: Data(contentsOf: stem.appendingPathExtension("json")))
  let tree = try! XMLDocument(contentsOf: file), body = tree.rootElement()!.one("body")!
  let sections = try! body.nodes(forXPath: ".//w:sectPr") as! [XMLElement]
  var paper = 0, sheet = 0, have: [(text: String, sheet: Int, x: Double, y: Double)] = []
  var sheets: [(NSLayoutManager, NSPoint, Int)] = [], keep: [Any] = [], rules: [(NSRect, Int)] = []
  var y = 0.0
  func margin(_ n: String) -> Double { sections[paper].one("pgMar")!.at(n)! / 20 }
  y = margin("top")
  var first = true
  for p in body.elements(forName: "w:p") {
    let pr = p.one("pPr")!, ind = pr.one("ind"), gap = pr.one("spacing")!
    if pr.one("pageBreakBefore") != nil { sheet += 1; y = margin("top"); first = true }
    // A line across the page is a paragraph with a border and nothing in it.
    if let edge = pr.one("pBdr")?.one("bottom") {
      if !first { y += (gap.at("before") ?? 0) / 20 }
      y += gap.at("line")! / 20
      rules.append((NSRect(x: margin("left"), y: y, width: 612 - margin("left") - margin("right"), height: edge.at("sz")! / 8), sheet))
      y += edge.at("sz")! / 8; first = false
      continue
    }
    let style = NSMutableParagraphStyle()
    if pr.one("bidi") != nil { style.baseWritingDirection = .rightToLeft }
    let left = (ind?.at("left") ?? 0) / 20, hang = (ind?.at("hanging") ?? 0) / 20
    style.headIndent = left; style.firstLineHeadIndent = left - hang
    style.minimumLineHeight = gap.at("line")! / 20; style.maximumLineHeight = gap.at("line")! / 20
    let stops = pr.one("tabs")?.elements(forName: "w:tab").filter { $0.attribute(forName: "w:val")!.stringValue == "right" }.count ?? 0
    style.tabStops = (pr.one("tabs")?.elements(forName: "w:tab") ?? []).map { NSTextTab(textAlignment: $0.attribute(forName: "w:val")!.stringValue == "right" ? .right : .left, location: $0.at("pos")! / 20) }
    if pr.one("bidi") != nil { style.tabStops = style.tabStops.map { NSTextTab(textAlignment: $0.alignment == .right ? .left : .right, location: $0.location) } }
    switch pr.one("jc")?.attribute(forName: "w:val")?.stringValue { case "center": style.alignment = .center; case "right": style.alignment = .right; default: style.alignment = pr.one("bidi") != nil ? .right : .left }
    let text = NSTextStorage()
    // Zero would turn kerning off, not leave it alone.
    for r in try! p.nodes(forXPath: ".//w:r") as! [XMLElement] {
      let f = r.one("rPr")!, bits = (f.one("b") != nil ? 2 : 0) + (f.one("i") != nil ? 1 : 0), family = f.one("rFonts")!.attribute(forName: "w:ascii")!.stringValue!
      let face = faces[family]?[bits] ?? NSFontManager.shared.font(withFamily: family, traits: bits > 1 ? .boldFontMask : [], weight: 5, size: 10)?.fontName ?? "Helvetica"
      let rgb = Int(f.one("color")!.attribute(forName: "w:val")!.stringValue!, radix: 16)!
      let s = r.one("tab") != nil ? "\t" : r.one("t")!.attribute(forName: "text")!.stringValue!
      text.append(NSAttributedString(string: f.one("caps") != nil ? s.uppercased() : s, attributes: [.font: NSFont(name: face, size: f.one("sz")!.at("val")! / 2)!, .kern: max(abs((f.one("spacing")?.at("val") ?? 0) / 20), 1e-6) * ((f.one("spacing")?.at("val") ?? 0) < 0 ? -1 : 1), .paragraphStyle: style, .strikethroughStyle: f.one("strike") != nil ? 1 : 0, .foregroundColor: NSColor(srgbRed: Double(rgb >> 16) / 255, green: Double(rgb >> 8 & 255) / 255, blue: Double(rgb & 255) / 255, alpha: 1)]))
    }
    let frame = pr.one("framePr"), layout = NSLayoutManager()
    let box = NSTextContainer(size: NSSize(width: frame.map { $0.at("w")! / 20 } ?? 612 - margin("left") - margin("right") - (ind?.at("right") ?? 0) / 20, height: 1e6))
    box.lineFragmentPadding = 0
    layout.addTextContainer(box); text.addLayoutManager(layout); layout.ensureLayout(for: box); keep.append(text)
    if !first { y += (gap.at("before") ?? 0) / 20 }
    let x0 = frame.map { $0.at("x")! / 20 } ?? margin("left"), all = text.string as NSString
    sheets.append((layout, NSPoint(x: x0, y: y), sheet))
    if frame == nil {
      first = false
      layout.enumerateLineFragments(forGlyphRange: layout.glyphRange(for: box)) { rect, _, _, glyphs, _ in
        let r = layout.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
        var s = all.substring(with: r), from = r.location
        if r.location == 0, hang > 0, let t = s.range(of: "\t"), all.components(separatedBy: "\t").count - 1 > stops { from += s[..<t.upperBound].utf16.count; s = String(s[t.upperBound...]) }
        // A date at the far edge comes after the words.
        s = String(s.prefix { $0 != "\t" })
        have.append((s, sheet, x0 + Double(layout.location(forGlyphAt: layout.glyphIndexForCharacter(at: from)).x + rect.minX), y + Double(rect.minY)))
      }
      y += Double(layout.usedRect(for: box).height)
      if y > sections[paper].one("pgSz")!.at("h")! / 20 - margin("bottom") + 0.05 { over += 1; note("\(name): runs over page \(sheet + 1) by \(y - sections[paper].one("pgSz")!.at("h")! / 20 + margin("bottom"))") }
    } else { framed += 1; y -= first ? 0 : (gap.at("before") ?? 0) / 20 }
    if pr.one("sectPr") != nil { paper += 1; sheet += 1; y = margin("top"); first = true }
  }
  pages += sheet + 1
  if sheet + 1 != want.sheets { wrongPages += 1; note("\(name): \(sheet + 1) pages") }
  var k = 0
  for row in want.rows where !row.beside {
    lines += 1
    guard let h = have[k...].prefix(4).firstIndex(where: { plain($0.text).lowercased() == plain(row.text).lowercased() }) else {
      differ += 1; note("\(name): \"\(row.text)\"  /  \"\(k < have.count ? have[k].text : "")\""); continue
    }
    k = h + 1
    let dx = have[h].x - row.x, dy = have[h].y - (row.y - row.height * 0.5 - row.size * 0.33)
    across.append(abs(dx)); down.append(abs(dy))
    if abs(dx) > 1.5 || abs(dy) > 1.5 || have[h].sheet != row.sheet { moved += 1; note("\(name): \"\(row.text.prefix(50))\" \(String(format: "%.1f across, %.1f down", dx, dy))") }
  }
  if args.count > 4 {
    for n in 0...sheet {
      let size = NSSize(width: 612, height: sections[min(n, sections.count - 1)].one("pgSz")!.at("h")! / 20)
      let picture = NSImage(size: size, flipped: true) { r in NSColor.white.setFill(); r.fill(); for s in sheets where s.2 == n { s.0.drawGlyphs(forGlyphRange: s.0.glyphRange(for: s.0.textContainers[0]), at: s.1) }; NSColor(white: 0.55, alpha: 1).setFill(); for l in rules where l.1 == n { l.0.fill() }; return true }
      let bits = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1224, pixelsHigh: Int(size.height * 2), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
      bits.size = size
      NSGraphicsContext.saveGraphicsState(); NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bits); picture.draw(in: NSRect(origin: .zero, size: size)); NSGraphicsContext.restoreGraphicsState()
      try! bits.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[4]).appendingPathComponent("\(name)-\(n).png"))
    }
  }
}
across.sort(); down.sort()
func at(_ v: [Double], _ p: Double) -> String { String(format: "%.2f", v.isEmpty ? 0 : v[Int(Double(v.count - 1) * p)]) }
print("\(files) files, \(pages) pages (\(wrongPages) files with a different count, \(over) running over), \(lines) lines: \(differ) broken elsewhere, \(moved) moved; points across median \(at(across, 0.5)) p99 \(at(across, 0.99)), down median \(at(down, 0.5)) p99 \(at(down, 0.99)); \(framed) dates in frames")
