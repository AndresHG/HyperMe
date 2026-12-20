// The quick panel's model, version 1 (spec 1049, interface.md "The model, version 1"): what Rust
// sends with `hm_panel_open` and `hm_panel_update`, as serde JSON. Every field is read, and an
// unknown or missing field is refused, as Rust's side refuses them, so a field renamed on one
// side fails the other side's test (AC-3). Golden files: Tests/HyperMeBubbleTests/panel-model/.
import Foundation

/// A key the model does not know, or the wrong version.
struct PanelModelRefused: Error, CustomStringConvertible {
    let description: String
}

/// Any key, to list every key an object holds; Swift's `Codable` skips unknown keys by itself.
private struct AnyKey: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }
    init(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
}

/// Refuses an object with a key that is not one of `Keys`.
private func refuseUnknown<Keys: CodingKey & CaseIterable>(_ decoder: Decoder, _: Keys.Type) throws {
    let known = Set(Keys.allCases.map(\.stringValue))
    let unknown = try decoder.container(keyedBy: AnyKey.self).allKeys.map(\.stringValue)
        .filter { !known.contains($0) }
    guard unknown.isEmpty else {
        throw PanelModelRefused(description: "unknown fields: \(unknown.sorted())")
    }
}

struct PanelModel: Decodable, Equatable {
    var v: Int
    /// The tab shown: 0 To do, 1 Chat, 2 Dictations.
    var tab: Int
    /// The header's date, "Thursday 17 December", as Rust wrote it (Swift formats no date); ""
    /// draws none.
    var date: String
    var tabs: [PanelTab]
    var rows: [PanelRow]
    /// "n more in HyperMe" under the rows, or null.
    var more: String?
    /// "n done", today's done tasks folded into one line, or null.
    var doneLine: String?
    /// The selected row's id (Rust owns the selection; hover is Swift's), or null.
    var selected: String?
    /// The GitHub offer shown under its row, or null.
    var offer: PanelOffer?
    /// A row whose ⋯ menu shows now (⇧↵ on a selected mail row), or null.
    var menu: String?
    /// True while the panel keys are held (5.4); false once a key typed elsewhere released them.
    var held: Bool
    /// The line shown when the tab has no rows.
    var empty: String
    /// The red error line under the rows (up to two lines), or null.
    var note: String?
    /// The note says To do could not be read: Retry shows beside it (7.6). A failed action's
    /// note has none.
    var retry: Bool
    /// The quiet line under the rows, in the secondary label colour ("The GitHub issue is still
    /// closed." after ⌘Z took back a tick whose issue the offer's Yes closed), or null.
    var info: String?
    var ask: PanelAsk

    private enum CodingKeys: String, CodingKey, CaseIterable {
        case v, tab, date, tabs, rows, more, doneLine = "done_line", selected, offer, menu, held, empty, note, retry, info, ask
    }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        v = try c.decode(Int.self, forKey: .v)
        guard v == 1 else { throw PanelModelRefused(description: "model version \(v), not 1") }
        tab = try c.decode(Int.self, forKey: .tab)
        date = try c.decode(String.self, forKey: .date)
        tabs = try c.decode([PanelTab].self, forKey: .tabs)
        rows = try c.decode([PanelRow].self, forKey: .rows)
        // `decode` of an optional still needs the key: null is read, a missing key refused.
        more = try c.decode(String?.self, forKey: .more)
        doneLine = try c.decode(String?.self, forKey: .doneLine)
        selected = try c.decode(String?.self, forKey: .selected)
        offer = try c.decode(PanelOffer?.self, forKey: .offer)
        menu = try c.decode(String?.self, forKey: .menu)
        held = try c.decode(Bool.self, forKey: .held)
        empty = try c.decode(String.self, forKey: .empty)
        note = try c.decode(String?.self, forKey: .note)
        retry = try c.decode(Bool.self, forKey: .retry)
        info = try c.decode(String?.self, forKey: .info)
        ask = try c.decode(PanelAsk.self, forKey: .ask)
    }

    /// Decodes the UTF-8 JSON Rust sent.
    static func decode(_ bytes: [UInt8]) throws -> PanelModel {
        try JSONDecoder().decode(PanelModel.self, from: Data(bytes))
    }
}

struct PanelTab: Decodable, Equatable {
    /// The accessibility id: `tab:todo`, `tab:chat`, `tab:dictations`.
    var id: String
    var title: String
    /// The count beside the name; null shows none.
    var count: Int?

    private enum CodingKeys: String, CodingKey, CaseIterable { case id, title, count }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        title = try c.decode(String.self, forKey: .title)
        count = try c.decode(Int?.self, forKey: .count)
    }
}

struct PanelAsk: Decodable, Equatable {
    var placeholder: String
    var text: String

    private enum CodingKeys: String, CodingKey, CaseIterable { case placeholder, text }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        placeholder = try c.decode(String.self, forKey: .placeholder)
        text = try c.decode(String.self, forKey: .text)
    }
}

/// A row of To do (slice 3) or Dictations (slice 4; slice 5 adds the turn kind). Every field is
/// always written; null where the row has none.
struct PanelRow: Decodable, Equatable {
    /// `<kind>:<id>`; the row's accessibility id is `row:` + this.
    var id: String
    /// `event`, `waiting`, `task`, `mail`, `dictation`.
    var kind: String
    /// The source icon: `calendar`, `approval`, `draft`, `rolled`, `dictionary`, `proposals`,
    /// `you`, `github`, `linear`, `mail`, `dictation`, `other`.
    var icon: String
    var title: String
    /// A mail row's sender, drawn "Sender · Subject".
    var sender: String?
    /// The short text on the right ("09:30", "due 16:00"), or null; the event card's time.
    var note: String?
    /// The event card's line under its title ("in 1 h 30 min"), or null.
    var soon: String?
    /// The note is a warning (a task due today or overdue): drawn in the warning colour. On a
    /// dictation, it failed: its title is drawn in the warning colour instead.
    var warn: Bool
    /// The row's buttons, in order: `join`, `review`, `done` (the circle), `draft`, `reply`, `more`,
    /// `retry` (a failed dictation).
    var actions: [String]
    /// The done circle drawn filled.
    var done: Bool

    private enum CodingKeys: String, CodingKey, CaseIterable {
        case id, kind, icon, title, sender, note, soon, warn, actions, done
    }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        kind = try c.decode(String.self, forKey: .kind)
        icon = try c.decode(String.self, forKey: .icon)
        title = try c.decode(String.self, forKey: .title)
        sender = try c.decode(String?.self, forKey: .sender)
        note = try c.decode(String?.self, forKey: .note)
        soon = try c.decode(String?.self, forKey: .soon)
        warn = try c.decode(Bool.self, forKey: .warn)
        actions = try c.decode([String].self, forKey: .actions)
        done = try c.decode(Bool.self, forKey: .done)
    }
}

/// The GitHub or Linear offer shown in its row's note place: Rust's short form ("Close #350 in
/// GitHub?") and the full question for VoiceOver and the tooltip.
struct PanelOffer: Decodable, Equatable {
    var rowId: String
    var question: String
    /// "Close AndresHG/HyperMe#350 in GitHub too?"
    var full: String
    /// ↵ may answer it now: Yes shows the "⏎" hint only then.
    var keys: Bool

    private enum CodingKeys: String, CodingKey, CaseIterable { case rowId = "row_id", question, full, keys }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        rowId = try c.decode(String.self, forKey: .rowId)
        question = try c.decode(String.self, forKey: .question)
        full = try c.decode(String.self, forKey: .full)
        keys = try c.decode(Bool.self, forKey: .keys)
    }
}
