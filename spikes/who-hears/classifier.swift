// Apple's sound classifier, over files, with the same words as src/main.rs. No microphone, no permission, no window.
//   classifier known                                   every label it can give
//   classifier LABELS WINDOWS hear|load|pace|rounds FILE...   LABELS: a file, one label a line. WINDOWS: seconds, as 1,3
import AVFoundation
import Foundation
import SoundAnalysis

let PIECE = 1600, RATE = 16000.0
let format = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: RATE, channels: 1, interleaved: false)!

func emit(_ line: String) { FileHandle.standardOutput.write(Data((line + "\n").utf8)) }
func json(_ v: [String: Any]) -> String { String(decoding: try! JSONSerialization.data(withJSONObject: v), as: UTF8.self) }
func fail(_ why: String) -> Never { FileHandle.standardError.write(Data((why + "\n").utf8)); exit(2) }
func request() throws -> SNClassifySoundRequest { try SNClassifySoundRequest(classifierIdentifier: .version1) }

/// What one window length gave: when each window ends, and the best confidence of any label of a person speaking.
final class Heard: NSObject, SNResultsObserving {
    let labels: [String], lock = NSLock(), first = DispatchSemaphore(value: 0), ended = DispatchSemaphore(value: 0)
    var windows: [[Double]] = [], error: String?
    init(_ labels: [String]) { self.labels = labels }
    func request(_ request: SNRequest, didProduce result: SNResult) {
        guard let r = result as? SNClassificationResult else { return }
        let best = labels.compactMap { r.classification(forIdentifier: $0)?.confidence }.max() ?? 0
        lock.withLock { windows.append([r.timeRange.end.seconds, best]) }
        first.signal()
    }
    func request(_ request: SNRequest, didFailWithError error: Error) {
        lock.withLock { self.error = "\(error)" }
        first.signal(); ended.signal()
    }
    func requestDidComplete(_ request: SNRequest) { ended.signal() }
}

final class Ear {
    let analyzer = SNAudioStreamAnalyzer(format: format), heard: [Heard]
    var at: AVAudioFramePosition = 0
    init(_ labels: [String], _ windows: [Double]) throws {
        heard = windows.map { _ in Heard(labels) }
        for (w, h) in zip(windows, heard) {
            let r = try request()
            r.windowDuration = CMTime(seconds: w, preferredTimescale: 16000)
            // It rounds a length it does not have without a word: another length would be another option.
            guard abs(r.windowDuration.seconds - w) < 0.05 else { fail("no window of \(w) s: it gives \(r.windowDuration.seconds)") }
            try analyzer.add(r, withObserver: h)
        }
    }
    func hear(_ pcm: ArraySlice<Float>) {
        let b = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(pcm.count))!
        b.frameLength = AVAudioFrameCount(pcm.count)
        pcm.withUnsafeBufferPointer { b.floatChannelData![0].update(from: $0.baseAddress!, count: pcm.count) }
        analyzer.analyze(b, atAudioFramePosition: at)
        at += AVAudioFramePosition(pcm.count)
    }
}

func samples(_ path: String) -> [Float]? {
    guard let d = FileManager.default.contents(atPath: path), d.count > 44, d[36..<40] == Data("data".utf8) else { return nil }
    return d.dropFirst(44).withUnsafeBytes { raw in
        (0..<raw.count / 2).map { Float(Int16(littleEndian: raw.loadUnaligned(fromByteOffset: $0 * 2, as: Int16.self))) / 32768 }
    }
}
func pieces(_ s: [Float]) -> [ArraySlice<Float>] { stride(from: 0, to: s.count - PIECE + 1, by: PIECE).map { s[$0..<$0 + PIECE] } }

let args = Array(CommandLine.arguments.dropFirst())
if args.first == "known" { try request().knownClassifications.sorted().forEach(emit); exit(0) }
guard args.count > 3, let text = try? String(contentsOfFile: args[0], encoding: .utf8) else { fail("see the top of classifier.swift") }
let labels = text.split(separator: "\n").map(String.init).filter { !$0.hasPrefix("#") }
let names = args[1].split(separator: ",").map(String.init), windows = names.compactMap(Double.init), files = Array(args[3...])

switch args[2] {
case "hear":
    // Only here: `load` and `pace` must not have loaded the classifier before they begin to measure.
    let known = try request().knownClassifications, unknown = labels.filter { !known.contains($0) }
    if labels.isEmpty || !unknown.isEmpty { fail("labels it does not know: \(unknown)") }
    for (n, file) in files.enumerated() {
        autoreleasepool {
            do {
                guard let s = samples(file) else { throw CocoaError(.fileReadUnknown) }
                let ear = try Ear(labels, windows)
                pieces(s).forEach(ear.hear)
                ear.analyzer.completeAnalysis()
                for h in ear.heard where h.ended.wait(timeout: .now() + 60) == .timedOut { h.lock.withLock { h.error = "no end after 60 s" } }
                if let e = ear.heard.compactMap(\.error).first { emit(json(["n": n, "error": e])); return }
                emit(json(["n": n, "windows": Dictionary(uniqueKeysWithValues: zip(names, ear.heard.map(\.windows)))]))
            } catch { emit(json(["n": n, "error": "\(error)"])) }
        }
    }
case "load":
    guard let s = samples(files[0]) else { fail("cannot read the file") }
    let times = try (0..<2).map { _ in
        let start = Date(), ear = try Ear(labels, windows)
        pieces(s).prefix(Int(windows[0] * 10) + 5).forEach(ear.hear)
        guard ear.heard[0].first.wait(timeout: .now() + 60) == .success, ear.heard[0].error == nil else { fail("no answer") }
        return Date().timeIntervalSince(start) * 1000
    }
    emit(json(["first": times[0], "second": times[1]]))
case "pace", "rounds":
    guard let a = samples(files[0]), let b = samples(files[1]) else { fail("cannot read the files") }
    let sides = [pieces(a), pieces(b)]
    emit("ready")
    Thread.sleep(forTimeInterval: 2)
    // `rounds` is three calls in one process, as in an app that stays open, with over 2 minutes after each.
    let calls = args[2] == "rounds" ? 3 : 1
    // The sound stays in memory to the end: let go earlier, it would hide as much of what the classifier keeps.
    try withExtendedLifetime(sides) {
        for _ in 0..<calls {
            try autoreleasepool {
                if calls > 1 { emit("loading") }
                let ears = try sides.map { _ in try Ear(labels, windows) }
                emit("hearing")
                let start = Date()
                for n in 0..<min(sides[0].count, sides[1].count) {
                    Thread.sleep(until: start.addingTimeInterval(0.1 * Double(n + 1)))
                    autoreleasepool { for (ear, side) in zip(ears, sides) { ear.hear(side[n]) } }
                }
            }
            emit("released")
            Thread.sleep(forTimeInterval: calls > 1 ? 125 : 12)
        }
    }
default: fail("hear, load, pace or rounds")
}
