// Runs several SpeechAnalyzers at once on audio files fed at real speed, as a call would feed them.
// Reads files only: no microphone, no system audio, no permission. Prints one JSON line per event.
// usage: applelive [--pace 1|0] [--fast] [--limit SECS] [--settle SECS] [--renew SECS] <locale[+locale]>=<wav> ...
//        applelive --install <locale>   the only call that may download a model from Apple; needs the owner's yes
// --renew starts a new analyzer at the first half second of quiet after every SECS, and lets the old one finish: does memory come back, are words lost?
// --settle asks for final text every SECS, up to 2 s before the latest sound.
// Each argument is one analyzer; "es-ES+en-US" attaches two transcribers to the same analyzer.
import AVFoundation
import Foundation
import Speech

let lock = NSLock()
func emit(_ o: [String: Any]) {
    let d = try! JSONSerialization.data(withJSONObject: o)
    lock.lock(); FileHandle.standardOutput.write(d + Data("\n".utf8)); lock.unlock()
}

@main
struct Main {
    static func main() async throws {
        var pace = 1.0, fast = false, limit = Double.infinity, settle = 0.0, renew = 0.0, specs: [(String, String)] = []
        var it = CommandLine.arguments.dropFirst().makeIterator()
        while let a = it.next() {
            switch a {
            case "--pace": pace = Double(it.next()!)!
            case "--fast": fast = true
            case "--settle": settle = Double(it.next()!)!
            case "--renew": renew = Double(it.next()!)!
            case "--install":
                let t = SpeechTranscriber(locale: Locale(identifier: it.next()!), preset: .transcription)
                try await AssetInventory.assetInstallationRequest(supporting: [t])?.downloadAndInstall()
                emit(["ev": "installed", "status": "\(await AssetInventory.status(forModules: [t]))"]); return
            case "--limit": limit = Double(it.next()!)!
            default:
                let p = a.split(separator: "=", maxSplits: 1).map(String.init)
                specs.append((p[0], p[1]))
            }
        }
        emit(["ev": "info", "max_reserved_locales": AssetInventory.maximumReservedLocales])
        // Everything is prepared first, then all the streams share one clock.
        let clock = ContinuousClock()
        var jobs: [(Int, [String], SpeechAnalyzer, [SpeechTranscriber], AVAudioFile, Double)] = []
        for (i, (locs, path)) in specs.enumerated() {
            let names = locs.split(separator: "+").map(String.init)
            let mods = transcribers(names, fast)
            // Never downloads: a missing model is reported, not fetched. Reserving only claims one already on disk.
            for l in names where await SpeechTranscriber.installedLocales.contains(where: { $0.identifier(.bcp47) == l }) {
                _ = try await AssetInventory.reserve(locale: Locale(identifier: l))
            }
            guard await AssetInventory.status(forModules: mods) == .installed else {
                emit(["ev": "error", "s": i, "at": "assets", "msg": "model not installed for \(locs)"]); exit(3)
            }
            let file = try AVAudioFile(forReading: URL(fileURLWithPath: path), commonFormat: .pcmFormatInt16, interleaved: true)
            let fmt = file.processingFormat
            let ok = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: mods, considering: fmt)
            guard ok == fmt else { emit(["ev": "error", "s": i, "at": "format", "msg": "\(String(describing: ok))"]); exit(3) }
            let an = SpeechAnalyzer(modules: mods)
            let p0 = clock.now
            do { try await an.prepareToAnalyze(in: fmt) } catch {
                emit(["ev": "error", "s": i, "at": "prepare", "msg": "\(error)", "ns": "\((error as NSError).domain) \((error as NSError).code)"])
            }
            let secs = min(Double(file.length) / fmt.sampleRate, limit)
            emit(["ev": "ready", "s": i, "loc": locs, "secs": secs, "prepare": sec(clock.now - p0)])
            jobs.append((i, names, an, mods, file, secs))
        }
        let t0 = clock.now
        let longest = jobs.map(\.5).max() ?? 0
        _ = Task {  // a stream that never ends is a result too
            try await Task.sleep(for: .seconds(longest + 90))
            emit(["ev": "error", "s": -1, "at": "timeout", "msg": "not finished 90 s after the audio"]); exit(4)
        }
        await withTaskGroup(of: Void.self) { g in
            for (i, names, an, mods, file, secs) in jobs {
                // Prints what one analyzer hears. A renewed one counts from its own start, so `from` is added.
                @Sendable func listen(_ mods: [SpeechTranscriber], from: Double) async {
                    await withTaskGroup(of: Void.self) { g in
                        for (m, tr) in mods.enumerated() {
                            g.addTask {
                                do {
                                    for try await r in tr.results {
                                        let t = sec(clock.now - t0)
                                        var runs: [[Any]] = []
                                        for run in r.text.runs {
                                            let w = String(r.text[run.range].characters)
                                            let tr = run.audioTimeRange
                                            runs.append([w, num(tr?.start) + from, num(tr?.end) + from, run.transcriptionConfidence ?? -1])
                                        }
                                        emit(["ev": "res", "s": i, "loc": names[m], "t": t, "final": r.isFinal,
                                              "a": num(r.range.start) + from, "b": num(r.range.end) + from, "text": String(r.text.characters), "runs": runs])
                                    }
                                    emit(["ev": "results_end", "s": i, "loc": names[m], "t": sec(clock.now - t0)])
                                } catch {
                                    emit(["ev": "error", "s": i, "at": "results", "t": sec(clock.now - t0), "msg": "\(error)",
                                          "ns": "\((error as NSError).domain) \((error as NSError).code)"])
                                }
                            }
                        }
                    }
                }
                g.addTask { await listen(mods, from: 0) }
                g.addTask {
                    var an = an, (seq, cont) = AsyncStream<AnalyzerInput>.makeStream()
                    var began = 0.0, quiet = 0, old: [Task<Void, Never>] = []
                    do {
                        try await an.start(inputSequence: seq)
                        var fed = 0.0, late = 0.0, settled = 0.0
                        let fmt = file.processingFormat, step = AVAudioFrameCount(fmt.sampleRate / 10)
                        while file.framePosition < file.length, fed < secs {  // read as it goes, so memory is only the recognizer's
                            let b = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: step)!
                            try file.read(into: b, frameCount: step)
                            fed += Double(b.frameLength) / b.format.sampleRate
                            if pace > 0 {  // a chunk arrives once it has been spoken
                                try await clock.sleep(until: t0 + .seconds(fed / pace), tolerance: .milliseconds(2))
                                late = max(late, sec(clock.now - t0) - fed / pace)
                            }
                            cont.yield(AnalyzerInput(buffer: b))
                            let samples = UnsafeBufferPointer(start: b.int16ChannelData![0], count: Int(b.frameLength))
                            quiet = samples.allSatisfy { abs(Int($0)) < 300 } ? quiet + 1 : 0
                            if renew > 0, fed - began >= renew, quiet >= 5 {
                                let (last, lastCont, from) = (an, cont, fed)
                                let mods = transcribers(names, fast)
                                an = SpeechAnalyzer(modules: mods)
                                (seq, cont) = AsyncStream<AnalyzerInput>.makeStream()
                                try await an.start(inputSequence: seq)
                                old.append(Task { await listen(mods, from: from) })
                                old.append(Task {
                                    lastCont.finish()
                                    do { try await last.finalizeAndFinishThroughEndOfInput() } catch { emit(["ev": "error", "s": i, "at": "renew", "msg": "\(error)"]) }
                                })
                                began = fed
                                emit(["ev": "renewed", "s": i, "at": fed, "t": sec(clock.now - t0)])
                            }
                            if settle > 0, fed - settled >= settle, fed > 4 {
                                settled = fed
                                let to = CMTime(seconds: fed - 2, preferredTimescale: 16000)
                                _ = Task { [an] in do { try await an.finalize(through: to) } catch { emit(["ev": "error", "s": i, "at": "settle", "msg": "\(error)"]) } }
                            }
                        }
                        cont.finish()
                        try await an.finalizeAndFinishThroughEndOfInput()
                        for t in old { await t.value }
                        emit(["ev": "done", "s": i, "t": sec(clock.now - t0), "feed_late_max": late])
                    } catch {
                        cont.finish()
                        emit(["ev": "error", "s": i, "at": "analyze", "t": sec(clock.now - t0), "msg": "\(error)",
                              "ns": "\((error as NSError).domain) \((error as NSError).code)"])
                        await an.cancelAndFinishNow()
                    }
                }
            }
        }
    }
    static func transcribers(_ names: [String], _ fast: Bool) -> [SpeechTranscriber] {
        names.map {
            SpeechTranscriber(locale: Locale(identifier: $0), transcriptionOptions: [],
                              reportingOptions: fast ? [.volatileResults, .fastResults] : [.volatileResults],
                              attributeOptions: [.audioTimeRange, .transcriptionConfidence])
        }
    }
    static func sec(_ d: Duration) -> Double { Double(d.components.seconds) + Double(d.components.attoseconds) / 1e18 }
    static func num(_ t: CMTime?) -> Double { t.map { $0.isNumeric ? $0.seconds : -1 } ?? -1 }
}
