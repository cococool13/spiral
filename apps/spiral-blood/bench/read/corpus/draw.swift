// Draws a resume with the Mac's own text system: draw < {flow, spec, target}
import AppKit

let input = try! JSONSerialization.jsonObject(with: FileHandle.standardInput.readDataToEndOfFile()) as! [String: Any]
let flow = input["flow"] as! [String: [[String: Any]]], spec = input["spec"] as! [String: Any]
let size = spec["size"] as? CGFloat ?? 10.5, family = spec["font"] as! String, margin: CGFloat = 54
var page = CGRect(x: 0, y: 0, width: 612, height: 792)

func font(_ style: String, _ k: CGFloat = 1) -> NSFont {
    let traits: NSFontTraitMask = style == "b" ? .boldFontMask : style == "i" ? .italicFontMask : []
    return NSFontManager.shared.font(withFamily: family, traits: traits, weight: style == "b" ? 9 : 5, size: size * k * (style == "s" ? 0.88 : 1)) ?? NSFont(name: family, size: size * k)!
}

func story(_ blocks: [[String: Any]], _ width: CGFloat) -> NSAttributedString {
    let out = NSMutableAttributedString()
    func para(_ runs: [(String, String)], k: CGFloat = 1, before: CGFloat = 0, indent: CGFloat = 0, hang: CGFloat = 0, right: Bool = false, color: NSColor = .black) {
        let p = NSMutableParagraphStyle()
        p.paragraphSpacingBefore = before
        p.firstLineHeadIndent = indent
        p.headIndent = indent + hang
        p.lineHeightMultiple = 1.08
        p.tabStops = [NSTextTab(textAlignment: right ? .right : .left, location: right ? width : indent + hang)]
        for (t, s) in runs + [("\n", "")] {
            out.append(NSAttributedString(string: t, attributes: [.font: font(s, k), .paragraphStyle: p, .foregroundColor: color]))
        }
    }
    var gap: CGFloat = 0
    for b in blocks {
        let text = b["text"] as? String ?? ""
        let runs = { (k: String) in (b[k] as? [[String]] ?? []).map { ($0[0], $0[1]) } }
        switch b["t"] as! String {
        case "name": para([(text, "b")], k: 2.1)
        case "headline": para([(text, "i")], k: 1.1)
        case "contact":
            let xs = (b["items"] as! [[String]]).map { $0[1] }
            if spec["contact_lines"] != nil { xs.forEach { para([($0, "")]) } } else { para([(xs.joined(separator: " – "), "")]) }
        case "h": para([((spec["upper"] != nil) ? text.uppercased() : text, "b")], k: 1.15, before: size, color: NSColor(red: 0.12, green: 0.3, blue: 0.45, alpha: 1))
        case "b": para([("•\t" + text, "")], indent: 4, hang: 11)
        case "p": para([(text, "")])
        case "skills":
            let label = b["label"] as! String
            para((label.isEmpty ? [] : [(label + ": ", "b")]) + [((b["items"] as! [String]).joined(separator: ", "), "")])
        case "gap": gap = size * 0.5
        default:
            let r = runs("r")
            para(runs("l") + (r.isEmpty ? [] : [("\t", "")] + r), before: gap, right: true)
            gap = 0
        }
    }
    return out
}

let context = CGContext(URL(fileURLWithPath: input["target"] as! String) as CFURL, mediaBox: &page, nil)!
var pages = 0
func fill(_ s: NSAttributedString, _ x: CGFloat, _ width: CGFloat, from start: CGFloat, on first: Int) -> [(Int, CTFrame)] {
    let setter = CTFramesetterCreateWithAttributedString(s)
    var at = 0, n = first, out: [(Int, CTFrame)] = []
    while at < s.length {
        let top = n == first ? start : margin
        let frame = CTFramesetterCreateFrame(setter, CFRange(location: at, length: 0), CGPath(rect: CGRect(x: x, y: margin, width: width, height: page.height - margin - top), transform: nil), nil)
        at += CTFrameGetVisibleStringRange(frame).length
        out.append((n, frame))
        n += 1
    }
    return out
}
let wide = page.width - 2 * margin
let head = story(flow["head"]!, wide)
let tall = CTFramesetterSuggestFrameSizeWithConstraints(CTFramesetterCreateWithAttributedString(head), CFRange(), nil, CGSize(width: wide, height: 9999), nil).height + 8
var frames = fill(head, margin, wide, from: margin, on: 0)
if let side = spec["side_width"] as? CGFloat {
    let right = spec["right"] != nil, main = wide - side - 22
    frames += fill(story(flow["side"]!, side), right ? margin + main + 22 : margin, side, from: margin + tall, on: 0)
    frames += fill(story(flow["main"]!, main), right ? margin : margin + side + 22, main, from: margin + tall, on: 0)
} else {
    frames += fill(story(flow["main"]!, wide), margin, wide, from: margin + tall, on: 0)
}
for n in 0...frames.map(\.0).max()! {
    context.beginPDFPage(nil)
    for (k, frame) in frames where k == n { CTFrameDraw(frame, context) }
    context.endPDFPage()
}
context.closePDF()
