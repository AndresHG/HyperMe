// Spec 1364, slice 0 (scripts/pill-spike.sh): how soon and at what cost each way of showing a held
// dictation is on screen. Only in a measuring build (feature gate391), with `HYPERME_PILL_WAY`; this
// branch is never merged.
//
// - `today`: Hyper's own glass pill.
// - `child`: the black pill as slice 1 has it, a child window of Hyper's.
// - `wide`: the same drawing inside Hyper's own window, which is then always 184 pt wide.
#if HYPER_SPIKE
import AppKit

@MainActor
final class PillSpike {
    enum Way: String { case today, child, wide }

    static let way = ProcessInfo.processInfo.environment["HYPERME_PILL_WAY"].flatMap(Way.init(rawValue:))
    /// The room `wide` leaves on each side of the cell.
    static let side: CGFloat = way == .wide ? 44 : 0
    static var look: DictationLook { way == .child ? .black : .glass }

    private unowned let controller: BubbleController
    /// `wide`: the pill, over Hyper in his own window.
    private var pill: DictationPillView?
    private var logged = false
    private var voice: Timer?
    private var clock = 0.0

    init?(_ controller: BubbleController) {
        guard Self.way != nil else { return nil }
        self.controller = controller
        guard Self.way == .wide else { return }
        let room = NSView(frame: NSRect(x: 0, y: 0, width: cell + 2 * Self.side, height: cell))
        room.wantsLayer = true
        controller.panel.contentView = room
        controller.panel.setContentSize(room.frame.size)
        controller.view.frame = NSRect(x: Self.side, y: 0, width: cell, height: cell)
        room.addSubview(controller.view)
        let pill = DictationPillView(frame: NSRect(x: 0, y: 0, width: cell, height: 32))
        room.addSubview(pill)
        self.pill = pill
    }

    /// Around a command, for every way alike. `drawn pill` is the web pill's kind of mark, on the
    /// view that shows the dictation.
    func around(_ command: BubbleCommand, was: BubbleActivity, _ apply: () -> Void) {
        guard case .activity(let activity, _) = command, activity == .listening, was != .listening else {
            return apply()
        }
        perfMark("pill told")
        apply()
        perfMark("pill in")
        DrawnMark.write("drawn pill", in: controller.pill?.view ?? pill ?? controller.view)
        if !logged {
            logged = true
            log("tap")
        }
    }

    /// `wide`: the pill in Hyper's window follows the state, as `DictationPill` does in its own.
    func follow(_ command: BubbleCommand, was: Bool) {
        guard let pill else { return }
        let state = controller.state
        guard state.covered, let offset = state.pill else {
            if was { PillLook.fade(pill.look, to: 0) }
            return
        }
        switch command {
        case .level: pill.look.setLevel(CGFloat(state.level))
        case .activity:
            if !was { pill.look.hush() }
            pill.frame = offset.offsetBy(dx: Self.side, dy: 0)
            pill.look.draw(size: offset.size, handsFree: false)
            if !was { PillLook.fade(pill.look, to: 1) }
        default: break
        }
    }

    /// The gate's listening phase: a held dictation with a made-up voice, 30 levels a second,
    /// through the commands Rust sends, whichever way draws it.
    func listen(_ on: Bool) {
        voice?.invalidate()
        voice = nil
        guard on else { return controller.apply(.activity(.idle)) }
        controller.apply(.activity(.listening, pill: NSRect(x: -12, y: 32, width: 120, height: 32)))
        log("listening")
        let timer = Timer(timeInterval: 1.0 / 30, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.speak() }
        }
        RunLoop.main.add(timer, forMode: .common)
        voice = timer
    }

    private func speak() {
        clock += 1.0 / 30
        let phrase = (sin(clock * 0.9) + 1) / 2 > 0.18 ? 1 : 0.15
        let syllable = pow(abs(sin(clock * 5.3) * sin(clock * 2.1 + 1.3)), 0.7)
        controller.apply(.level(Float((0.2 + 0.8 * syllable) * phrase)))
    }

    /// Which windows are up, so a run with the wrong one does not count.
    private func log(_ when: String) {
        guard let path = ProcessInfo.processInfo.environment["HYPERME_PILL_LOG"] else { return }
        func size(_ window: NSWindow?) -> String {
            guard let window, window.isVisible else { return "none" }
            return "\(Int(window.frame.width))x\(Int(window.frame.height))"
        }
        let line = "\(when) hyper=\(size(controller.panel)) pill=\(size(controller.pill?.panel)) "
            + "windows=\(NSApp.windows.filter(\.isVisible).count)\n"
        if !FileManager.default.fileExists(atPath: path) {
            FileManager.default.createFile(atPath: path, contents: nil)
        }
        guard let file = FileHandle(forWritingAtPath: path) else { return }
        file.seekToEndOfFile()
        file.write(Data(line.utf8))
        try? file.close()
    }
}
#endif
