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
        // Section 5's motion is slices 6 and 7; until then AppKit's own, none.
        animationBehavior = .none
        contentView = panelView
    }

    override func resignKey() {
        super.resignKey()
        onResignKey?()
    }
}

/// A tab: its name, the shown one selected (accessibility selected and value 1). Its segment in
/// the track draws the selection; the button itself has no fill.
final class QuickPanelTab: NSButton {
    var shown = false {
        didSet {
            state = shown ? .on : .off
            contentTintColor = shown ? Tokens.Color.pillLabel : Tokens.Color.pillLabelSecondary
        }
    }

    override func isAccessibilitySelected() -> Bool { shown }
}

/// The ask box's cell: the text and the placeholder centred in the box's height, inset from its
/// leading edge (#1128).
final class QuickPanelAskCell: NSTextFieldCell {
    override func drawingRect(forBounds rect: NSRect) -> NSRect {
        let r = super.drawingRect(forBounds: rect).insetBy(dx: Tokens.Space.n2, dy: 0)
        let h = cellSize(forBounds: r).height
        guard h < r.height else { return r }
        return NSRect(x: r.minX, y: r.minY + (r.height - h) / 2, width: r.width, height: h)
    }
}

/// The ask box. A click is a request to Rust (`ask_focus`); the box takes the cursor only once
/// Rust answers with `focus_box(true)` (5.4). Its own delegate, for Esc.
final class QuickPanelAskField: NSTextField, NSTextFieldDelegate {
    var mayTakeCursor: () -> Bool = { false }
    var onRequest: (() -> Void)?
    /// Esc in the box with the cursor (R-24): Rust gives the keyboard back. A second Esc, with
    /// the box let go, is the sheet keys' (slice 5).
    var onEscape: (() -> Void)?

    /// Esc reaches the field editor's delegate as `cancelOperation:`; it lets the box go only
    /// while the box may have the cursor. Any other command is the field editor's own.
    func control(_ control: NSControl, textView: NSTextView, doCommandBy commandSelector: Selector) -> Bool {
        guard commandSelector == #selector(NSResponder.cancelOperation(_:)), mayTakeCursor() else {
            return false
        }
        onEscape?()
        return true
    }

    /// Not even AppKit's first key view when the panel is ordered in takes the cursor before Rust.
    override var acceptsFirstResponder: Bool { mayTakeCursor() && super.acceptsFirstResponder }

    override func mouseDown(with event: NSEvent) {
        guard mayTakeCursor() else {
            onRequest?()
            return
        }
        super.mouseDown(with: event)
    }
}

/// The panel's content (frames A and C): the header (today's date, "Open in HyperMe ⌘↑"), the
/// tabs in a segmented track, a separator, the list, the note line with Retry, a separator, and
/// the ask box. Colours, sizes, spacing and radii from `Tokens` (R-3).
final class QuickPanelView: NSView {
    private(set) var tabButtons: [QuickPanelTab] = []
    /// A count inside each tab's segment whose model has one (`count:<tab>`); To do's in v1.
    private(set) var countLabels: [NSTextField] = []
    /// Each tab's segment in the track: the shown one is filled.
    private(set) var segments: [NSView] = []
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
        field.cell?.isScrollable = true
        field.cell?.wraps = false
        field.delegate = field
        return field
    }()
    private let tabBar = NSStackView()
    private var drawnTabs: [PanelTab] = []

    var onTab: ((Int) -> Void)?
    var onPointer: ((Bool) -> Void)?
    /// The header's "Open in HyperMe" and the note's Retry, as the list's intents.
    var onIntent: ((String, String) -> Void)?

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.backgroundColor = Tokens.Color.pillBg.cgColor
        layer?.cornerRadius = Tokens.Radius.sheet
        layer?.borderWidth = Tokens.Size.borderWidth
        layer?.borderColor = Tokens.Color.pillBorder.cgColor
        layer?.masksToBounds = true

        dateLabel.font = .systemFont(ofSize: Tokens.Text.title3, weight: .bold)
        dateLabel.textColor = Tokens.Color.pillLabel
        dateLabel.lineBreakMode = .byTruncatingTail
        dateLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        dateLabel.setAccessibilityIdentifier("date")
        openButton.contentTintColor = Tokens.Color.pillAccentText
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
        tabBar.layer?.backgroundColor = Tokens.Color.pillRaised.cgColor
        tabBar.layer?.cornerRadius = Tokens.Radius.control
        let inset = Tokens.Size.segmentInset
        tabBar.edgeInsets = NSEdgeInsets(top: inset, left: inset, bottom: inset, right: inset)
        let tabRow = NSStackView(views: [tabBar, NSView()])
        tabRow.orientation = .horizontal

        emptyLabel.font = .systemFont(ofSize: Tokens.Text.body)
        emptyLabel.textColor = Tokens.Color.pillLabelSecondary
        // At the top of the middle, on the rows' leading edge, never centred (theme rule).
        emptyLabel.alignment = .left

        askField.font = .systemFont(ofSize: Tokens.Text.body)
        askField.textColor = Tokens.Color.pillLabel
        // The fill is the layer's: the cell's own would fill only its centred text rect.
        askField.drawsBackground = false
        askField.isBordered = false
        askField.isBezeled = false
        askField.focusRingType = .none
        askField.wantsLayer = true
        askField.layer?.backgroundColor = Tokens.Color.pillRaised.cgColor
        askField.layer?.cornerRadius = Tokens.Radius.control

        rowList.setContentHuggingPriority(.defaultLow, for: .vertical)
        rowList.setContentCompressionResistancePriority(.defaultLow, for: .vertical)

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
        infoLabel.textColor = Tokens.Color.pillLabelSecondary
        infoLabel.maximumNumberOfLines = 2
        infoLabel.cell?.truncatesLastVisibleLine = true
        infoLabel.lineBreakMode = .byWordWrapping
        infoLabel.isSelectable = false
        infoLabel.setAccessibilityIdentifier("info")
        infoLabel.isHidden = true

        let separators = [separator(), separator()]
        let column = NSStackView(views: [
            header, tabRow, separators[0], emptyLabel, rowList, noteLine, infoLabel, separators[1],
            askField,
        ])
        column.orientation = .vertical
        // Centred: the separators run edge to edge, the rest sits inside the panel's inset.
        column.alignment = .centerX
        // The empty line or the rows (hugging low) take the height between the tabs and the box.
        column.distribution = .fill
        column.spacing = Tokens.Space.n3
        column.edgeInsets = NSEdgeInsets(top: Tokens.Space.n3, left: 0, bottom: Tokens.Space.n3, right: 0)
        column.setHuggingPriority(.defaultLow, for: .vertical)
        // Only the empty line or the rows take the free height; the other lines keep theirs. The
        // header has its own fixed height (`controlHeight`): a required hug as well pulled it down
        // to its tallest view (Open in HyperMe, `controlHeightSmall`), a conflict in every layout.
        for line in [tabRow, noteLine] { line.setHuggingPriority(.required, for: .vertical) }
        column.setCustomSpacing(Tokens.Space.n2, after: header)
        emptyLabel.setContentHuggingPriority(.defaultLow, for: .vertical)
        column.translatesAutoresizingMaskIntoConstraints = false
        addSubview(column)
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
            askField.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeightLarge),
            tabBar.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight + 2 * inset),
            header.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight),
        ]
        for v in [header, tabRow, rowList, noteLine, askField] as [NSView] {
            constraints.append(v.widthAnchor.constraint(equalTo: column.widthAnchor, constant: inner))
        }
        for s in separators {
            constraints.append(s.widthAnchor.constraint(equalTo: column.widthAnchor))
        }
        // Not `NSLayoutConstraint.activate`: the sources hold no call named like a focus call
        // (BubbleTests.testTheSourcesNeverTakeFocus).
        for constraint in constraints { constraint.isActive = true }

        // `.activeAlways`: hover is reported while another app is active (7.3).
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self, userInfo: nil))
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseEntered(with event: NSEvent) { onPointer?(true) }
    override func mouseExited(with event: NSEvent) { onPointer?(false) }

    /// A line across the panel, in the pill's border colour.
    private func separator() -> NSView {
        let line = NSView()
        line.wantsLayer = true
        line.layer?.backgroundColor = Tokens.Color.pillBorder.cgColor
        line.heightAnchor.constraint(equalToConstant: Tokens.Size.borderWidth).isActive = true
        return line
    }

    /// Draws `model`. The tab buttons are built again only when the tabs themselves change.
    func draw(_ model: PanelModel) {
        if model.tabs.map(\.id) != drawnTabs.map(\.id) || model.tabs.map(\.title) != drawnTabs.map(\.title)
            || model.tabs.map({ $0.count == nil }) != drawnTabs.map({ $0.count == nil })
        {
            buildTabs(model.tabs)
        }
        drawnTabs = model.tabs
        for (n, button) in tabButtons.enumerated() {
            button.shown = n == model.tab
            segments[n].layer?.backgroundColor = (n == model.tab ? Tokens.Color.pillHover : NSColor.clear).cgColor
        }
        var labels = countLabels.makeIterator()
        for tab in model.tabs {
            if let count = tab.count { labels.next()?.stringValue = String(count) }
        }
        dateLabel.stringValue = model.date
        // A read that failed says so on the red line, never "nothing to do" (7.6); the empty
        // line's place still takes the list's height, so the panel keeps its frame, header and
        // bottom bar in every state (design pass, round 2).
        emptyLabel.stringValue = model.retry ? "" : model.empty
        emptyLabel.isHidden = !model.rows.isEmpty
        rowList.isHidden = model.rows.isEmpty && model.more == nil && model.doneLine == nil
        rowList.draw(model)
        noteLabel.stringValue = model.note ?? ""
        noteLabel.toolTip = model.note
        noteLine.isHidden = model.note == nil
        placeNote(atTop: model.rows.isEmpty)
        noteLabel.isHidden = model.note == nil
        retryButton.isHidden = !model.retry
        infoLabel.stringValue = model.info ?? ""
        infoLabel.isHidden = model.info == nil
        askField.placeholderAttributedString = NSAttributedString(
            string: model.ask.placeholder,
            attributes: [
                .foregroundColor: Tokens.Color.pillLabelTertiary,
                .font: NSFont.systemFont(ofSize: Tokens.Text.body),
            ])
        // Rust's text is the box's text unless the user is typing in it.
        if askField.currentEditor() == nil { askField.stringValue = model.ask.text }
    }

    private func buildTabs(_ tabs: [PanelTab]) {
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
            segment.wantsLayer = true
            segment.layer?.cornerRadius = Tokens.Radius.small
            segment.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight).isActive = true
            if tab.count != nil {
                let label = NSTextField(labelWithString: "")
                label.font = .systemFont(ofSize: Tokens.Text.subheadline)
                label.textColor = Tokens.Color.pillLabelSecondary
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
    /// rows, under them. The empty line, without words, still takes the height below.
    private func placeNote(atTop: Bool) {
        guard let column = noteLine.superview as? NSStackView,
              let empty = column.arrangedSubviews.firstIndex(of: emptyLabel),
              let at = column.arrangedSubviews.firstIndex(of: noteLine)
        else { return }
        let inset = atTop ? Tokens.Space.n2 : 0
        noteLine.edgeInsets = NSEdgeInsets(top: 0, left: inset, bottom: 0, right: inset)
        if atTop, at != empty - 1 {
            column.insertArrangedSubview(noteLine, at: empty)
        } else if !atTop, let rows = column.arrangedSubviews.firstIndex(of: rowList), at != rows + 1 {
            column.insertArrangedSubview(noteLine, at: rows + (at < rows ? 0 : 1))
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

    @objc private func openPressed() { onIntent?("home", "open") }

    @objc private func retryPressed() { onIntent?("note", "retry") }
}
