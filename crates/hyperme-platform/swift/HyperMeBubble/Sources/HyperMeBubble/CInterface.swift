// The C interface between Rust and the bubble (spec 391, design.md "The interface"). Plain
// numbers, one UTF-8 pointer and length, and C function pointers: no Swift type crosses. Every
// function is called on the main thread (Rust's wrappers take a `MainThreadMarker`), which
// `MainActor.assumeIsolated` checks. The `hm_bubble_*` names must stay global in the archive:
// hyperme-platform's build.rs fails the build otherwise (Xcode 27 keeps `@_cdecl` symbols of
// static products internal; swift-rs promotes them with rustup's llvm-objcopy).
import AppKit

/// `kind` is a `BubbleEventKind`; then x, y, width, height and the screen's display id.
public typealias HmEventCallback =
    @convention(c) (UInt8, Double, Double, Double, Double, UInt32) -> Void

/// Developer probe (AC-23): pointer x, y, the panel's new origin x, y, the timestamp of the event
/// answered and the time the panel was moved (both seconds since boot).
public typealias HmDragProbe =
    @convention(c) (Double, Double, Double, Double, Double, Double) -> Void

@MainActor var sharedController: BubbleController?

/// Creates the hidden bubble and registers the event callback. Only once: a second call, or a
/// null callback, returns false and creates nothing.
@_cdecl("hm_bubble_create")
public func hmBubbleCreate(_ callback: HmEventCallback?) -> Bool {
    MainActor.assumeIsolated {
        guard sharedController == nil, let callback else { return false }
        sharedController = BubbleController(emit: { event in
            callback(event.kind.rawValue, event.x, event.y, event.width, event.height, event.screen)
        })
        return true
    }
}

@_cdecl("hm_bubble_show")
public func hmBubbleShow(_ on: Bool) {
    MainActor.assumeIsolated { sharedController?.apply(.show(on)) }
}

/// The cell's origin in AppKit screen points (bottom-left), at once or with a glide.
@_cdecl("hm_bubble_place")
public func hmBubblePlace(_ x: Double, _ y: Double, _ glideMs: UInt32) {
    MainActor.assumeIsolated { sharedController?.apply(.place(x: x, y: y, glideMs: glideMs)) }
}

/// The hover label's text, copied before this returns; a null pointer hides it.
@_cdecl("hm_bubble_set_label")
public func hmBubbleSetLabel(_ bytes: UnsafePointer<UInt8>?, _ length: Int) {
    let text = bytes.map {
        String(decoding: UnsafeBufferPointer(start: $0, count: max(length, 0)), as: UTF8.self)
    }
    MainActor.assumeIsolated { sharedController?.apply(.label(text)) }
}

@_cdecl("hm_bubble_set_ring")
public func hmBubbleSetRing(_ on: Bool, _ breathe: Bool) {
    MainActor.assumeIsolated { sharedController?.apply(.ring(on: on, breathe: breathe)) }
}

/// What waits and is unseen (spec 391, R-12, D-16), the single most urgent kind Rust chose: 0
/// nothing, 1 task, 2 meeting, 3 a connector needs a yes, 4 other; anything else is ignored.
@_cdecl("hm_bubble_set_waiting")
public func hmBubbleSetWaiting(_ kind: UInt8) {
    guard let kind = BubbleWaitingKind(rawValue: kind) else { return }
    MainActor.assumeIsolated { sharedController?.apply(.waitingKind(kind)) }
}

/// The sheet open or closed, and its side: 0 none, 1 to 6 upLeft, above, upRight, downLeft,
/// below, downRight (`HyperPanel(raw:)`).
@_cdecl("hm_bubble_set_sheet_open")
public func hmBubbleSetSheetOpen(_ open: Bool, _ side: UInt8) {
    MainActor.assumeIsolated { sharedController?.apply(.sheetOpen(open, side: side)) }
}

/// The voice level while listening, 0 to 1 (clamped), at most 30 times a second.
@_cdecl("hm_bubble_set_level")
public func hmBubbleSetLevel(_ level: Float) {
    MainActor.assumeIsolated { sharedController?.apply(.level(level)) }
}

/// The seconds left before the dictation stops by itself (#1233), in place of the bars; 0 is none.
@_cdecl("hm_bubble_set_countdown")
public func hmBubbleSetCountdown(_ left: UInt8) {
    MainActor.assumeIsolated { sharedController?.apply(.countdown(left)) }
}

/// Off while nobody can see Hyper: the Mac asleep, locked or its displays off (spec 1276, R-4). Hyper
/// then rests, as while hidden. A dictation draws its pill all the same (R-1).
@_cdecl("hm_bubble_set_awake")
public func hmBubbleSetAwake(_ on: Bool) {
    MainActor.assumeIsolated { sharedController?.apply(.awake(on)) }
}

/// 0 idle, 1 listening, 2 working, 3 done, 4 error, 5 hands-free; anything else is ignored. While it
/// records, the black pill's rectangle from the cell's bottom-left corner (spec 1364); no width is no
/// pill.
@_cdecl("hm_bubble_set_activity")
public func hmBubbleSetActivity(
    _ activity: UInt8, _ x: Double, _ y: Double, _ width: Double, _ height: Double
) {
    guard let activity = BubbleActivity(rawValue: activity) else { return }
    MainActor.assumeIsolated { 
        let pill = width > 0 ? NSRect(x: x, y: y, width: width, height: height) : nil
        sharedController?.apply(.activity(activity, pill: pill))
    }
}

/// The gate's drag probe (developer builds that ask for it); null turns it off.
@_cdecl("hm_bubble_set_drag_probe")
public func hmBubbleSetDragProbe(_ probe: HmDragProbe?) {
    MainActor.assumeIsolated {
        sharedController?.dragProbe = probe.map { probe in
            { pointer, origin, eventTime in
                probe(
                    pointer.x, pointer.y, origin.x, origin.y, eventTime,
                    ProcessInfo.processInfo.systemUptime)
            }
        }
    }
}

/// The gate's focus checks (AC-23): bit 0 the bubble's panel is key, bit 1 HyperMe is the active
/// app, bit 2 any HyperMe window is key.
@_cdecl("hm_bubble_focus")
public func hmBubbleFocus() -> UInt8 {
    MainActor.assumeIsolated {
        var bits: UInt8 = 0
        if sharedController?.panel.isKeyWindow == true { bits |= 1 }
        if NSApplication.shared.isActive { bits |= 2 }
        if NSApplication.shared.keyWindow != nil { bits |= 4 }
        return bits
    }
}

/// Whether the black pill draws a dictation (spec 1364, R-19); false is the glass one.
@_cdecl("hm_bubble_black_pill")
public func hmBubbleBlackPill() -> Bool { dictationLook == .black }
