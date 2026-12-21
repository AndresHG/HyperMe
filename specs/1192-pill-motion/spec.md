# The pill moves in and out, in one step, from Hyper's side (issue 1192)

**Status:** draft, 21 December 2026.

- **Behaviour approved** by the owner on 21 December 2026, through the coordinator, for feedback item 49:
  "Eso y también lo pequeño".
- **Needs approval** before production code. Size L: it touches the live dictation path and changes the
  page–Rust interface.
- **Earlier gates.** The architect and critic passes on the first design (in the issue) asked for
  changes. Their points are answered here: [A1] to [A10] are the architect's, [C1] to [C11] the critic's.

## Problem

The numbers are in `docs/results/2026-12-21-perf-fluidity.md`. With Hyper on, the pill pops instead of
moving.

- **No motion in or out.** At rest the page is `hidden` (`display:none`). A state appears at full size in
  one frame, and `pill-hidden` removes it the same way. The 180 ms spring (`Pill.svelte:173`) only runs in
  the old bead mode.
- **The window changes in steps that are not tied to the motion:**
  - `place`, `set_card_frame` and `place_sheet` call `set_size` and then `set_position`, so one frame can
    show the new size at the old origin.
  - Shrinking to the bead waits a fixed 200 ms (`runtime.rs:1509`), whatever the token or Reduce motion
    says.
  - A card leaving resizes the panel at once, so the card can show clipped for a frame.
  - A width change between two states snaps, because the capsule is `width:100%` of the panel.
- **The capsule sits centred in the panel** while the panel is anchored beside the bubble. So the capsule
  slides about 49 pt sideways, and when a card gives way to a pill it drops by half the card's height.

## Requirements

- **R-1** When a pill state appears from nothing, HyperMe shall fade it in (opacity 0 to 1) and scale it in
  (0.92 to 1) from the side facing Hyper, over `--duration` with `--easing`. Under Reduce motion it shall
  fade it in over 120 ms and not scale it.
- **R-2** When a pill state leaves to nothing, HyperMe shall play the reverse of R-1, also when a new
  dictation replaces the label while Hyper draws the recording (`Change::Clear`) [C5]. The panel stays
  where it is until the page reports that the exit ended, or until `SETTLE_WAIT` (R-9) has passed.
- **R-3** While a pill state leaves, its panel shall take no clicks [C4], and a click that reaches
  `pill_clicked` meanwhile shall do nothing.
- **R-4** When the width changes between two shown states, HyperMe shall animate the capsule's width from
  the frame last drawn to the new one, pinned at the still side (R-5):
  - when it grows, the panel takes the new frame before the page draws;
  - when it shrinks, the panel keeps the old frame until the page reports the end of the motion.
- **R-5** The capsule shall be pinned on both axes [C2]:
  - horizontally by `geometry::anchor` (`start`, `centre` or `end`): the side of the frame that stays
    still, or, on entry, the side facing the bubble;
  - vertically to the edge facing the bubble: the bottom of the panel when Hyper is below it, the top
    when Hyper is above, the centre beside Hyper or with no bubble.

  R-1's scale starts from that point.
- **R-6** When a card, a Draft at the sheet's frame or the web sheet leaves for a smaller frame [C6],
  HyperMe shall give the panel the smaller frame only once the page reports it no longer draws them (two
  animation frames after the change), or once `SETTLE_WAIT` has passed.
- **R-7** Every change of the pill panel's frame shall be one `setFrame:display:` on the main thread, in
  AppKit coordinates [A8]: `place`, `set_card_frame` and `place_sheet` [A6]. The event that draws it
  shall be sent from the same main-thread block, after the frame [C6].
- **R-8** A state shall be ordered in before its entry starts [C6]. While a step waits for the page (R-2,
  R-4, R-6), no other `sync_panel` and no `give_keyboard_back` shall order the panel out [A4, C3].
- **R-9** `SETTLE_WAIT` shall be a named constant of 400 ms: the 180 ms token, two frames and the page's
  answer, with room to spare. When it passes without an answer, the step shall be applied as if the page
  had answered [C9].
- **R-10** An answer for an older serial, or one after a newer view, shall change nothing [A3, C7].
- **R-11** When the native quick panel takes the slot (spec 1049 R-14b), the pill or card on the panel
  shall go at once, with no motion and no wait, so two never show together [A7].
- **R-12** The macOS shadow shall be computed again after each frame a step applies and after an entry
  ends [A5, C8]. It is turned off when an exit starts; the design pass judges that on machine images.
- **R-13** The dictation engine shall never wait for the page. A recording state that comes while a step
  waits shall paint at once and drop the step [A10].

## Design

### The payload [A1, C1]

`pill` and `pill-hidden` carry their motion in the same payload:

```rust
pub struct Pill { #[serde(flatten)] pub view: View, pub motion: Option<Motion> }
pub struct PillHidden { pub motion: Option<Motion> }
pub struct Motion {
    pub serial: u64,   // the panel's generation; the page's answer names it
    pub width: f64,    // the capsule's width in points: 14 for the bead [C10]
    pub x: String,     // "start" | "centre" | "end"
    pub y: String,     // "top" | "centre" | "bottom"
    pub at_once: bool, // R-11: no motion
}
```

`View` does not change; it is built in 135 places. A payload with no `motion` draws as today, at once and
at 100% of the panel. That covers the existing page checks and `pill_view` for a page that loaded late
[C10].

### One gate for frames and paints [A2, A3]

- **The gate.** Every pill emit and every frame change goes through `paint_in_order(generation, …)`, as
  cards do. The gate keeps the last frame sent beside `PAINTED` (`Mutex<(u64, Option<Rect>)>`). That
  frame is `old` for `geometry::anchor` and for the choice between grow and shrink.
- **The waiting step.** It lives in `Shared` as `pending: Option<Pending { generation, frame, order_out }>`.
  It is set or cleared in the same critical section that bumps `generation`.
- **The answer.** `pill_settled(serial)` is a `#[tauri::command(async)]`. Under the lock it takes the step
  only when `pending.generation == serial == shared.generation`, then applies it, with the lock released,
  inside `paint_in_order(serial, …)`.
  - `SETTLE_WAIT`'s task takes the step the same way.
  - Both follow the shape of the Draft leave in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`). This spec reads
    that file and does not edit it.
- **A moved bubble.** `place_current` while a step waits updates `pending.frame` instead of cutting the
  exit [A6, C3]. Frames are computed before the lock, because `screen()` waits on the main thread.
- **`setFrame`.** It runs through a closure variant of `on_panel`. It converts with
  `native_bubble::to_appkit` and reads the flip height inside the closure from `NSScreen.screens()[0]`,
  never from `main_height()`. Other systems keep the size then position.

### The page

- **Pinning.** The capsule gets the motion's width in px. It is pinned with the body's `justify-content`
  and `align-items` from `x` and `y`, and `transform-origin` is the same point.
- **Motion.** Entry and exit are CSS animations of `transform` and `opacity`. A width change is a px
  `width` transition: a few nodes, measured at 60 fps for the bead's growth. The design pass may ask for
  `clip-path` instead [A9].
- **The answer** [C7]:
  - After a motion's DOM change, the page waits for every animation on the capsule to finish or be
    cancelled (`getAnimations()`, its own serial's promises only). Then it waits one more frame and calls
    `pill_settled(serial)`.
  - With nothing animating (a card, an equal width, a size change under Reduce motion), it answers two
    frames after the change.
  - A newer motion drops the older wait.
- **Reduce motion.** The 120 ms fade is the sheet's. `docs/DESIGN.md` (Reduce motion) is amended:
  durations become 0, and the pill, cards and sheet cross-fade over 120 ms instead [C7].

### Where each `place` goes [A6]

| Today | Then |
| --- | --- |
| `runtime.rs:1509`, the 200 ms timer | removed; the step waits (R-4) |
| `:1524`, the native sheet takes the slot | at once, with `at_once` (R-11) |
| `:1559`, a grow | in the gate: panel ordered in, frame, then emit (R-7, R-8) |
| `:1600`/`:1602` `place_current` | in the gate; updates `pending.frame` while a step waits |
| `:3370` `hide_as` | the step waits (R-2, R-6) |
| `:2002` `set_card_frame`, `:2324` `place_card` | in the gate; one `setFrame` |
| `:4322` `place_sheet` | one `setFrame` (R-7) |

## Acceptance criteria

- **AC-1** Entry: from nothing to a pill state, only `opacity` and `transform` animate, from the R-5
  point, for `--duration` with `--easing`. Under Reduce motion only `opacity` animates, for 120 ms.
  [check: pages::pill-motion-entry]
- **AC-2** Exit, with and without a bubble [C10]: the reverse of AC-1. The panel is not moved, resized or
  ordered out until `pill_settled` for that serial or `SETTLE_WAIT`. No click acts during the exit.
  [check: pages::pill-motion-exit, pill::motion::an_exit_waits_for_the_page, pill::motion::the_wait_ends_at_settle_wait]
- **AC-3** Width: between two states the capsule's width animates from the last drawn width, pinned. A
  grow resizes before the paint, a shrink after the answer. The live probe samples the panel's frame and
  pixels every frame and never finds the capsule cut by the edge.
  [check: pages::pill-motion-width, pill::motion::a_shrink_waits_and_a_grow_does_not, live::pill_never_cut]
- **AC-4** Pinning: `x` is the still side, or on entry the side facing the bubble; `y` is the edge facing
  the bubble. Each edge and each clamp is covered.
  [check: geometry::tests::the_pill_grows_from_the_side_that_stays_still, pill::motion::the_capsule_is_pinned_toward_hyper, pages::pill-motion-pinned]
- **AC-5** One step: `place`, `set_card_frame` and `place_sheet` each make one `setFrame` on the main
  thread, and the event goes after it from the same block.
  [check: live::pill_frame_in_one_step]
- **AC-6** A card, a Draft at the sheet's frame and the web sheet keep their frame until the page answers
  that it no longer draws them, or until `SETTLE_WAIT`.
  [check: pill::motion::a_card_leaves_before_the_panel_shrinks, pages::pill-motion-card-leaves]
- **AC-7** An answer for an older serial, one after a newer view, and one after a recording came change
  nothing; the newer view's own frame stays.
  [check: pill::motion::a_stale_answer_changes_nothing, pill::motion::a_recording_drops_the_wait]
- **AC-8** When the native panel takes the slot, the pill goes at once (`at_once`), with no wait.
  [check: pill::motion::the_native_panel_takes_the_slot_at_once]
- **AC-9** Key-down to recording does not change: the engine never waits on the page, and the budget
  report and the existing key-down checks stay green. `pill_drawn`'s mark for `measure-pill.sh` now
  counts the entry's first frame, drawn at low opacity, and the script says so.
  [check: live::*, e2e::*]
- **AC-10** The shadow is computed again after each applied step and each entry.
  [check: pill::motion::the_shadow_is_computed_again_after_a_step]

## Prior art and reuse

- `paint_in_order` and `PAINTED` (#707).
- The Draft leave's answer and wait in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`).
- `pill_drawn` (spec 1049 R-11).
- `native_bubble::to_appkit`.
- `tauri_nspanel::NSPanel` for `setFrame:display:` (used at `runtime.rs:3897`).
- `geometry::grow_from`, and the tokens.

No new crate. `NSAnimationContext` is not needed: the page draws the motion, and the window changes once.

## Non-goals

- Today's task rows: the owner chose their hover (#1048).
- Entry and exit motion of their own for cards, the sheet and the Draft. They keep their rise and only
  stop being clipped.
- The pill panel following the bubble's 180 ms glide. That is a follow-up, `NSAnimationContext` over
  `GLIDE_MS`.
- The native quick panel's motion, which belongs to spec 1049.

## Pre-mortem

- "The exit left a dead window that ate a click": R-3, and AC-2's click check.
- "Back-to-back dictations still pop": R-2 covers `Clear`.
- "A fast second dictation shows a stale wide panel": R-13 and AC-7.
- "A throttled WebKit page never answered": R-9's wait, and R-8 orders the panel in first.
- "E2E checks that read the DOM got slower": `page_has pill`, `draft_gone` and `card_gone` retry. A label
  that lingers 180 ms on an exit must still pass `until_n 2` (`rig-e2e-lib.sh:4807`); checked in the
  pull request.

## Decisions

- **D-1** `Change::Clear` plays the exit [C5]. It is the most frequent hide with Hyper, and the owner asked
  that the pill hide with motion. The architect proposed hiding at once. Default with veto for the owner,
  on the decision card.
- **D-2** Motion goes in the `pill` payload, not in an event of its own [A1, C1].
- **D-3** The width is a px transition, not `clip-path`, because it was measured at 60 fps. The design pass
  may reverse this [A9].
