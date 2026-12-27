// The native quick panel's window and its drawing (spec 1049, R-1, R-3, 7.3; slice 2: the tabs,
// To do's count, the empty line and the ask box; slice 3: To do's rows, QuickPanelRows.swift). It
// draws the model Rust sends and reports what the pointer does; it decides nothing (R-2).
//
// The spec places the panel in a new target `QuickPanel`; it lives in the `HyperMeBubble` target
// instead, in files prefixed `QuickPanel`, so it reaches `BubbleController` (Hyper's panel, its
// drag) without making that public API. Both are linked into the same static library either way.
import AppKit

/// The panel: non-activating, never main, key only while Rust's `focus_box(true)` holds, on every
/// space and over full-screen apps, dark in both appearances, at Hyper's level (R-1).
final class QuickPanel: NSPanel {
    /// Rust's `focus_box`: the only time the panel may take the keyboard (5.4).
    var allowsKey = false
    /// The panel stopped being key (Rust's release or another way, ⌘Tab).
    var onResignKey: (() -> Void)?
    let panelView: QuickPanelView

    override var canBecomeKey: Bool { allowsKey }
    override var canBecomeMain: Bool { false }

    init(frame: NSRect) {
        panelView = QuickPanelView(frame: NSRect(origin: .zero, size: frame.size))
        super.init(
            contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered,
            defer: true)
        title = "Quick panel"
        isFloatingPanel = true
        becomesKeyOnlyIfNeeded = true
        hidesOnDeactivate = false
        level = bubbleLevel
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        appearance = NSAppearance(named: .darkAqua)
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        // A child of Hyper's panel: the window server moves it; it never moves on its own.
        isMovable = false
        // Section 5's motion is the controller's own (the open, the hop, the reset's
        // spring, the close); AppKit's none.
        animationBehavior = .none
        contentView = panelView
    }

    override func resignKey() {
        super.resignKey()
        onResignKey?()
    }

    /// ⌘1 to ⌘4 by key code, as Rust's key holder reads them (layout-independent).
    private static let tabKeys: [UInt16: Int?] = [18: 0, 19: 1, 20: 2, 21: nil]

    /// #1212, AC-9: with the cursor in the box Rust lets the sheet's keys go and the panel is
    /// key, so ⌘1 to ⌘3 come here: each is a tab press, reported as one (R-2), a held key's
    /// repeats taken and not reported; ⌘4 is taken and does nothing until a fourth tab exists
    /// (5.7). Without the keyboard the holder has them.
    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let mods = event.modifierFlags.intersection([.command, .shift, .option, .control])
        guard allowsKey, event.type == .keyDown, mods == .command,
              let tab = Self.tabKeys[event.keyCode] else {
            return super.performKeyEquivalent(with: event)
        }
        if let n = tab, !event.isARepeat { panelView.onTab?(n) }
        return true
    }
}

/// A tab: its name, the shown one selected (accessibility selected and value 1). Its segment in
/// the track draws the selection; the button itself has no fill.
final class QuickPanelTab: NSButton {
    var shown = false {
        didSet {
            state = shown ? .on : .off
            contentTintColor = shown ? Tokens.Color.label : Tokens.Color.labelSecondary
        }
    }

    override func isAccessibilitySelected() -> Bool { shown }
}

/// The ask box's cell: the text and the placeholder centred in the box's height, inset from its
/// leading edge (#1128) and ending before the microphone.
final class QuickPanelAskCell: NSTextFieldCell {
    /// The microphone, its place from the box's end, and a gap, as the web box's.
    static let trailing = Tokens.Space.n1 + Tokens.Size.controlHeightSmall + Tokens.Space.n2

    /// AppKit draws the text 2 pt further in, so its edge is `n2` from the box's, as every other
    /// line's of the panel.
    static let leading = Tokens.Space.n2 - 2

    /// Room before the microphone for the calendar, while it shows.
    var calendarRoom: CGFloat = 0

    override func drawingRect(forBounds rect: NSRect) -> NSRect {
        var r = super.drawingRect(forBounds: rect)
        guard rect != placed else { return r }
        r.origin.x += Self.leading
        r.size.width = max(r.width - Self.leading - Self.trailing - calendarRoom, 0)
        // The same room above and below at every height: `fitAsk` makes the box as tall as its
        // lines. The cell's own size would be that of the text before it was typed on.
        let room = (Tokens.Size.controlHeightLarge - Self.lineHeight) / 2
        return r.insetBy(dx: 0, dy: min(room, r.height / 2))
    }

    static let lineHeight = ceil(NSLayoutManager().defaultLineHeight(for: .systemFont(ofSize: Tokens.Text.body)))

    /// The rectangle the editor is being placed in, which already has the insets: a macOS that
    /// asks for its `drawingRect` on the way must not take them twice. Not a flag: a click stays
    /// in `super.edit` until the mouse is up, and the box may be laid out meanwhile.
    private var placed: NSRect?

    /// AppKit hands the editor the whole box: the text would move as the cursor comes, and a long
    /// line run under the microphone.
    override func edit(withFrame rect: NSRect, in view: NSView, editor: NSText, delegate: Any?, event: NSEvent?) {
        let text = drawingRect(forBounds: rect)
        let outer = placed
        placed = text
        defer { placed = outer }
        super.edit(withFrame: text, in: view, editor: editor, delegate: delegate, event: event)
    }

    override func select(
        withFrame rect: NSRect, in view: NSView, editor: NSText, delegate: Any?, start: Int, length: Int
    ) {
        let text = drawingRect(forBounds: rect)
        let outer = placed
        placed = text
        defer { placed = outer }
        super.select(
            withFrame: text, in: view, editor: editor, delegate: delegate, start: start, length: length)
    }
}

/// The ask box's microphone (spec 391 R-16, #1329): a click starts a dictation into the box, a
/// second one ends it; Rust decides (`ask` / `dictate`). In the recording colour while the box
/// listens. It never takes the cursor from the box, nor is it in the Tab order: the hotkey is
/// the keyboard's way.
final class QuickPanelMicrophone: QuickPanelButton {
    /// Its `state` says so to accessibility, as a tab's says whether it is shown.
    var listening = false { didSet { state = listening ? .on : .off } }
    var hovered = false { didSet { paint() } }
    override var isHighlighted: Bool { didSet { paint() } }

    init() {
        super.init(frame: .zero)
        title = ""
        isBordered = false
        // A toggle: AppKit gives other processes its `state` as the accessibility value only for
        // a button that shows its state. One image per state, in its colour: AppKit tints an off
        // toggle in a colour of its own. A press only changes the fill (`paint`).
        setButtonType(.toggle)
        (cell as? NSButtonCell)?.highlightsBy = .pushInCellMask
        imagePosition = .imageOnly
        image = Self.glyph(Tokens.Color.labelSecondary)
        alternateImage = Self.glyph(Tokens.Color.recording)
        refusesFirstResponder = true
        wantsLayer = true
        layer?.cornerRadius = Tokens.Radius.small
        setAccessibilityIdentifier("ask-microphone")
        setAccessibilityLabel("Dictate")
        // `.activeAlways`: hover is reported while another app is active (7.3).
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self, userInfo: nil))
        translatesAutoresizingMaskIntoConstraints = false
        widthAnchor.constraint(equalToConstant: Tokens.Size.controlHeightSmall).isActive = true
        heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeightSmall).isActive = true
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func mouseEntered(with event: NSEvent) { hovered = true }
    override func mouseExited(with event: NSEvent) { hovered = false }

    private func paint() {
        let fill = isHighlighted ? Tokens.Color.pressed : hovered ? Tokens.Color.hover : .clear
        layer?.backgroundColor = fill.cgColor
    }

    /// The web box's glyph (`QuickSheet.svelte`), in its own 16 by 16 coordinates, y down.
    private static func glyph(_ color: NSColor) -> NSImage {
        NSImage(size: NSSize(width: 16, height: 16), flipped: true) { _ in
            color.setStroke()
            let path = NSBezierPath(
                roundedRect: NSRect(x: 5.5, y: 1.5, width: 5, height: 8.5), xRadius: 2.5, yRadius: 2.5)
            path.move(to: NSPoint(x: 3, y: 7.5))
            path.appendArc(
                withCenter: NSPoint(x: 8, y: 7.5), radius: 5, startAngle: 180, endAngle: 0, clockwise: true)
            path.move(to: NSPoint(x: 8, y: 12.5))
            path.line(to: NSPoint(x: 8, y: 14.5))
            path.lineWidth = 1.5
            path.lineCapStyle = .round
            path.stroke()
            return true
        }
    }
}

/// The ask box. A click is a request to Rust (`ask_focus`); the box takes the cursor only once
/// Rust answers with `focus_box(true)` (5.4). Its own delegate, for Esc, ↵ and every edit. It
/// wraps, and grows to three lines, then scrolls (5.5, Q-7).
final class QuickPanelAskField: NSTextField, NSTextFieldDelegate {
    var mayTakeCursor: () -> Bool = { false }
    var onRequest: (() -> Void)?
    /// Esc in the box with the cursor (R-24): `ask_escape`; Rust cancels a dictation or gives the
    /// keyboard back, and a second Esc, with the box let go, is the panel keys' (5.4).
    var onEscape: (() -> Void)?
    /// ↵ in the box: its text, whether the key is held down (a repeat), and the `rev` it was pressed
    /// on. Rust owns the ↵ phases (7.6); Swift sends every ↵.
    var onSubmit: ((String, Bool, Int) -> Void)?
    /// Every edit and caret move: the text, the caret (a UTF-16 offset), the `rev` it was made on
    /// and its number (`ask_edited`).
    var onEdited: ((String, Int, Int, Int) -> Void)?
    /// The text changed: the box may grow or shrink.
    var onTextChange: (() -> Void)?
    /// The box took the cursor, or let it go.
    var onCursor: ((Bool) -> Void)?
    /// The key event being handled; tests replace it.
    var currentEvent: () -> NSEvent? = { NSApp.currentEvent }
    /// What was last reported, so a caret move that changed nothing is not sent twice.
    private var reported: (text: String, caret: Int)?
    /// The number of the last edit sent; they count up, past Rust's `seen` in a new window too.
    private(set) var sent = 0
    /// The texts and carets sent since Rust's text was last taken, by number: what Rust changed
    /// may have been made on any of them (`ask.seen`). Rust is a few behind, more only while
    /// Hyper is dragged, which holds its models back; the last thousand are kept.
    private var texts: [(n: Int, text: String, caret: Int)] = []
    /// Rust's text and `rev` as last taken into the box; none before
    /// an opening's first model. The same `rev` again brings nothing new: Rust's text is what the
    /// box sent, or was before Rust read what was typed since (#1163). A new one is a change Rust
    /// made on its own, and what Rust had not read by then goes on it (#1176).
    private var taken: (text: String, rev: Int)?
    /// Rust's change, held while an accent or an input method's text is unfinished in the box:
    /// putting text in then would make it real text, and the finished letter come after it.
    private var held: PanelAsk?
    /// Set while Rust's text is put in the box, so that is not reported back.
    private var applying = false

    /// Esc reaches the field editor's delegate as `cancelOperation:`, ↵ as `insertNewline:`;
    /// ⇧↵ (and ⌃↵, `insertLineBreak:`) makes a new line and is never sent. Only while the box may
    /// have the cursor; any other command is the field editor's own.
    func control(_ control: NSControl, textView: NSTextView, doCommandBy commandSelector: Selector) -> Bool {
        guard mayTakeCursor() else { return false }
        switch commandSelector {
        case #selector(NSResponder.cancelOperation(_:)):
            onEscape?()
            return true
        case #selector(NSResponder.insertNewline(_:)) where currentEvent()?.modifierFlags.contains(.shift) == true,
             #selector(NSResponder.insertLineBreak(_:)):
            textView.insertNewlineIgnoringFieldEditor(nil)
            return true
        case #selector(NSResponder.insertNewline(_:)):
            let event = currentEvent()
            onSubmit?(textView.string, event?.type == .keyDown && event?.isARepeat == true, taken?.rev ?? 0)
            takeHeld()
            return true
        case #selector(NSResponder.insertTab(_:)), #selector(NSResponder.insertBacktab(_:)):
            // #1212, AC-9: Tab does nothing in the box. Left to AppKit it ends editing and moves
            // to the next key view: the box loses the cursor, or takes it back with all selected.
            return true
        default:
            return false
        }
    }

    func controlTextDidChange(_ obj: Notification) {
        onTextChange?()
        report()
        takeHeld()
    }

    /// The cursor left the box: nothing in it is unfinished any more.
    override func textDidEndEditing(_ notification: Notification) {
        super.textDidEndEditing(notification)
        onCursor?(false)
        takeHeld()
    }

    private func takeHeld() {
        if let held { apply(held) }
    }

    /// The field editor's caret moved.
    @objc func textViewDidChangeSelection(_ notification: Notification) { report() }

    /// Sends the text and the caret (the end of the selection, in UTF-16) when either changed.
    func report() {
        guard !applying, let editor = currentEditor() else { return }
        let range = editor.selectedRange
        let now = (text: editor.string, caret: range.location + range.length)
        guard reported.map({ $0.text != now.text || $0.caret != now.caret }) ?? true else { return }
        reported = now
        send(now.text, now.caret)
    }

    private func send(_ text: String, _ caret: Int) {
        sent += 1
        texts.append((sent, text, caret))
        if texts.count > 1000 { texts.removeFirst() }
        onEdited?(text, caret, taken?.rev ?? 0, sent)
    }

    /// A close or an opening: the next model is drawn as it is.
    func forget() {
        taken = nil
        held = nil
        texts = []
    }

    /// Rust's text and caret (5.5): drawn when Rust changed the text on its own (a new `rev`), with
    /// what was typed since the edit Rust had last read (`seen`) put on it and sent back, so
    /// neither side's words are lost and a sent question does not come back. With the cursor in
    /// the box the caret moves there; the cursor stays.
    func apply(_ ask: PanelAsk) {
        if let taken {
            // Made before the text the box has.
            if ask.rev < taken.rev { return }
            if ask.rev == taken.rev, !texts.isEmpty {
                texts.removeAll { $0.n < ask.seen }
                return
            }
        }
        let editor = currentEditor()
        if taken != nil, (editor as? NSTextView)?.hasMarkedText() == true {
            held = ask
            return
        }
        held = nil
        var now = (text: ask.text, caret: ask.caret)
        if let taken {
            let unread = texts.drop { $0.n <= ask.seen }
            let base = texts.last { $0.n <= ask.seen }?.text ?? taken.text
            if unread.contains(where: { $0.text != base }) {
                var carry = AskCarry(base: base, rust: ask.text, caret: ask.caret)
                unread.forEach { carry.edit($0.text, caret: $0.caret) }
                now = carry.result
            }
        }
        sent = max(sent, ask.seen)
        taken = (ask.text, ask.rev)
        texts = []
        let caret = min(max(now.caret, 0), (now.text as NSString).length)
        if let editor {
            if editor.string != now.text {
                applying = true
                // A drag under way would select words Rust has just put in, and a letter replace them.
                dragAnchor = nil
                editor.string = now.text
                editor.selectedRange = NSRange(location: caret, length: 0)
                applying = false
                onTextChange?()
            }
            let range = editor.selectedRange
            reported = (now.text, range.location + range.length)
        } else {
            reported = nil
            if stringValue != now.text { stringValue = now.text }
        }
        let shown = reported?.caret ?? caret
        if now.text != ask.text || shown != ask.caret { send(now.text, shown) }
    }

    /// Takes the cursor in `window` at Rust's caret. Nothing is reported on the way: AppKit
    /// selects the whole text first, and reporting that would move Rust's caret to the end
    /// (review of PR 1160).
    func takeCursor(in window: NSWindow, caret: Int?) {
        applying = true
        defer { applying = false }
        window.makeFirstResponder(self)
        guard let editor = currentEditor() else { return }
        if let caret {
            editor.selectedRange = NSRange(location: min(max(caret, 0), (editor.string as NSString).length), length: 0)
        }
        reported = (editor.string, editor.selectedRange.location + editor.selectedRange.length)
    }

    /// The drawn box is what the ring and the microphone are laid out on: AppKit's 2 pt at each
    /// side of a label would leave it wider than its anchors.
    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsets() }

    /// The text, while typed or not.
    var shownText: String { currentEditor()?.string ?? stringValue }

    /// Not even AppKit's first key view when the panel is ordered in takes the cursor before Rust.
    override var acceptsFirstResponder: Bool { mayTakeCursor() && super.acceptsFirstResponder }

    override func becomeFirstResponder() -> Bool {
        let took = super.becomeFirstResponder()
        if took { onCursor?(true) }
        return took
    }

    override func mouseDown(with event: NSEvent) {
        dragAnchor = nil
        guard mayTakeCursor() else {
            onRequest?()
            return
        }
        guard let editor = currentEditor() as? NSTextView else { return super.mouseDown(with: event) }
        // Beside the text (the editor takes a click on it), with the cursor in the box: AppKit would
        // select the whole text, and the next letter replace it. The caret goes to the nearest letter.
        guard !editor.hasMarkedText() else { return }
        let at = index(of: event, in: editor)
        dragAnchor = at
        editor.setSelectedRange(NSRange(location: at, length: 0))
    }

    override func mouseDragged(with event: NSEvent) {
        guard let from = dragAnchor, let editor = currentEditor() as? NSTextView, !editor.hasMarkedText() else {
            return super.mouseDragged(with: event)
        }
        // Text may have been deleted since the press.
        let end = (editor.string as NSString).length
        let a = min(from, end)
        let b = min(index(of: event, in: editor), end)
        editor.setSelectedRange(NSRange(location: min(a, b), length: abs(a - b)))
    }

    override func mouseUp(with event: NSEvent) {
        dragAnchor = nil
        super.mouseUp(with: event)
    }

    /// Where a click in the box beside its text was pressed, while the button is down: a drag
    /// selects from there.
    private var dragAnchor: Int?

    /// The place in the text nearest to the pointer, on the lines that show.
    private func index(of event: NSEvent, in editor: NSTextView) -> Int {
        let shown = editor.visibleRect
        let point = editor.convert(event.locationInWindow, from: nil)
        return editor.characterIndexForInsertion(at: NSPoint(
            x: min(max(point.x, shown.minX), shown.maxX - 1), y: min(max(point.y, shown.minY), shown.maxY - 1)))
    }
}

/// The panel's content (frames A and C): the header (today's date, "Open in HyperMe ⌘↑"), the
/// tabs in a segmented track, a separator, the list, the note line with Retry, a separator, and
/// the ask box. Colours, sizes, spacing and radii from `Tokens` (R-3).
final class QuickPanelView: NSView {
    private(set) var tabButtons: [QuickPanelTab] = []
    /// A count inside each tab's segment whose model has one (`count:<tab>`); To do's in v1.
    private(set) var countLabels: [NSTextField] = []
    /// Each tab's segment in the track.
    private(set) var segments: [NSView] = []
    /// The fill behind the shown tab's segment; it moves there on a switch (5.7).
    let tabFill = NSView()
    private var fillEdges: [NSLayoutConstraint] = []
    /// What a tab shows, between the tabs and the ask box: the empty line, the rows or Chat's
    /// thread, the red line and the quiet line. It cross-fades on a switch (5.7).
    let content = NSStackView()
    /// The key of the segment's motion on `tabFill`.
    static let segmentKey = "quickPanel.segment"
    /// The motions of a switch of tab under way: cancels each one's timer.
    private var tabEnds: [() -> Void] = []
    /// Today's date, as Rust wrote it.
    let dateLabel = NSTextField(labelWithString: "")
    /// "Open in HyperMe ⌘↑": what ⌘↑ does (`home` / `open`).
    let openButton = quickPanelButton("Open in HyperMe ⌘↑", style: .quiet)
    let emptyLabel = NSTextField(labelWithString: "")
    /// The rows, between the tabs and the ask box (slice 3).
    let rowList = QuickPanelRowList()
    /// Shown once the panel keys let go while there are rows (5.4), directly under the last row.
    var clickToChoose: NSTextField { rowList.clickToChoose }
    /// The model's red error line, one line cut with "…", its whole text in the tooltip (7.6),
    /// with Retry at its end when the read failed.
    let noteLabel = NSTextField(labelWithString: "")
    let retryButton = quickPanelButton("Retry", style: .primary)
    let noteLine = NSStackView()
    /// The model's quiet line, in the secondary label colour, at most two lines (5.6).
    let infoLabel = NSTextField(wrappingLabelWithString: "")
    let askField: QuickPanelAskField = {
        let field = QuickPanelAskField()
        field.cell = QuickPanelAskCell(textCell: "")
        field.isEditable = true
        field.isSelectable = true
        // It wraps and grows to three lines, then scrolls (5.5).
        field.usesSingleLineMode = false
        field.cell?.isScrollable = false
        field.cell?.wraps = true
        field.lineBreakMode = .byWordWrapping
        field.delegate = field
        return field
    }()
    /// At the box's end, on its last line.
    let askMicrophone = QuickPanelMicrophone()
    /// Before the microphone while the box asks for a day and time (specs/1291-alerts, R-21): a
    /// click shows a small calendar, and a day of it goes to Rust.
    let askCalendar = quickPanelButton("", style: .quiet)
    let calendar = NSDatePicker()
    /// The row the box asks about.
    private var pick: String?
    /// The row the calendar was opened for: the click that picks a day may end the field first.
    private var calendarRow: String?
    /// The focus ring around the box, while it has the cursor (DESIGN.md, "Focus").
    let askRing = NSView()
    /// The box's height: one line in `controlHeightLarge`, up to three.
    private var askHeight: NSLayoutConstraint!
    /// The quiet line under the box (5.5): "Listening…", "Writing…", or a dictation's quiet
    /// message ("Nothing heard", "Copied", an edit's), in the secondary label colour, as the web
    /// sheet's status; at most two lines, then "…", its whole text in the tooltip.
    let askLine = NSTextField(wrappingLabelWithString: "")
    /// The room under the box: one line's, whether or not it shows, so the box and its microphone
    /// stay where they are as "Listening…" comes and goes, and a second click in the same place
    /// ends the dictation (#1329). A second line of a long message moves the box up.
    private lazy var askFooter: CGFloat = {
        let line = NSTextField(labelWithString: "Listening…")
        line.font = askLine.font
        return Tokens.Space.n1 + line.intrinsicContentSize.height + Tokens.Space.n1
    }()
    private let column = NSStackView()
    /// Chat's thread (slice 5), in the list's place on tab 1.
    let chatView = QuickPanelChatView()
    /// The grip, in the corner farthest from Hyper (slice 6, 5.3), over the rest.
    let grip = QuickPanelGrip()
    /// The tab last drawn: an ask failure's Retry is the ask's on Chat.
    private var shownTab = -1
    private let tabBar = NSStackView()
    private var drawnTabs: [PanelTab] = []

    var onTab: ((Int) -> Void)?
    var onPointer: ((Bool) -> Void)?
    /// The header's "Open in HyperMe" and the note's Retry, as the list's intents.
    var onIntent: ((String, String) -> Void)?

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        // Flat, and every colour here the web sheet's own token (`.sheet-frame`, `QuickSheet.svelte`),
        // so a Draft takes the panel's place in the same colours (7.3).
        layer?.backgroundColor = Tokens.Color.contentBg.cgColor
        layer?.cornerRadius = Tokens.Radius.sheet
        layer?.borderWidth = Tokens.Size.borderWidth
        layer?.borderColor = Tokens.Color.separator.cgColor
        layer?.masksToBounds = true

        dateLabel.font = .systemFont(ofSize: Tokens.Text.title3, weight: .bold)
        dateLabel.textColor = Tokens.Color.label
        dateLabel.lineBreakMode = .byTruncatingTail
        dateLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        dateLabel.setAccessibilityIdentifier("date")
        openButton.contentTintColor = Tokens.Color.accentText
        openButton.target = self
        openButton.action = #selector(openPressed)
        openButton.setAccessibilityIdentifier("open-home")
        let header = NSStackView(views: [dateLabel, NSView(), openButton])
        header.orientation = .horizontal
        header.alignment = .centerY
        header.spacing = Tokens.Space.n2

        // The segmented track: the tabs side by side on a raised fill, the shown one's segment
        // filled (#1127).
        tabBar.orientation = .horizontal
        tabBar.spacing = 0
        tabBar.alignment = .centerY
        tabBar.wantsLayer = true
        tabBar.layer?.backgroundColor = Tokens.Color.fill.cgColor
        tabBar.layer?.cornerRadius = Tokens.Radius.control
        let inset = Tokens.Size.segmentInset
        tabBar.edgeInsets = NSEdgeInsets(top: inset, left: inset, bottom: inset, right: inset)
        tabFill.wantsLayer = true
        tabFill.layer?.backgroundColor = Tokens.Color.controlBg.cgColor
        tabFill.layer?.cornerRadius = Tokens.Radius.small
        tabFill.translatesAutoresizingMaskIntoConstraints = false
        // Before any segment, so it is behind them.
        tabBar.addSubview(tabFill)
        let tabRow = NSStackView(views: [tabBar, NSView()])
        tabRow.orientation = .horizontal

        emptyLabel.font = .systemFont(ofSize: Tokens.Text.body)
        emptyLabel.textColor = Tokens.Color.labelSecondary
        // At the top of the middle, on the rows' leading edge, never centred (theme rule).
        emptyLabel.alignment = .left

        askField.font = .systemFont(ofSize: Tokens.Text.body)
        askField.textColor = Tokens.Color.label
        // The fill is the layer's: the cell's own would fill only its centred text rect.
        askField.drawsBackground = false
        askField.isBordered = false
        askField.isBezeled = false
        askField.focusRingType = .none
        askField.wantsLayer = true
        askField.layer?.backgroundColor = Tokens.Color.fill.cgColor
        askField.layer?.cornerRadius = Tokens.Radius.control
        askField.layer?.borderColor = Tokens.Color.accent.cgColor
        askField.onCursor = { [weak self] on in
            self?.askRing.isHidden = !on
            self?.askField.layer?.borderWidth = on ? Tokens.Size.borderWidth : 0
        }
        askRing.wantsLayer = true
        askRing.layer?.borderColor = Tokens.Color.focusRing.cgColor
        askRing.layer?.borderWidth = Tokens.Size.focusRingWidth
        askRing.layer?.cornerRadius = Tokens.Radius.control + Tokens.Size.focusRingWidth
        askRing.isHidden = true
        askRing.translatesAutoresizingMaskIntoConstraints = false
        askMicrophone.target = self
        askMicrophone.action = #selector(microphonePressed)
        askCalendar.image = quickPanelIcon("calendar")
        askCalendar.imagePosition = .imageOnly
        askCalendar.refusesFirstResponder = true
        askCalendar.target = self
        askCalendar.action = #selector(calendarPressed)
        askCalendar.setAccessibilityIdentifier("ask-calendar")
        askCalendar.setAccessibilityLabel("Pick a day")
        askCalendar.translatesAutoresizingMaskIntoConstraints = false
        askCalendar.isHidden = true
        calendar.datePickerStyle = .clockAndCalendar
        calendar.datePickerElements = .yearMonthDay
        calendar.target = self
        calendar.action = #selector(dayPicked)

        rowList.setContentHuggingPriority(.defaultLow, for: .vertical)
        rowList.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        chatView.setContentHuggingPriority(.defaultLow, for: .vertical)
        chatView.setContentCompressionResistancePriority(.defaultLow, for: .vertical)
        chatView.isHidden = true
        askField.onTextChange = { [weak self] in self?.fitAsk() }
        askLine.font = .systemFont(ofSize: Tokens.Text.subheadline)
        askLine.textColor = Tokens.Color.labelSecondary
        askLine.maximumNumberOfLines = 2
        askLine.cell?.truncatesLastVisibleLine = true
        askLine.lineBreakMode = .byWordWrapping
        askLine.isSelectable = false
        askLine.setAccessibilityIdentifier("ask-line")
        askField.setAccessibilityIdentifier("ask")
        askLine.isHidden = true

        noteLabel.font = .systemFont(ofSize: Tokens.Text.callout)
        noteLabel.textColor = Tokens.Color.redText
        // One line, so the rows keep their room (design pass, round 2).
        noteLabel.maximumNumberOfLines = 1
        noteLabel.lineBreakMode = .byTruncatingTail
        noteLabel.isSelectable = false
        noteLabel.setAccessibilityIdentifier("note")
        noteLabel.setContentHuggingPriority(.init(1), for: .horizontal)
        noteLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        retryButton.target = self
        retryButton.action = #selector(retryPressed)
        retryButton.setAccessibilityIdentifier("retry")
        noteLine.orientation = .horizontal
        noteLine.alignment = .centerY
        noteLine.spacing = Tokens.Space.n2
        noteLine.addArrangedSubview(noteLabel)
        noteLine.addArrangedSubview(retryButton)
        noteLine.isHidden = true
        infoLabel.font = .systemFont(ofSize: Tokens.Text.callout)
        infoLabel.textColor = Tokens.Color.labelSecondary
        infoLabel.maximumNumberOfLines = 2
        infoLabel.cell?.truncatesLastVisibleLine = true
        infoLabel.lineBreakMode = .byWordWrapping
        infoLabel.isSelectable = false
        infoLabel.setAccessibilityIdentifier("info")
        infoLabel.isHidden = true

        let separators = [separator(), separator()]
        for view in [emptyLabel, rowList, chatView, noteLine, infoLabel] { content.addArrangedSubview(view) }
        content.orientation = .vertical
        content.alignment = .centerX
        content.distribution = .fill
        content.spacing = Tokens.Space.n3
        content.setHuggingPriority(.defaultLow, for: .vertical)
        content.wantsLayer = true
        for view in [header, tabRow, separators[0], content, separators[1], askField, askLine] {
            column.addArrangedSubview(view)
        }
        column.orientation = .vertical
        // Centred: the separators run edge to edge, the rest sits inside the panel's inset.
        column.alignment = .centerX
        // The empty line or the rows (hugging low) take the height between the tabs and the box.
        column.distribution = .fill
        column.spacing = Tokens.Space.n3
        column.edgeInsets = NSEdgeInsets(top: Tokens.Space.n3, left: 0, bottom: askFooter, right: 0)
        column.setHuggingPriority(.defaultLow, for: .vertical)
        // Only the empty line or the rows take the free height; the other lines keep theirs. The
        // header has its own fixed height (`controlHeight`): a required hug as well pulled it down
        // to its tallest view (Open in HyperMe, `controlHeightSmall`), a conflict in every layout.
        for line in [tabRow, noteLine] { line.setHuggingPriority(.required, for: .vertical) }
        column.setCustomSpacing(Tokens.Space.n2, after: header)
        column.setCustomSpacing(Tokens.Space.n1, after: askField)
        emptyLabel.setContentHuggingPriority(.defaultLow, for: .vertical)
        column.translatesAutoresizingMaskIntoConstraints = false
        // The ring behind the box, the microphone over it.
        addSubview(askRing)
        addSubview(column)
        addSubview(askMicrophone)
        addSubview(askCalendar)
        let ring = Tokens.Size.focusRingWidth
        let inner = -2 * Tokens.Space.n3
        var constraints = [
            column.leadingAnchor.constraint(equalTo: leadingAnchor),
            column.trailingAnchor.constraint(equalTo: trailingAnchor),
            column.topAnchor.constraint(equalTo: topAnchor),
            column.bottomAnchor.constraint(equalTo: bottomAnchor),
            // The empty line starts where the rows' content does.
            emptyLabel.widthAnchor.constraint(equalTo: column.widthAnchor, constant: inner - 2 * Tokens.Space.n2),
            // So does the quiet line ("Copied", "The GitHub issue is still closed."): one text edge.
            infoLabel.widthAnchor.constraint(equalTo: column.widthAnchor, constant: inner - 2 * Tokens.Space.n2),
            // The phase line's words start where the box's text does.
            askLine.widthAnchor.constraint(equalTo: column.widthAnchor, constant: inner - 2 * Tokens.Space.n2),
            tabBar.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight + 2 * inset),
            header.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight),
            askRing.leadingAnchor.constraint(equalTo: askField.leadingAnchor, constant: -ring),
            askRing.trailingAnchor.constraint(equalTo: askField.trailingAnchor, constant: ring),
            askRing.topAnchor.constraint(equalTo: askField.topAnchor, constant: -ring),
            askRing.bottomAnchor.constraint(equalTo: askField.bottomAnchor, constant: ring),
            askMicrophone.trailingAnchor.constraint(equalTo: askField.trailingAnchor, constant: -Tokens.Space.n1),
            askMicrophone.bottomAnchor.constraint(equalTo: askField.bottomAnchor, constant: -Tokens.Space.n1),
            askCalendar.trailingAnchor.constraint(equalTo: askMicrophone.leadingAnchor),
            askCalendar.centerYAnchor.constraint(equalTo: askMicrophone.centerYAnchor),
            askCalendar.widthAnchor.constraint(equalToConstant: Tokens.Size.controlHeightSmall),
        ]
        askHeight = askField.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeightLarge)
        constraints.append(askHeight)
        constraints.append(content.widthAnchor.constraint(equalTo: column.widthAnchor))
        for v in [header, tabRow, rowList, chatView, noteLine, askField] as [NSView] {
            constraints.append(v.widthAnchor.constraint(equalTo: column.widthAnchor, constant: inner))
        }
        for s in separators {
            constraints.append(s.widthAnchor.constraint(equalTo: column.widthAnchor))
        }
        // Not `NSLayoutConstraint.activate`: the sources hold no call named like a focus call
        // (BubbleTests.testTheSourcesNeverTakeFocus).
        for constraint in constraints { constraint.isActive = true }

        addSubview(grip)

        // `.activeAlways`: hover is reported while another app is active (7.3).
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self, userInfo: nil))
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// Off while the panel fades out: a press on it does nothing. Not the window's
    /// `ignoresMouseEvents`, which once set also takes the presses on its clear corners.
    var takesPointer = true

    override func hitTest(_ point: NSPoint) -> NSView? { takesPointer ? super.hitTest(point) : nil }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseEntered(with event: NSEvent) { onPointer?(true) }
    override func mouseExited(with event: NSEvent) { onPointer?(false) }

    /// A line across the panel, in the separator colour.
    private func separator() -> NSView {
        let line = NSView()
        line.wantsLayer = true
        line.layer?.backgroundColor = Tokens.Color.separator.cgColor
        line.heightAnchor.constraint(equalToConstant: Tokens.Size.borderWidth).isActive = true
        return line
    }

    /// Draws `model`. The tab buttons are built again only when the tabs themselves change. With
    /// `moves` (the panel is open), a switch of tab moves (5.7).
    func draw(_ model: PanelModel, moves: Bool = false) {
        var switches = moves && model.tab != shownTab
        if model.tabs.map(\.id) != drawnTabs.map(\.id) || model.tabs.map(\.title) != drawnTabs.map(\.title)
            || model.tabs.map({ $0.count == nil }) != drawnTabs.map({ $0.count == nil })
        {
            buildTabs(model.tabs)
            switches = false
        }
        // Where the fill is on screen: on its way, when the last switch still moves it.
        let fill = tabFill.layer.map { layer in
            let shown = layer.animation(forKey: Self.segmentKey) == nil ? layer : layer.presentation() ?? layer
            return (shown.position, shown.bounds.size)
        }
        if switches { fadeContent() }
        drawnTabs = model.tabs
        for (n, button) in tabButtons.enumerated() {
            button.shown = n == model.tab
        }
        if model.tab != shownTab || fillEdges.isEmpty { fillSegment(model.tab, from: switches ? fill : nil) }
        var labels = countLabels.makeIterator()
        for (n, tab) in model.tabs.enumerated() {
            guard let count = tab.count, let label = labels.next() else { continue }
            label.stringValue = String(count)
            // In its tab's colour, as on the web sheet: the secondary label on the shown tab's
            // segment is 4.4 to 1, short of WCAG AA's 4.5.
            label.textColor = n == model.tab ? Tokens.Color.label : Tokens.Color.labelSecondary
        }
        dateLabel.stringValue = model.date
        // A read that failed says so on the red line, never "nothing to do" (7.6); the empty
        // line's place still takes the list's height, so the panel keeps its frame, header and
        // bottom bar in every state (design pass, round 2).
        emptyLabel.stringValue = model.retry ? "" : model.empty
        // Chat says its empty line only with no thread and no question being answered (5.7).
        let chatEmpty = model.chat.map { !$0.thread && $0.turns.isEmpty } ?? false
        emptyLabel.isHidden = model.chat == nil ? !model.rows.isEmpty : !chatEmpty
        rowList.isHidden = model.chat != nil || (model.rows.isEmpty && model.more == nil && model.doneLine == nil)
        rowList.draw(model)
        if let chat = model.chat, !chatEmpty {
            // A switch to Chat, or its thread showing again, starts at the newest turn.
            let toEnd = chatView.isHidden
            chatView.isHidden = false
            chatView.draw(chat, toEnd: toEnd)
        } else {
            chatView.isHidden = true
        }
        shownTab = model.tab
        noteLabel.stringValue = model.note ?? ""
        noteLabel.toolTip = model.note
        noteLine.isHidden = model.note == nil
        placeNote(atTop: chatView.isHidden && model.rows.isEmpty, under: chatView.isHidden ? rowList : chatView)
        noteLabel.isHidden = model.note == nil
        retryButton.isHidden = !model.retry
        infoLabel.stringValue = model.info ?? ""
        infoLabel.isHidden = model.info == nil
        askField.placeholderAttributedString = NSAttributedString(
            string: model.ask.placeholder,
            attributes: [
                .foregroundColor: Tokens.Color.labelSecondary,
                .font: NSFont.systemFont(ofSize: Tokens.Text.body),
            ])
        pick = model.pick
        askCalendar.isHidden = pick == nil
        (askField.cell as? QuickPanelAskCell)?.calendarRoom = pick == nil ? 0 : Tokens.Size.controlHeightSmall
        askMicrophone.listening = model.ask.phase == "listening"
        // Rust's text and caret, without taking the cursor (5.5).
        askField.apply(model.ask)
        askLine.stringValue = model.ask.line
        askLine.toolTip = model.ask.line.isEmpty ? nil : model.ask.line
        askLine.isHidden = model.ask.line.isEmpty
        column.edgeInsets.bottom = askLine.isHidden ? askFooter : Tokens.Space.n1
        fitAsk()
        if !chatView.isHidden { chatView.settle() }
    }

    /// The box's height for its text: one line, up to three, then it scrolls (5.5).
    func fitAsk() {
        guard let font = askField.font else { return }
        let lineHeight = QuickPanelAskCell.lineHeight
        // The box's width inside the panel's inset, less the cell's insets and its text padding.
        let width = max(
            bounds.width - 2 * Tokens.Space.n3 - QuickPanelAskCell.leading - QuickPanelAskCell.trailing
                - (askCalendar.isHidden ? 0 : Tokens.Size.controlHeightSmall) - 4, 1)
        var text = askField.shownText
        if text.isEmpty || text.hasSuffix("\n") { text += " " }
        let height = NSAttributedString(string: text, attributes: [.font: font]).boundingRect(
            with: NSSize(width: width, height: .greatestFiniteMagnitude),
            options: [.usesLineFragmentOrigin, .usesFontLeading]
        ).height
        let lines = min(3, max(1, Int((height / lineHeight).rounded())))
        let grown = CGFloat(lines) * lineHeight + Tokens.Size.controlHeightLarge - lineHeight
        let wanted = lines == 1 ? Tokens.Size.controlHeightLarge : grown
        if askHeight.constant != wanted { askHeight.constant = wanted }
    }

    override func setFrameSize(_ newSize: NSSize) {
        let wider = newSize.width != frame.width
        super.setFrameSize(newSize)
        if wider { fitAsk() }
        grip.place()
    }

    /// A switch of tab cross-fades the content (5.7); with Reduce motion it changes at once.
    private func fadeContent() {
        settleTabs()
        guard !rowList.reduceMotion() else { return }
        let fade = CATransition()
        fade.type = .fade
        fade.timingFunction = QuickPanelMotion.easing
        // Core Animation keeps a transition under this key whatever key it is given.
        run(fade, on: content.layer, key: kCATransition, for: QuickPanelMotion.tabContent)
    }

    /// Puts the fill behind segment `n`, moving there in a spring from the place and size `from`,
    /// if any (5.7); with Reduce motion it fades in there.
    private func fillSegment(_ n: Int, from: (NSPoint, CGSize)?) {
        fillEdges.forEach { $0.isActive = false }
        fillEdges = []
        tabFill.isHidden = !segments.indices.contains(n)
        guard !tabFill.isHidden else { return }
        let segment = segments[n]
        fillEdges = [
            tabFill.leadingAnchor.constraint(equalTo: segment.leadingAnchor),
            tabFill.trailingAnchor.constraint(equalTo: segment.trailingAnchor),
            tabFill.topAnchor.constraint(equalTo: segment.topAnchor),
            tabFill.bottomAnchor.constraint(equalTo: segment.bottomAnchor),
        ]
        fillEdges.forEach { $0.isActive = true }
        guard let (from, size) = from, let layer = tabFill.layer else { return }
        tabBar.layoutSubtreeIfNeeded()
        if rowList.reduceMotion() {
            let fade = CABasicAnimation(keyPath: "opacity")
            fade.fromValue = 0
            fade.toValue = 1
            run(fade, on: layer, key: Self.segmentKey, for: QuickPanelMotion.reducedFade)
            return
        }
        let (to, bounds) = (layer.position, layer.bounds)
        let move = CAKeyframeAnimation(keyPath: "position")
        move.values = QuickPanelHop.springValues {
            NSValue(point: NSPoint(x: from.x + (to.x - from.x) * $0, y: from.y + (to.y - from.y) * $0))
        }
        let resize = CAKeyframeAnimation(keyPath: "bounds")
        resize.values = QuickPanelHop.springValues {
            NSValue(rect: NSRect(
                x: 0, y: 0, width: size.width + (bounds.width - size.width) * $0,
                height: size.height + (bounds.height - size.height) * $0))
        }
        let group = CAAnimationGroup()
        group.animations = [move, resize]
        run(group, on: layer, key: Self.segmentKey, for: QuickPanelMotion.segment)
    }

    /// Runs `motion` on `layer` for `time` on the rows' clock, then takes it off (5.8).
    private func run(_ motion: CAAnimation, on layer: CALayer?, key: String, for time: TimeInterval) {
        motion.duration = time
        // Holds the motion's start should a frame be drawn before it begins. In 3 of 16 recorded
        // switches one frame showed the end first; whether this is why is not known (#1243).
        motion.fillMode = .backwards
        layer?.add(motion, forKey: key)
        tabEnds.append(rowList.schedule(time) { [weak layer] in layer?.removeAnimation(forKey: key) })
    }

    /// Ends a switch's motions at once: before another switch, and when the panel closes.
    func settleTabs() {
        tabEnds.forEach { $0() }
        tabEnds = []
        tabFill.layer?.removeAnimation(forKey: Self.segmentKey)
        content.layer?.removeAnimation(forKey: kCATransition)
    }

    private func buildTabs(_ tabs: [PanelTab]) {
        fillEdges = []
        tabBar.arrangedSubviews.forEach { $0.removeFromSuperview() }
        tabButtons = []
        countLabels = []
        segments = []
        for (n, tab) in tabs.enumerated() {
            let button = QuickPanelTab(title: tab.title, target: self, action: #selector(tabPressed(_:)))
            button.setButtonType(.pushOnPushOff)
            button.isBordered = false
            button.font = .systemFont(ofSize: Tokens.Text.body, weight: .medium)
            button.tag = n
            button.setAccessibilityIdentifier(tab.id)
            button.setAccessibilityTitle(tab.title)
            tabButtons.append(button)
            // The segment: the name and, when the tab has one, its count inside it, centred. Every
            // segment is wide enough for its name and a two-digit count, so no tab moves when a
            // count comes or goes (5.8; design pass, round 2).
            let segment = NSStackView()
            segment.orientation = .horizontal
            segment.alignment = .centerY
            segment.distribution = .gravityAreas
            segment.addView(button, in: .center)
            segment.widthAnchor.constraint(
                greaterThanOrEqualToConstant: Self.segmentWidth(tab.title, font: button.font)
            ).isActive = true
            segment.spacing = Tokens.Space.n1
            segment.edgeInsets = NSEdgeInsets(top: 0, left: Tokens.Space.n3, bottom: 0, right: Tokens.Space.n3)
            segment.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight).isActive = true
            if tab.count != nil {
                let label = NSTextField(labelWithString: "")
                label.font = .systemFont(ofSize: Tokens.Text.subheadline)
                label.textColor = Tokens.Color.labelSecondary
                label.setAccessibilityIdentifier(
                    "count:" + (tab.id.hasPrefix("tab:") ? String(tab.id.dropFirst(4)) : tab.id))
                countLabels.append(label)
                segment.addView(label, in: .center)
            }
            segments.append(segment)
            tabBar.addArrangedSubview(segment)
        }
    }

    /// With no rows, the red line and Retry sit where the empty line's words go: at the top of
    /// the list's place, on its text edge ("a state's words sit at the top of the middle"); with
    /// rows (or Chat's turns), under `under`. The empty line, without words, still takes the
    /// height below.
    private func placeNote(atTop: Bool, under: NSView) {
        guard let column = noteLine.superview as? NSStackView,
              let empty = column.arrangedSubviews.firstIndex(of: emptyLabel),
              let at = column.arrangedSubviews.firstIndex(of: noteLine)
        else { return }
        // On Chat the red line keeps the turns' text edge, and Retry ends where New does.
        let inset = atTop || under === chatView ? Tokens.Space.n2 : 0
        noteLine.edgeInsets = NSEdgeInsets(top: 0, left: inset, bottom: 0, right: inset)
        if atTop, at != empty - 1 {
            column.insertArrangedSubview(noteLine, at: empty)
        } else if !atTop, let list = column.arrangedSubviews.firstIndex(of: under), at != list + 1 {
            column.insertArrangedSubview(noteLine, at: list + (at < list ? 0 : 1))
        }
    }

    /// A segment's width: its name, a gap and two digits of count, inside its insets.
    static func segmentWidth(_ title: String, font: NSFont?) -> CGFloat {
        func width(_ text: String, _ font: NSFont) -> CGFloat {
            ceil(NSAttributedString(string: text, attributes: [.font: font]).size().width)
        }
        let name = width(title, font ?? .systemFont(ofSize: Tokens.Text.body, weight: .medium))
        let count = width("88", .systemFont(ofSize: Tokens.Text.subheadline))
        // The button and the label each draw a little wider than their text.
        return name + 4 + Tokens.Space.n1 + count + 4 + 2 * Tokens.Space.n3
    }

    @objc private func tabPressed(_ sender: QuickPanelTab) {
        // The button toggled itself; the shown tab is Rust's, so it is put back (R-2).
        sender.state = sender.shown ? .on : .off
        onTab?(sender.tag)
    }

    @objc private func microphonePressed() {
        // The button toggled itself; whether the box listens is Rust's to say.
        askMicrophone.state = askMicrophone.listening ? .on : .off
        onIntent?("ask", "dictate")
    }

    /// The calendar in a menu of its own, as the panel's other choices show: it takes no keyboard
    /// from the box, and Esc or a click elsewhere closes it with nothing picked.
    @objc private func calendarPressed() {
        calendarRow = pick
        calendar.minDate = Calendar.current.startOfDay(for: Date())
        calendar.dateValue = Date()
        calendar.setFrameSize(calendar.fittingSize)
        let item = NSMenuItem()
        item.view = calendar
        let menu = NSMenu(title: "Pick a day")
        menu.addItem(item)
        _ = rowList.presentMenu(menu, askCalendar)
        item.view = nil
    }

    /// A day of the calendar: Rust says what time of it (R-22).
    @objc private func dayPicked() {
        calendar.enclosingMenuItem?.menu?.cancelTracking()
        guard let row = calendarRow else { return }
        var days = Calendar(identifier: .gregorian)
        days.timeZone = .current
        let day = days.dateComponents([.year, .month, .day], from: calendar.dateValue)
        guard let y = day.year, let m = day.month, let d = day.day else { return }
        onIntent?(row, String(format: "day:%04d-%02d-%02d", y, m, d))
    }

    @objc private func openPressed() { onIntent?("home", "open") }

    /// On Chat the red line is an ask's failure: Retry asks again (`ask` / `retry`); elsewhere it
    /// reads To do again (7.6).
    @objc private func retryPressed() { onIntent?(shownTab == 1 ? "ask" : "note", "retry") }
}
