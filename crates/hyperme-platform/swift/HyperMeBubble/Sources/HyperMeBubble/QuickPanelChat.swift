// Chat in the native quick panel (spec 1049, slice 5: 5.7, R-2): the thread's turns as plain text,
// the question then the answer, as the web sheet's Chat tab draws them (`ChatTurn.svelte`). Links
// are Rust's ranges, never found here, and a click on one sends its number, never a URL. Swift
// owns only the scrolling: it opens at the end, follows an answer that is still coming unless the
// user scrolled up, and otherwise keeps where the user put it.
import AppKit

/// Plain text drawn by its own TextKit stack: it wraps at `wrapWidth`, is neither selectable nor
/// editable (no cursor, no selection), and maps a point to a UTF-16 offset for the link hit-test.
final class QuickPanelTextBlock: NSView {
    private let storage = NSTextStorage()
    private let layoutManager = NSLayoutManager()
    private let container = NSTextContainer(size: NSSize(width: 0, height: CGFloat.greatestFiniteMagnitude))
    /// The links drawn, each with its number in the model's `links`, in UTF-16 ranges.
    private(set) var links: [(n: Int, range: NSRange)] = []
    /// The width the text wraps at; the chat view sets it to the turns' width before layout.
    var wrapWidth: CGFloat = 0 {
        didSet {
            guard wrapWidth != oldValue else { return }
            invalidateIntrinsicContentSize()
            needsDisplay = true
        }
    }
    /// A click on the block, with its mouse-down and its mouse-up, told on the mouse-up as a
    /// button acts; nil sends nothing (a question).
    var onClick: ((QuickPanelTextBlock, NSEvent, NSEvent) -> Void)?
    /// The mouse-down of the press under way, until its mouse-up.
    private var down: NSEvent?

    override var isFlipped: Bool { true }

    init() {
        super.init(frame: .zero)
        container.lineFragmentPadding = 0
        layoutManager.addTextContainer(container)
        storage.addLayoutManager(layoutManager)
        translatesAutoresizingMaskIntoConstraints = false
        setContentHuggingPriority(.required, for: .vertical)
        setContentCompressionResistancePriority(.required, for: .vertical)
        setAccessibilityElement(true)
        setAccessibilityRole(.staticText)
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    var text: String { storage.string }
    /// The colour of the text's first character: what the turn's state draws it in.
    var textColor: NSColor? {
        storage.length == 0 ? nil : storage.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? NSColor
    }

    /// Draws `text` in `font` and `color`; `links` (UTF-16, numbered in the model's order) in the
    /// accent text colour, underlined. A range outside the text is not drawn.
    func set(_ text: String, font: NSFont, color: NSColor, links: [PanelLink] = []) {
        let length = (text as NSString).length
        self.links = links.enumerated().compactMap { n, link in
            guard link.start >= 0, link.len > 0, link.start + link.len <= length else { return nil }
            return (n, NSRange(location: link.start, length: link.len))
        }
        let drawn = NSMutableAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
        for link in self.links {
            drawn.addAttributes([
                .foregroundColor: Tokens.Color.pillAccentText,
                .underlineStyle: NSUnderlineStyle.single.rawValue,
            ], range: link.range)
        }
        setAccessibilityLabel(text)
        setAccessibilityValue(text)
        guard !drawn.isEqual(to: storage) else { return }
        storage.setAttributedString(drawn)
        invalidateIntrinsicContentSize()
        needsDisplay = true
        window?.invalidateCursorRects(for: self)
    }

    private func laidOut() {
        let width = wrapWidth > 0 ? wrapWidth : CGFloat.greatestFiniteMagnitude
        if container.size.width != width { container.size = NSSize(width: width, height: .greatestFiniteMagnitude) }
        layoutManager.ensureLayout(for: container)
    }

    override var intrinsicContentSize: NSSize {
        laidOut()
        let height = storage.length == 0 ? 0 : ceil(layoutManager.usedRect(for: container).height)
        return NSSize(width: NSView.noIntrinsicMetric, height: height)
    }

    override func draw(_ dirtyRect: NSRect) {
        laidOut()
        let glyphs = layoutManager.glyphRange(for: container)
        layoutManager.drawBackground(forGlyphRange: glyphs, at: .zero)
        layoutManager.drawGlyphs(forGlyphRange: glyphs, at: .zero)
    }

    /// The UTF-16 offset of the character drawn under `point` (the view's flipped coordinates),
    /// or nil past the end of a line or of the text.
    func characterIndex(at point: NSPoint) -> Int? {
        laidOut()
        guard layoutManager.numberOfGlyphs > 0 else { return nil }
        var fraction: CGFloat = 0
        let glyph = layoutManager.glyphIndex(for: point, in: container, fractionOfDistanceThroughGlyph: &fraction)
        let box = layoutManager.boundingRect(forGlyphRange: NSRange(location: glyph, length: 1), in: container)
        guard box.contains(point) else { return nil }
        return layoutManager.characterIndexForGlyph(at: glyph)
    }

    /// The number of the link drawn under `point`, or nil.
    func link(at point: NSPoint) -> Int? {
        guard let i = characterIndex(at: point) else { return nil }
        return links.first { NSLocationInRange(i, $0.range) }?.n
    }

    /// Where a character is drawn, in the view's flipped coordinates.
    func rect(of range: NSRange) -> NSRect {
        laidOut()
        let glyphs = layoutManager.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
        return layoutManager.boundingRect(forGlyphRange: glyphs, in: container)
    }

    /// The hand only over a link that opens the browser (DESIGN.md, "Cursor").
    override func resetCursorRects() {
        laidOut()
        for link in links {
            let glyphs = layoutManager.glyphRange(forCharacterRange: link.range, actualCharacterRange: nil)
            layoutManager.enumerateEnclosingRects(
                forGlyphRange: glyphs, withinSelectedGlyphRange: NSRange(location: NSNotFound, length: 0),
                in: container
            ) { [self] rect, _ in addCursorRect(rect, cursor: .pointingHand) }
        }
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) { down = event }

    override func mouseUp(with event: NSEvent) {
        guard let down else { return }
        self.down = nil
        onClick?(self, down, event)
    }
}

/// One turn: the question in semibold, then the answer ("Thinking…" until its first words, a
/// failed one's message in the warning colour), and a line under it, as `ChatTurn.svelte`.
final class QuickPanelTurnView: NSStackView {
    private(set) var turn: PanelTurn
    let question = QuickPanelTextBlock()
    let answer = QuickPanelTextBlock()
    private let line = CALayer()
    var onIntent: ((String, String) -> Void)?

    init(_ turn: PanelTurn) {
        self.turn = turn
        super.init(frame: .zero)
        orientation = .vertical
        alignment = .leading
        spacing = Tokens.Space.n1
        edgeInsets = NSEdgeInsets(top: Tokens.Space.n3, left: 0, bottom: Tokens.Space.n3, right: 0)
        translatesAutoresizingMaskIntoConstraints = false
        addArrangedSubview(question)
        addArrangedSubview(answer)
        for block in [question, answer] {
            block.widthAnchor.constraint(equalTo: widthAnchor).isActive = true
        }
        // The line under the turn, in the pill's border colour.
        wantsLayer = true
        line.backgroundColor = Tokens.Color.pillBorder.cgColor
        layer?.addSublayer(line)
        answer.onClick = { [weak self] block, down, up in self?.clicked(block, down, up) }
        draw()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override var isFlipped: Bool { true }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        line.frame = CGRect(
            x: 0, y: bounds.height - Tokens.Size.borderWidth, width: bounds.width, height: Tokens.Size.borderWidth)
        CATransaction.commit()
    }

    func update(_ new: PanelTurn) {
        guard new != turn else { return }
        turn = new
        draw()
    }

    /// The words the answer shows, and their colour.
    private func draw() {
        let body = NSFont.systemFont(ofSize: Tokens.Text.body)
        question.set(
            turn.question, font: .systemFont(ofSize: Tokens.Text.body, weight: .semibold), color: Tokens.Color.pillLabel)
        question.setAccessibilityIdentifier(turn.id + ":question")
        answer.setAccessibilityIdentifier(turn.id)
        let words = turn.answer ?? ""
        if turn.state == "failed" {
            answer.set(words.isEmpty ? "The answer failed" : words, font: body, color: Tokens.Color.orangeText)
        } else if turn.running && words.isEmpty {
            answer.set("Thinking…", font: body, color: Tokens.Color.pillLabelSecondary)
        } else {
            answer.set(words, font: body, color: Tokens.Color.pillLabel, links: turn.plain ? [] : turn.links)
        }
    }

    /// A click on the answer, on its mouse-up as a button acts: pressed and released on the same
    /// link, `open` with its number; pressed elsewhere on a finished answer and released inside
    /// it, `copy`; on an answer still coming or failed, nothing. A press dragged out first sends
    /// nothing. Rust decides what each does (R-2). Only the first click of a double-click counts.
    private func clicked(_ block: QuickPanelTextBlock, _ down: NSEvent, _ up: NSEvent) {
        guard down.clickCount <= 1 else { return }
        let pressed = block.convert(down.locationInWindow, from: nil)
        let released = block.convert(up.locationInWindow, from: nil)
        guard block.bounds.contains(released) else { return }
        if let n = block.link(at: pressed) {
            if block.link(at: released) == n {
                onIntent?("\(turn.id)/link:\(n)", "open")
            }
        } else if turn.state == "done" {
            onIntent?(turn.id, "copy")
        }
    }
}

/// Chat's list: the turns, then "Older chats in HyperMe" and New on one line, in a scroll view.
final class QuickPanelChatView: NSView {
    /// How far above the end the list still counts as at its end, so it follows (5.7).
    static let followSlack: CGFloat = 4

    let scroll = NSScrollView()
    let stack = QuickPanelFlippedStack()
    let olderButton = quickPanelButton("Older chats in HyperMe", style: .quiet)
    let newButton = quickPanelButton("New", style: .raised)
    let linksLine = NSStackView()
    private(set) var turns: [QuickPanelTurnView] = []
    var onIntent: ((String, String) -> Void)?

    override init(frame: NSRect) {
        super.init(frame: frame)
        stack.orientation = .vertical
        stack.alignment = .leading
        stack.spacing = 0
        let inset = Tokens.Space.n2
        stack.edgeInsets = NSEdgeInsets(top: 0, left: inset, bottom: Tokens.Space.n2, right: inset)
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

        olderButton.contentTintColor = Tokens.Color.pillAccentText
        olderButton.alignment = .left
        olderButton.target = self
        olderButton.action = #selector(olderPressed)
        olderButton.setAccessibilityIdentifier("chat:older")
        newButton.target = self
        newButton.action = #selector(newPressed)
        newButton.setAccessibilityIdentifier("chat:new")
        linksLine.orientation = .horizontal
        linksLine.alignment = .centerY
        linksLine.spacing = Tokens.Space.n2
        let gap = NSView()
        gap.setContentHuggingPriority(.init(1), for: .horizontal)
        for v in [olderButton, gap, newButton] { linksLine.addArrangedSubview(v) }
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    func turn(_ id: String) -> QuickPanelTurnView? { turns.first { $0.turn.id == id } }

    /// The text wraps at the turns' width: a width that changed lays the list out again, with
    /// the turns' new heights.
    override func layout() {
        super.layout()
        if fitWidths() { needsLayout = true }
    }

    /// Sets the width each turn's text wraps at; true when one changed.
    @discardableResult
    private func fitWidths() -> Bool {
        let width = max(scroll.contentView.bounds.width - stack.edgeInsets.left - stack.edgeInsets.right, 0)
        var changed = false
        for view in turns {
            for block in [view.question, view.answer] where block.wrapWidth != width {
                block.wrapWidth = width
                changed = true
            }
        }
        return changed
    }

    /// The list is at its end, give or take `followSlack`.
    var atEnd: Bool {
        let height = scroll.documentView?.frame.height ?? 0
        return height - scroll.contentView.bounds.maxY <= Self.followSlack
    }

    /// The draw asked to end at the newest turn; `settle` does it once the panel's other lines
    /// (the note, the phase line, the box's height) have their size.
    private var endNext = false

    /// Draws `chat`. `toEnd`: an opening or a switch to Chat, which starts at the newest turn.
    /// Otherwise the list follows its end while an answer is coming (or just finished), if it was
    /// at its end, and keeps the user's place in every other case (5.7). `settle` scrolls.
    func draw(_ chat: PanelChat, toEnd: Bool) {
        let follow = atEnd && (turns.contains { $0.turn.running } || chat.turns.contains { $0.running })
        // A question the owner just sent shows, wherever he had scrolled (review of PR 1160).
        let asked = chat.turns.contains { $0.id == "turn:pending" } && !turns.contains { $0.turn.id == "turn:pending" }
        // Drawn as sent: Rust leaves the kept turns out after New (R-2).
        let shown = chat.turns
        var old = Dictionary(turns.map { ($0.turn.id, $0) }, uniquingKeysWith: { a, _ in a })
        turns = shown.map { turn in
            if let view = old.removeValue(forKey: turn.id) {
                view.update(turn)
                return view
            }
            let view = QuickPanelTurnView(turn)
            view.onIntent = { [weak self] row, action in self?.onIntent?(row, action) }
            return view
        }
        newButton.isHidden = chat.fresh || shown.contains { $0.running }
        let arranged: [NSView] = turns + (chat.thread ? [linksLine] : [])
        if arranged.map(ObjectIdentifier.init) != stack.arrangedSubviews.map(ObjectIdentifier.init) {
            stack.arrangedSubviews.forEach { $0.removeFromSuperview() }
            for v in arranged {
                stack.addArrangedSubview(v)
                v.widthAnchor.constraint(
                    equalTo: stack.widthAnchor, constant: -stack.edgeInsets.left - stack.edgeInsets.right
                ).isActive = true
            }
        }
        // The first question starts where a tab's first line does (the column already leaves
        // 12 pt under the separator); the others 12 pt under the line above them.
        for (n, view) in turns.enumerated() {
            view.edgeInsets.top = n == 0 ? 0 : Tokens.Space.n3
        }
        // "Older chats" and New 12 pt under the last turn's line, as the web's `.chat-links`
        // margin; a stack does not keep an arranged view's own top inset.
        if let last = turns.last, chat.thread { stack.setCustomSpacing(Tokens.Space.n3, after: last) }
        endNext = endNext || toEnd || follow || asked
    }

    /// Ends a draw: scrolled to the end if it asked to be.
    func settle() {
        guard endNext else { return }
        endNext = false
        toTheEnd()
    }

    /// The list scrolled to its end, at once (5.8: scrolling never animates).
    func toTheEnd() {
        let root = window?.contentView ?? self
        root.layoutSubtreeIfNeeded()
        // New turns learn their width in that pass; their heights need one more.
        if fitWidths() { root.layoutSubtreeIfNeeded() }
        let clip = scroll.contentView
        let height = scroll.documentView?.frame.height ?? 0
        clip.scroll(to: NSPoint(x: clip.bounds.minX, y: max(0, height - clip.bounds.height)))
        scroll.reflectScrolledClipView(clip)
    }

    @objc private func olderPressed() { onIntent?("chat", "older") }

    @objc private func newPressed() { onIntent?("chat", "new") }
}
