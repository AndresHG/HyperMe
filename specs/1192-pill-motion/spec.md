# The pill moves in and out, in one step, from Hyper's side (issue 1192)

**Status:** draft revision after slice 0, 22 December 2026: the clip design (D-6). It waits for fresh
architect and critic passes on this design, then the owner's approval through the coordinator.

- **History.** The owner approved the first design on 21 December 2026 ("Sí, así", by button through the
  coordinator), with D-1 and D-4 as written, on condition that slice 0 pass. Slice 0's spike did not
  prove one `setFrame` clean and showed two stale frames, so the spec went back to the gates (D-5).
- **Behaviour approved** by the owner on 21 December 2026, through the coordinator, for feedback item 49:
  "Eso y también lo pequeño". His two answers of 22 December 2026 are D-7 and D-8.
- Size L: it touches the live dictation path, the keyboard hand-back, and the page–Rust interface.
- **Gates.** All passes are posted in the comments of issue 1192:
  - the architect pass on the first design, tagged [A1] to [A10] below;
  - the critic pass, tagged [C1] to [C11];
  - the re-check of this spec's first draft, tagged [R1] to [R8];
  - a narrow check of those answers, tagged [N1] to [N8];
  - after slice 0, the architect's return pass, tagged [G-A1] to [G-A10], and the critic's, tagged
    [G-C1] to [G-C7].

  Each asked for changes, and they are answered here. Decisions lists the return-pass findings not taken.

## Problem

The numbers are in `docs/results/2026-12-21-perf-fluidity.md` (PR #1188). With Hyper on, the pill pops
instead of moving.

- **No motion in or out.** At rest the page is `hidden` (`display:none`). A state appears at full size in
  one frame, and `pill-hidden` removes it the same way. The 180 ms spring (`Pill.svelte:173`) only runs in
  the old bead mode.
- **The window changes in steps that are not tied to the motion:**
  - `place`, `set_card_frame` and `place_sheet` call `set_size` and then `set_position`, so one frame can
    show the new size at the old origin.
  - Shrinking to the bead waits a fixed 200 ms (`runtime.rs:1512`), whatever the token or Reduce motion
    says.
  - A card leaving resizes the panel at once, so the card can show clipped for a frame.
  - A width change between two states snaps, because the capsule is `width:100%` of the panel.
- **The capsule sits centred in the panel** while the panel is anchored beside the bubble. So the capsule
  slides about 49 pt sideways, and when a card gives way to a pill it drops by half the card's height.
- **One `setFrame` is not enough** (slice 0) [G-A1, G-C1, G-C2]. After `setFrame:display:`, WebKit shows
  its last layout at the web view's top-left for about one frame, then catches up. So any resize that
  moves the window's top or left edge shows the pill shifted or cut for a frame. Run 50900645137 caught
  it twice:
  - **End pin, step 1:** a grow from 200 to 320 pt wide, with the origin 120 pt to the left. At 1,639.9 ms
    the window already had its new size and place, and the capsule was at x 36: the old layout's place,
    120 pt left of where it belongs. At 1,655.3 ms it was right.
  - **Bottom pin, step 2:** a shrink from 120 to 60 pt tall. At 2,047.4 ms the frame was complete at the new
    size with no capsule: the old layout's capsule sat below the new bottom edge. At 2,064.3 ms it was back.
  - The start and top pins are blind to this by construction: their still corner is the top-left, so
    their clean result proves nothing. Of the 24 steps that could show it, 2 did.
  - R-4's and R-6's order (grow first, shrink after the answer) does not cure it. A grow toward the left
    or upward, a shrink at the end pin, a card giving way to a pill with Hyper below, and the centre pin
    without the bubble all move the top or left edge [G-C2].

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
- **R-4** When the width changes between two shown states, HyperMe shall slide the capsule's ends to the
  new width while the old text cross-fades to the new, pinned at the still side (R-5), over `--duration`
  with `--easing` [G-A7, D-3, D-7]:
  - only `transform` and `opacity` animate, never `width` (the theme's rule, owner, 21 December 2026);
  - the end caps move by `translateX`, the middle by `scaleX`, and the old and new labels cross-fade by
    opacity;
  - when it grows, the window takes the new visible frame before the page draws;
  - when it shrinks, the window keeps the old visible frame until the page reports the end of the motion;
  - under Reduce motion the ends take the new width at once and the labels cross-fade over 120 ms.
- **R-5** The capsule shall be pinned on both axes [C2]:
  - horizontally by `hyperme_core::geometry::anchor` (`start`, `centre` or `end`): the side of the frame
    that stays still, or, on entry, the side facing the bubble;
  - vertically to the edge facing the bubble: the bottom of the panel when Hyper is below it, the top when
    Hyper is above, the centre beside Hyper or with no bubble.

  R-1's scale starts from that point. The page gets the capsule's place in points (R-16), never only the
  side [G-C4d].
- **R-6** When a card, a Draft at the sheet's frame or the web sheet leaves for a smaller frame [C6], the
  window shall take the smaller visible frame only once the page reports it no longer draws them, or once
  `SETTLE_WAIT` has passed. This covers a leave to a pill and a leave to a smaller card [R5]. A card or the
  sheet leaving to nothing is an exit (R-2): it waits, and the keyboard hand-back passes the key on [N8]. A
  card replaced by an equal or larger frame applies at once. The web view does not change in any of these
  (R-7).
- **R-7** The pill panel's web view shall keep, after it is created, the size of the stage (R-15) [D-6,
  G-C5]. A frame change only changes how much of an unchanged web view the window shows.
  - The one exception is a user dragging the sheet's grip: a live resize, as today (Non-goals, #410).
  - While the window's frame changes, the web view stays where it is on screen. It is pinned by
    autoresizing to the window's corner that stays still beside the bubble. Where no corner stays still
    (the centre pin, a clamp at a screen edge), its origin in the window is set in the same main-thread
    block, before the frame.
  - Every change of the window's frame shall be one `setFrame:display:` on the main thread, in AppKit
    coordinates, never `set_size` then `set_position` [A8, G-C3]: `place` (`runtime.rs:3199`),
    `set_card_frame` (`:2336`) and `place_sheet` (`:4322`) [A6]. The event that draws the view shall be
    sent from the same main-thread block, after the frame [C6].
  - The window still equals the visible frame, as today: it takes no click outside what is drawn, its
    native shadow follows what is drawn (R-12), and `canBecomeKey` and the keyboard hand-back are
    unchanged.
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
  - **Rust:** `old`, for the anchor and for the choice between grow and shrink, is the last visible frame
    sent. If the new visible frame holds the old one, it applies at once; otherwise it becomes the new
    waiting step. The web view's size is never part of the choice (R-7).
  - **Page:** it cancels the exit and animates from the capsule's current transform and opacity to the new
    state, and never restarts from 0. Opacity also continues from where it is, except for recording and
    locked, whose first frame is drawn at opacity 1, as on entry [N4].
- **R-15** The stage is the web view's rectangle on screen [G-C5, G-C4b]. Its size is a named constant,
  `geometry::STAGE`: the larger width and the larger height among the widest pill with its scale margin,
  the largest card, and the sheet at its default frame. Rust shall place it so that every visible frame the
  panel can take for the bubble's place lies inside it: each pill width at each pin, each card, the Draft
  and the sheet, at each edge and clamp. It moves only when the bubble's place or the screen changes. When
  the bubble moves with a view shown, the window and the web view move together, position only. The part of
  the stage outside the window is not on screen and takes no click.
- **R-16** The page shall lay out every view (pill, card, Draft, sheet) inside a stage box of the size Rust
  sends, at the rectangle in the stage that the view's payload names [G-C4d]. It never lays out against the
  viewport's size.

R-2, R-3, R-8 to R-13 stay as approved on 21 December 2026, with "panel" for the window. R-4, R-6, R-7 and
R-14's frame parts are rewritten for the clip design. R-15 and R-16 are new.

## Design

### Slice 0: done [G-A1, G-C3]

1. **The spike: one `setFrame` and WebKit's layout.** Two runs on GitHub-hosted `macos-26` runners
   (50878297073 and 50900645137), both inconclusive by the rule fixed before them, because the VM's display
   stalls. The coordinator asked the gates to take the two stale frames of the second run as real, and both
   did (Problem). R-7's first design is refuted. The spike's code is not merged. Results:
   `docs/results/2026-12-21-pill-setframe-spike.md` (PR 1201).
2. **The pixel sampler (PR 1201).** Kept only as a smoke check. It failed its own fixture check in both
   runs (12.5 and 21.0 frames a second, gaps over 1.2 s), so it carries no check on hosted VMs, and no
   criterion of this spec depends on it [G-C6].

### Slice 0b: before any slice, an M-sized check

On a GitHub-hosted `macos-26` runner, measured by machine, in a throwaway harness that holds a WKWebView at
the stage's size inside a pill-sized `NSPanel`, pinned as R-7 says. Its numbers go into
`docs/results/<date>-pill-clip-slice-0b.md`.

- **(a) Idle memory.** With the web view at the stage's size inside a 120 × 32 pt window, at rest: does
  WebKit tile beyond what the window shows? The app's budget is idle memory under 100 MB and idle CPU near
  0% (`CLAUDE.md`). The harness reports the web content process's footprint at the stage's size against the
  same page at the window's size.
- **(b) The native layer moves in step.** After each `setFrame:display:` of a scripted grow and shrink at
  each pin (start, centre, end; top, bottom), the web view's frame origin in the window and the window's
  frame land together: read back in the same main-thread block and on the next display tick. The page sees
  no `resize` event and no change in `innerWidth` or `innerHeight`. The harness notes `clipsToBounds`: it
  defaults to false since macOS 14, so it is the window that clips.
- If (a) or (b) fails, the spec goes back to the gates.

### The payload [A1, C1]

`stage`, `pill`, `pill-hidden` and `card` carry what the page lays out [R5]:

```rust
pub struct Stage { pub width: f64, pub height: f64 }   // geometry::STAGE, R-15
pub struct Pill { #[serde(flatten)] pub view: View, pub motion: Option<Motion> }
pub struct PillHidden { pub motion: Option<Motion> }
pub struct Card {
    #[serde(flatten)] pub card: pill::Card,
    pub motion_serial: Option<u64>,
    pub at: Option<geometry::Point>,   // the card's top-left in the stage, in points (R-16)
}
pub struct Motion {
    pub serial: u64,       // the panel's generation; the page's answer names it
    pub at: geometry::Point,   // the view's top-left in the stage, in points [G-C4d]
    pub width: f64,        // the capsule's width in points: 14 for the bead [C10]
    pub x: geometry::Anchor,   // Start | Centre | End: the still side, for transform-origin
    pub y: geometry::Pin,      // Top | Centre | Bottom (Edge already exists, geometry.rs:106) [N8]
    pub at_once: bool,     // R-11: no motion
    pub full_opacity: bool,// R-1: recording and locked
}
```

- `View` does not change; it is built in 135 places. The sheet is a `View` too, so its place comes in
  `Motion.at`.
- `Stage` is emitted before the first view and returned by `pill_view` for a page that loaded late. The page
  sizes its stage box to it, so a stray change of the viewport never moves a view.
- A payload with no `motion` (or a card with no `at`) draws as today, at once, at the stage's origin. That
  covers the existing page checks [C10].
- `PillHidden` goes from a unit struct to an object, and `Card` gains two fields, so the typed bindings
  (spec 257) are regenerated (`bindings.rs:194`).
- `pill::Card::Command` already carries its own `serial` (`pill.rs:870`), which the page sends back on every
  click. So the card's motion field is `motion_serial`, never `serial` [N5], and a bindings test holds the
  two apart.
- `card-keys` is emitted from the worker today (`runtime.rs:2143`). Slice 3 moves it onto the same
  main-thread path, after `card`, so `showCard`'s reset of the key state cannot overtake it [N8].

### One gate for frames and paints [A2, A3]

- **The gate.** Every pill and card emit and every frame change goes through
  `paint_in_order(generation, …)`, as cards do today. That includes the emit at `runtime.rs:690` [A6].
  The gate keeps the last visible frame sent beside `PAINTED` (`Mutex<(u64, Option<Rect>)>`). That frame is
  `old` for the anchor and for the choice between grow and shrink.
- **The waiting step.** It lives in `Shared` as `pending: Option<Pending { generation, frame, order_out }>`.
  `frame` is the window's visible frame still to apply, with the web view's origin in the window that goes
  with it; never a size for the web view. It is set or cleared in the same critical section that bumps
  `generation`.
- **One panel state, lock-free** [R1, R2, N3]. `PANEL_SHOWING` becomes `PANEL_STATE`, one `AtomicU8`:
  `Hidden`, `Showing` or `Leaving`. A single store moves it, so the main thread can never read a hidden
  panel between two stores. It is written in the same critical sections as `pending`.
  - It is `Leaving` only while an exit waits: a step whose `order_out` is set [N1]. A shrink or a card
    giving way to a smaller card waits with the state still `Showing`. Its mouse, its shadow and its clicks
    are unchanged.
  - **A known limit, a swallowed-click case** [G-C7]. During a shrink's wait, for up to `SETTLE_WAIT`, the
    strip the capsule no longer covers is still in the window. A click there goes to the panel, not to the
    app below, and acts as a click on the view shown. AC-3 holds it with a live click check.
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
  exit [A6, C3]. It moves the stage with it (R-15). Frames are computed before the lock, because `screen()`
  waits on the main thread.
- **The web view at the stage's size** [D-6]. wry 0.57 puts the WKWebView in a `WryWebViewParent` content
  view with a width- and height-sizable autoresizing mask (`wkwebview/mod.rs:549`, `:735`). Slice 3 gives it
  the stage's size once, through a closure variant of `on_panel`, and a mask with flexible margins on the
  sides away from the still corner. Only the parent view follows the window.
- **`setFrame`.**
  - It reuses `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`).
  - It runs through the same closure variant of `on_panel`. In one main-thread block: the web view's origin
    in the window when no corner stays still (R-7), then `setFrame:display:`, then the emit.
  - It converts with `native_bubble::to_appkit`, reading the flip height inside the closure from
    `NSScreen.screens()[0]`, never from `main_height()`.
  - Other systems keep setting the size, then the position, and their web view still follows the window.
- **A seam for AC-5.** The existing `PanelOps` trait (`pill.rs:384`: order, ignore_mouse, shadow_off) gains
  `set_frame(visible, web_view_origin)` and `emit`, and a recording fake keeps them in order [N8]. Neither
  takes a size for the web view, so no step can ask for one [G-C3]. On macOS the real implementation calls
  AppKit; tests use a recording fake.

### The page

- **The stage box.** One box of the `Stage` size holds every view. The body no longer centres anything.
- **Pinning.** Each view is placed in the stage box at its payload's `at`. The capsule gets the motion's
  width in points, and `transform-origin` is the R-5 point from `x` and `y`.
- **Motion.** Entry and exit are CSS animations of `transform` and `opacity`. A width change follows R-4:
  the end caps by `translateX`, the middle by `scaleX`, the labels by opacity [G-A7]. No layout property is
  animated, so WebKit lays out nothing during a motion. The design pass judges the look on machine images
  and measures 60 fps again, the way `docs/results/2026-12-21-perf-fluidity.md` measured the bead.
- **The answer** [C7]:
  - After each motion's DOM change, the page waits on `capsule.getAnimations()` (the capsule only), for its
    own serial's finite animations to finish or be cancelled. It ignores infinite animations, such as the
    working shimmer. Then it waits one more frame and calls `pill_settled(serial)`.
  - With nothing finite animating (an equal width, a size change under Reduce motion), it answers two
    frames after the change.
  - For a card with a `motion_serial`, it answers two frames after the card is drawn or removed.
  - A newer motion drops the older wait.
- **Reduce motion.** The 120 ms fade is the sheet's. `docs/DESIGN.md` (Reduce motion) is amended: durations
  become 0, recording and locked appear at once, and the other pill states, cards and the sheet cross-fade
  over 120 ms instead [C7].

### Where each `place` goes [A6]

Line numbers are on master at `c6fb971`.

| Today | Then |
| --- | --- |
| `runtime.rs:690`, a late page's pill emit | in the gate, no motion; `Stage` first |
| `:1512`, the 200 ms timer | removed; the step waits (R-4) |
| `:1524`, the native sheet takes the slot | at once, with `at_once` (R-11) |
| `:1559`, a grow | in the gate: panel ordered in, one `setFrame`, then emit (R-7, R-8) |
| `:1598` to `:1602`, `place_current` | in the gate; moves the stage with the bubble; updates `pending.frame` while a step waits (R-15) |
| `:3308` `hide_as`, `:3370` | the step waits (R-2, R-6) |
| `:2002` and `:2324`, through `set_card_frame` (`:2336`) | in the gate; one `setFrame`; a smaller card waits (R-6) |
| `:3199` `place` | one `setFrame` of the visible frame; the web view keeps its size (R-7) |
| `:4322` `place_sheet` | one `setFrame` of the visible frame; the web view keeps its size (R-7) |

### Slices

0. Done: the spike and the pixel sampler (above).
0b. The M-sized check of the clip design (above). If (a) or (b) fails, the spec goes back to the gates.
1. The payload with `Stage` and `at`, `geometry::STAGE` and its placing, the gate, `pending`, `PANEL_STATE`,
   `pill_settled`, `SETTLE_WAIT`, and the unit tests (`pill::motion::*`, `geometry::tests::*`), behind no
   visible change: the page ignores the motion.
2. The page's stage box, its motion (R-4 by transform and opacity) and answers, and the page checks
   (`pages::pill-motion-*`, `pages::pill-stage-*`). Re-approve `pill.png` [C11].
3. The web view at the stage's size, one `setFrame` per frame change, cards with `motion_serial` and `at`,
   `card-keys` on the main-thread path, the shadow, and the e2e and live checks.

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
- **AC-3** Width [G-A7, G-C6, G-C7]:
  [check: pages::pill-motion-width, pages::pill-motion-inside-the-frame, pill::motion::a_shrink_waits_and_a_grow_does_not, live::pill_shrink_strip_click]
  - page DOM: during a width change only `transform` and `opacity` animate on the capsule and its parts,
    no `width` or other layout property changes until the motion ends, the ends slide and the two labels
    cross-fade. It fails if any layout property is animated;
  - page DOM: at every animation frame of a scripted sequence (entry, grow, shrink, exit, at each pin), the
    capsule's box lies inside the visible frame its payload names, and that frame inside the stage. It fails
    on the first frame a box crosses an edge;
  - unit, on the `PanelOps` fake: a grow sets the frame before the emit, a shrink after the answer;
  - live: during a shrink's wait, a click on the strip the capsule left reaches the pill's page as a click
    on the view shown, never the app below; after the answer, a click on the same point reaches a fixture
    window under the panel. If the rig has no such window, slice 3 builds it first (rule 976, item 1).
- **AC-4** Pinning: `x` is the still side, or on entry the side facing the bubble; `y` is the edge facing
  the bubble. Each edge and each clamp is covered. The view's `at` puts its still side at the same point of
  the stage before and after a step.
  [check: geometry::tests::the_pill_grows_from_the_side_that_stays_still, pill::motion::the_capsule_is_pinned_toward_hyper, pages::pill-motion-pinned]
- **AC-5** One step, and the web view never resized [G-A9, G-C3, G-C6]:
  [check: pill::motion::one_set_frame_then_the_event, pill::motion::the_web_view_size_never_changes, e2e::pill_page_never_resizes, e2e::pill_web_view_size_is_fixed]
  - unit, on the `PanelOps` fake: `place`, `set_card_frame` and `place_sheet` each make one `set_frame` on
    the panel, and the event goes after it;
  - unit, on the `PanelOps` fake: across a scripted sequence of pill states, a card, a smaller card, a
    Draft, the sheet and back to rest, no step asks for a web view size, and every visible frame lies
    inside the stage;
  - e2e: from load to the end of a session of pill states, cards, a Draft and the sheet, the page records
    no `resize` event and `innerWidth` and `innerHeight` never change. It fails on the first event or
    change;
  - e2e: the test copy writes the web view's frame to the rig's event log after each frame change. Across
    the same session its size never changes, and its place on screen changes only when the bubble moves.
- **AC-6** A card, a Draft at the sheet's frame and the web sheet keep their visible frame until the page
  answers that it no longer draws them, or until `SETTLE_WAIT`. This covers a leave to a pill and a leave to
  a smaller card.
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
- **AC-12** The stage [G-C4b, G-C5]: every visible frame the panel can take for a bubble's place (each pill
  width at each pin, each card size, the Draft and the sheet) lies inside the stage for that place, at each
  edge and clamp, and with no bubble. The page lays each view out at its payload's place in the stage box;
  a viewport of another size moves no view.
  [check: geometry::tests::every_frame_fits_the_stage, pages::pill-stage-layout]
- **AC-13** Slice 0b: the idle memory at the stage's size stays inside the budget, and after each
  `setFrame:display:` the web view's origin and the window frame land together, with no `resize` in the
  page. The app's own budgets hold with the web view at the stage's size.
  [record: docs/results/<date>-pill-clip-slice-0b.md] [check: live::budgets]

## Prior art and reuse

- `paint_in_order` and `PAINTED` (#707).
- The Draft leave's answer and wait in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`).
- `pill_drawn` (spec 1049 R-11) and `measure-pill.sh` (spec 391 R-50).
- `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`). The spike of spec 391 (`spike391.rs:355`)
  proved the call works on the pill panel, not how WebKit draws after it [G-C7].
- Slice 0's spike harness is a plain WKWebView in an `NSPanel`: no wry, no `tauri-nspanel`, no shadow, no
  Svelte. The real app does more on each resize, so the stale frames it showed carry over to the app in the
  direction that matters: the app can only be worse [G-C7].
- wry's web view parent and autoresizing mask (`wkwebview/mod.rs`, wry 0.57.4), which slice 3 changes for
  the pill panel only.
- `native_bubble::to_appkit` (`native_bubble.rs:189`). `quick_panel.rs:553` has another one, for the
  native panel, and this spec does not use it.
- `pill::key_back` and `KeyBack::PassOn` (`pill.rs:370`), `pill::panel_sync` (`pill.rs:354`).
- `hyperme_core::geometry::grow_from`, and the new `anchor` with its `Anchor` enum.
- `scripts/rig-windows.swift frames` (window bounds). The pixel sampler of PR 1201 stays as a smoke check.
- The motion tokens.

No new crate. `NSAnimationContext` is not needed: the page draws the motion.

## Non-goals

- Today's task rows: the owner chose their hover (#1048).
- Entry and exit motion of their own for cards, the sheet and the Draft. They keep their rise and only stop
  being clipped.
- The pill panel following the bubble's 180 ms glide. That is a follow-up, `NSAnimationContext` over
  `GLIDE_MS`.
- The native quick panel's motion, which belongs to spec 1049.
- A user dragging the sheet's grip: the web view follows the window live, as today (#410). The still corner
  holds while the sheet reflows.
- Follow-ups, both true today [G-C4d, G-C7]: a display scale change re-rasters the web view, and the side
  flipping during a drag re-pins with the frame of before.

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
- "The grown pill showed 120 pt to the left for a frame" (slice 0, end pin, step 1) and "the shrunk pill
  vanished for a frame" (bottom pin, step 2) [G-C1, G-C2]: WebKit's stale layout at the web view's
  top-left. R-7 keeps the web view's size and place on screen, so its last layout equals the current one;
  AC-5 holds it.
- "WebKit tiles the whole stage at idle": slice 0b (a) measures it before any slice, and AC-13 holds the
  budget.
- "The native layer lags the window": the web view's origin lands a frame after the window's frame, and the
  pill jumps. Slice 0b (b) checks it before any slice; a failure sends the spec back to the gates.
- "A sheet grip drag reflowed the stage": the grip resizes the web view live, as today (Non-goals, #410),
  and the still corner holds. A grip drag never happens during a pill's motion.
- "A click in the strip of a shrink went to the wrong place": the known limit, held by AC-3's live check
  [G-C7].
- "E2E checks that read the DOM got slower or flaky": the pill-label waits are `page_has pill`
  (`rig-e2e-lib.sh:4668`) and `card_gone` (`rig-live.sh:202`). Both retry. A label that lingers for 180 ms
  on an exit must still pass them, and slice 2's pull request runs `e2e.yml` and the live checks to show it.

## Decisions

- **D-1** `Change::Clear` plays the exit [C5]. It is the most frequent hide with Hyper, and the owner asked
  that the pill hide with motion. The architect proposed hiding at once. The fading label sits beside
  Hyper's recording for 180 ms. Default with veto for the owner, on the decision card.
- **D-2** Motion goes in the payload, not in an event of its own [A1, C1].
- **D-3** The width changes by transform and opacity: the ends slide and the text cross-fades (R-4). It is
  not a px `width` transition, nor `clip-path` [A9]: both animate what the theme's rule forbids (owner,
  21 December 2026) [G-A7]. The owner chose this on 22 December 2026 (D-7). The design pass judges the look
  on machine images and measures 60 fps again.
- **D-4** Recording and locked enter with scale only, at full opacity, so the key-down budget keeps its
  meaning [R3]. The other option was to fade them and measure at an opacity threshold, which changes what
  the budget means. Default with veto for the owner, on the decision card.
- **D-5** Slice 0 refuted the first R-7: one `setFrame` of a web view whose size changes is not clean
  [G-A1, G-C1, G-C3]. So the spec came back to draft with a new frame design (D-6), as the old D-5 said it
  would, for a fresh architect and critic pass. The visible frames stay those of today, per state, so the
  new design changes nothing the owner sees and does not go back to him for that. His two answers on what
  it needed are D-7 and D-8.
- **D-6** The clip design (the coordinator, 22 December 2026) [G-C5]. The pill panel's WKWebView is created
  once at the stage's size and pinned to the window's still corner; Rust tells the page the stage, and every
  view lays out inside it; `setFrame:display:` only changes how much of an unchanged web view the window
  shows, so WebKit has nothing to lay out again and its stale frame equals the current one. The coordinator
  chose it because it changes nothing the owner sees and adds no area that can swallow clicks. It keeps the
  window equal to the visible frame, so there is no click-through mechanism, the native shadow (R-12), the
  keyboard hand-back and `canBecomeKey` stay as today, and it covers cards and the sheet.
  - **Rejected: design A, a fixed frame with click-through outside the pill** [G-A2 to G-A4], for the
    critic's reasons [G-C4]:
    - `docs/DESIGN.md` (Windows) and `docs/results/2026-11-28-pill-shadow.md` already rejected a padded
      panel: its transparent padding would take clicks meant for the app underneath, and the pill sits just
      above the Dock;
    - toggling `ignoresMouseEvents` from the pointer's place races: the capsule grows under a still
      pointer, the first click after entering, a click during the toggle; each lands on the wrong target or
      is swallowed;
    - it is a second writer of the mouse flag that `panel_sync` sets for R-3;
    - the native shadow goes stale while the capsule moves inside a still frame, so it must be drawn by the
      page, which `docs/DESIGN.md` forbids, or turned off during motion [G-A6];
    - cards, the Draft and the sheet still resize, so the risk moves there, and the only cure, resizing
      while nothing is drawn, adds a visible gap the owner would have to accept [G-C4e].
  - **Not needed with D-6:** the pointer monitor and its idle cost [G-A5], CSS shadows [G-A6], and
    `pending` for the sheet and Draft only [G-A10].
- **D-7** The owner's answer on the width (22 December 2026, by button through the coordinator): "Bordes
  deslizan, texto funde". The pill's ends slide to the new width while the old text cross-fades to the new,
  with transform and opacity only, and no `width` animation, as his rule of 21 December in the theme says
  (R-4, D-3) [G-A7].
- **D-8** The owner's answer on the proof (22 December 2026, by button through the coordinator): "Con las
  pruebas automáticas". Machine checks on events and the DOM are enough: the page never resizes during
  motion, and the content never lays out again (AC-3, AC-5). There is no filming run on his Mac and no
  Screen Recording grant [G-C6]. Rule 976 holds: each behaviour has its machine check, and the owner
  accepted those checks as the proof.

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Idle memory, with the pill panel's web view at the stage's size | under 100 MB (`CLAUDE.md`) | slice 0b (a), then `live::budgets` (AC-13) |
| Idle CPU, same | near 0% | `live::budgets` |
| Key-down to recording | under 50 ms, and in the 21 December range | `measure-pill.sh` (AC-9) |
| The pill's motion | 60 fps, as the bead was measured on 21 December | the design pass (D-3) |
