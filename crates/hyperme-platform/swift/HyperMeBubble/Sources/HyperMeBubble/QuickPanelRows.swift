// To do's rows in the native quick panel (spec 1049, slice 3: 5.6, 5.7, 7.3, R-9 to R-14). The
// rows are what Rust sent; Swift owns only hover and motion (R-2): the selection, the offer and the
// ⋯ menu shown by keys are the model's. A press is an intent to Rust, never an action here.
import AppKit

/// Section 5's timings for the rows (AC-11).
enum QuickPanelMotion {
    /// A mail row grows after the pointer rests this long on it ...
    static let mailHoverDelay: TimeInterval = 0.25
    /// ... in this long, ease-out.
    static let mailGrow: TimeInterval = 0.16
    /// It collapses this long after the pointer leaves ...
    static let mailCollapseDelay: TimeInterval = 0.12
    /// ... in this long.
    static let mailCollapse: TimeInterval = Tokens.Motion.fast
    /// The done circle fills in this long.
    static let tickFill: TimeInterval = Tokens.Motion.fast
    /// Rust keeps a ticked row this long (⌘Z can undo it) before it leaves the model.
    static let tickStay: TimeInterval = 0.6
    /// A ticked row that leaves the model folds into the "n done" line in this long.
    static let fold: TimeInterval = Tokens.Motion.base
    /// The selection highlight fades out in this long when the panel keys let go of it.
    static let highlightFade: TimeInterval = Tokens.Motion.fast
    /// A tab's selected segment moves to the new tab in this long, a spring (5.7).
    static let segment: TimeInterval = Tokens.Motion.base
    /// The content cross-fades in this long on a switch of tab.
    static let tabContent: TimeInterval = Tokens.Motion.fast
    /// With Reduce motion heights change at once and the buttons fade in this long.
    static let reducedFade: TimeInterval = 0.1
    /// `--easing`, an ease-out curve.
    static var easing: CAMediaTimingFunction {
        let e = Tokens.Motion.easing
        return CAMediaTimingFunction(controlPoints: e[0], e[1], e[2], e[3])
    }
}

/// A one-shot timer: runs `work` after `delay` seconds; the closure it returns cancels it. Tests
/// replace it to drive time by hand.
typealias QuickPanelSchedule = @MainActor (TimeInterval, @escaping @MainActor () -> Void) -> () -> Void

@MainActor
let quickPanelTimer: QuickPanelSchedule = { delay, work in
    let timer = Timer(timeInterval: delay, repeats: false) { _ in MainActor.assumeIsolated { work() } }
    // `.common`, so it also fires while a menu tracks.
    RunLoop.main.add(timer, forMode: .common)
    return { timer.invalidate() }
}

/// A button that works on a panel that is neither key nor active.
class QuickPanelButton: NSButton {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

/// The source icon, 14 pt, a template drawn in the secondary label colour (5.6).
@MainActor
func quickPanelIcon(_ name: String) -> NSImage {
    let symbols = [
        "calendar": "calendar", "approval": "checkmark.seal", "draft": "doc.text",
        "rolled": "arrow.clockwise", "dictionary": "book", "proposals": "lightbulb", "you": "person",
        "mail": "envelope", "dictation": "waveform", "other": "circle",
    ]
    if let symbol = symbols[name],
        let image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 11, weight: .regular))
    {
        image.isTemplate = true
        return image
    }
    // GitHub and Linear have no SF Symbol. Their marks are trademarks, so these are plain generic
    // glyphs drawn here, our own (#1122): a branch for GitHub; for Linear a semibold "L" on a
    // circle filled at low opacity. A hatched circle read as "blocked" and a rounded square as a
    // checkbox; a stroked circle is too close to the done circle beside it (design pass, round 3).
    let image = NSImage(size: NSSize(width: 14, height: 14), flipped: false) { _ in
        NSColor.black.setStroke()
        let path = NSBezierPath()
        path.lineWidth = 1.3
        if name == "linear" {
            NSColor.black.withAlphaComponent(0.3).setFill()
            NSBezierPath(ovalIn: NSRect(x: 1, y: 1, width: 12, height: 12)).fill()
            let letter = NSAttributedString(string: "L", attributes: [
                .font: NSFont.systemFont(ofSize: 9, weight: .semibold), .foregroundColor: NSColor.black,
            ])
            let size = letter.size()
            letter.draw(at: NSPoint(x: (14 - size.width) / 2, y: (14 - size.height) / 2))
            return true
        } else if name == "github" {
            path.move(to: NSPoint(x: 4, y: 4.1))
            path.line(to: NSPoint(x: 4, y: 9.9))
            path.move(to: NSPoint(x: 10, y: 8.4))
            path.curve(
                to: NSPoint(x: 4, y: 5.5), controlPoint1: NSPoint(x: 10, y: 6),
                controlPoint2: NSPoint(x: 6, y: 6.5))
            for c in [NSPoint(x: 4, y: 2.5), NSPoint(x: 4, y: 11.5), NSPoint(x: 10, y: 10)] {
                path.appendOval(in: NSRect(x: c.x - 1.6, y: c.y - 1.6, width: 3.2, height: 3.2))
            }
        } else {
            path.appendOval(in: NSRect(x: 2, y: 2, width: 10, height: 10))
        }
        path.stroke()
        return true
    }
    image.isTemplate = true
    return image
}

/// The done circle of a task row; filled, with a tick, when the row is done.
final class QuickPanelDoneCircle: QuickPanelButton {
    private let ring = CAShapeLayer()
    let fill = CAShapeLayer()
    private(set) var filled = false
    static let size: CGFloat = 14

    init() {
        super.init(frame: NSRect(x: 0, y: 0, width: Self.size, height: Self.size))
        title = ""
        isBordered = false
        setButtonType(.momentaryChange)
        wantsLayer = true
        let box = CGRect(x: 0.75, y: 0.75, width: Self.size - 1.5, height: Self.size - 1.5)
        ring.path = CGPath(ellipseIn: box, transform: nil)
        ring.fillColor = nil
        ring.strokeColor = Tokens.Color.labelSecondary.cgColor
        ring.lineWidth = 1.5
        fill.path = CGPath(ellipseIn: box, transform: nil)
        fill.fillColor = Tokens.Color.done.cgColor
        let mark = CAShapeLayer()
        let m = CGMutablePath()
        // A button is flipped: y runs down.
        m.move(to: CGPoint(x: 4, y: 7))
        m.addLine(to: CGPoint(x: 6, y: 9))
        m.addLine(to: CGPoint(x: 10, y: 4.5))
        mark.path = m
        mark.strokeColor = Tokens.Color.onAccent.cgColor
        mark.fillColor = nil
        mark.lineWidth = 1.5
        fill.addSublayer(mark)
        fill.opacity = 0
        layer?.addSublayer(ring)
        layer?.addSublayer(fill)
        widthAnchor.constraint(equalToConstant: Self.size).isActive = true
        heightAnchor.constraint(equalToConstant: Self.size).isActive = true
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    /// Filled or not; a change to filled fills in 120 ms when `animated`.
    func setFilled(_ on: Bool, animated: Bool) {
        guard on != filled else { return }
        filled = on
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        fill.opacity = on ? 1 : 0
        CATransaction.commit()
        guard on, animated else { return }
        let a = CABasicAnimation(keyPath: "opacity")
        a.fromValue = 0
        a.toValue = 1
        a.duration = QuickPanelMotion.tickFill
        a.timingFunction = QuickPanelMotion.easing
        fill.add(a, forKey: QuickPanelRowList.motionKey)
    }
}

/// A flipped view: rows lie from the top down.
final class QuickPanelFlippedView: NSView {
    override var isFlipped: Bool { true }
}

/// A flipped stack: a row that grows keeps the rows above where they are, in its layers too.
final class QuickPanelFlippedStack: NSStackView {
    override var isFlipped: Bool { true }
}

/// One row: a first line of 28 pt, and for a mail row and a to-do a second line with its buttons
/// shown when it grows. A put-off to-do is quieter, says at its end when it comes back, and a click
/// on it asks for its choices (specs/1291-alerts, R-31). The event row is a two-line card in the accent tint: its time large on the left, the
/// title with when it starts under it, and Join (frames A and C). A dictation row is one line, its
/// text cut with an ellipsis, its time on the right, and Retry when it failed (5.7); a click on its
/// body copies it. Its accessibility id is `row:` + the row's id, its label the words drawn.
final class QuickPanelRowView: NSView {
    private(set) var row: PanelRow
    private(set) var grown = false
    /// Folding away after its tick; no longer the model's.
    private(set) var folding = false
    private(set) var doneCircle: QuickPanelDoneCircle?
    private(set) var iconName = ""
    private(set) var buttons: [String: QuickPanelButton] = [:]
    let titleLabel = NSTextField(labelWithString: "")
    /// The note on the right; on the event card, its time on the left.
    let noteLabel = NSTextField(labelWithString: "")
    /// The event card's line under its title ("in 1 h 30 min").
    let soonLabel = NSTextField(labelWithString: "")
    /// When a put-off to-do comes back, after its note.
    let backLabel = NSTextField(labelWithString: "")
    /// The second line (its buttons), present on mail rows and on to-dos that can be put off.
    private(set) var secondLine: NSStackView?
    /// The GitHub offer, drawn in the note's place while it shows (5.6).
    private(set) var offer: QuickPanelOfferView?
    private var firstLine: NSStackView?
    private var height: NSLayoutConstraint!
    var onAction: ((QuickPanelRowView, String, NSView) -> Void)?
    var onPointer: ((QuickPanelRowView, Bool) -> Void)?
    /// Drawn selected (the list's highlight), and so selected to accessibility, for a reader of the
    /// live panel (spec 1049 AC-10a, Q-8); the e2e's keys are not held, so it asks the rig instead.
    var drawnSelected = false

    override var isFlipped: Bool { true }
    override func isAccessibilitySelected() -> Bool { drawnSelected }

    /// The source icon's side (5.6).
    static let iconSize: CGFloat = 14
    /// Where a row's title starts, from the row's leading edge: the inset, the done circle's slot
    /// (empty on rows with no circle) and the icon, each followed by the spacing. Every title, the
    /// mail row's buttons and the offer start here (design gate, slice 3).
    static let textEdge = 3 * Tokens.Space.n2 + QuickPanelDoneCircle.size + iconSize

    init(_ row: PanelRow) {
        self.row = row
        super.init(frame: .zero)
        wantsLayer = true
        layer?.masksToBounds = true
        translatesAutoresizingMaskIntoConstraints = false
        height = heightAnchor.constraint(equalToConstant: Tokens.Size.rowHeight)
        height.isActive = true
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self, userInfo: nil))
        build()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    var isMail: Bool { row.kind == "mail" }
    var isEvent: Bool { row.kind == "event" }
    var isDictation: Bool { row.kind == "dictation" }
    var isPutOff: Bool { row.back != nil }
    /// The row opens for its second line.
    var grows: Bool { secondLine != nil && !row.done }
    /// A click on its body, not on a button, is the row's own.
    private var takesClicks: Bool { isDictation || isPutOff }
    /// What VoiceOver reads: the words, and when a put-off to-do comes back.
    private var spoken: String { row.back.map { "\(words), comes back \($0)" } ?? words }
    /// The words drawn: "Sender · Subject" for mail, a dictation's text on one line, else the title.
    var words: String {
        if isDictation { return row.title.split(whereSeparator: \.isNewline).joined(separator: " ") }
        return row.sender.map { "\($0) · \(row.title)" } ?? row.title
    }
    var rowHeight: CGFloat { height.constant }
    /// The row's fill when neither selected nor under the pointer: the event card's accent tint.
    var restColor: NSColor { isEvent ? Tokens.Color.accentSoft : .clear }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseEntered(with event: NSEvent) { onPointer?(self, true) }
    override func mouseExited(with event: NSEvent) { onPointer?(self, false) }

    /// A dictation row's body (all but its Retry) and a put-off to-do's (all but its circle) take
    /// the click themselves, over the title and icon.
    override func hitTest(_ point: NSPoint) -> NSView? {
        let hit = super.hitTest(point)
        guard takesClicks, let hit, !(hit is NSButton) else { return hit }
        return self
    }

    /// A click on a dictation's body sends `copy` at once, never waiting for a second click, and a
    /// double-click sends `history` too (R-12). On a put-off to-do the release asks for its choices.
    override func mouseDown(with event: NSEvent) {
        if isPutOff { return }
        guard isDictation else { return super.mouseDown(with: event) }
        switch event.clickCount {
        case 1: onAction?(self, "copy", self)
        case 2: onAction?(self, "history", self)
        default: break
        }
    }

    /// A click on a put-off to-do asks for its choices once the button is up: a menu that opened under
    /// a button still down would take its release as a choice.
    override func mouseUp(with event: NSEvent) {
        guard isPutOff else { return super.mouseUp(with: event) }
        guard event.clickCount == 1, bounds.contains(convert(event.locationInWindow, from: nil)) else { return }
        onAction?(self, "remind", self)
    }

    /// VoiceOver's press on a dictation copies it, as a click on its body does (R-12), and on a
    /// put-off to-do asks for its choices.
    override func accessibilityPerformPress() -> Bool {
        if isPutOff {
            onAction?(self, "remind", self)
            return true
        }
        guard isDictation else { return false }
        onAction?(self, "copy", self)
        return true
    }

    /// Draws a new model of the same row; the circle fills in 120 ms when it becomes done.
    func update(_ new: PanelRow, animated: Bool) {
        guard new != row else { return }
        let wasDone = doneCircle?.filled ?? false
        let rebuild = new.kind != row.kind || new.icon != row.icon || new.actions != row.actions
            || (new.back == nil) != (row.back == nil)
        row = new
        if rebuild {
            let shown = offer
            subviews.forEach { $0.removeFromSuperview() }
            buttons = [:]
            offer = nil
            build()
            setOffer(shown)
            doneCircle?.setFilled(wasDone, animated: false)
        }
        titleLabel.stringValue = words
        titleLabel.textColor = titleColor
        drawNote()
        soonLabel.stringValue = new.soon ?? ""
        soonLabel.isHidden = new.soon == nil
        setAccessibilityLabel(spoken)
        setAccessibilityTitle(spoken)
        doneCircle?.setAccessibilityLabel("Done: \(new.title)")
        doneCircle?.setFilled(new.done, animated: animated)
    }

    func setHeight(_ value: CGFloat) { height.constant = value }

    func setGrown(_ on: Bool) {
        grown = on
        setHeight(on ? 2 * Tokens.Size.rowHeight : Tokens.Size.rowHeight)
        if on { secondLine?.isHidden = false }
    }

    func startFolding() { folding = true }

    /// Shows `new` in the note's place on the first line, or the note again when nil (5.6).
    func setOffer(_ new: QuickPanelOfferView?) {
        guard new !== offer || new?.superview !== firstLine else { return }
        offer?.removeFromSuperview()
        offer = new
        if let new, let line = firstLine, let at = line.arrangedSubviews.firstIndex(of: noteLabel) {
            line.insertArrangedSubview(new, at: at + 1)
        }
        if frame.width > 0 { packOffer() }
        drawNote()
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        packOffer()
    }

    /// Each new width or offer decides the offer's packing: it packs tighter, without its ⏎
    /// hint, when the line could not hold the open offer and four characters of the title
    /// (360 pt).
    private func packOffer() {
        guard let offer else { return }
        // The title starts after the inset, the circle's slot and the icon, each with its gap.
        let start = 3 * Tokens.Space.n2 + QuickPanelDoneCircle.size + Self.iconSize
        let open = offer.fittingSize.width + (offer.squeezed ? offer.roomWhenOpen : 0)
        offer.squeezed = start + Self.titleFour + Tokens.Space.n2 + open + Tokens.Space.n2 > frame.width + 0.5
    }

    /// A title's width in the body font with the label's own inset.
    static func titleWidth(_ text: String) -> CGFloat {
        ceil(NSAttributedString(string: text, attributes: [.font: NSFont.systemFont(ofSize: Tokens.Text.body)])
            .size().width) + 4
    }
    /// About four characters of a title.
    static let titleFour = titleWidth("Fix…")

    private func drawNote() {
        noteLabel.stringValue = row.note ?? ""
        noteLabel.isHidden = row.note == nil || offer != nil
        backLabel.stringValue = row.back ?? ""
        backLabel.isHidden = row.back == nil || offer != nil
        noteLabel.textColor =
            isEvent ? Tokens.Color.label
            : row.warn && !isDictation ? Tokens.Color.orangeText
            : Tokens.Color.labelSecondary
    }

    /// A failed dictation's words are the warning; its time stays quiet. A put-off to-do is quieter
    /// than today's.
    private var titleColor: NSColor {
        isDictation && row.warn ? Tokens.Color.orangeText : isPutOff ? Tokens.Color.labelSecondary : Tokens.Color.label
    }

    private func build() {
        setAccessibilityIdentifier("row:" + row.id)
        setAccessibilityLabel(spoken)
        setAccessibilityTitle(spoken)
        // A dictation is copied by VoiceOver through its Copy action, or its press.
        setAccessibilityCustomActions(isDictation ? [NSAccessibilityCustomAction(name: "Copy") { [weak self] in
            self?.accessibilityPerformPress() ?? false
        }] : [])
        layer?.cornerRadius = isEvent ? Tokens.Radius.card : Tokens.Radius.control
        titleLabel.textColor = titleColor
        titleLabel.lineBreakMode = .byTruncatingTail
        titleLabel.maximumNumberOfLines = 1
        titleLabel.stringValue = words
        titleLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        // The title takes the room left, so the note and the buttons sit on the right.
        titleLabel.setContentHuggingPriority(.init(1), for: .horizontal)
        titleLabel.setAccessibilityElement(false)
        noteLabel.stringValue = row.note ?? ""
        noteLabel.setContentCompressionResistancePriority(.required, for: .horizontal)
        if isEvent {
            buildEventCard()
            return
        }
        setHeight(Tokens.Size.rowHeight)
        doneCircle = nil
        secondLine = nil

        let first = line()
        if row.actions.contains("done") {
            let circle = QuickPanelDoneCircle()
            circle.target = self
            circle.action = #selector(pressed(_:))
            circle.identifier = NSUserInterfaceItemIdentifier("done")
            circle.setAccessibilityIdentifier("done:" + row.id)
            circle.setAccessibilityLabel("Done: \(row.title)")
            circle.setFilled(row.done, animated: false)
            doneCircle = circle
            first.addArrangedSubview(circle)
        } else {
            // An empty slot where the circle would be: the icon sits in the tasks' icon column
            // and every title starts on the same edge.
            let slot = NSView()
            slot.widthAnchor.constraint(equalToConstant: QuickPanelDoneCircle.size).isActive = true
            first.addArrangedSubview(slot)
        }
        iconName = row.icon
        let icon = NSImageView(image: quickPanelIcon(row.icon))
        icon.contentTintColor = Tokens.Color.labelSecondary
        icon.imageScaling = .scaleProportionallyDown
        icon.setAccessibilityElement(false)
        icon.widthAnchor.constraint(equalToConstant: Self.iconSize).isActive = true
        icon.heightAnchor.constraint(equalToConstant: Self.iconSize).isActive = true
        first.addArrangedSubview(icon)

        titleLabel.font = .systemFont(ofSize: Tokens.Text.body)
        first.addArrangedSubview(titleLabel)
        // The title keeps about four characters ("Fix…") when the row has room, and one and its
        // "…" after the ⏎ hint has gone, so a row is never a bare "…" (design pass, round 2).
        // Both sit under the window's stay-put 500, so neither ever widens the panel.
        let one = titleLabel.widthAnchor.constraint(greaterThanOrEqualToConstant: Self.titleWidth("F…"))
        one.priority = .init(495)
        one.isActive = true
        let four = titleLabel.widthAnchor.constraint(greaterThanOrEqualToConstant: Self.titleFour)
        four.priority = .init(490)
        four.isActive = true
        noteLabel.font = .systemFont(ofSize: Tokens.Text.subheadline)
        first.addArrangedSubview(noteLabel)
        backLabel.font = noteLabel.font
        backLabel.textColor = Tokens.Color.labelSecondary
        backLabel.setContentCompressionResistancePriority(.required, for: .horizontal)
        backLabel.setAccessibilityIdentifier("back:" + row.id)
        first.addArrangedSubview(backLabel)
        drawNote()

        // The waiting row's Review is a quiet text button (frames A and C).
        for action in row.actions where action == "review" {
            first.addArrangedSubview(button(action, title: "Review", style: .quiet))
        }
        // A failed dictation's Retry, the main button as the note line's Retry is (spec 391 R-21).
        for action in row.actions where action == "retry" && isDictation {
            first.addArrangedSubview(button(action, title: "Retry", style: .primary))
        }
        place(first, line: 0)
        firstLine = first

        if isMail || row.actions.contains("remind") {
            let second = line()
            // Under the text, on its edge, never covering it (DESIGN.md, hover); buttons at their
            // own width.
            second.edgeInsets.left = Self.textEdge
            second.distribution = .gravityAreas
            for action in row.actions {
                switch action {
                case "remind": second.addArrangedSubview(button(action, title: "Remind me later"))
                case "reply": second.addArrangedSubview(button(action, title: "Reply"))
                case "draft": second.addArrangedSubview(button(action, title: "Draft", style: .primary))
                case "more":
                    let more = button(action, title: "⋯")
                    more.setAccessibilityLabel("More")
                    second.addArrangedSubview(more)
                default: break
                }
            }
            second.isHidden = !grown
            second.wantsLayer = true
            place(second, line: 1)
            secondLine = second
        }
    }

    /// The event card: two lines, the time large on the left, the title with when it starts under
    /// it in the accent text colour, and Join as the main button on the right (frames A and C).
    private func buildEventCard() {
        setHeight(2 * Tokens.Size.rowHeight)
        doneCircle = nil
        secondLine = nil
        iconName = row.icon
        noteLabel.font = .systemFont(ofSize: Tokens.Text.title3, weight: .semibold)
        titleLabel.font = .systemFont(ofSize: Tokens.Text.body, weight: .semibold)
        soonLabel.font = .systemFont(ofSize: Tokens.Text.callout, weight: .medium)
        soonLabel.textColor = Tokens.Color.accentText
        soonLabel.stringValue = row.soon ?? ""
        soonLabel.isHidden = row.soon == nil
        soonLabel.lineBreakMode = .byTruncatingTail
        soonLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        soonLabel.setAccessibilityIdentifier("soon:" + row.id)
        drawNote()
        let words = NSStackView(views: [titleLabel, soonLabel])
        words.orientation = .vertical
        words.alignment = .leading
        words.spacing = 0
        // The words take the room left, so Join sits on the right.
        words.setHuggingPriority(.init(1), for: .horizontal)
        words.setClippingResistancePriority(.defaultLow, for: .horizontal)
        let card = NSStackView(views: [noteLabel, words])
        card.orientation = .horizontal
        card.alignment = .centerY
        card.spacing = Tokens.Space.n4
        card.edgeInsets = NSEdgeInsets(top: 0, left: Tokens.Space.n3, bottom: 0, right: Tokens.Space.n3)
        for action in row.actions where action == "join" {
            card.addArrangedSubview(button(action, title: "Join", style: .primary))
        }
        card.translatesAutoresizingMaskIntoConstraints = false
        addSubview(card)
        for c in [
            card.leadingAnchor.constraint(equalTo: leadingAnchor),
            card.trailingAnchor.constraint(equalTo: trailingAnchor),
            card.topAnchor.constraint(equalTo: topAnchor),
            card.bottomAnchor.constraint(equalTo: bottomAnchor),
        ] { c.isActive = true }
        firstLine = nil
    }

    private func line() -> NSStackView {
        let line = NSStackView()
        line.orientation = .horizontal
        line.distribution = .fill
        line.spacing = Tokens.Space.n2
        line.alignment = .centerY
        line.edgeInsets = NSEdgeInsets(top: 0, left: Tokens.Space.n2, bottom: 0, right: Tokens.Space.n2)
        return line
    }

    private func place(_ line: NSStackView, line n: CGFloat) {
        line.translatesAutoresizingMaskIntoConstraints = false
        addSubview(line)
        for c in [
            line.leadingAnchor.constraint(equalTo: leadingAnchor),
            line.trailingAnchor.constraint(equalTo: trailingAnchor),
            line.topAnchor.constraint(equalTo: topAnchor, constant: n * Tokens.Size.rowHeight),
            line.heightAnchor.constraint(equalToConstant: Tokens.Size.rowHeight),
        ] { c.isActive = true }
    }

    private func button(_ action: String, title: String, style: QuickPanelButtonStyle = .raised) -> QuickPanelButton {
        let b = quickPanelButton(title, style: style)
        b.target = self
        b.action = #selector(pressed(_:))
        b.identifier = NSUserInterfaceItemIdentifier(action)
        b.setAccessibilityIdentifier(action + ":" + row.id)
        buttons[action] = b
        return b
    }

    @objc private func pressed(_ sender: NSButton) {
        guard let action = sender.identifier?.rawValue else { return }
        onAction?(self, action, sender)
    }
}

/// How a panel button is drawn.
enum QuickPanelButtonStyle {
    /// Raised fill, the label colour: Reply, ⋯, Not now.
    case raised
    /// The main action, the accent button (DESIGN.md: the accent is for the main button):
    /// `accentStrong` under `onAccent`, 5.4 to 1, since `accent` under white is 4.3 to 1, short of
    /// WCAG AA's 4.5 for text this size.
    case primary
    /// No fill, the secondary label colour: Review, "n more in HyperMe".
    case quiet
}

/// A small borderless button of the panel, in `style`.
@MainActor
func quickPanelButton(_ title: String, style: QuickPanelButtonStyle = .raised) -> QuickPanelButton {
    let b = QuickPanelButton(title: title, target: nil, action: nil)
    b.isBordered = false
    b.wantsLayer = true
    let fill: NSColor = switch style {
    case .raised: Tokens.Color.controlBg
    case .primary: Tokens.Color.accentStrong
    case .quiet: .clear
    }
    b.layer?.backgroundColor = fill.cgColor
    b.layer?.cornerRadius = Tokens.Radius.control
    b.font = .systemFont(ofSize: Tokens.Text.callout, weight: style == .quiet ? .regular : .medium)
    b.contentTintColor = switch style {
    case .raised: Tokens.Color.label
    case .primary: Tokens.Color.onAccent
    case .quiet: Tokens.Color.labelSecondary
    }
    b.setAccessibilityLabel(title)
    b.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeightSmall).isActive = true
    let pad = style == .quiet ? 0 : 2 * Tokens.Space.n2
    b.widthAnchor.constraint(greaterThanOrEqualToConstant: b.intrinsicContentSize.width + pad)
        .isActive = true
    return b
}

/// The GitHub offer, in the note's place on its ticked row (5.6, "in the note line"): the
/// question, "⏎" when ↵ may answer it, Yes (the main button) and Not now. The question keeps its
/// words: the row's title gives way first (Rust sends a short form that fits at 360 pt); it never
/// wraps.
final class QuickPanelOfferView: NSStackView {
    let rowId: String
    let question = NSTextField(labelWithString: "")
    let keysHint = NSTextField(labelWithString: "⏎")
    let yes = quickPanelButton("Yes", style: .primary)
    let notNow = quickPanelButton("Not now")

    init(_ offer: PanelOffer) {
        rowId = offer.rowId
        super.init(frame: .zero)
        orientation = .horizontal
        spacing = Tokens.Space.n2
        alignment = .centerY
        translatesAutoresizingMaskIntoConstraints = false
        // A stack view is not an accessibility element by itself: without this the offer's id
        // never reaches the reader, only its buttons do (spec 1049 slice 3, e2e run 50529416753).
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityIdentifier("offer:" + offer.rowId)
        question.font = .systemFont(ofSize: Tokens.Text.callout)
        question.textColor = Tokens.Color.labelSecondary
        question.lineBreakMode = .byTruncatingTail
        question.maximumNumberOfLines = 1
        // The row's title (`defaultLow`) truncates before the question does: the user must read
        // what Yes does.
        question.setContentCompressionResistancePriority(.defaultHigh, for: .horizontal)
        keysHint.font = .systemFont(ofSize: Tokens.Text.callout)
        keysHint.textColor = Tokens.Color.labelSecondary
        keysHint.setAccessibilityIdentifier("offer-keys:" + offer.rowId)
        yes.setAccessibilityIdentifier("offer_yes:" + offer.rowId)
        notNow.setAccessibilityIdentifier("offer_no:" + offer.rowId)
        for v in [question, keysHint, yes, notNow] { addArrangedSubview(v) }
        update(offer)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func update(_ offer: PanelOffer) {
        question.stringValue = offer.question
        // The short form fits at 360 pt; the full question is what VoiceOver reads and the
        // tooltip shows.
        question.setAccessibilityLabel(offer.full)
        question.toolTip = offer.full
        setAccessibilityLabel(offer.full)
        keys = offer.keys
        keysHint.isHidden = !keys || squeezed
    }

    private var keys = false
    /// The row is too narrow (360 pt): the ⏎ hint goes first and the offer's gaps close to
    /// `n1`, so the question stays whole and the title keeps a character (design pass, round 2).
    /// Set by its row at layout.
    var squeezed = false {
        didSet {
            guard squeezed != oldValue else { return }
            keysHint.isHidden = !keys || squeezed
            spacing = squeezed ? Tokens.Space.n1 : Tokens.Space.n2
        }
    }
    /// What opening again takes on the line: the ⏎ hint and its gap, and the wider gaps.
    var roomWhenOpen: CGFloat {
        keys
            ? keysHint.intrinsicContentSize.width + 3 * Tokens.Space.n2 - 2 * Tokens.Space.n1
            : 2 * (Tokens.Space.n2 - Tokens.Space.n1)
    }
}

/// To do's list: the rows (at most ten and the event card, as Rust sends them), "Click to choose"
/// directly under the last row, and "+ n more in HyperMe · n done" as one quiet line (frame C), in
/// a scroll view. Owns hover and the motion of section 5.6.
final class QuickPanelRowList: NSView {
    /// The key every animation of the list is added under, so a test finds what runs.
    static let motionKey = "quickPanel.motion"

    let scroll = NSScrollView()
    let stack = QuickPanelFlippedStack()
    let moreButton = quickPanelButton("", style: .quiet)
    let doneLabel = NSTextField(labelWithString: "")
    /// "+ n more in HyperMe · n done" on the rows' leading edge: the "+", the "more" button, the
    /// "·" between them when both show, and "n done".
    let footer = NSStackView()
    private let plusLabel = NSTextField(labelWithString: "+")
    private let dotLabel = NSTextField(labelWithString: "·")
    /// Shown once the panel keys let go while there are rows (5.4), directly under the last row.
    let clickToChoose = NSTextField(labelWithString: "Click to choose")
    private let clickToChooseLine = NSStackView()
    /// The thin line between today's to-dos and the put-off ones (specs/1291-alerts, R-30).
    let putOffLine = NSView()
    /// "n more in HyperMe" at its words' width, so "·" follows it closely.
    private lazy var moreWidth = moreButton.widthAnchor.constraint(equalToConstant: 0)
    /// The model's rows, in its order.
    private(set) var rows: [QuickPanelRowView] = []
    private(set) var offerView: QuickPanelOfferView?
    private(set) var folding: [QuickPanelRowView] = []

    var onIntent: ((String, String) -> Void)?
    var schedule: QuickPanelSchedule = quickPanelTimer
    var reduceMotion: () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    /// Shows a ⋯ menu; true when an item was chosen. Tests replace it (`popUp` tracks modally).
    var presentMenu: @MainActor (NSMenu, NSView) -> Bool = { menu, view in
        menu.popUp(positioning: nil, at: NSPoint(x: 0, y: view.bounds.height + 2), in: view)
    }

    /// The row under the pointer (hover is Swift's) and the model's selection.
    private(set) var pointerRow: String?
    private var selected: String?
    /// The panel keys are held (5.4): only then is the selection highlighted.
    private var held = true
    private var shownMenu: String?
    private var shownRemind: String?
    /// A height change runs until its end; hover changes wait for it (5.6).
    private(set) var moving = false
    private var growTimer: (id: String, cancel: () -> Void)?
    private var collapseTimers: [String: () -> Void] = [:]
    /// Rows whose hover or leave delay has passed, waiting for a height change to end.
    private var readyToGrow: Set<String> = []
    private var readyToCollapse: Set<String> = []

    override init(frame: NSRect) {
        super.init(frame: frame)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 0
        stack.translatesAutoresizingMaskIntoConstraints = false
        let document = QuickPanelFlippedView()
        document.translatesAutoresizingMaskIntoConstraints = false
        document.addSubview(stack)
        scroll.documentView = document
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.autohidesScrollers = true
        scroll.scrollerStyle = .overlay
        scroll.verticalScrollElasticity = .none
        scroll.translatesAutoresizingMaskIntoConstraints = false
        addSubview(scroll)
        let clip = scroll.contentView
        for c in [
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: trailingAnchor),
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            document.leadingAnchor.constraint(equalTo: clip.leadingAnchor),
            document.topAnchor.constraint(equalTo: clip.topAnchor),
            document.widthAnchor.constraint(equalTo: clip.widthAnchor),
            stack.leadingAnchor.constraint(equalTo: document.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: document.trailingAnchor),
            stack.topAnchor.constraint(equalTo: document.topAnchor),
            stack.bottomAnchor.constraint(equalTo: document.bottomAnchor),
        ] { c.isActive = true }

        moreButton.alignment = .left
        moreButton.target = self
        moreButton.action = #selector(morePressed)
        moreButton.setAccessibilityIdentifier("more")
        doneLabel.setAccessibilityIdentifier("done-line")
        for label in [plusLabel, dotLabel, doneLabel, clickToChoose] {
            label.font = .systemFont(ofSize: Tokens.Text.callout)
            label.textColor = Tokens.Color.labelSecondary
        }
        plusLabel.setAccessibilityElement(false)
        dotLabel.setAccessibilityElement(false)
        clickToChoose.setAccessibilityIdentifier("click-to-choose")
        clickToChoose.isHidden = true
        // Layer-backed, so it moves with a row that grows.
        putOffLine.wantsLayer = true
        let rule = NSView()
        rule.wantsLayer = true
        rule.layer?.backgroundColor = Tokens.Color.separator.cgColor
        rule.translatesAutoresizingMaskIntoConstraints = false
        putOffLine.addSubview(rule)
        for c in [
            putOffLine.heightAnchor.constraint(equalToConstant: 2 * Tokens.Space.n2 + Tokens.Size.borderWidth),
            rule.heightAnchor.constraint(equalToConstant: Tokens.Size.borderWidth),
            rule.centerYAnchor.constraint(equalTo: putOffLine.centerYAnchor),
            rule.leadingAnchor.constraint(equalTo: putOffLine.leadingAnchor),
            rule.trailingAnchor.constraint(equalTo: putOffLine.trailingAnchor),
        ] { c.isActive = true }
        // Both lines start on the rows' leading inset, where the done circle does.
        for (line, views) in [(footer, [plusLabel, moreButton, dotLabel, doneLabel]), (clickToChooseLine, [clickToChoose])] {
            line.orientation = .horizontal
            line.alignment = .centerY
            line.spacing = Tokens.Space.n1
            // Layer-backed, so it moves with a row that grows (5.6).
            line.wantsLayer = true
            line.edgeInsets = NSEdgeInsets(top: 0, left: Tokens.Space.n2, bottom: 0, right: Tokens.Space.n2)
            line.setHuggingPriority(.init(1), for: .horizontal)
            views.forEach(line.addArrangedSubview)
            line.addArrangedSubview(NSView())
            line.heightAnchor.constraint(equalToConstant: Tokens.Size.rowHeight).isActive = true
        }
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func row(_ id: String) -> QuickPanelRowView? { rows.first { $0.row.id == id } }

    // MARK: Drawing

    func draw(_ model: PanelModel) {
        let animated = window != nil && !restNext
        restNext = false
        let reduced = reduceMotion()
        let previous = stack.arrangedSubviews
        let wasEmpty = rows.isEmpty
        let wasHeld = held
        var old = Dictionary(uniqueKeysWithValues: rows.map { ($0.row.id, $0) })
        var views: [QuickPanelRowView] = []
        for row in model.rows {
            if let view = old.removeValue(forKey: row.id) {
                let wasFilled = view.doneCircle?.filled
                view.update(row, animated: animated)
                if animated, wasFilled == false, let circle = view.doneCircle, circle.filled {
                    finish(after: QuickPanelMotion.tickFill) { [weak circle] in
                        circle?.fill.removeAnimation(forKey: Self.motionKey)
                    }
                }
                views.append(view)
            } else {
                let view = QuickPanelRowView(row)
                view.onAction = { [weak self] view, action, sender in self?.pressed(view, action, sender) }
                view.onPointer = { [weak self] view, over in self?.pointer(view, over) }
                views.append(view)
            }
        }
        rows = views
        // A ticked row that leaves folds into "n done" (5.6); any other row leaves at once.
        for view in old.values {
            if pointerRow == view.row.id { pointerRow = nil }
            if view.row.done, animated, !reduced { fold(view) }
        }

        if let offer = model.offer, views.contains(where: { $0.row.id == offer.rowId }) {
            if let o = offerView, o.rowId == offer.rowId {
                o.update(offer)
            } else {
                let o = QuickPanelOfferView(offer)
                o.yes.target = self
                o.yes.action = #selector(offerPressed(_:))
                o.notNow.target = self
                o.notNow.action = #selector(offerPressed(_:))
                offerView = o
            }
        } else {
            offerView = nil
        }
        for view in views { view.setOffer(offerView?.rowId == view.row.id ? offerView : nil) }
        moreButton.title = model.more ?? ""
        moreWidth.constant = ceil(moreButton.attributedTitle.size().width)
        moreWidth.isActive = true
        moreButton.setAccessibilityLabel(model.more)
        moreButton.setAccessibilityTitle(model.more)
        doneLabel.stringValue = model.doneLine ?? ""
        plusLabel.isHidden = model.more == nil
        moreButton.isHidden = model.more == nil
        dotLabel.isHidden = model.more == nil || model.doneLine == nil
        doneLabel.isHidden = model.doneLine == nil
        clickToChoose.isHidden = model.held || model.rows.isEmpty

        var arranged: [NSView] = views
        // A folding row keeps its place, after the view that was above it.
        for view in folding {
            let above = previous.prefix { $0 !== view }.last { a in arranged.contains { $0 === a } }
            let at = above.flatMap { a in arranged.firstIndex { $0 === a } }.map { $0 + 1 } ?? 0
            arranged.insert(view, at: at)
        }
        // No line with nothing above it.
        if let at = arranged.firstIndex(where: { ($0 as? QuickPanelRowView)?.isPutOff == true }), at > 0 {
            arranged.insert(putOffLine, at: at)
        }
        if !clickToChoose.isHidden { arranged.append(clickToChooseLine) }
        if model.more != nil || model.doneLine != nil { arranged.append(footer) }
        if arranged.map(ObjectIdentifier.init) != previous.map(ObjectIdentifier.init) {
            previous.forEach { $0.removeFromSuperview() }
            for v in arranged {
                stack.addArrangedSubview(v)
                v.widthAnchor.constraint(equalTo: stack.widthAnchor).isActive = true
            }
        }

        // The selection is the model's: its highlight snaps, and fades out only when it goes or
        // the panel keys let go (5.4).
        let was = highlighted
        let moved = selected != model.selected
        selected = model.selected
        held = model.held
        if was != highlighted, highlighted == nil, animated, let gone = was.flatMap(row(_:)), let layer = gone.layer {
            let fade = CABasicAnimation(keyPath: "backgroundColor")
            fade.fromValue = Tokens.Color.accentSelected.cgColor
            fade.toValue = gone.restColor.cgColor
            fade.duration = QuickPanelMotion.highlightFade
            fade.timingFunction = QuickPanelMotion.easing
            layer.add(fade, forKey: Self.motionKey)
            finish(after: QuickPanelMotion.highlightFade) { [weak layer] in
                layer?.removeAnimation(forKey: Self.motionKey)
            }
        }
        paintHighlights()
        settle()
        // ↑ ↓ moved the selection: its row comes into view at once, with no animation (5.8).
        // With no row drawn selected (none, or the keys let go) the list sits at its top, so the
        // event card is never cut under the separator (design pass, round 2).
        if let id = highlighted, moved || wasHeld != held, let view = row(id) {
            reveal(view)
        } else if highlighted == nil, moved || wasEmpty || wasHeld != held {
            toTop()
        }

        if model.menu != shownMenu {
            shownMenu = model.menu
            // After this command returns: a menu tracks modally.
            if let id = model.menu {
                _ = schedule(0) { [weak self] in
                    guard let self, self.shownMenu == id, let view = self.row(id) else { return }
                    self.openMenu(view, at: view.buttons["more"] ?? view)
                }
            }
        }
        if model.remind?.rowId != shownRemind {
            shownRemind = model.remind?.rowId
            if let remind = model.remind {
                _ = schedule(0) { [weak self] in
                    guard let self, self.shownRemind == remind.rowId, let view = self.row(remind.rowId) else { return }
                    self.openChoices(remind, at: view.buttons["remind"] ?? view.buttons["more"] ?? view)
                }
            }
        }
    }

    /// A new opening (5.4, R-32): the last opening's selection, growth, hover, folding rows, motions
    /// and their timers are forgotten, so its first frame shows every row at rest (live run
    /// 50623601575 found one still grown; its review, a selection's colour fading).
    func reopened() {
        finishes.values.forEach { $0() }
        finishes = [:]
        for view in folding { view.removeFromSuperview() }
        folding = []
        selected = nil
        growTimer?.cancel()
        growTimer = nil
        collapseTimers.values.forEach { $0() }
        collapseTimers = [:]
        readyToGrow = []
        readyToCollapse = []
        pointerRow = nil
        moving = false
        // A row collapsing at the close is no longer grown but still shows its second line.
        for view in rows {
            if view.grown { view.setGrown(false) }
            view.secondLine?.isHidden = true
        }
        // The opening's first draw snaps: no fold, fill or fade from what changed while closed.
        restNext = true
        for view in stack.arrangedSubviews {
            view.layer?.removeAllAnimations()
        }
        for view in rows {
            view.secondLine?.layer?.removeAllAnimations()
            view.doneCircle?.fill.removeAllAnimations()
        }
        paintHighlights()
    }

    /// The row drawn selected: the model's selection while the panel keys are held.
    private var highlighted: String? { held ? selected : nil }

    private func paintHighlights() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for view in rows {
            view.drawnSelected = view.row.id == highlighted
            let color: NSColor =
                view.row.id == highlighted ? Tokens.Color.accentSelected
                : view.row.id == pointerRow && !view.isEvent ? Tokens.Color.hover : view.restColor
            view.layer?.backgroundColor = color.cgColor
        }
        CATransaction.commit()
    }

    // MARK: Hover and growth (5.6, R-10)

    private func pointer(_ view: QuickPanelRowView, _ over: Bool) {
        guard !view.folding else { return }
        if over { pointerRow = view.row.id } else if pointerRow == view.row.id { pointerRow = nil }
        paintHighlights()
        settle()
    }

    /// Brings each row with a second line towards what it should be: grown while the pointer rests on it or
    /// while it is selected. One height change at a time; hover waits for it.
    private func settle() {
        guard !moving else { return }
        for view in rows where view.secondLine != nil {
            let id = view.row.id
            if view.grows, id == selected || id == pointerRow {
                collapseTimers.removeValue(forKey: id)?()
                readyToCollapse.remove(id)
                guard !view.grown else { continue }
                if id == selected || readyToGrow.contains(id) {
                    readyToGrow.remove(id)
                    if growTimer?.id == id {
                        growTimer?.cancel()
                        growTimer = nil
                    }
                    resize(view, grown: true)
                    if moving { return }
                } else if growTimer?.id != id {
                    growTimer?.cancel()
                    growTimer = (id, schedule(QuickPanelMotion.mailHoverDelay) { [weak self] in
                        self?.growTimer = nil
                        self?.readyToGrow.insert(id)
                        self?.settle()
                    })
                }
            } else {
                if growTimer?.id == id {
                    growTimer?.cancel()
                    growTimer = nil
                }
                readyToGrow.remove(id)
                guard view.grown else { continue }
                if readyToCollapse.contains(id) {
                    readyToCollapse.remove(id)
                    resize(view, grown: false)
                    if moving { return }
                } else if collapseTimers[id] == nil {
                    collapseTimers[id] = schedule(QuickPanelMotion.mailCollapseDelay) { [weak self] in
                        self?.collapseTimers[id] = nil
                        self?.readyToCollapse.insert(id)
                        self?.settle()
                    }
                }
            }
        }
    }

    /// Grows or collapses a row: the rows below move down, the rows above never move. With
    /// Reduce motion the height changes at once and the buttons fade in.
    private func resize(_ view: QuickPanelRowView, grown: Bool) {
        guard window != nil, !reduceMotion() else {
            view.setGrown(grown)
            if !grown { view.secondLine?.isHidden = true }
            if grown, window != nil, let line = view.secondLine?.layer {
                let fade = CABasicAnimation(keyPath: "opacity")
                fade.fromValue = 0
                fade.toValue = 1
                fade.duration = QuickPanelMotion.reducedFade
                line.add(fade, forKey: Self.motionKey)
                finish(after: QuickPanelMotion.reducedFade) { [weak line] in
                    line?.removeAnimation(forKey: Self.motionKey)
                }
            }
            reveal(view)
            return
        }
        let duration = grown ? QuickPanelMotion.mailGrow : QuickPanelMotion.mailCollapse
        moving = true
        animateHeights(duration) { view.setGrown(grown) }
        finish(after: duration) { [weak self, weak view] in
            // The buttons stay drawn while the row closes over them, then leave the tree.
            if let view, !view.grown { view.secondLine?.isHidden = true }
            self?.moving = false
            self?.settle()
        }
        reveal(view)
    }

    /// A ticked row folds to nothing in 180 ms, then leaves.
    private func fold(_ view: QuickPanelRowView) {
        view.startFolding()
        folding.append(view)
        animateHeights(QuickPanelMotion.fold) { view.setHeight(0) }
        finish(after: QuickPanelMotion.fold) { [weak self, weak view] in
            guard let self, let view else { return }
            self.folding.removeAll { $0 === view }
            view.removeFromSuperview()
        }
    }

    /// Runs `change` (a height change), lays the list out, and animates every arranged view from
    /// where it was, so the rows below move with it and the rows above, unchanged, do not.
    private func animateHeights(_ duration: TimeInterval, _ change: () -> Void) {
        let document = scroll.documentView
        document?.layoutSubtreeIfNeeded()
        let before = stack.arrangedSubviews.map { ($0, $0.layer?.position, $0.layer?.bounds) }
        change()
        document?.layoutSubtreeIfNeeded()
        for (view, position, bounds) in before {
            guard let layer = view.layer, let position, let bounds else { continue }
            var animations: [CAAnimation] = []
            if position != layer.position {
                let a = CABasicAnimation(keyPath: "position")
                a.fromValue = NSValue(point: position)
                a.toValue = NSValue(point: layer.position)
                animations.append(a)
            }
            if bounds != layer.bounds {
                let a = CABasicAnimation(keyPath: "bounds")
                a.fromValue = NSValue(rect: bounds)
                a.toValue = NSValue(rect: layer.bounds)
                animations.append(a)
            }
            guard !animations.isEmpty else { continue }
            let group = CAAnimationGroup()
            group.animations = animations
            group.duration = duration
            group.timingFunction = QuickPanelMotion.easing
            layer.add(group, forKey: Self.motionKey)
            finish(after: duration) { [weak layer] in layer?.removeAnimation(forKey: Self.motionKey) }
        }
    }

    /// The list scrolled to its first row, at once.
    func toTop() {
        layOutForScroll()
        scroll.contentView.scroll(to: .zero)
        scroll.reflectScrolledClipView(scroll.contentView)
    }

    /// Keeps a grown or newly selected row in view (5.6, 5.8), at once.
    private func reveal(_ view: QuickPanelRowView) {
        layOutForScroll()
        view.scrollToVisible(view.bounds)
        // The list's top lands on a row's edge, so no sliver of a row (the event card) stays under
        // the separator: the row cut there is wholly hidden, or wholly shown when hiding it would
        // push `view` out (design pass, round 3).
        let clip = scroll.contentView
        let y = clip.bounds.minY
        let tops = rows.filter { $0.superview != nil && !$0.isHidden }.map(\.frame.minY).sorted()
        guard !tops.contains(where: { abs($0 - y) < 0.5 }) else { return }
        let end = (scroll.documentView?.frame.height ?? 0) - clip.bounds.height
        let target = view.frame
        let edge = tops.first { $0 > y && $0 <= end + 0.5 && $0 <= target.minY + 0.5 }
            ?? tops.last { $0 < y && $0 + clip.bounds.height >= target.maxY - 0.5 }
        guard let edge else { return }
        clip.scroll(to: NSPoint(x: clip.bounds.minX, y: edge))
        scroll.reflectScrolledClipView(clip)
    }

    /// Lays out the panel, not only the rows: the list's own height may have just changed (it
    /// was hidden while empty), and a scroll against a stale height lands too far down.
    private func layOutForScroll() {
        (window?.contentView ?? scroll).layoutSubtreeIfNeeded()
    }

    /// Ends of motions still to run, so a new opening can drop the last one's (review of PR 1149).
    private var finishes: [Int: () -> Void] = [:]
    /// The next draw is an opening's first frame: drawn at rest (review of PR 1149).
    private var restNext = false
    private var finishCount = 0

    /// Runs `end` after `delay`, on the list's clock.
    private func finish(after delay: TimeInterval, _ end: @escaping @MainActor () -> Void) {
        finishCount += 1
        let n = finishCount
        finishes[n] = schedule(delay) { [weak self] in
            self?.finishes[n] = nil
            end()
        }
    }

    // MARK: Presses

    private func pressed(_ view: QuickPanelRowView, _ action: String, _ sender: NSView) {
        if action == "more" {
            // Rust hears that the menu shows, so the panel keys let go and the menu gets ↑ ↓ ↵
            // Esc (5.4); ⇧↵'s menu is Rust's own already.
            onIntent?(view.row.id, "menu_opened")
            openMenu(view, at: sender)
        } else {
            onIntent?(view.row.id, action)
        }
    }

    @objc private func morePressed() { onIntent?("more", "open") }

    @objc private func offerPressed(_ sender: NSButton) {
        guard let offer = offerView else { return }
        onIntent?(offer.rowId, sender === offer.yes ? "offer_yes" : "offer_no")
    }

    /// The ⋯ menu: Summarise in Chat, Open in HyperMe, Remind me later, Not now. Opened by a click, Rust hears
    /// `menu_opened` first; closed with no choice, it hears `menu_closed`.
    private func openMenu(_ view: QuickPanelRowView, at anchor: NSView) {
        let menu = NSMenu(title: "More")
        menu.autoenablesItems = false
        for (title, action) in [
            ("Summarise in Chat", "summarise"), ("Open in HyperMe", "open"),
            ("Remind me later", "remind"), ("Not now", "not_now"),
        ] {
            menu.addItem(menuItem(title, view.row.id, action))
        }
        let id = view.row.id
        // The model naming this menu (Rust's answer to `menu_opened`) does not open it again.
        shownMenu = id
        if !presentMenu(menu, anchor) { onIntent?(id, "menu_closed") }
    }

    /// "Remind me later" (specs/1291-alerts, R-20, R-31): Rust's choices, each with its time and its
    /// digit, Bring back now first on a put-off to-do, and Pick a day and time last. The digits need
    /// no modifier: the menu has the keyboard while it shows.
    private func openChoices(_ remind: PanelRemind, at anchor: NSView) {
        let menu = NSMenu(title: "Remind me later")
        menu.autoenablesItems = false
        if remind.bringBack { menu.addItem(menuItem("Bring back now", remind.rowId, "bring_back")) }
        for choice in remind.choices {
            menu.addItem(menuItem(
                "\(choice.label) · \(choice.at)", remind.rowId, "remind:\(choice.key)", key: "\(choice.key)"))
        }
        menu.addItem(menuItem("Pick a day and time", remind.rowId, "remind:6", key: "6"))
        if !presentMenu(menu, anchor) { onIntent?(remind.rowId, "menu_closed") }
    }

    private func menuItem(_ title: String, _ row: String, _ action: String, key: String = "") -> NSMenuItem {
        let item = NSMenuItem(title: title, action: #selector(menuChose(_:)), keyEquivalent: key)
        item.keyEquivalentModifierMask = []
        item.target = self
        item.representedObject = [row, action]
        return item
    }

    @objc private func menuChose(_ item: NSMenuItem) {
        guard let pair = item.representedObject as? [String], pair.count == 2 else { return }
        onIntent?(pair[0], pair[1])
    }
}
