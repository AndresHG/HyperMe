// The C interface of the native quick panel (spec 1049, specs/1049-quick-panel-native/
// interface.md). Plain numbers, UTF-8 bytes with their length and C function pointers: no Swift
// type crosses. Every function is called on the main thread, as `hm_bubble_*` are. The
// `hm_panel_*` names are in hyperme-platform's build.rs symbol check.
//
// STUB: the contract's symbols with no panel behind them, so the Rust side links while the panel
// is built. Replaced by the panel's controller in the same pull request.
import AppKit

/// A kind byte (1 to 11, interface.md) and UTF-8 JSON with its length.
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

@_cdecl("hm_panel_create")
public func hmPanelCreate(_ event: HmPanelEvent?, _ geometry: HmPanelGeometry?) -> Bool {
    MainActor.assumeIsolated { event != nil && geometry != nil }
}

@_cdecl("hm_panel_geometry_context")
public func hmPanelGeometryContext(_ values: UnsafePointer<Double>?, _ count: Int) {}

@_cdecl("hm_panel_open")
public func hmPanelOpen(
    _ model: UnsafePointer<UInt8>?, _ len: Int,
    _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ side: UInt8, _ parented: Bool
) {}

@_cdecl("hm_panel_update")
public func hmPanelUpdate(_ model: UnsafePointer<UInt8>?, _ len: Int) {}

@_cdecl("hm_panel_place")
public func hmPanelPlace(
    _ x: Double, _ y: Double, _ w: Double, _ h: Double, _ side: UInt8, _ hop: Bool
) {}

@_cdecl("hm_panel_close")
public func hmPanelClose(_ cause: UInt8) {}

@_cdecl("hm_panel_focus_box")
public func hmPanelFocusBox(_ on: Bool) {}
