// Spec 1293, 0.8 and 0.9 on the owner's Mac: what a call costs, how fast the dictation key still is, and
// how loud the speakers come back into the microphone. Throwaway: part of no product.
//
// NO SOUND AND NO WORDS ARE KEPT. Sound lives in memory while it is counted and is then dropped; nothing
// here can write it to a file. The log has levels, counts and times only. sitting.py checks both.
//
//   sitting run --log FILE --with PID --them VOICES.wav --locale es-ES [--dry] [--short]
//   sitting keys LABEL --log FILE          the dictation key from a program of its own; started by `run`
//
// --dry opens no microphone, no system sound and plays nothing: both sides come from the file.
// --short makes every part a tenth as long. When the program PID ends, however it ends, this one does too.
import AudioToolbox
import AVFoundation
import CoreAudio
import Foundation
import Speech

var args = Array(CommandLine.arguments.dropFirst())
func flag(_ name: String) -> Bool {
    guard let i = args.firstIndex(of: name) else { return false }
    args.remove(at: i); return true
}
func value(_ name: String) -> String? {
    guard let i = args.firstIndex(of: name), i + 1 < args.count else { return nil }
    let v = args[i + 1]; args.removeSubrange(i...(i + 1)); return v
}
let logPath = value("--log")!
if !FileManager.default.fileExists(atPath: logPath) { FileManager.default.createFile(atPath: logPath, contents: nil) }
let log = FileHandle(forWritingAtPath: logPath)!
let logLock = NSLock()
func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e9 }
let began = now()
func emit(_ event: String, _ fields: [String: Any] = [:]) {
    let line = try! JSONSerialization.data(withJSONObject: fields.merging(["ev": event, "t": (now() * 1000).rounded() / 1000]) { $1 }, options: [.sortedKeys])
    logLock.lock(); defer { logLock.unlock() }
    log.seekToEndOfFile(); log.write(line + Data("\n".utf8))
}
func stop(_ why: String) -> Never { emit("stopped", ["why": why]); exit(3) }
func round1(_ x: Double) -> Double { (x * 10).rounded() / 10 }

let dry = flag("--dry"), short = flag("--short")
func pause(_ secs: Double) async { try? await Task.sleep(for: .seconds(short ? secs / 10 : secs)) }

// MARK: Who listens: counts words, keeps none

final class Ear: @unchecked Sendable {
    let analyzer: SpeechAnalyzer, words: SpeechTranscriber, feed: AsyncStream<AnalyzerInput>.Continuation
    static let format = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16000, channels: 1, interleaved: true)!
    private var said = 0
    private let lock = NSLock()
    init(_ locale: String) async throws {
        words = SpeechTranscriber(locale: Locale(identifier: locale), transcriptionOptions: [],
                                  reportingOptions: [.volatileResults, .fastResults], attributeOptions: [.transcriptionConfidence])
        // Reserving only claims a model already on disk; nothing here downloads one.
        if await SpeechTranscriber.installedLocales.contains(where: { $0.identifier(.bcp47) == locale }) {
            _ = try await AssetInventory.reserve(locale: Locale(identifier: locale))
        }
        guard await AssetInventory.status(forModules: [words]) == .installed else { stop("no recognizer model for \(locale)") }
        analyzer = SpeechAnalyzer(modules: [words])
        let (stream, feed) = AsyncStream<AnalyzerInput>.makeStream()
        self.feed = feed
        try await analyzer.start(inputSequence: stream)
        Task { [self] in
            do {
                for try await r in words.results where r.isFinal {
                    let n = String(r.text.characters).split(separator: " ").count
                    lock.withLock { said += n }
                }
            } catch { emit("error", ["at": "recognizer", "code": (error as NSError).code]) }
        }
    }
    func count() -> Int { lock.withLock { said } }
    func close() async { feed.finish(); try? await analyzer.finalizeAndFinishThroughEndOfInput() }
}

/// One side of the call. What arrives is measured, given to the recognizer if there is one, and dropped.
final class Side: @unchecked Sendable {
    let name: String
    private let lock = NSLock()
    private var pieces: [Double] = [], frames = 0, ear: Ear?, converter: AVAudioConverter?
    init(_ name: String) { self.name = name }
    func listen(_ ear: Ear?) { lock.withLock { self.ear = ear } }
    func take(_ b: AVAudioPCMBuffer) {
        lock.lock(); defer { lock.unlock() }
        frames += Int(b.frameLength)
        guard let one = small(b), let p = one.int16ChannelData?[0] else { return }
        var i = 0
        while i + 320 <= Int(one.frameLength) {  // 20 ms
            var sum = 0.0
            for k in i..<(i + 320) { let x = Double(p[k]) / 32768; sum += x * x }
            pieces.append(sum / 320); i += 320
        }
        ear?.feed.yield(AnalyzerInput(buffer: one))
    }
    private func small(_ b: AVAudioPCMBuffer) -> AVAudioPCMBuffer? {
        if b.format == Ear.format { return b }
        if converter?.inputFormat != b.format { converter = AVAudioConverter(from: b.format, to: Ear.format) }
        let room = AVAudioFrameCount(Double(b.frameLength) * 16000 / b.format.sampleRate) + 64
        guard let converter, let one = AVAudioPCMBuffer(pcmFormat: Ear.format, frameCapacity: room) else { return nil }
        var given = false
        converter.convert(to: one, error: nil) { _, status in
            if given { status.pointee = .noDataNow; return nil }
            given = true; status.pointee = .haveData; return b
        }
        return one
    }
    /// Since the last call: the level while there is sound (the loudest third), and the middle one.
    func level() -> [String: Any] {
        lock.lock(); defer { lock.unlock() }
        let e = pieces.sorted(); pieces = []
        let got = frames; frames = 0
        guard !e.isEmpty else { return ["side": name, "frames": got] }
        let top = e.suffix(max(1, e.count / 3))
        func db(_ x: Double) -> Double { round1(10 * log10(max(x, 1e-16))) }
        return ["side": name, "frames": got, "loud_db": db(top.reduce(0, +) / Double(top.count)), "middle_db": db(e[e.count / 2])]
    }
}

// MARK: Core Audio

let system = AudioObjectID(kAudioObjectSystemObject)
func address(_ s: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    .init(mSelector: s, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
}
func read<T>(_ id: AudioObjectID, _ s: AudioObjectPropertySelector, _ zero: T) -> T? {
    var a = address(s), v = zero, size = UInt32(MemoryLayout<T>.size)
    return AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr ? v : nil
}
func text(_ id: AudioObjectID, _ s: AudioObjectPropertySelector) -> String {
    var a = address(s), size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size), v: Unmanaged<CFString>?
    return AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr ? (v?.takeRetainedValue() as String? ?? "") : ""
}
func check(_ at: String, _ s: OSStatus) { if s != noErr { stop("\(at): \(s)") } }

/// The microphone and what the Mac plays, as a meeting has them. Neither is written anywhere.
final class Capture {
    let engine = AVAudioEngine()
    var tap = AudioObjectID(0), device = AudioObjectID(0), proc: AudioDeviceIOProcID?
    init(me: Side, them: Side) throws {
        if dry { stop("the dry run must not open a stream") }
        engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: engine.inputNode.outputFormat(forBus: 0)) { b, _ in me.take(b) }
        try engine.start()
        // This program's own sound too: it plays the other side.
        let what = CATapDescription(monoGlobalTapButExcludeProcesses: [])
        what.isPrivate = true; what.muteBehavior = .unmuted
        check("system sound", AudioHardwareCreateProcessTap(what, &tap))
        var asbd = read(tap, kAudioTapPropertyFormat, AudioStreamBasicDescription())!
        let format = AVAudioFormat(streamDescription: &asbd)!
        let output = text(read(system, kAudioHardwarePropertyDefaultSystemOutputDevice, AudioObjectID(0)) ?? 0, kAudioDevicePropertyDeviceUID)
        check("private device", AudioHardwareCreateAggregateDevice([
            kAudioAggregateDeviceNameKey: "HyperMe call test", kAudioAggregateDeviceUIDKey: UUID().uuidString,
            kAudioAggregateDeviceMainSubDeviceKey: output, kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceIsStackedKey: false, kAudioAggregateDeviceTapAutoStartKey: true,
            kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: output]],
            kAudioAggregateDeviceTapListKey: [[kAudioSubTapDriftCompensationKey: true, kAudioSubTapUIDKey: what.uuid.uuidString]],
        ] as CFDictionary, &device))
        check("system sound's reader", AudioDeviceCreateIOProcIDWithBlock(&proc, device, DispatchQueue(label: "tap")) { _, input, _, _, _ in
            guard let last = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: input)).last else { return }
            var one = AudioBufferList(mNumberBuffers: 1, mBuffers: last)
            if let b = AVAudioPCMBuffer(pcmFormat: format, bufferListNoCopy: &one) { them.take(b) }
        })
        check("system sound's start", AudioDeviceStart(device, proc))
    }
    func close() {
        engine.inputNode.removeTap(onBus: 0); engine.stop()
        AudioDeviceStop(device, proc); if let proc { AudioDeviceDestroyIOProcID(device, proc) }
        AudioHardwareDestroyAggregateDevice(device); AudioHardwareDestroyProcessTap(tap)
    }
}

/// The dictation key: one input unit built once and started for each press, as the app's own microphone
/// code does. Times the first sound captured. Never reads the sound.
final class Keys {
    var unit: AudioUnit!, rate = 0.0
    var first: (Double, UInt32)?
    let lock = NSLock()
    init() {
        if dry { stop("the dry run must not open a stream") }
        var what = AudioComponentDescription(componentType: kAudioUnitType_Output, componentSubType: kAudioUnitSubType_HALOutput,
                                             componentManufacturer: kAudioUnitManufacturer_Apple, componentFlags: 0, componentFlagsMask: 0)
        var u: AudioUnit?
        check("key unit", AudioComponentInstanceNew(AudioComponentFindNext(nil, &what)!, &u)); unit = u!
        var on: UInt32 = 1, off: UInt32 = 0, size = UInt32(MemoryLayout<UInt32>.size)
        check("key in", AudioUnitSetProperty(unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Input, 1, &on, size))
        check("key out", AudioUnitSetProperty(unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Output, 0, &off, size))
        var mic = read(system, kAudioHardwarePropertyDefaultInputDevice, AudioObjectID(0)) ?? 0
        check("key device", AudioUnitSetProperty(unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &mic, size))
        var f = AudioStreamBasicDescription(); size = UInt32(MemoryLayout<AudioStreamBasicDescription>.size)
        check("key format", AudioUnitGetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 1, &f, &size))
        rate = f.mSampleRate
        var call = AURenderCallbackStruct(inputProc: { me, _, _, _, frames, _ in
            let k = Unmanaged<Keys>.fromOpaque(me).takeUnretainedValue(), at = now()
            k.lock.lock(); if k.first == nil { k.first = (at, frames) }; k.lock.unlock()
            return noErr
        }, inputProcRefCon: Unmanaged.passUnretained(self).toOpaque())
        check("key call", AudioUnitSetProperty(unit, kAudioOutputUnitProperty_SetInputCallback, kAudioUnitScope_Global, 0, &call,
                                               UInt32(MemoryLayout<AURenderCallbackStruct>.size)))
        check("key ready", AudioUnitInitialize(unit))
    }
    func press(_ times: Int, _ label: String) {
        var ms: [Double] = [], none = 0
        for _ in 0..<times {
            lock.withLock { first = nil }
            let start = now()
            check("key down", AudioOutputUnitStart(unit))
            var got: (Double, UInt32)?
            while got == nil && now() - start < 2 { usleep(1000); got = lock.withLock { first } }
            AudioOutputUnitStop(unit)
            if let got { ms.append((got.0 - start - Double(got.1) / rate) * 1000) } else { none += 1 }
            usleep(150_000)
        }
        ms.sort()
        guard !ms.isEmpty else { emit("keys", ["label": label, "none": none]); return }
        emit("keys", ["label": label, "n": ms.count, "none": none, "median_ms": round1(ms[ms.count / 2]),
                      "p90_ms": round1(ms[ms.count * 9 / 10]), "max_ms": round1(ms.last!)])
    }
    deinit { AudioComponentInstanceDispose(unit) }
}
let presses = short ? 5 : 50

/// The other side's voices, through the speakers.
final class Voices {
    let engine = AVAudioEngine(), player = AVAudioPlayerNode(), file: AVAudioFile
    init(_ path: String) throws {
        if dry { stop("the dry run must not play") }
        file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
        engine.attach(player); engine.connect(player, to: engine.mainMixerNode, format: file.processingFormat)
        try engine.start()
    }
    func play(_ volume: Float) { player.volume = volume; if !player.isPlaying { again(); player.play() } }
    private func again() { player.scheduleFile(file, at: nil) { [weak self] in DispatchQueue.main.async { self?.again() } } }
    func close() { player.stop(); engine.stop() }
}

/// The dry run's sound: the file, at real speed, to both sides.
func pretend(_ path: String, _ sides: [Side]) throws -> Task<Void, Error> {
    let file = try AVAudioFile(forReading: URL(fileURLWithPath: path), commonFormat: .pcmFormatInt16, interleaved: true)
    guard file.processingFormat == Ear.format else { stop("the voices must be 16 kHz, one channel, 16 bits") }
    return Task.detached {
        while !Task.isCancelled {
            if file.framePosition >= file.length { file.framePosition = 0 }
            let b = AVAudioPCMBuffer(pcmFormat: Ear.format, frameCapacity: 1600)!
            try file.read(into: b, frameCount: 1600)
            sides.forEach { $0.take(b) }
            try await Task.sleep(for: .milliseconds(100))
        }
    }
}

// MARK: The run

let command = args.isEmpty ? "" : args.removeFirst()
// Whatever hangs, it ends.
DispatchQueue.global().asyncAfter(deadline: .now() + (short ? 240 : 20 * 60)) { stop("time limit") }
// And with who started it: a closed Terminal must not leave a microphone open.
let starter = pid_t(value("--with") ?? "") ?? 0
if starter <= 1 { stop("--with is missing") }
let watch = DispatchSource.makeTimerSource(queue: DispatchQueue(label: "starter"))
watch.schedule(deadline: .now(), repeating: 0.5)
watch.setEventHandler { if kill(starter, 0) != 0 { stop("who started it has gone") } }
watch.resume()

switch command {
case "keys":
    Keys().press(presses, args.first ?? "other program")

case "run":
    let voicesPath = value("--them")!, locale = value("--locale") ?? "es-ES"
    // How each is connected, not its name, which may be a person's: 'bltn' is the Mac's own.
    func kind(_ s: AudioObjectPropertySelector) -> String {
        let of = read(read(system, s, AudioObjectID(0)) ?? 0, kAudioDevicePropertyTransportType, UInt32(0)) ?? 0
        return withUnsafeBytes(of: of.bigEndian) { String(decoding: $0, as: UTF8.self) }
    }
    emit("begin", ["pid": getpid(), "dry": dry, "short": short, "microphone": kind(kAudioHardwarePropertyDefaultInputDevice),
                   "speakers": kind(kAudioHardwarePropertyDefaultSystemOutputDevice)])
    // Before anything is asked for or opened: headphones would leave nothing to measure.
    if !dry, kind(kAudioHardwarePropertyDefaultInputDevice) != "bltn" || kind(kAudioHardwarePropertyDefaultSystemOutputDevice) != "bltn" {
        stop("choose the Mac's own microphone and speakers in Sound settings, and start again")
    }
    let me = Side("me"), them = Side("them")
    func measure(_ part: String) { emit("level", me.level().merging(["part": part]) { $1 }); emit("level", them.level().merging(["part": part]) { $1 }) }
    func keysBothWays(_ part: String) async {
        if dry { emit("keys", ["label": "\(part): not in a dry run"]); return }
        await Task.detached { Keys().press(presses, "\(part), same program") }.value
        let other = Process()
        other.executableURL = Bundle.main.executableURL
        other.arguments = ["keys", "\(part), other program", "--log", logPath, "--with", "\(getpid())"] + (short ? ["--short"] : [])
        do { try other.run() } catch { stop("the second program did not start") }
        await Task.detached { other.waitUntilExit() }.value
    }

    // 1. The questions of macOS. Without the microphone nothing goes on.
    if !dry {
        emit("say", ["what": "permissions"])
        guard await AVCaptureDevice.requestAccess(for: .audio) else { stop("no permission for the microphone") }
    }
    var capture: Capture?, voices: Voices?, fake: Task<Void, Error>?
    if dry { fake = try pretend(voicesPath, [me, them]) } else {
        capture = try Capture(me: me, them: them)
        voices = try Voices(voicesPath)
        // Refused or unanswered, macOS gives silence and no error: play until it is heard.
        var heard = false
        for _ in 0..<60 where !heard {
            voices!.play(0.3); _ = them.level()
            try await Task.sleep(for: .seconds(2))
            heard = (them.level()["loud_db"] as? Double ?? -160) > -90
        }
        voices!.player.pause()
        guard heard else { stop("no system sound: not allowed, or the volume is at zero") }
    }
    // 2. His own voice, 20 s, for its level only. Then he can go.
    emit("say", ["what": "read"])
    await pause(5); _ = me.level(); await pause(20); measure("his voice")
    emit("say", ["what": "leave"])
    await pause(60); _ = me.level(); _ = them.level()
    await pause(20); measure("quiet room")

    // 3. The speakers at three volumes: how loud they come back, and how many of their words are written as his.
    for volume in [Float(0.25), 0.5, 1] {
        let ear = try await Ear(locale), other = try await Ear(locale)
        voices?.player.play(); voices?.play(volume)
        me.listen(ear); them.listen(other)
        await pause(5); _ = me.level(); _ = them.level(); await pause(45)
        measure("speakers at \(volume)")
        voices?.player.pause(); me.listen(nil); them.listen(nil)
        await ear.close(); await other.close()
        emit("words", ["part": "speakers at \(volume)", "in_microphone": ear.count(), "in_system_sound": other.count()])
    }
    capture?.close()

    // 4. Nothing open: the key as it is today.
    emit("part", ["name": "nothing open"]); await pause(30)
    await keysBothWays("nothing open")

    // 5. The two streams alone, then with both recognizers.
    if !dry { capture = try Capture(me: me, them: them) }
    voices?.player.play(); voices?.play(0.5)
    emit("part", ["name": "streams"]); await pause(120)
    let (mine, theirs) = (try await Ear(locale), try await Ear(locale))
    me.listen(mine); them.listen(theirs)
    emit("part", ["name": "streams and recognizers"]); await pause(300)
    emit("part", ["name": "the key in a call"])
    await keysBothWays("in a call")
    me.listen(nil); them.listen(nil); measure("call")
    await mine.close(); await theirs.close()
    emit("words", ["part": "call", "in_microphone": mine.count(), "in_system_sound": theirs.count()])
    capture?.close(); voices?.close(); fake?.cancel()
    emit("part", ["name": "closed"]); await pause(60)
    emit("end")

default:
    stop("usage: sitting run|keys")
}
exit(0)
