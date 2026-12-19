# Spec 1049: the panel's interface, as slice 2 builds it

The contract between Rust and Swift for the native quick panel (section 7.2 of `spec.md`, made
exact). Slices 3 to 6 extend it; a change here changes both sides and the golden files in the same
pull request.

## The switch until slice 7

The native panel is used only when the app starts with `HYPERME_NATIVE_PANEL=1` on macOS with the
native bubble active (`quick_panel::enabled()`, read once). Otherwise everything is as before slice
2: a click on Hyper and ⌥Space open the web sheet, and a drag closes it. The rig, the end to end
job and the live job set the variable. Slice 7 makes the native panel the default and removes the
web sheet and the variable (R-17).

## Coordinates and sides

- Every frame that crosses is AppKit's: screen points, origin bottom-left of the primary screen.
  Rust converts at the boundary: `y_top_left = flip − (y + height)`, where `flip` is the primary
  screen's height (`NSScreen.screens[0].frame.maxY`), sent in the geometry context.
- Rust stores the panel's frame and Hyper's cell top-left, so a change of the primary screen's
  height makes them stale. On a screen change (`ScreensChanged`, which places or reaffirms Hyper),
  Rust reads the height again, moves its stored frames by the change (`Panel::rebase`), sends the
  new context and places the panel again (`mac::bubble_moved`).
- A side is one byte, the same as `hm_bubble_set_sheet_open`'s: 0 none, 1 UpLeft, 2 Above,
  3 UpRight, 4 DownLeft, 5 Below, 6 DownRight (`geometry::PanelSide`).

## Commands, Rust to Swift

All on the main thread (`MainActor.assumeIsolated`), like `hm_bubble_*`. Every name is in
`hyperme-platform/build.rs`'s symbol check.

| C function | Arguments | Does |
| --- | --- | --- |
| `hm_panel_create` | `event: HmPanelEvent`, `geometry: HmPanelGeometry` | Registers both callbacks. Builds nothing (R-5). Once: a second call or a null pointer returns false. |
| `hm_panel_geometry_context` | `values: *const f64`, `count: usize` | Swift copies the numbers and passes them back on every geometry call. Layout below. |
| `hm_panel_open` | `model: *const u8`, `len: usize`, `x, y, w, h: f64`, `side: u8`, `parented: bool` | Builds the panel on the first open, shows it at the frame with the model drawn in its first frame, as a child of Hyper's panel when `parented` (R-14c: not when Hyper is hidden). Emits `placed`. |
| `hm_panel_update` | `model: *const u8`, `len: usize` | Draws a new model in the next frame. |
| `hm_panel_place` | `x, y, w, h: f64`, `side: u8`, `hop: bool` | Moves it. Dropped when it arrives during a drag (AC-6a). Emits `placed`. |
| `hm_panel_close` | `cause: u8` | Hides it (ordered out, kept built), removes it as a child. Nothing runs while hidden (R-5). |
| `hm_panel_focus_box` | `on: bool` | `canBecomeKey` follows it; on: the panel becomes key and the ask field takes the cursor; off: the field lets go and the panel resigns key. |

While Hyper is dragged (`BubbleController.dragging`), every command except `hm_panel_place`
waits and runs, in order, after the drop; a place that came during the drag is dropped.

## Events, Swift to Rust

`HmPanelEvent = @convention(c) (UInt8, UnsafePointer<UInt8>?, Int) -> Void`: a kind byte and UTF-8
JSON with its length (no bytes for an event with nothing to say), decoded by `quick_panel::decode` (slice 1), which refuses unknown fields. The callback copies the bytes and returns.

| Kind | Name | JSON | Slice 2 sends it |
| --- | --- | --- | --- |
| 1 | `intent` | `{"row_id":"<row id>","action":"<action>"}` | no (slice 3) |
| 2 | `tab` | `{"n":0}` 0 To do, 1 Chat, 2 Dictations | yes, on a tab click |
| 3 | `ask_edited` | `{"text":"…"}` | no (slice 5) |
| 4 | `ask_submit` | `{"text":"…"}` | no (slice 5) |
| 5 | `ask_focus` | no bytes (length 0) | yes, a click in the ask field (a request: Rust answers with `hm_panel_focus_box`) |
| 6 | `ask_release` | no bytes (length 0) | yes, on Esc in the field or when it loses the cursor any other way (⌘Tab). Rust treats both as a release that is not Esc, so the typing guard stays; slice 5 tells Esc apart, so a second Esc closes the panel (spec 5.4) |
| 7 | `pointer_over` | `{"over":true}` | yes, on entering and leaving the panel |
| 8 | `resized` | `{"w":0,"h":0}` | no (slice 6) |
| 9 | `grip_reset` | no bytes (length 0) | no (slice 6) |
| 10 | `placed` | `{"frame":{"x":0,"y":0,"w":0,"h":0},"side":"up_left"}` (side by name: `up_left`, `above`, `up_right`, `down_left`, `below`, `down_right`) | yes, after every placement Swift applied |
| 11 | `dismissed` | no bytes (length 0) | yes, a click in another app while the panel shows |

## The geometry function

Rust exports it and passes its address to `hm_panel_create`; Swift never links it by name.

```
HmPanelGeometry = @convention(c) (
    UnsafePointer<Double>?, Int,            // the context, as last sent
    Double, Double, Double, Double,         // Hyper's frame
    Double, Double, Double, Double,         // the panel's frame now
    UInt8, Double, Double,                  // side, now (ms), last hop (ms; −1 when none)
    UnsafeMutablePointer<Double>?,          // out: x, y, w, h
    UnsafeMutablePointer<UInt8>?            // out: side
) -> UInt8                                  // 0 no change, 1 moved, 2 hopped
```

Pure: no lock, no allocation per call, wrapped in `catch_unwind`; a panic, a short context or a
number that is not finite returns 0 and writes nothing. Slice 2 builds and tests it (AC-5); slice 6
calls it from the drag loop.

The context, all `f64`: `[1 (version), flip, saved_w, saved_h, n, then n × (x, y, w, h)]`, each
screen's usable area as Rust computes it (Dock and menu-bar rules), in AppKit points.

## The model, version 1

Serde JSON; Swift decodes it with `Codable`, every field read. Golden files:
`crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperMeBubbleTests/panel-model/*.json`, inside
the Swift package, written by `quick_panel::tests::golden_model` (with `HYPERME_UPDATE_GOLDEN=1` it
rewrites them) and decoded by `QuickPanelTests::testDecodesGoldenModel`. They live in the package
because the Swift job copies only the package out of the checkout (#708) and runs only when a file
under `crates/hyperme-platform/swift/` changes (`scripts/ci-swift.sh`): a renamed field that changes
a golden file then always runs the Swift test.

Decoding is strict on both sides (unknown fields refused), with one exception: Rust's `note` is an
`Option`, which serde also accepts when the key is missing. Rust only writes the model, always
with the key (`"note": null`), so no model without it ever crosses; Swift requires the key.

```json
{
  "v": 1,
  "tab": 0,
  "tabs": [
    {"id": "tab:todo", "title": "To do", "count": 0},
    {"id": "tab:chat", "title": "Chat", "count": null},
    {"id": "tab:dictations", "title": "Dictations", "count": null}
  ],
  "rows": [],
  "empty": "Nothing to do right now",
  "note": null,
  "ask": {"placeholder": "Ask Hyper", "text": ""}
}
```

`rows` stays empty in slice 2; slice 3 defines a row. Unknown fields are refused on both sides, so
a renamed field fails the other side's test (AC-3).

## What Swift draws in slice 2

An `NSPanel` subclass titled "Quick panel": non-activating, never main, `canBecomeKey` only after
`focus_box(true)`, on every space and over full-screen apps, dark in both appearances, at Hyper's
level as its child. Inside: three tab buttons (accessibility ids `tab:todo`, `tab:chat`,
`tab:dictations`, title the tab's name, the shown one selected), To do's count (`count:todo`), the
empty line, and the ask field. Colours, sizes, spacing and radii from the generated `Tokens.swift`
(R-3). No animation yet beyond what AppKit gives (slice 6 and 7 add section 5's motion).
