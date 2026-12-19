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
    var tabs: [PanelTab]
    var rows: [PanelRow]
    /// The line shown when the tab has no rows.
    var empty: String
    var note: String?
    var ask: PanelAsk

    private enum CodingKeys: String, CodingKey, CaseIterable { case v, tab, tabs, rows, empty, note, ask }

    init(from decoder: Decoder) throws {
        try refuseUnknown(decoder, CodingKeys.self)
        let c = try decoder.container(keyedBy: CodingKeys.self)
        v = try c.decode(Int.self, forKey: .v)
        guard v == 1 else { throw PanelModelRefused(description: "model version \(v), not 1") }
        tab = try c.decode(Int.self, forKey: .tab)
        tabs = try c.decode([PanelTab].self, forKey: .tabs)
        rows = try c.decode([PanelRow].self, forKey: .rows)
        empty = try c.decode(String.self, forKey: .empty)
        // `decode` of an optional still needs the key: null is read, a missing key refused.
        note = try c.decode(String?.self, forKey: .note)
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

/// A row. Slice 3 defines its fields; until then the model's rows stay empty and any row is
/// refused, so a row Rust sends before Swift reads it fails loudly instead of being skipped.
struct PanelRow: Decodable, Equatable {
    init(from decoder: Decoder) throws {
        throw PanelModelRefused(description: "rows are defined in slice 3")
    }
}
