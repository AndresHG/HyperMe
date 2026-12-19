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

/// A tab: its name, the shown one selected (accessibility selected and value 1).
final class QuickPanelTab: NSButton {
    var shown = false {
        didSet {
            state = shown ? .on : .off
            layer?.backgroundColor = (shown ? Tokens.Color.pillHover : NSColor.clear).cgColor
            contentTintColor = shown ? Tokens.Color.pillLabel : Tokens.Color.pillLabelSecondary
        }
    }

    override func isAccessibilitySelected() -> Bool { shown }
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

/// The panel's content. Colours, sizes, spacing and radii from `Tokens` (R-3).
final class QuickPanelView: NSView {
    private(set) var tabButtons: [QuickPanelTab] = []
    /// A count beside each tab whose model has one (`count:<tab>`); To do's in v1.
    private(set) var countLabels: [NSTextField] = []
    let emptyLabel = NSTextField(labelWithString: "")
    /// The rows, between the tabs and the ask box (slice 3).
    let rowList = QuickPanelRowList()
    /// Shown once the panel keys let go while there are rows (5.4).
    let clickToChoose = NSTextField(labelWithString: "Click to choose")
    /// The model's red error line, at most two lines (7.6).
    let noteLabel = NSTextField(wrappingLabelWithString: "")
    /// The model's quiet line, in the secondary label colour, at most two lines (5.6).
    let infoLabel = NSTextField(wrappingLabelWithString: "")
    let askField: QuickPanelAskField = {
        let field = QuickPanelAskField()
        field.delegate = field
        return field
    }()
    private let tabBar = NSStackView()
    private var drawnTabs: [PanelTab] = []

    var onTab: ((Int) -> Void)?
    var onPointer: ((Bool) -> Void)?

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.backgroundColor = Tokens.Color.pillBg.cgColor
        layer?.cornerRadius = Tokens.Radius.sheet
        layer?.borderWidth = Tokens.Size.borderWidth
        layer?.borderColor = Tokens.Color.pillBorder.cgColor
        layer?.masksToBounds = true

        tabBar.orientation = .horizontal
        tabBar.spacing = Tokens.Space.n1
        tabBar.alignment = .centerY

        emptyLabel.font = .systemFont(ofSize: Tokens.Text.body)
        emptyLabel.textColor = Tokens.Color.pillLabelSecondary
        emptyLabel.alignment = .center

        askField.font = .systemFont(ofSize: Tokens.Text.body)
        askField.textColor = Tokens.Color.pillLabel
        askField.backgroundColor = Tokens.Color.pillRaised
        askField.drawsBackground = true
        askField.isBordered = false
        askField.focusRingType = .none
        askField.wantsLayer = true
        askField.layer?.cornerRadius = Tokens.Radius.control

        rowList.setContentHuggingPriority(.defaultLow, for: .vertical)
        rowList.setContentCompressionResistancePriority(.defaultLow, for: .vertical)

        clickToChoose.font = .systemFont(ofSize: Tokens.Text.callout)
        clickToChoose.textColor = Tokens.Color.pillLabelSecondary
        clickToChoose.setAccessibilityIdentifier("click-to-choose")
        clickToChoose.isHidden = true
        noteLabel.font = .systemFont(ofSize: Tokens.Text.callout)
        noteLabel.textColor = Tokens.Color.redText
        noteLabel.maximumNumberOfLines = 2
        noteLabel.cell?.truncatesLastVisibleLine = true
        noteLabel.lineBreakMode = .byWordWrapping
        noteLabel.isSelectable = false
        noteLabel.setAccessibilityIdentifier("note")
        noteLabel.isHidden = true
        infoLabel.font = .systemFont(ofSize: Tokens.Text.callout)
        infoLabel.textColor = Tokens.Color.pillLabelSecondary
        infoLabel.maximumNumberOfLines = 2
        infoLabel.cell?.truncatesLastVisibleLine = true
        infoLabel.lineBreakMode = .byWordWrapping
        infoLabel.isSelectable = false
        infoLabel.setAccessibilityIdentifier("info")
        infoLabel.isHidden = true

        let column = NSStackView(views: [
            tabBar, emptyLabel, rowList, clickToChoose, noteLabel, infoLabel, askField,
        ])
        column.orientation = .vertical
        column.alignment = .leading
        // The empty line or the rows (hugging low) take the height between the tabs and the box.
        column.distribution = .fill
        column.spacing = Tokens.Space.n3
        column.edgeInsets = NSEdgeInsets(
            top: Tokens.Space.n3, left: Tokens.Space.n3, bottom: Tokens.Space.n3,
            right: Tokens.Space.n3)
        column.setHuggingPriority(.defaultLow, for: .vertical)
        emptyLabel.setContentHuggingPriority(.defaultLow, for: .vertical)
        column.translatesAutoresizingMaskIntoConstraints = false
        addSubview(column)
        for constraint in [
            column.leadingAnchor.constraint(equalTo: leadingAnchor),
            column.trailingAnchor.constraint(equalTo: trailingAnchor),
            column.topAnchor.constraint(equalTo: topAnchor),
            column.bottomAnchor.constraint(equalTo: bottomAnchor),
            emptyLabel.widthAnchor.constraint(equalTo: column.widthAnchor, constant: -2 * Tokens.Space.n3),
            rowList.widthAnchor.constraint(equalTo: column.widthAnchor, constant: -2 * Tokens.Space.n3),
            noteLabel.widthAnchor.constraint(equalTo: column.widthAnchor, constant: -2 * Tokens.Space.n3),
            infoLabel.widthAnchor.constraint(equalTo: column.widthAnchor, constant: -2 * Tokens.Space.n3),
            askField.widthAnchor.constraint(equalTo: column.widthAnchor, constant: -2 * Tokens.Space.n3),
            askField.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeightLarge),
            tabBar.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight),
        ] { constraint.isActive = true }

        // `.activeAlways`: hover is reported while another app is active (7.3).
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self, userInfo: nil))
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseEntered(with event: NSEvent) { onPointer?(true) }
    override func mouseExited(with event: NSEvent) { onPointer?(false) }

    /// Draws `model`. The tab buttons are built again only when the tabs themselves change.
    func draw(_ model: PanelModel) {
        if model.tabs.map(\.id) != drawnTabs.map(\.id) || model.tabs.map(\.title) != drawnTabs.map(\.title)
            || model.tabs.map({ $0.count == nil }) != drawnTabs.map({ $0.count == nil })
        {
            buildTabs(model.tabs)
        }
        drawnTabs = model.tabs
        for (n, button) in tabButtons.enumerated() { button.shown = n == model.tab }
        var labels = countLabels.makeIterator()
        for tab in model.tabs {
            if let count = tab.count { labels.next()?.stringValue = String(count) }
        }
        emptyLabel.stringValue = model.empty
        emptyLabel.isHidden = !model.rows.isEmpty
        rowList.isHidden = model.rows.isEmpty && model.more == nil && model.doneLine == nil
        rowList.draw(model)
        clickToChoose.isHidden = model.held || model.rows.isEmpty
        noteLabel.stringValue = model.note ?? ""
        noteLabel.isHidden = model.note == nil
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
        for (n, tab) in tabs.enumerated() {
            let button = QuickPanelTab(title: tab.title, target: self, action: #selector(tabPressed(_:)))
            button.setButtonType(.pushOnPushOff)
            button.isBordered = false
            button.wantsLayer = true
            button.layer?.cornerRadius = Tokens.Radius.control
            button.font = .systemFont(ofSize: Tokens.Text.body, weight: .medium)
            button.tag = n
            button.setAccessibilityIdentifier(tab.id)
            button.setAccessibilityTitle(tab.title)
            button.heightAnchor.constraint(equalToConstant: Tokens.Size.controlHeight).isActive = true
            tabButtons.append(button)
            tabBar.addArrangedSubview(button)
            if tab.count != nil {
                let label = NSTextField(labelWithString: "")
                label.font = .systemFont(ofSize: Tokens.Text.subheadline)
                label.textColor = Tokens.Color.pillLabelSecondary
                label.setAccessibilityIdentifier(
                    "count:" + (tab.id.hasPrefix("tab:") ? String(tab.id.dropFirst(4)) : tab.id))
                countLabels.append(label)
                tabBar.addArrangedSubview(label)
            }
        }
    }

    @objc private func tabPressed(_ sender: QuickPanelTab) {
        // The button toggled itself; the shown tab is Rust's, so it is put back (R-2).
        sender.state = sender.shown ? .on : .off
        onTab?(sender.tag)
    }
}
