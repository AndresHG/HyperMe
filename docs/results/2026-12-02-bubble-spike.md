# Bubble spike (spec 391, slice 1), 2026-12-02

- Machine: MacBookPro18,3, Apple M1 Pro, macOS 26.6.2, built-in display 1512 × 982 pt
- Build: branch `feat/391-bubble-hooks`, debug, a test copy (`HyperMe Dev` data folder)
- Tool: `HYPERME_SPIKE_391=<log>` (`app/src-tauri/src/spike391.rs`): the bead with no dictation,
  native hooks from `crates/hyperme-platform/src/bubble.rs`, one JSON line per observation. The
  run used the tool as it was at commit 5b5c697; when spec 391 moved the bubble to a native panel,
  the bead's hover, click, drag and cursor probes were taken out and the sheet's grip, menu and
  focus probes kept
- Run: one copy, about 7 minutes, stopped by its pid; the owner made the gestures with the
  pointer while TextEdit or the Claude app was frontmost (computer use cannot press on a
  menu-bar-only app's window)

## Focus (R-2, R-42)

| Check | Count | HyperMe became active | Panel became key | Front app changed by it |
| --- | --- | --- | --- | --- |
| Hover enter and exit (tracking area, active always) | 83 / 83 | 0 | 0 | 0 |
| Click on the bead (caught on mouse-down, taken from the page) | 7 | 0 | 0 | 0 |
| Window drag from the kept mouse-down | 7 | 0 | 0 | 0 |
| Right-click menu (the menu-bar menu, `popUpMenuPositioningItem`) | 2 | 0 | 0 | 0 |
| Native resize loop from the grip | 8 | 0 | 0 | 0 |
| Focus snapshots taken (at the event and 300 ms later) | 388 | 0 | 0 | — |

The only app activations logged were the owner's own switches (Claude, a browser) and an
updater of another app.

## Presses

| Measure | Value |
| --- | --- |
| Clicks seen (press under 4 pt), held | 0.2 to 167 ms |
| Clicks missed | 0 |
| Mouse-up with no mouse-down seen | 0 |
| Drags started by `performWindowDragWithEvent` after the press | 7 of 7 |
| Mouse-down to drag start | 16.5 to 49.8 ms |
| Movement at drag start | 4.1 to 29.6 pt |
| Drags that moved the panel | 7 of 7 |
| Drags that macOS tiled (panel set to 1008 × 876 pt) | 1 of 7 |
| Grip presses seen | 8 of 8 |
| Page pointer events from grip presses (down / up) | 0 / 0 |
| Page pointer events from clicks on the sheet (down / up / click) | 9 / 9 / 9 |

## Resize loop (8 resizes, 1,544 pointer events)

| Measure | Value |
| --- | --- |
| Pointer event to panel frame set, median | 3.3 ms |
| 95th percentile | 5.6 ms |
| Slowest | 37.6 ms |
| Grip corner off the pointer after the frame was set, above the 200 pt test floor (582 events) | 99th percentile 0 pt, worst 4.7 pt |
| Frames set per second (the pointer's event rate) | 43 to 78 |
| Page reflows per second (ResizeObserver) | 11 to 30 |
| Page animation frames per second (requestAnimationFrame) | 30 |
| Frame set to page reflow at that width, median | 14 ms |
| 90th percentile | 31 ms |
| Frame sizes the page skipped (coalesced) | 667 of 1,544 |

## Resize cursor while another app is in front

| Measure | Value |
| --- | --- |
| Times the pointer entered the grip | 8 |
| Times the system cursor was the resize cursor 150 ms later | 0 |

## Notes

- Clicks and drags were caught by a local event monitor (`addLocalMonitorForEventsMatchingMask`)
  filtered to the panel, which design.md allows in place of overriding `sendEvent:`.
- The tiled drag: dragged towards the screen edge, macOS window tiling set the panel to two
  thirds of the screen. The panel is resizable by Tauri's default, so tiling applies.
- "Corner off the pointer" is larger where the test floor of 200 pt stopped the sheet; those
  events are left out of that row.
- The page's animation frames run at 30 per second while HyperMe is inactive, so the page
  reflows at most 30 times a second during a resize.

## Decisions

- Page reflow during a resize: the owner chose "Live redraw, as tested" on 2 December 2026, so
  the sheet's resize (slice 3b) keeps the live reflow measured above, with no stretch fallback.
- Tiling: with the 0.2 preview the pill's panel is made non-resizable at launch (only its
  Resizable bit is cleared), so macOS does not tile it; the panel's size is only ever set by
  HyperMe. The native bubble's panel is non-resizable too (spec 391, R-45).
- Resize cursor: R-42's fallback as written (the visible grip resizes, the cursor stays an arrow).
