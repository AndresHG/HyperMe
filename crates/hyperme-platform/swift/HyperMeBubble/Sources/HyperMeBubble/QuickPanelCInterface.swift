// The C interface of the native quick panel (spec 1049, specs/1049-quick-panel-native/
// interface.md). Plain numbers, UTF-8 bytes with their length and C function pointers: no Swift
// type crosses. Every function is called on the main thread, as `hm_bubble_*` are, which
// `MainActor.assumeIsolated` checks. The `hm_panel_*` names are in hyperme-platform's build.rs
// symbol check.
import AppKit

/// A kind byte (1 to 12, interface.md) and UTF-8 JSON with its length; no bytes for an event with
/// nothing to say. The bytes are valid only during the call.
public typealias HmPanelEvent = @convention(c) (UInt8, UnsafePointer<UInt8>?, Int) -> Void

/// Rust's geometry function (interface.md): context, Hyper's frame, the panel's frame, side, now,
/// last hop; out frame and side. Returns 0 no change, 1 moved, 2 hopped.
public typealias HmPanelGeometry = @convention(c) (
    UnsafePointer<Double>?, Int,
    Double, Double, Double, Double,
    Double, Double, Double, Double,
    UInt8, Double, Double,
    UnsafeMutablePointer<Double>?, UnsafeMutablePointer<UInt8>?
) -> UInt8

@MainActor var sharedPanelController: QuickPanelController?

/// Copies `len` bytes at `bytes`; nothing for a null pointer.
private func copied(_ bytes: UnsafePointer<UInt8>?, _ len: Int) -> [UInt8] {
    guard let bytes, len > 0 else { return [] }
    return Array(UnsafeBufferPointer(start: bytes, count: len))
}

/// Registers both callbacks; builds nothing (R-5). Once: a second call or a null pointer returns
/// false.
@_cdecl("hm_panel_create")
public func hmPanelCreate(_ event: HmPanelEvent?, _ geometry: HmPanelGeometry?) -> Bool {
    MainActor.assumeIsolated {
        guard sharedPanelController == nil, let event, let geometry else { return false }
        sharedPanelController = QuickPanelController(
            emit: { kind, bytes in
                // A non-null pointer even with no bytes: Rust reads a slice from it.
                var empty: UInt8 = 0
                if bytes.isEmpty {
                    withUnsafePointer(to: &empty) { event(kind, $0, 0) }
                } else {
                    bytes.withUnsafeBufferPointer { event(kind, $0.baseAddress, $0.count) }
                }
            },
            geometry: geometry)
        return true
    }
}

/// The geometry context, copied: Swift passes it back on every geometry call (slice 6).
@_cdecl("hm_panel_geometry_context")
public func hmPanelGeometryContext(_ values: UnsafePointer<Double>?, _ count: Int) {
    let values = values.map { Array(UnsafeBufferPointer(start: $0, count: max(count, 0))) } ?? []
    MainActor.assumeIsolated { sharedPanelController?.setGeometryContext(values) }
}

@_cdecl("hm_panel_open")
public func hmPanelOpen(
    _ model: UnsafePointer<UInt8>?, _ len: Int,
    _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ side: UInt8, _ parented: Bool
) {
    let model = copied(model, len)
    MainActor.assumeIsolated {
        sharedPanelController?.apply(.open(
            model: model, frame: NSRect(x: x, y: y, width: w, height: h), side: side,
            parented: parented))
    }
}

@_cdecl("hm_panel_update")
public func hmPanelUpdate(_ model: UnsafePointer<UInt8>?, _ len: Int) {
    let model = copied(model, len)
    MainActor.assumeIsolated { sharedPanelController?.apply(.update(model)) }
}

@_cdecl("hm_panel_place")
public func hmPanelPlace(
    _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ side: UInt8, _ hop: Bool
) {
    MainActor.assumeIsolated {
        sharedPanelController?.apply(.place(
            frame: NSRect(x: x, y: y, width: w, height: h), side: side, hop: hop))
    }
}

@_cdecl("hm_panel_close")
public func hmPanelClose(_ cause: UInt8) {
    MainActor.assumeIsolated { sharedPanelController?.apply(.close(cause: cause)) }
}

@_cdecl("hm_panel_focus_box")
public func hmPanelFocusBox(_ on: Bool) {
    MainActor.assumeIsolated { sharedPanelController?.apply(.focusBox(on)) }
}

/// The panel is the key window now, or becomes it at the drop of a drag of Hyper (issue 1266); false
/// while it is closed, but not while it fades out still key. A dictation's start asks it: the box
/// holds the keyboard only while its panel is key (review of PR 568, #1107).
@_cdecl("hm_panel_is_key")
public func hmPanelIsKey() -> Bool {
    MainActor.assumeIsolated { sharedPanelController?.keyOrWaiting == true }
}
