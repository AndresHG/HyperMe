// The black dictation pill's window (spec 1364): a small panel over Hyper while a dictation records,
// a child of his, so the window server moves both together. It follows the bubble's commands
// (`BubbleController`); what a press on it means is Rust's to say, as a click on Hyper.
import AppKit
import QuartzCore

@MainActor
final class DictationPill {
    let panel: BubblePanel
    let view: DictationPillView
    private unowned let controller: BubbleController
    /// A dictation records: the pill is drawn and its buttons act.
    private(set) var recording = false
    /// Where the pill is from Hyper's corner.
    private var offset = NSRect.zero
    /// The press in progress, with the button it began on.
    private struct Press { var on: HyperButton? }
    private var press: Press?
    /// After the recording: when it fires the window goes (R-13, R-18). None while recording.
    private(set) var goes: Timer?
    /// Whether a press puts the window's going off: after hands-free only.
    private var dropsPresses = false
    /// How long the way back to Hyper takes.
    private var leaves = PillLook.fade
    /// How often the window's shadow was taken anew, for the tests.
    private(set) var shadowsTaken = 0
    /// Whether a mouse button is down now (a closure so tests can set it).
    var buttonDown: () -> Bool = { NSEvent.pressedMouseButtons != 0 }

    init(_ controller: BubbleController) {
        self.controller = controller
        panel = BubblePanel(
            contentRect: NSRect(x: 0, y: 0, width: cell, height: 32),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.title = "Dictation pill"
        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.hidesOnDeactivate = false
        panel.level = bubbleLevel
        panel.collectionBehavior = controller.panel.collectionBehavior
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.isMovable = false
        panel.animationBehavior = .none
        // Said, not left to the default, which lets a click through where a clear window is clear:
        // the window takes the mouse over its whole frame, drawn or not (R-13).
        panel.ignoresMouseEvents = false
        view = DictationPillView(frame: NSRect(x: 0, y: 0, width: cell, height: 32))
        panel.contentView = view
        view.pill = self
    }

    /// Records, held or hands-free: the pill at `offset` from Hyper's frame. A new recording takes
    /// the window over from the last one.
    func show(at offset: NSRect, handsFree: Bool) {
        let starts = !recording
        recording = true
        if starts {
            goes?.invalidate()
            goes = nil
            press = nil
            // Caught on its way back it keeps its bars: they fall by themselves.
            if view.look.openShown == 0 { view.look.hush() }
        }
        // A held one opens to hands-free from where its middle was.
        let locks = !starts && handsFree && !view.look.handsFree
        let opens = locks && !controller.view.reduceMotion()
        let slide = opens ? self.offset.midX - offset.midX : nil
        self.offset = offset
        // One commit, so no frame shows it open before it opens; its shadow again once it has.
        CATransaction.begin()
        if locks { CATransaction.setCompletionBlock(shadowOnceIn) }
        view.look.draw(size: offset.size, handsFree: handsFree, slide: slide)
        place(at: offset)
        CATransaction.commit()
        view.refreshAids()
        guard starts else { return }
        panel.hasShadow = true
        let parent = controller.panel
        panel.orderFrontRegardless()
        if panel.parent !== parent { parent.addChildWindow(panel, ordered: .above) }
        // The window's shadow is taken from what it shows: again once the pill is all there.
        CATransaction.begin()
        CATransaction.setCompletionBlock(shadowOnceIn)
        view.look.change(open: true, spot: visor)
        CATransaction.commit()
        // For scripts/gate-391.sh: when the dictation is on screen (AC-13).
        DrawnMark.write("drawn pill", in: view)
    }

    /// Hyper's visor, in points of the pill; none with Reduce motion, where the pill only fades.
    private var visor: VisorSpot? {
        guard !controller.view.reduceMotion() else { return nil }
        var spot = VisorSpot(controller.view.hyper.shownPose)
        spot.centre.x -= offset.minX
        spot.centre.y -= cell - offset.maxY
        return spot
    }

    /// The change ended, or was cut short: then the window has no shadow, or a newer fade is on.
    private func fadedIn() {
        if recording { takeShadow() }
    }

    private var shadowOnceIn: @Sendable () -> Void {
        { [weak self] in MainActor.assumeIsolated { self?.fadedIn() } }
    }

    private func takeShadow() {
        shadowsTaken += 1
        panel.invalidateShadow()
    }

    /// The pill where Hyper's frame now is.
    func place(at offset: NSRect) {
        let origin = controller.panel.frame.origin
        let frame = NSRect(
            x: origin.x + offset.minX, y: origin.y + offset.minY, width: offset.width, height: offset.height)
        guard panel.frame != frame else { return }
        panel.setFrame(frame, display: true)
        takeShadow()
    }

    /// The recording is over: the pill goes back to Hyper. After a held one its window goes then. After
    /// hands-free it stays, empty, to take the rest of a double click (R-13).
    func end() {
        guard recording else { return }
        #if RIG_MARKS
        // Over 15 bytes, as the other one: a shorter name is not in the binary as text.
        perfMark("pill turned back")
        #endif
        recording = false
        dropsPresses = view.look.handsFree
        view.look.setHovered(nil)
        view.refreshAids()
        panel.hasShadow = false
        leaves = view.look.change(open: false, spot: visor)
        goLater()
    }

    /// Hyper is hidden: the window goes at once.
    func go() {
        recording = false
        press = nil
        goes?.invalidate()
        goes = nil
        view.look.close()
        view.refreshAids()
        // Hyper hidden may have taken his child off the screen, still attached.
        guard panel.isVisible || panel.parent != nil else { return }
        panel.parent?.removeChildWindow(panel)
        panel.orderOut(nil)
        #if RIG_MARKS
        perfMark("pill window gone")
        #endif
        controller.view.pillGone()
    }

    private func goLater() {
        goes?.invalidate()
        let timer = Timer(
            timeInterval: dropsPresses ? afterButtonQuiet : leaves, repeats: false
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.due() }
        }
        // Also while a menu or a press is tracked.
        RunLoop.main.add(timer, forMode: .common)
        goes = timer
    }

    /// The time is up. Not under a press still down: its release would reach the app below.
    func due() {
        goes = nil
        guard !recording else { return }
        if buttonDown() { goLater() } else { go() }
    }

    // MARK: Presses (points of the pill)

    func pressBegan(at point: CGPoint) {
        guard recording else { return dropPress() }
        press = Press(on: view.look.button(at: point))
        view.look.setHovered(view.look.button(at: point))
    }

    func pressEnded(at point: CGPoint) {
        let began = press
        press = nil
        guard recording else { return dropPress() }
        view.look.setHovered(view.look.button(at: point))
        guard let began else { return }
        if let button = began.on, view.look.button(at: point) == button {
            pressButton(button)
        } else if !controller.justPressedButton {
            controller.pillClicked()
        }
    }

    /// Any press after the recording: nothing hears of it, and the window stays for the next one.
    func dropPress() {
        if !recording, dropsPresses, panel.isVisible { goLater() }
    }

    /// ✕ or ✓, by the mouse or by VoiceOver: once, until Rust answers.
    @discardableResult
    func pressButton(_ button: HyperButton) -> Bool {
        guard recording, view.look.handsFree, !controller.justPressedButton else { return false }
        controller.emitButton(button == .cancel ? .cancel : .finish)
        return true
    }
}

/// The pill's view: its drawing, its presses, its hover colours and its buttons for VoiceOver.
final class DictationPillView: NSView, HandsFreeButtons {
    fileprivate(set) weak var pill: DictationPill?
    let look = PillLayer()
    private(set) var handsFreeElements: [HandsFreeElement] = []

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.addSublayer(look)
        applyBackingScale(NSScreen.main?.backingScaleFactor ?? 2)
        addTrackingArea(
            NSTrackingArea(
                rect: .zero, options: [.activeAlways, .mouseEnteredAndExited, .mouseMoved, .inVisibleRect],
                owner: self))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        applyBackingScale(window?.backingScaleFactor ?? 2)
    }

    func applyBackingScale(_ scale: CGFloat) {
        layerTree(look).forEach { $0.contentsScale = scale }
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    private func point(_ event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }

    override func mouseDown(with event: NSEvent) { pill?.pressBegan(at: point(event)) }
    override func mouseUp(with event: NSEvent) { pill?.pressEnded(at: point(event)) }
    override func rightMouseDown(with event: NSEvent) { pill?.dropPress() }
    override func otherMouseDown(with event: NSEvent) { pill?.dropPress() }

    override func mouseMoved(with event: NSEvent) {
        guard pill?.recording == true else { return }
        look.setHovered(look.button(at: point(event)))
    }
    override func mouseExited(with event: NSEvent) { look.setHovered(nil) }

    // MARK: VoiceOver

    override func accessibilityChildren() -> [Any]? {
        (super.accessibilityChildren() ?? []) + handsFreeElements
    }

    func buttonFrame(_ button: HyperButton) -> CGRect? {
        pill?.recording == true && look.handsFree ? look.circle(button) : nil
    }

    func press(_ button: HyperButton) -> Bool { pill?.pressButton(button) ?? false }

    func refreshAids() {
        let shows = buttonFrame(.cancel) != nil
        guard shows == handsFreeElements.isEmpty else { return }
        handsFreeElements = handsFreeAids(shows)
        NSAccessibility.post(element: self, notification: .layoutChanged)
    }
}
