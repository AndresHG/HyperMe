// The red sign of a meeting (spec 1293, R-7, R-8): the time and what cannot be heard, always on the
// screen while anything is recorded, and under them a question or the buttons. It decides nothing:
// Rust says what it reads (core's meeting_sign.rs) and where it goes, and hears which button was
// clicked. A panel of its own and not Hyper's label, which hides during a drag, a dictation and an
// open sheet and takes no click; and not a web page, since one that died leaves an empty window that
// macOS counts as visible.
import AppKit

/// What the sign shows; the JSON that Rust sends.
struct SignModel: Codable, Equatable {
    var red: Bool
    /// Above other apps' full-screen windows.
    var above: Bool
    var line: String
    var text: String
    var acts: [String]
    /// A new one for each new set of buttons. A click carries it back.
    var serial: UInt32
    /// The text is in a box of one size, so that new words never move a button.
    var boxed = false
    /// What people say now, in the box when there is no text.
    var live = ""
}

/// Above every window of an app, in full screen and in a slide show too, and above the menu bar, but
/// one under its menus, which must open over the sign.
let signAboveLevel = NSWindow.Level(rawValue: NSWindow.Level.popUpMenu.rawValue - 1)
/// One above Hyper and its label, which may come up beside it, and under the menu bar.
let signLevel = NSWindow.Level(rawValue: bubbleLevel.rawValue + 1)

/// Never key or main, so a click never takes the keyboard from the app in front (R-8).
final class SignPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

/// The part that is there all the time. A click on it, or anywhere that is not a button, is `line`.
final class SignView: NSView {
    var onPress: (() -> Void)?
    /// The time and the text would take the click otherwise: only the buttons have their own.
    override func hitTest(_ point: NSPoint) -> NSView? {
        let hit = super.hitTest(point)
        return hit == nil || hit is NSButton ? hit : self
    }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with event: NSEvent) {}
    override func mouseUp(with event: NSEvent) {
        if bounds.contains(convert(event.locationInWindow, from: nil)) { onPress?() }
    }
    override func accessibilityPerformPress() -> Bool {
        onPress?()
        return true
    }
}

@MainActor
final class SignController {
    /// The button reported for a click on the sign itself.
    static let line: UInt8 = 255
    /// The widest a text goes before it wraps.
    private static let textWidth: CGFloat = 300
    /// The lines of the box: two of live text that wrap, or the longest explanation.
    private static let boxLines = 4

    let panel: SignPanel
    let view = SignView()
    private(set) var model: SignModel?
    private(set) var buttons: [NSButton] = []
    private let emit: (UInt8, UInt32) -> Void
    private let dot = NSView()
    private let line = NSTextField(labelWithString: "")
    private let text = NSTextField(wrappingLabelWithString: "")
    /// The size of the box, on only while there is one.
    private var box: [NSLayoutConstraint] = []
    private let row = NSStackView()
    private let stack = NSStackView()

    init(emit: @escaping (UInt8, UInt32) -> Void) {
        self.emit = emit
        panel = SignPanel(
            contentRect: NSRect(x: 0, y: 0, width: 10, height: 10),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        // Nobody sees it: what reads the windows (VoiceOver, the rig) finds it by it.
        panel.title = "Meeting sign"
        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.hidesOnDeactivate = false
        // ⌘H with Home open hides the app, and not this.
        panel.canHide = false
        panel.level = signLevel
        panel.collectionBehavior = [
            .canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle,
        ]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.isMovable = false
        panel.animationBehavior = .none
        panel.appearance = NSAppearance(named: .darkAqua)

        view.wantsLayer = true
        view.layer?.backgroundColor = Tokens.Color.pillBg.cgColor
        view.layer?.cornerRadius = 14
        view.layer?.borderWidth = 1.5
        view.setAccessibilityElement(true)
        view.setAccessibilityRole(.button)
        view.onPress = { [weak self] in self?.pressed(Self.line) }

        dot.wantsLayer = true
        dot.layer?.cornerRadius = 4
        dot.widthAnchor.constraint(equalToConstant: 8).isActive = true
        dot.heightAnchor.constraint(equalToConstant: 8).isActive = true
        // The digits keep their width, so the sign does not move each second.
        line.font = .monospacedDigitSystemFont(ofSize: Tokens.Text.callout, weight: .semibold)
        line.textColor = Tokens.Color.pillLabel
        text.font = .systemFont(ofSize: Tokens.Text.callout)
        text.textColor = Tokens.Color.pillLabel
        text.isSelectable = false
        text.preferredMaxLayoutWidth = Self.textWidth
        let font = text.font ?? .systemFont(ofSize: Tokens.Text.callout)
        let height = NSLayoutManager().defaultLineHeight(for: font) * CGFloat(Self.boxLines)
        box = [
            text.widthAnchor.constraint(equalToConstant: Self.textWidth),
            text.heightAnchor.constraint(equalToConstant: ceil(height) + 2),
        ]

        let head = NSStackView(views: [dot, line])
        head.spacing = Tokens.Space.n2
        row.spacing = Tokens.Space.n2
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = Tokens.Space.n2
        stack.edgeInsets = NSEdgeInsets(top: 6, left: 12, bottom: 6, right: 12)
        for part in [head, text, row] { stack.addArrangedSubview(part) }
        stack.frame = view.bounds
        stack.autoresizingMask = [.width, .height]
        view.addSubview(stack)
        panel.contentView = view
    }

    /// Draws `model` and answers with the size it needs. The buttons are made again only when they
    /// change, so the time that passes never takes one from under a click.
    func draw(_ model: SignModel) -> NSSize {
        let color = model.red ? Tokens.Color.recording : Tokens.Color.pillBorderStrong
        dot.layer?.backgroundColor = color.cgColor
        view.layer?.borderColor = color.cgColor
        line.stringValue = model.line
        show(model)
        text.isHidden = text.stringValue.isEmpty && !model.boxed
        text.maximumNumberOfLines = model.boxed ? Self.boxLines : 0
        for size in box { size.isActive = model.boxed }
        panel.level = model.above ? signAboveLevel : signLevel
        view.setAccessibilityLabel(
            [model.red ? "Recording" : "", model.line, model.text]
                .filter { !$0.isEmpty }.joined(separator: ". "))
        if model.acts != self.model?.acts || model.serial != self.model?.serial {
            buttons.forEach { $0.removeFromSuperview() }
            buttons = model.acts.enumerated().map { index, label in
                let button = QuickPanelButton(
                    title: label, target: self, action: #selector(clicked(_:)))
                button.bezelStyle = .rounded
                button.controlSize = .small
                button.font = .systemFont(ofSize: Tokens.Text.subheadline)
                button.tag = index
                row.addArrangedSubview(button)
                return button
            }
        }
        row.isHidden = buttons.isEmpty
        self.model = model
        stack.layoutSubtreeIfNeeded()
        let size = stack.fittingSize
        return NSSize(width: ceil(size.width), height: ceil(size.height))
    }

    /// Changes only the live words. The box keeps its size, so nothing is laid out or moved.
    func say(_ words: String) {
        guard var model, model.boxed, model.text.isEmpty else { return }
        model.live = words
        self.model = model
        show(model)
    }

    private func show(_ model: SignModel) {
        text.stringValue = model.text.isEmpty ? model.live : model.text
        // Not in the label, which VoiceOver would say again with each word.
        view.setAccessibilityValue(model.text.isEmpty && !model.live.isEmpty ? model.live : nil)
    }

    /// Puts it there and orders it in, without being made key or activating the app. Each time,
    /// so that whatever put it away or over it lasts a second at most.
    func place(_ frame: NSRect) {
        panel.setFrame(frame, display: true)
        panel.orderFrontRegardless()
    }

    func hide() {
        panel.orderOut(nil)
        // What people said goes with it.
        model = nil
        text.stringValue = ""
        view.setAccessibilityValue(nil)
    }

    /// Whether some of it can be seen now: macOS's own answer, which is no when it is not on a
    /// screen, when something covers all of it and when the screen sleeps.
    var shows: Bool {
        panel.isVisible && panel.screen != nil && panel.occlusionState.contains(.visible)
    }

    @objc private func clicked(_ button: NSButton) {
        pressed(UInt8(clamping: button.tag))
    }

    private func pressed(_ button: UInt8) {
        guard let model else { return }
        emit(button, model.serial)
    }
}

// MARK: The C interface: on the main thread, as `hm_bubble_*`.

/// The button's place in `acts`, or `SignController.line`; and the model's serial.
public typealias HmSignCallback = @convention(c) (UInt8, UInt32) -> Void

@MainActor var sharedSign: SignController?

/// Makes the hidden sign. Only once: a second call, or a null callback, makes nothing.
@_cdecl("hm_sign_create")
public func hmSignCreate(_ callback: HmSignCallback?) -> Bool {
    MainActor.assumeIsolated {
        guard sharedSign == nil, let callback else { return false }
        sharedSign = SignController(emit: { callback($0, $1) })
        return true
    }
}

/// Draws the model, UTF-8 JSON, and writes the size it needs. False for one it cannot read.
@_cdecl("hm_sign_draw")
public func hmSignDraw(
    _ bytes: UnsafePointer<UInt8>?, _ length: Int, _ width: UnsafeMutablePointer<Double>?,
    _ height: UnsafeMutablePointer<Double>?
) -> Bool {
    guard let bytes, let width, let height else { return false }
    let json = Data(bytes: bytes, count: max(length, 0))
    let size: NSSize? = MainActor.assumeIsolated {
        guard let model = try? JSONDecoder().decode(SignModel.self, from: json) else { return nil }
        return sharedSign?.draw(model)
    }
    guard let size else { return false }
    width.pointee = size.width
    height.pointee = size.height
    return true
}

/// Shows it at this frame, in AppKit screen points (bottom-left).
@_cdecl("hm_sign_place")
public func hmSignPlace(_ x: Double, _ y: Double, _ width: Double, _ height: Double) {
    MainActor.assumeIsolated {
        sharedSign?.place(NSRect(x: x, y: y, width: width, height: height))
    }
}

/// Changes only the live words, UTF-8.
@_cdecl("hm_sign_words")
public func hmSignWords(_ bytes: UnsafePointer<UInt8>?, _ length: Int) {
    guard let bytes else { return }
    let words = String(
        decoding: UnsafeBufferPointer(start: bytes, count: max(length, 0)), as: UTF8.self)
    MainActor.assumeIsolated { sharedSign?.say(words) }
}

@_cdecl("hm_sign_hide")
public func hmSignHide() {
    MainActor.assumeIsolated { sharedSign?.hide() }
}

@_cdecl("hm_sign_shows")
public func hmSignShows() -> Bool {
    MainActor.assumeIsolated { sharedSign?.shows ?? false }
}
