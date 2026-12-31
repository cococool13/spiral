// Prints the path of every picture and the words in it: labels, calendars, diagrams. look.py leaves those with words out.
//     swiftc -O reads.swift -o reads; ls RAW/*.jpg | reads >> RAW/words.tsv
import Foundation
import Vision

while let path = readLine() {
    let ask = VNRecognizeTextRequest()
    ask.recognitionLevel = .accurate
    ask.usesLanguageCorrection = false
    // The Neural Engine turns callers away for a while when others keep it busy. A picture nobody read is not
    // passed on: it stays unread, and the next run asks again.
    var read = false
    for wait in [0, 5, 20] where !read {
        Thread.sleep(forTimeInterval: Double(wait))
        do { try VNImageRequestHandler(url: URL(fileURLWithPath: path)).perform([ask]); read = true } catch { FileHandle.standardError.write(Data("\(path): \(error)\n".utf8)) }
    }
    if !read { exit(1) }
    let words = (ask.results ?? []).compactMap { $0.topCandidates(1).first }.filter { $0.confidence > 0.4 }.map(\.string)
        .filter { $0.filter(\.isLetter).count >= 3 }
    print("\(path)\t\(words.joined(separator: " ").replacingOccurrences(of: "\t", with: " "))")
    fflush(stdout)
}
