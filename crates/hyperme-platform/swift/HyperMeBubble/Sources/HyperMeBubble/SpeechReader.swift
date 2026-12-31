// Apple's recognizer on a meeting's sound, for Rust (specs/1293-meetings, 6.1 and 6.2). Plain
// numbers, bytes with their length and a C function pointer: no Swift type crosses. Every decision
// is Rust's (hyperme-platform's meeting_reader.rs). The `hm_reader_*` names are in build.rs's symbol
// check. They may be called on any thread, unlike the panels'.
//
// It never opens a microphone, asks for a permission, uses the network or downloads a language's
// model, and no error leaves here with its text: only its domain and number (AC-20).
import AVFoundation
import Foundation
import Speech

/// The reading's number; a `ReaderEvent`; two times in ms from the first sample, -1 for none; UTF-8
/// and its length, valid only during the call. Called on any thread.
public typealias HmReaderEvent =
    @convention(c) @Sendable (UInt64, UInt8, Int64, Int64, UnsafePointer<UInt8>?, Int) -> Void

/// The kinds of `Event::from_raw` in meeting_reader.rs.
enum ReaderEvent: UInt8, Sendable {
    /// The recognizer asked for the next piece.
    case taken = 1
    case words = 2
    case stretchEnd = 3
    /// The end is the last moment it read.
    case done = 4
    case failed = 5
    /// The first number is a `ReaderAnswer`.
    case looked = 6
    /// All the words of a stretch that may still change, maybe none. Only for live text.
    case changing = 7
}

/// The answers of `can_read` in meeting_reader.rs.
enum ReaderAnswer: Int64, Sendable {
    case here = 1
    case missing = 2
    case unknownLanguage = 3
    case noRecognizer = 4
}

/// Sends the events of one reading.
struct ReaderListener: Sendable {
    let id: UInt64
    let event: HmReaderEvent

    func send(_ kind: ReaderEvent, _ start: Int64 = -1, _ end: Int64 = -1, _ text: String = "") {
        let bytes = Array(text.utf8)
        bytes.withUnsafeBufferPointer {
            event(id, kind.rawValue, start, end, $0.baseAddress, $0.count)
        }
    }

    /// Its domain and number, never its text.
    func fail(_ error: any Error) {
        let known = error as NSError
        send(.failed, -1, -1, "\(known.domain) \(known.code)")
    }
}

/// A reading that goes on, without naming a type that only macOS 26 has.
protocol OpenReading: Sendable {
    func feed(_ samples: UnsafeBufferPointer<Int16>)
    func end()
    func cancel()
}

/// The readings that go on, by Rust's number.
final class OpenReadings: @unchecked Sendable {
    static let shared = OpenReadings()
    private let lock = NSLock()
    private var all: [UInt64: any OpenReading] = [:]
    /// Those whose work goes on, and of them those that were let go.
    private var working: Set<UInt64> = []
    private var closing: Set<UInt64> = []

    func add(_ id: UInt64, _ reading: any OpenReading) {
        lock.withLock { all[id] = reading }
    }

    func begins(_ id: UInt64) {
        lock.withLock { _ = working.insert(id) }
    }

    func ended(_ id: UInt64) {
        lock.withLock {
            working.remove(id)
            closing.remove(id)
        }
    }

    /// macOS refuses too many recognizers at once, and one that was let go takes a moment to end
    /// (6.2b, L-9). 5 s at most.
    func waitForThoseClosing() async {
        for _ in 0..<50 where lock.withLock({ !closing.isEmpty }) {
            try? await Task.sleep(for: .milliseconds(100))
        }
    }

    func get(_ id: UInt64) -> (any OpenReading)? {
        lock.withLock { all[id] }
    }

    func take(_ id: UInt64) -> (any OpenReading)? {
        lock.withLock {
            if working.contains(id) { closing.insert(id) }
            return all.removeValue(forKey: id)
        }
    }
}

/// Swift 6.2 is the first that comes with macOS 26's SDK. An older one builds the app without a
/// recognizer.
#if compiler(>=6.2)
    @available(macOS 26, *)
    final class SpeechReading: OpenReading {
        private let input: AsyncStream<AnalyzerInput>.Continuation
        private let work: Task<Void, Never>
        private let listener: ReaderListener

        init(_ language: String, _ live: Bool, _ listener: ReaderListener) {
            let (sound, input) = AsyncStream<AnalyzerInput>.makeStream()
            self.input = input
            self.listener = listener
            OpenReadings.shared.begins(listener.id)
            work = Task.detached {
                await SpeechReading.read(language, live, sound, listener)
                OpenReadings.shared.ended(listener.id)
            }
        }

        func feed(_ samples: UnsafeBufferPointer<Int16>) {
            guard let from = samples.baseAddress, let format = Self.format(),
                let buffer = AVAudioPCMBuffer(
                    pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)),
                let to = buffer.int16ChannelData?[0]
            else {
                // Never a piece less with nobody told.
                listener.send(.failed, -1, -1, "no memory")
                return cancel()
            }
            to.update(from: from, count: samples.count)
            buffer.frameLength = AVAudioFrameCount(samples.count)
            input.yield(AnalyzerInput(buffer: buffer))
        }

        func end() { input.finish() }

        func cancel() {
            work.cancel()
            input.finish()
        }

        /// The sound of a meeting's file.
        private static func format() -> AVAudioFormat? {
            AVAudioFormat(
                commonFormat: .pcmFormatInt16, sampleRate: 16_000, channels: 1, interleaved: true)
        }

        /// The default option, with nothing that may still change: the most accurate one (6.2). For
        /// live text, the fast one with what may.
        private static func transcriber(
            _ language: String, live: Bool = false
        ) -> SpeechTranscriber {
            SpeechTranscriber(
                locale: Locale(identifier: language), transcriptionOptions: [],
                reportingOptions: live ? [.volatileResults, .fastResults] : [],
                attributeOptions: [.audioTimeRange])
        }

        /// Whether the language's model is on this Mac. Reserving it claims one that is here; it is
        /// not asked for one that is not, so nothing is downloaded. An error is not a missing model.
        private static func isHere(
            _ language: String, _ module: SpeechTranscriber
        ) async throws -> Bool {
            let installed = await SpeechTranscriber.installedLocales
            guard installed.contains(where: { $0.identifier(.bcp47) == language }) else {
                return false
            }
            _ = try await AssetInventory.reserve(locale: Locale(identifier: language))
            return await AssetInventory.status(forModules: [module]) == .installed
        }

        static func look(_ language: String) async throws -> ReaderAnswer {
            guard SpeechTranscriber.isAvailable else { return .noRecognizer }
            if try await isHere(language, transcriber(language)) { return .here }
            let known = await SpeechTranscriber.supportedLocales
            return known.contains { $0.identifier(.bcp47) == language }
                ? .missing : .unknownLanguage
        }

        private static func read(
            _ language: String, _ live: Bool, _ sound: AsyncStream<AnalyzerInput>,
            _ listener: ReaderListener
        ) async {
            await OpenReadings.shared.waitForThoseClosing()
            let module = Self.transcriber(language, live: live)
            do {
                guard try await isHere(language, module) else {
                    return listener.send(.failed, -1, -1, "no model")
                }
            } catch {
                return listener.fail(error)
            }
            let best = await SpeechAnalyzer.bestAvailableAudioFormat(
                compatibleWith: [module], considering: format())
            guard best == format() else { return listener.send(.failed, -1, -1, "format") }
            // Live text gives way to a dictation.
            let options =
                live ? SpeechAnalyzer.Options(priority: .utility, modelRetention: .whileInUse) : nil
            let analyzer = SpeechAnalyzer(modules: [module], options: options)
            await withTaskCancellationHandler {
                // Not `async let`: leaving the block after an error would wait for it, unsaid.
                let heard = Task { try await SpeechReading.hear(module, live, listener) }
                do {
                    let taken = sound.map { input in
                        listener.send(.taken)
                        return input
                    }
                    let last = try await analyzer.analyzeSequence(taken)
                    if let last {
                        try await analyzer.finalizeAndFinish(through: last)
                    } else {
                        await analyzer.cancelAndFinishNow()
                    }
                    // Every word is sent before the end is.
                    try await heard.value
                    listener.send(.done, -1, ms(last))
                } catch {
                    listener.fail(error)
                    heard.cancel()
                    await analyzer.cancelAndFinishNow()
                }
            } onCancel: {
                Task { await analyzer.cancelAndFinishNow() }
            }
        }

        private static func hear(
            _ module: SpeechTranscriber, _ live: Bool, _ listener: ReaderListener
        ) async throws {
            for try await result in module.results {
                let (from, to) = (ms(result.range.start), ms(result.range.end))
                if live {
                    // Of a final one, empty: its words follow and take the place of these.
                    let words = result.isFinal ? "" : String(result.text.characters)
                    listener.send(.changing, from, to, words)
                }
                // The reading that stays keeps all it is given.
                if live && !result.isFinal { continue }
                for run in result.text.runs {
                    let time = run.audioTimeRange
                    let words = String(result.text[run.range].characters)
                    listener.send(.words, ms(time?.start), ms(time?.end), words)
                }
                listener.send(.stretchEnd, from, to)
            }
        }

        private static func ms(_ time: CMTime?) -> Int64 {
            guard let time, time.isNumeric else { return -1 }
            return Int64((time.seconds * 1_000).rounded())
        }
    }
#endif

private func text(_ bytes: UnsafePointer<UInt8>?, _ length: Int) -> String {
    bytes.map {
        String(decoding: UnsafeBufferPointer(start: $0, count: max(length, 0)), as: UTF8.self)
    } ?? ""
}

/// Whether this Mac can read `language`, as in `es-ES`: one `looked` event, or one `failed`.
@_cdecl("hm_reader_look")
public func hmReaderLook(
    _ id: UInt64, _ language: UnsafePointer<UInt8>?, _ length: Int, _ event: HmReaderEvent?
) {
    guard let event else { return }
    let listener = ReaderListener(id: id, event: event)
    #if compiler(>=6.2)
        if #available(macOS 26, *) {
            let name = text(language, length)
            Task.detached {
                do {
                    let answer = try await SpeechReading.look(name)
                    listener.send(.looked, answer.rawValue)
                } catch {
                    listener.fail(error)
                }
            }
            return
        }
    #endif
    listener.send(.looked, ReaderAnswer.noRecognizer.rawValue)
}

/// Starts to read a sound: its pieces come with `hm_reader_feed`. It ends with one `done` or one
/// `failed` event. `live`: fast, with the words that may still change.
@_cdecl("hm_reader_open")
public func hmReaderOpen(
    _ id: UInt64, _ language: UnsafePointer<UInt8>?, _ length: Int, _ live: Bool,
    _ event: HmReaderEvent?
) {
    guard let event else { return }
    let listener = ReaderListener(id: id, event: event)
    #if compiler(>=6.2)
        if #available(macOS 26, *) {
            OpenReadings.shared.add(id, SpeechReading(text(language, length), live, listener))
            return
        }
    #endif
    listener.send(.failed, -1, -1, "no recognizer")
}

/// Mono 16-bit samples at 16 kHz, copied before this returns.
@_cdecl("hm_reader_feed")
public func hmReaderFeed(_ id: UInt64, _ samples: UnsafePointer<Int16>?, _ count: Int) {
    guard let samples, count > 0 else { return }
    OpenReadings.shared.get(id)?.feed(UnsafeBufferPointer(start: samples, count: count))
}

/// There is no more sound.
@_cdecl("hm_reader_end")
public func hmReaderEnd(_ id: UInt64) {
    OpenReadings.shared.get(id)?.end()
}

/// Lets a reading go, ended or not. Of one that goes on, the work stops.
@_cdecl("hm_reader_close")
public func hmReaderClose(_ id: UInt64) {
    OpenReadings.shared.take(id)?.cancel()
}
