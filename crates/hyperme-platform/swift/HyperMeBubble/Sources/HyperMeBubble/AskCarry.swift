import Foundation

/// The ask box's text while Rust has changed it and the box has edits Rust had not read (#1176):
/// every character of either side in its order, so each edit goes where it was made, in the text
/// it was made on, and the result is Rust's text with those edits in it.
struct AskCarry {
    private enum From { case both, typed, rust }
    /// A UTF-16 unit; `shown` is false for one Rust took away. All but `rust` ones are in the
    /// box's text.
    private struct Unit {
        let code: UInt16
        let from: From
        var shown = true
    }

    private var units: [Unit]
    /// The box's text and caret after the last edit put in.
    private var box: [UInt16]
    private var caret: Int

    /// `base`, the box's text as Rust last read it, and what Rust made of it, `rust`, with its
    /// caret at `caret`.
    init(base: String, rust: String, caret: Int) {
        box = Array(base.utf16)
        self.caret = box.count
        let new = Array(rust.utf16)
        let (at, removed, added) = Self.change(box, new, caret: caret)
        units = box.enumerated().map { i, code in
            Unit(code: code, from: .both, shown: i < at || i >= at + removed)
        }
        units.insert(contentsOf: added.map { Unit(code: $0, from: .rust) }, at: at + removed)
    }

    /// The box's next text and caret, after one more edit or caret move.
    mutating func edit(_ text: String, caret: Int) {
        let new = Array(text.utf16)
        let (at, removed, added) = Self.change(box, new, caret: caret)
        for _ in 0..<removed { units.remove(at: place(at + 1) - 1) }
        units.insert(contentsOf: added.map { Unit(code: $0, from: .typed) }, at: place(at))
        box = new
        self.caret = min(max(caret, 0), new.count)
    }

    /// Rust's text with the edits in it, and the caret where typing goes on. Typed letters and
    /// words Rust put in that meet get a space between them.
    var result: (text: String, caret: Int) {
        var out: [UInt16] = []
        var at = 0
        let end = place(caret)
        var last: Unit?
        for (i, unit) in units.enumerated() where unit.shown {
            if let last, last.from != .both, unit.from != .both, last.from != unit.from,
               !Self.space(last.code), !Self.space(unit.code) {
                out.append(32)
            }
            out.append(unit.code)
            if i < end { at = out.count }
            last = unit
        }
        return (String(decoding: out, as: UTF16.self), at)
    }

    /// The place in `units` just after the box's first `n` characters.
    private func place(_ n: Int) -> Int {
        var left = n
        for (i, unit) in units.enumerated() where unit.from != .rust {
            if left == 0 { break }
            left -= 1
            if left == 0 { return i + 1 }
        }
        return 0
    }

    private static func space(_ code: UInt16) -> Bool {
        Unicode.Scalar(code).map(CharacterSet.whitespacesAndNewlines.contains) ?? false
    }

    /// The change from `old` to `new`, whose caret is at `caret`: the text after the caret is the
    /// same as far as it can be, as after typing, deleting or putting words in. Never splits a
    /// character of two units.
    private static func change(_ old: [UInt16], _ new: [UInt16], caret: Int) -> (at: Int, removed: Int, added: ArraySlice<UInt16>) {
        var after = 0
        let most = min(old.count, new.count - min(max(caret, 0), new.count))
        while after < most, old[old.count - after - 1] == new[new.count - after - 1] { after += 1 }
        if after > 0, UTF16.isTrailSurrogate(old[old.count - after]) { after -= 1 }
        var at = 0
        while at < min(old.count, new.count) - after, old[at] == new[at] { at += 1 }
        if at > 0, UTF16.isLeadSurrogate(old[at - 1]) { at -= 1 }
        return (at, old.count - after - at, new[at..<(new.count - after)])
    }
}
