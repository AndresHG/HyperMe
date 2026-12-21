# The pill moves in and out, in one step, from Hyper's side (issue 1192)

**Status:** approved by the owner, 21 December 2026 ("Sí, así", by button through the coordinator), with
D-1 and D-4 as written. Slice 0 comes first, and if its spike fails, the spec goes back to the gates.

- **Behaviour approved** by the owner on 21 December 2026, through the coordinator, for feedback item 49:
  "Eso y también lo pequeño".
- Size L: it touches the live dictation path, the keyboard hand-back, and the page–Rust interface.
- **Gates.** All three passes are posted in the comments of issue 1192:
  - the architect pass on the first design, tagged [A1] to [A10] below;
  - the critic pass, tagged [C1] to [C11];
  - the re-check of this spec's first draft, tagged [R1] to [R8];
  - a narrow check of those answers, tagged [N1] to [N8].

  Each asked for changes, and they are answered here.

## Problem

The numbers are in `docs/results/2026-12-21-perf-fluidity.md` (PR #1188). With Hyper on, the pill pops
instead of moving.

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

- **R-1** When a pill state appears from nothing, HyperMe shall scale it in (0.92 to 1) from the side
  facing Hyper, over `--duration` with `--easing`.
  - The recording and locked states start at full opacity, so their first frame already shows the
    dictation [R3, D-4].
  - Every other state also fades in, from opacity 0 to 1.
  - Under Reduce motion: recording and locked appear at once; the other states fade in over 120 ms, with no
    scale.
- **R-2** When a pill state, a card or the sheet leaves to nothing, HyperMe shall scale it out toward Hyper
  and fade it to 0, for every state, recording and locked included [N7], also when a new
  dictation replaces the label while Hyper draws the recording (`Change::Clear`) [C5]. The panel stays
  where it is, and ordered in, until the page reports that the exit ended or until `SETTLE_WAIT` (R-9)
  has passed.
- **R-3** While a pill state leaves, its panel shall ignore the mouse, and `pill_clicked` shall do nothing
  [C4, R1]. This holds with and without the bubble.
- **R-4** When the width changes between two shown states, HyperMe shall animate the capsule's width from
  the frame last drawn to the new one, pinned at the still side (R-5):
  - when it grows, the panel takes the new frame before the page draws;
  - when it shrinks, the panel keeps the old frame until the page reports the end of the motion.
- **R-5** The capsule shall be pinned on both axes [C2]:
  - horizontally by `hyperme_core::geometry::anchor` (`start`, `centre` or `end`): the side of the frame
    that stays still, or, on entry, the side facing the bubble;
  - vertically to the edge facing the bubble: the bottom of the panel when Hyper is below it, the top when
    Hyper is above, the centre beside Hyper or with no bubble.

  R-1's scale starts from that point.
- **R-6** When a card, a Draft at the sheet's frame or the web sheet leaves for a smaller frame [C6], the
  panel shall take the smaller frame only once the page reports it no longer draws them, or once
  `SETTLE_WAIT` has passed. This covers a leave to a pill and a leave to a smaller card [R5]. A card or the sheet
  leaving to nothing is an exit (R-2): it waits, and the keyboard hand-back passes the key on [N8]. A card
  replaced by an equal or larger frame applies at once.
- **R-7** Every change of the pill panel's frame shall be one `setFrame:display:` on the main thread, in
  AppKit coordinates [A8]: `place`, `set_card_frame` and `place_sheet` [A6]. The event that draws it shall
  be sent from the same main-thread block, after the frame [C6].
  - This is conditional on slice 0's spike [R6]. If the spike shows the web content displaced for a frame
    after one `setFrame`, this spec goes back to draft for a new frame design (slice 0).
- **R-8** A state shall be ordered in before its entry starts [C6]. While a step waits for the page (R-2,
  R-4, R-6) [A4, C3]:
  - no `sync_panel` shall order the panel out;
  - the keyboard hand-back shall pass the key on (`KeyBack::PassOn`) instead of ordering out (`Reorder`),
    so keystrokes never go to a panel that is fading [R2].
- **R-9** `SETTLE_WAIT` shall be a named constant of 400 ms: the 180 ms token, two frames and the page's
  answer, with room to spare. When it passes without an answer, the step shall be applied as if the page
  had answered [C9].
- **R-10** An answer for an older serial, or one after a newer view, shall change nothing [A3, C7].
- **R-11** When the native quick panel takes the slot (spec 1049 R-14b), the pill or card on the panel
  shall go at once, with no motion and no wait, so two never show together [A7].
- **R-12** The macOS shadow shall be computed again after each frame a step applies and after each entry
  ends: the page answers entries too [A5, C8]. The shadow is turned off when an exit starts, with or without
  the bubble. The design pass judges that on machine images.
- **R-13** The dictation engine shall never wait for the page. A view's paint is never deferred; only a
  shrinking frame waits [A10].
- **R-14** When a view arrives while a step waits (an exit, a shrink or a card leave), HyperMe shall drop
  the waiting step and treat the view as a change from what the page draws now [R4]:
  - **Rust:** `old` for the anchor and for the grow-or-shrink choice is the last frame sent. If the new frame
    is wider, it applies at once; if it is narrower, it becomes the new waiting step.
  - **Page:** it cancels the exit and animates from the capsule's current scale and width to the new state,
    and never restarts from 0. Opacity also continues from where it is, except for recording and locked,
    whose first frame is drawn at opacity 1, as on entry [N4].

## Design

### Slice 0: before production code [R6, R7]

1. **Spike: one `setFrame` and WebKit's layout.**
   - **What runs:** a throwaway build on a GitHub-hosted `macos-26` runner, where the live checks run. The
     rig refuses any other machine, the owner's Mac included (`rig/probe/guard.sh`, `docs/RUNNER.md`)
     [N8]. It resizes
     the pill panel with one `setFrame:display:` for each pin (start, centre, end; top, bottom). The sampler
     (item 2) records the frames that follow.
   - **Result:** the numbers go into `docs/results/`. The spike's code is not merged.
   - **If WebKit draws the old layout displaced for any frame, this spec goes back to draft** [N6]. It gets a
     new design for the frame, for example one frame for all pill states with a named click-through
     mechanism, and a fresh architect and critic pass on that design before slice 2. No fallback ships
     without that review.
2. **Rig piece: a per-frame pixel sampler.**
   - `scripts/rig-windows.swift` gains a `pixels` mode. It uses ScreenCaptureKit on the pill panel's window
     only, captures every display frame for a given time, and reports for each frame whether a capsule
     pixel touches the window's edge.
   - It needs screen capture. GitHub's runner image grants that to the job's shell (spec 671, section 6
     notes), and `rig-live.sh` already captures windows with `screencapture -l`. The sampler is started
     from the job's shell like that tool. Its first run shows whether a ScreenCaptureKit binary inherits
     the grant. If it does not, it falls back to `screencapture -l` frames at the rate they come, and says
     so with the numbers. No grant is asked of the owner.
   - `live::pill_never_cut` (AC-3) needs it. Per rule 976 item 1, it is built before the slices that need it.

### The payload [A1, C1]

`pill`, `pill-hidden` and `card` carry their motion in the same payload [R5]:

```rust
pub struct Pill { #[serde(flatten)] pub view: View, pub motion: Option<Motion> }
pub struct PillHidden { pub motion: Option<Motion> }
pub struct Card { #[serde(flatten)] pub card: pill::Card, pub motion_serial: Option<u64> }
pub struct Motion {
    pub serial: u64,       // the panel's generation; the page's answer names it
    pub width: f64,        // the capsule's width in points: 14 for the bead [C10]
    pub x: geometry::Anchor,   // Start | Centre | End
    pub y: geometry::Pin,      // Top | Centre | Bottom (Edge already exists, geometry.rs:106) [N8]
    pub at_once: bool,     // R-11: no motion
    pub full_opacity: bool,// R-1: recording and locked
}
```

- `View` does not change; it is built in 135 places.
- A payload with no `motion` draws as today, at once and at 100% of the panel. That covers the existing
  page checks and `pill_view` for a page that loaded late [C10].
- `PillHidden` goes from a unit struct to an object, and `Card` gains a field, so the typed bindings
  (spec 257) are regenerated (`bindings.rs:194`).
- `pill::Card::Command` already carries its own `serial` (`pill.rs:870`), which the page sends back on every
  click. So the card's motion field is `motion_serial`, never `serial` [N5], and a bindings test holds the
  two apart.
- `card-keys` is emitted from the worker today (`runtime.rs:2143`). Slice 3 moves it onto the same
  main-thread path, after `card`, so `showCard`'s reset of the key state cannot overtake it [N8].

### One gate for frames and paints [A2, A3]

- **The gate.** Every pill and card emit and every frame change goes through
  `paint_in_order(generation, …)`, as cards do today. That includes the emit at `runtime.rs:690` [A6].
  The gate keeps the last frame sent beside `PAINTED` (`Mutex<(u64, Option<Rect>)>`). That frame is `old`
  for the anchor and for the choice between grow and shrink.
- **The waiting step.** It lives in `Shared` as `pending: Option<Pending { generation, frame, order_out }>`.
  It is set or cleared in the same critical section that bumps `generation`.
- **One panel state, lock-free** [R1, R2, N3]. `PANEL_SHOWING` becomes `PANEL_STATE`, one `AtomicU8`:
  `Hidden`, `Showing` or `Leaving`. A single store moves it, so the main thread can never read a hidden
  panel between two stores. It is written in the same critical sections as `pending`.
  - It is `Leaving` only while an exit waits: a step whose `order_out` is set [N1]. A shrink or a card
    giving way to a smaller card waits with the state still `Showing`. Its mouse, its shadow and its clicks
    are unchanged, and for up to `SETTLE_WAIT` the strip the capsule no longer covers takes clicks for the
    view on screen (a known limit).
  - `sync_panel` and the keyboard hand-back read it on the main thread without a lock, as they read
    `PANEL_SHOWING` today:
    - `panel_sync(state, native)` orders the panel in unless the state is `Hidden` (or `native`). It sets
      the mouse explicitly in both modes [N2]: ignore while `Leaving`, take clicks while `Showing`. Without
      the bubble this replaces today's "leave the setting alone", so a later state is never left ignoring
      clicks. While `Hidden`, the empty panel beside the bubble ignores the mouse, as today
      (`with_the_native_bubble_the_empty_panel_stays_on_screen_at_rest`, `pill.rs:2586`).
    - `key_back(field, key, state != Hidden)` passes the key on while leaving.
    - `pill_clicked` returns at once while `Leaving`.
    - `panels_key_now` (`runtime.rs:4047`) treats `Leaving` as not key, so a fading sheet never routes keys.
- **The answer.** `pill_settled(serial)` is a `#[tauri::command(async)]`. Under the lock it takes the step
  only when `pending.generation == serial == shared.generation`, then applies it, with the lock released,
  inside `paint_in_order(serial, …)`.
  - An answer with no waiting step, but with the current serial, only invalidates the shadow (an entry,
    R-12).
  - `SETTLE_WAIT`'s task takes the step the same way.
  - Both follow the shape of the Draft leave in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`). This spec reads that
    file and does not edit it.
- **A moved bubble.** `place_current` while a step waits updates `pending.frame` instead of cutting the
  exit [A6, C3]. Frames are computed before the lock, because `screen()` waits on the main thread.
- **`setFrame`.**
  - It reuses `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`), which the spike of spec 391
    already ran on the pill panel.
  - It runs through a closure variant of `on_panel`.
  - It converts with `native_bubble::to_appkit`, reading the flip height inside the closure from
    `NSScreen.screens()[0]`, never from `main_height()`.
  - Other systems keep setting the size, then the position.
- **A seam for AC-5.** The existing `PanelOps` trait (`pill.rs:383`: order, ignore_mouse, shadow_off) gains
  `set_frame` and `emit`, and a recording fake keeps them in order [N8]. On macOS the real
  implementation calls AppKit; tests use a recording fake.

### The page

- **Pinning.** The capsule gets the motion's width in px. It is pinned with the body's `justify-content`
  and `align-items` from `x` and `y`, and `transform-origin` is the same point.
- **Motion.** Entry and exit are CSS animations of `transform` and `opacity`. A width change is a px
  `width` transition: a few nodes, measured at 60 fps for the bead's growth. The design pass may ask for
  `clip-path` instead [A9].
- **The answer** [C7]:
  - After each motion's DOM change, the page waits on `capsule.getAnimations()` (the capsule only), for its
    own serial's finite animations to finish or be cancelled. It ignores infinite animations, such as the
    working shimmer. Then it waits one more frame and calls `pill_settled(serial)`.
  - With nothing finite animating (an equal width, a size change under Reduce motion), it answers two
    frames after the change.
  - For a card with a `serial`, it answers two frames after the card is drawn or removed.
  - A newer motion drops the older wait.
- **Reduce motion.** The 120 ms fade is the sheet's. `docs/DESIGN.md` (Reduce motion) is amended: durations
  become 0, recording and locked appear at once, and the other pill states, cards and the sheet cross-fade
  over 120 ms instead [C7].

### Where each `place` goes [A6]

| Today | Then |
| --- | --- |
| `runtime.rs:690`, a late page's pill emit | in the gate, no motion |
| `runtime.rs:1509`, the 200 ms timer | removed; the step waits (R-4) |
| `:1524`, the native sheet takes the slot | at once, with `at_once` (R-11) |
| `:1559`, a grow | in the gate: panel ordered in, frame, then emit (R-7, R-8) |
| `:1600`/`:1602` `place_current` | in the gate; updates `pending.frame` while a step waits |
| `:3370` `hide_as` | the step waits (R-2, R-6) |
| `:2002` `set_card_frame`, `:2324` `place_card` | in the gate; one `setFrame`; a smaller card waits (R-6) |
| `:4322` `place_sheet` | one `setFrame` (R-7) |

### Slices

0. The spike and the pixel sampler (above). Their numbers confirm R-7, or send the spec back to draft, before slice 2.
1. The payload, the gate, `pending`, `PANEL_STATE`, `pill_settled`, `SETTLE_WAIT`, and the unit tests
   (`pill::motion::*`), behind no visible change: the page ignores the motion.
2. The page's motion and answers, and the page checks (`pages::pill-motion-*`). Re-approve `pill.png`
   [C11].
3. `setFrame` in one step, cards with `motion_serial`, `card-keys` on the main-thread path, the shadow, and
   the live checks.

## Acceptance criteria

- **AC-1** Entry: from nothing to a pill state, only `transform` animates for recording and locked, at full
  opacity from the first frame. Only `opacity` and `transform` animate for the other states, from the R-5
  point, for `--duration` with `--easing`. Under Reduce motion, recording and locked do not animate and the
  others animate only `opacity`, for 120 ms.
  [check: pages::pill-motion-entry, pages::pill-motion-recording-visible-first-frame]
- **AC-2** Exit, with and without a bubble [C10]:
  [check: pages::pill-motion-exit, pill::motion::an_exit_waits_for_the_page, pill::motion::the_wait_ends_at_settle_wait, pill::motion::a_leaving_panel_stays_in_and_ignores_the_mouse, pill::motion::a_click_while_leaving_does_nothing, pill::motion::a_shown_state_takes_clicks_after_an_exit, live::pill_exit_takes_no_click]
  - the capsule scales out toward Hyper and fades to 0, recording and locked included [N7];
  - the panel is not moved, resized or ordered out until `pill_settled` for that serial or `SETTLE_WAIT`;
  - during the exit the panel ignores the mouse and a click acts on nothing;
  - after the exit, the next shown state takes clicks again, with and without the bubble [N2].
- **AC-3** Width: between two states the capsule's width animates from the last drawn width, pinned. A grow
  resizes before the paint, a shrink after the answer. The pixel sampler (slice 0) samples the panel's frame
  and pixels every frame and never finds the capsule cut by the edge.
  [check: pages::pill-motion-width, pill::motion::a_shrink_waits_and_a_grow_does_not, live::pill_never_cut]
- **AC-4** Pinning: `x` is the still side, or on entry the side facing the bubble; `y` is the edge facing
  the bubble. Each edge and each clamp is covered.
  [check: geometry::tests::the_pill_grows_from_the_side_that_stays_still, pill::motion::the_capsule_is_pinned_toward_hyper, pages::pill-motion-pinned]
- **AC-5** One step: `place`, `set_card_frame` and `place_sheet` each make one `set_frame` on the panel, and
  the event goes after it. The recording fake of `PanelOps` sees exactly that order. The live sampler sees
  no frame with the new size at the old origin.
  [check: pill::motion::one_set_frame_then_the_event, live::pill_frame_in_one_step]
- **AC-6** A card, a Draft at the sheet's frame and the web sheet keep their frame until the page answers
  that it no longer draws them, or until `SETTLE_WAIT`. This covers a leave to a pill and a leave to a
  smaller card.
  [check: pill::motion::a_card_leaves_before_the_panel_shrinks, pill::motion::a_smaller_card_waits, pages::pill-motion-card-leaves, bindings::card_motion_serial_is_not_the_command_serial]
- **AC-7** Stale answers and views during a wait:
  [check: pill::motion::a_stale_answer_changes_nothing, pill::motion::a_recording_drops_the_wait, pill::motion::a_view_during_an_exit_is_a_change, pages::pill-motion-interrupted-exit]
  - an answer for an older serial, one after a newer view, and one after a recording came change nothing,
    and the newer view's own frame stays;
  - a view during an exit continues from what the page draws, with no restart from 0, and a recording or
    locked view that arrives during an exit draws its first frame at opacity 1 (R-14).
- **AC-8** When the native panel takes the slot, the pill goes at once (`at_once`), with no wait.
  [check: pill::motion::the_native_panel_takes_the_slot_at_once]
- **AC-9** Key-down to recording keeps its meaning and its budget:
  [check: pill::motion::the_engine_never_waits, pages::pill-motion-recording-visible-first-frame, live::pill_drawn_after_key_down]
  - the engine never waits on the page;
  - the recording state's first frame is drawn at full opacity, so `pill_drawn`'s mark for `measure-pill.sh`
    still marks the first frame that shows the dictation (spec 391 R-50);
  - `measure-pill.sh`'s key-down numbers are run in slice 3's pull request and stay in the 21 December range
    (`docs/results/2026-12-21-perf-fluidity.md`).
- **AC-10** The shadow is computed again after each applied step and each entry's answer, and it is off
  from the start of each exit.
  [check: pill::motion::the_shadow_is_computed_again_after_a_step, pill::motion::the_shadow_is_off_during_an_exit]
- **AC-11** The keyboard: while a step waits, the hand-back passes the key on and never orders the panel
  out. Keystrokes typed during a sheet's exit reach the app that had them.
  [check: pill::tests::key_back_passes_on_while_leaving, live::keys_reach_the_app_during_a_sheet_exit]

## Prior art and reuse

- `paint_in_order` and `PAINTED` (#707).
- The Draft leave's answer and wait in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`).
- `pill_drawn` (spec 1049 R-11) and `measure-pill.sh` (spec 391 R-50).
- `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`), already run on the pill panel by the spike
  of spec 391 (`spike391.rs:355`).
- `native_bubble::to_appkit` (`native_bubble.rs:189`). `quick_panel.rs:553` has another one, for the
  native panel, and this spec does not use it.
- `pill::key_back` and `KeyBack::PassOn` (`pill.rs:370`), `pill::panel_sync` (`pill.rs:354`).
- `hyperme_core::geometry::grow_from`, and the new `anchor` with its `Anchor` enum.
- `scripts/rig-windows.swift frames` (window bounds), which the pixel sampler extends.
- The motion tokens.

No new crate. ScreenCaptureKit is a system framework, used only by the rig script. `NSAnimationContext` is
not needed: the page draws the motion, and the window changes once.

## Non-goals

- Today's task rows: the owner chose their hover (#1048).
- Entry and exit motion of their own for cards, the sheet and the Draft. They keep their rise and only stop
  being clipped.
- The pill panel following the bubble's 180 ms glide. That is a follow-up, `NSAnimationContext` over
  `GLIDE_MS`.
- The native quick panel's motion, which belongs to spec 1049.

## Pre-mortem

- "The exit left a dead window that ate a click, with no bubble": R-3, `PANEL_STATE`, and AC-2's checks.
- "After the first exit without the bubble, nothing took a click again": `panel_sync` sets the mouse in
  both modes, and AC-2 checks a later click [N2].
- "A newly shown smaller card ignored its buttons for 400 ms": only an exit is `Leaving` [N1].
- "Keystrokes went to a fading sheet": R-8, AC-11.
- "The key-down number stayed green while the pill showed later": R-1 keeps recording at full opacity, and
  AC-9 says what the mark means.
- "Back-to-back dictations still pop": R-2 covers `Clear`, and R-14 covers a new view during an exit.
- "A fast second dictation shows a stale wide panel": R-13, R-14 and AC-7.
- "A throttled WebKit page never answered": R-9's wait, and R-8 orders the panel in first.
- "One setFrame still showed the old layout displaced": slice 0's spike decides before code, and a failed
  spike sends the spec back to the gates [N6].
- "E2E checks that read the DOM got slower or flaky": the pill-label waits are `page_has pill`
  (`rig-e2e-lib.sh:4668`) and `card_gone` (`rig-live.sh:202`). Both retry. A label that lingers for 180 ms
  on an exit must still pass them, and slice 2's pull request runs `e2e.yml` and the live checks to show it.

## Decisions

- **D-1** `Change::Clear` plays the exit [C5]. It is the most frequent hide with Hyper, and the owner asked
  that the pill hide with motion. The architect proposed hiding at once. The fading label sits beside
  Hyper's recording for 180 ms. Default with veto for the owner, on the decision card.
- **D-2** Motion goes in the payload, not in an event of its own [A1, C1].
- **D-3** The width is a px transition, not `clip-path`, because it was measured at 60 fps. The design pass
  may reverse this [A9].
- **D-4** Recording and locked enter with scale only, at full opacity, so the key-down budget keeps its
  meaning [R3]. The other option was to fade them and measure at an opacity threshold, which changes what
  the budget means. Default with veto for the owner, on the decision card.
- **D-5** The pill panel keeps today's resize-per-state if slice 0's spike shows one `setFrame` is clean.
  Otherwise the spec returns to draft with a new frame design and a fresh architect and critic pass [R6, N6].
  It goes back to the owner only if the new design changes what he sees.
