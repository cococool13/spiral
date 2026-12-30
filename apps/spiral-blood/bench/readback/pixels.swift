// swiftc -O pixels.swift -o pixels; pixels FOLDER: draws each PDF at 2x and compares it with the screen's picture.
import CoreGraphics
import Foundation
let dir = URL(fileURLWithPath: CommandLine.arguments[1])
var pages = 0, wrong = 0, worst = 0.0
for file in try! FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil).filter({ $0.pathExtension == "pdf" }).sorted(by: { $0.path < $1.path }) {
  let stem = file.deletingPathExtension().path
  let pdf = CGPDFDocument(file as CFURL)!
  for i in 0..<pdf.numberOfPages {
    guard let ppm = try? Data(contentsOf: URL(fileURLWithPath: "\(stem)-\(i).ppm")) else { print("extra page", stem, i); wrong += 1; continue }
    let head = ppm.firstIndex(of: 10)!
    let size = String(data: ppm[..<head], encoding: .ascii)!.split(separator: " ").map { Int($0) ?? 0 }
    let page = pdf.page(at: i + 1)!
    let w = size[1], h = size[2]
    if (page.getBoxRect(.mediaBox).height * 2).rounded() != Double(h).rounded() { print("size", stem, i); wrong += 1 }
    var rgba = [UInt8](repeating: 255, count: w * h * 4)
    let c = CGContext(data: &rgba, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    c.scaleBy(x: 2, y: 2)
    c.drawPDFPage(page)
    var off = 0, ink = 0
    ppm.withUnsafeBytes { (p: UnsafeRawBufferPointer) in
      for k in 0..<(w * h) {
        let a = Int(p[head + 1 + k * 3 + 1]), b = Int(rgba[k * 4 + 1])
        if a < 128 || b < 128 { ink += 1 }
        if abs(a - b) > 64 { off += 1 }
      }
    }
    let share = Double(off) / Double(max(ink, 1))
    worst = max(worst, share); pages += 1
    if share > 0.02 { wrong += 1; print(stem, i, "ink off", share) }
  }
  if FileManager.default.fileExists(atPath: "\(stem)-\(pdf.numberOfPages).ppm") { print("missing page", stem); wrong += 1 }
}
print("pages \(pages), wrong \(wrong), worst share of ink off by more than a quarter: \(worst)")
