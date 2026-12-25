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
    /// The row whose "Remind me later" choices show now, or null (specs/1291-alerts, R-20).
    var remind: PanelRemind?
    /// The row "6 Pick a day and time" asks about, or null: the ask box is its field, and its
    /// calendar shows beside the microphone (R-21).
    var pick: String?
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
    /// Chat's thread (slice 5): null on To do and Dictations.
    var chat: PanelChat?

    private enum CodingKeys: String, CodingKey, CaseIterable {
        case v, tab, date, tabs, rows, more, doneLine = "done_line", selected, offer, menu, remind, pick, held, empty, note, retry, info, ask, chat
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
        remind = try c.decode(PanelRemind?.self, forKey: .remind)
        pick = try c.decode(String?.self, forKey: .pick)
        held = try c.decode(Bool.self, forKey: .held)
        empty = try c.decode(String.self, forKey: .empty)
        note = try c.decode(String?.self, forKey: .note)
        retry = try c.decode(Bool.self, forKey: .retry)
        info = try c.decode(String?.self, forKey: .info)
        ask = try c.decode(PanelAsk.self, forKey: .ask)
        chat = try c.decode(PanelChat?.self, forKey: .chat)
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

/// Refuses a string that is not one of `known`.
private func oneOf(_ value: String, _ known: Set<String>, _ field: String) throws -> String {
    guard known.contains(value) else {
        throw PanelModelRefused(description: "\(field) \"\(value)\" is not one of \(known.sorted())")
    }
    return value
}

/// The ask box (5.5): Rust owns its text; Swift reports every edit and caret move (`ask_edited`).
struct PanelAsk: Decodable, Equatable {
    var placeholder: String
    var text: String
    /// The caret, a UTF-16 offset in `text`: where Rust inserts dictated words.
    var caret: Int
    /// `idle`, `listening`, `writing`, `working`.
    var phase: String
    /// The line under the box: "", "Listening…" or "Writing…" (`BoxPhase::line`).
    var line: String
    /// Moves with each change Rust makes to `text` on its own (dictated words, the box emptied, a
    /// failed question back), never with Swift's edits (#1163).
    var rev: Int
    /// The number of the last edit of Swift's in `text`: with a new `rev`, what was typed after it
    /// goes on `text` (#1176).
    var seen: Int

    private enum CodingKeys: String, CodingKey, CaseIterable { case placeholder, text, caret, phase, line, rev, seen }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        placeholder = try c.decode(String.self, forKey: .placeholder)
        text = try c.decode(String.self, forKey: .text)
        caret = try c.decode(Int.self, forKey: .caret)
        phase = try oneOf(c.decode(String.self, forKey: .phase), ["idle", "listening", "writing", "working"], "phase")
        line = try c.decode(String.self, forKey: .line)
        rev = try c.decode(Int.self, forKey: .rev)
        seen = try c.decode(Int.self, forKey: .seen)
    }
}

/// Chat's thread on tab 1 (5.7, slice 5).
struct PanelChat: Decodable, Equatable {
    var turns: [PanelTurn]
    /// New was pressed: Rust leaves the kept turns out (a question asked since is still sent);
    /// Swift hides New.
    var fresh: Bool
    /// A thread exists: "Older chats in HyperMe" shows, and New unless `fresh` or a turn runs.
    var thread: Bool

    private enum CodingKeys: String, CodingKey, CaseIterable { case turns, fresh, thread }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        turns = try c.decode([PanelTurn].self, forKey: .turns)
        fresh = try c.decode(Bool.self, forKey: .fresh)
        thread = try c.decode(Bool.self, forKey: .thread)
    }
}

/// One turn: the question, then the answer as plain text. Links are Rust's ranges; Swift never
/// finds a link itself and never sends a URL (the hrefs stay in Rust).
struct PanelTurn: Decodable, Equatable {
    /// `turn:<id>`, or `turn:pending` for the question still being answered. The answer's
    /// accessibility id; the question's is this + `:question`.
    var id: String
    var question: String
    /// The answer so far; a failed turn's message; null before the first words.
    var answer: String?
    /// `thinking`, `streaming`, `done`, `failed`.
    var state: String
    /// The links in `answer`, in UTF-16 offsets; `[]` on a plain turn.
    var links: [PanelLink]
    /// A mail thread's turn: plain text, no live link.
    var plain: Bool

    private enum CodingKeys: String, CodingKey, CaseIterable { case id, question, answer, state, links, plain }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        question = try c.decode(String.self, forKey: .question)
        answer = try c.decode(String?.self, forKey: .answer)
        state = try oneOf(c.decode(String.self, forKey: .state), ["thinking", "streaming", "done", "failed"], "state")
        links = try c.decode([PanelLink].self, forKey: .links)
        plain = try c.decode(Bool.self, forKey: .plain)
    }

    /// The answer is still coming: Chat follows its end (5.7).
    var running: Bool { state == "thinking" || state == "streaming" }
}

/// A link in an answer: `start` and `len` in UTF-16 code units.
struct PanelLink: Decodable, Equatable {
    var start: Int
    var len: Int

    private enum CodingKeys: String, CodingKey, CaseIterable { case start, len }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        start = try c.decode(Int.self, forKey: .start)
        len = try c.decode(Int.self, forKey: .len)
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
    /// The row's buttons, in order: `join`, `review`, `done` (the circle), `remind`, `draft`,
    /// `reply`, `more`, `retry` (a failed dictation).
    var actions: [String]
    /// The done circle drawn filled.
    var done: Bool
    /// When a put-off to-do comes back ("15:30"), drawn at the row's end, or null. Such rows are
    /// the last, under a thin line (specs/1291-alerts, R-30, R-31).
    var back: String?

    private enum CodingKeys: String, CodingKey, CaseIterable {
        case id, kind, icon, title, sender, note, soon, warn, actions, done, back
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
        back = try c.decode(String?.self, forKey: .back)
    }
}

/// The choices of "Remind me later" on a row (specs/1291-alerts, R-20): Rust's words and times;
/// "Pick a day and time" is always the last, by 6.
struct PanelRemind: Decodable, Equatable {
    var rowId: String
    /// The row is put off: Bring back now is the first.
    var bringBack: Bool
    var choices: [PanelRemindItem]

    private enum CodingKeys: String, CodingKey, CaseIterable { case rowId = "row_id", bringBack = "bring_back", choices }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        rowId = try c.decode(String.self, forKey: .rowId)
        bringBack = try c.decode(Bool.self, forKey: .bringBack)
        choices = try c.decode([PanelRemindItem].self, forKey: .choices)
    }
}

/// One choice: the digit that picks it, its words and when that is.
struct PanelRemindItem: Decodable, Equatable {
    var key: Int
    var label: String
    var at: String

    private enum CodingKeys: String, CodingKey, CaseIterable { case key, label, at }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        key = try c.decode(Int.self, forKey: .key)
        label = try c.decode(String.self, forKey: .label)
        at = try c.decode(String.self, forKey: .at)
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
