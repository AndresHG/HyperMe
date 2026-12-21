# The pill moves in and out, in one step, from Hyper's side (issue 1192)

**Status:** draft revision after slice 0, 22 December 2026: the clip design (D-6), third draft. It answers
both gates' passes on the second draft ([H-A1] to [H-A12], [H-C1] to [H-C12]). It waits for the gates'
re-check, then the owner's approval through the coordinator.

- **History.** The owner approved the first design on 21 December 2026 ("Sí, así", by button through the
  coordinator), with D-1 and D-4 as written, on condition that slice 0 pass. Slice 0's spike did not prove
  one `setFrame` clean and showed two stale frames, so the spec went back to the gates (D-5). The second
  draft (PR 1209, `9abff98`) brought the clip design; the architect answered CHANGE FIRST and the critic
  FIX FIRST.
- **Behaviour approved** by the owner on 21 December 2026, through the coordinator, for feedback item 49:
  "Eso y también lo pequeño". His answers of 22 December 2026 are D-7 and D-8. The coordinator's defaults of
  the same day, which the owner may veto, are D-9 and D-10.
- Size L: it touches the live dictation path, the keyboard hand-back, and the page–Rust interface.
- **Gates.** All passes are posted on issue 1192 or on PR 1209:
  - the architect pass on the first design, tagged [A1] to [A10] below;
  - the critic pass, tagged [C1] to [C11];
  - the re-check of this spec's first draft, tagged [R1] to [R8];
  - a narrow check of those answers, tagged [N1] to [N8];
  - after slice 0, the architect's return pass, tagged [G-A1] to [G-A10], and the critic's, tagged
    [G-C1] to [G-C7];
  - on the second draft, the architect's pass, tagged [H-A1] to [H-A12], and the critic's, tagged [H-C1] to
    [H-C12].

  Each asked for changes, and they are answered here. Decisions lists the findings not taken.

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
    says. Every other shrink resizes at once (`:1557` to `:1561`).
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
- **R-4** When the width changes between two shown states, HyperMe shall move each end of the capsule from
  its old x in the stage to its new x, while the old text cross-fades to the new, over `--duration` with
  `--easing` [G-A7, H-A10, H-C6, D-3, D-7]:
  - only `transform` and `opacity` animate, never `width` (the theme's rule, owner, 21 December 2026);
  - the end caps move by `translateX`, the middle by `scaleX`, and the old and new labels cross-fade by
    opacity;
  - with a still side, that end does not move; a step from a centred frame to a clamped one has no still
    side, and both ends move;
  - when the new frame holds the old one, the window takes it before the page draws; when it shrinks, the
    window keeps the old frame until the page reports the end of the motion;
  - under Reduce motion the ends take their new place at once and the labels cross-fade over 120 ms.
- **R-5** Each view's place shall come from the frame `hyperme_core::geometry::grow_from` returns, so a
  narrow area shrinks it to the room as today [H-A10]. The page gets that place in points (R-16), never only
  a side [G-C4d]. The scale of R-1 and R-2 starts from the point facing the bubble [C2, H-C6]:
  - horizontally `geometry::anchor` (`start`, `centre` or `end`): the side facing the bubble;
  - vertically the edge facing the bubble: the bottom when Hyper is below, the top when Hyper is above, the
    centre beside Hyper or with no bubble.

  The anchor is only the scale's origin for entry and exit; a width step moves by R-4.
- **R-6** When a card, a Draft at the sheet's frame or the web sheet leaves for a smaller frame inside the
  current one [C6], the window shall take the smaller visible frame only once the page reports it no longer
  draws them, or once `SETTLE_WAIT` has passed. This covers a leave to a pill and a leave to a smaller card
  [R5]. A card or the sheet leaving to nothing is an exit (R-2): it waits, and the keyboard hand-back passes
  the key on [N8]. A card replaced by a frame that holds the current one applies at once. The web view does
  not change in any of these (R-7).
- **R-7** The pill panel's web view shall have the stage's size and place on screen (R-15) [D-6, G-C5,
  H-A1, H-A2, H-C4]. A frame change only changes how much of an unchanged web view the window shows.
  - The web view has no autoresizing: wry's parent view stops resizing its subviews
    (`setAutoresizesSubviews(false)`), or the web view's mask is none.
  - On every change of the window's frame, the web view's origin in the window is set to the stage's AppKit
    origin minus the window's new AppKit origin, with the flip height read from `NSScreen.screens()[0]`.
    That holds at every pin and clamp and with no bubble.
  - Every change of the window's frame shall be one main-thread block inside a `CATransaction` with actions
    disabled, in this order: the web view's origin, one `setFrame:display:` in AppKit coordinates, then the
    event that draws the view [A8, C6, G-C3]. Never `set_size` then `set_position`. This covers `place`
    (`runtime.rs:3199`), `set_card_frame` (`:2336`) and `place_sheet` (`:4322`) [A6].
  - The window still equals the visible frame, as today: it takes no click outside the visible frame, its
    native shadow follows what is drawn (R-12), and `canBecomeKey` and the keyboard hand-back are
    unchanged.
  - No grip resizes the sheet today [H-A9, H-C10]. When #410 adds one, it changes only the visible frame,
    inside a stage that already holds `limits().max`, so the web view keeps its size.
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
- **R-12** The macOS shadow shall be computed again twice during each motion, at 40 and 220 ms from the
  motion's start, as today's `shadow` does from a resize (`runtime.rs:3243` to `:3255`), and after each
  frame a step applies [A5, C8, H-A7, D-9]. The shadow is turned off when an exit starts, with or without the
  bubble. The design pass judges it on machine images.
- **R-13** The dictation engine shall never wait for the page. A view's paint is never deferred; only a
  shrinking frame waits [A10].
- **R-14** When a view arrives while a step waits (an exit, a shrink or a card leave), HyperMe shall drop
  the waiting step and treat the view as a change from what the page draws now [R4]:
  - **Rust:** `old`, for the choice between grow and shrink, is the last visible frame sent. If the new
    visible frame holds the old one, it applies at once; if it lies inside it, it becomes the new waiting
    step; otherwise R-17 applies. The web view's size is never part of the choice (R-7).
  - **Page:** it cancels the exit and animates from the capsule's current transform and opacity to the new
    state, and never restarts from 0. Opacity also continues from where it is, except for recording and
    locked, whose first frame is drawn at opacity 1, as on entry [N4].
- **R-15** The stage shall be `geometry::stage(place, area)`: the bounding box of the room-clamped frames
  every view can take at that bubble place [H-A1, H-C3]. That is each pill width from the bead to 420 pt,
  each card up to its room (`native_bubble::card_room`), the Draft and the sheet up to `limits().max`
  (`geometry.rs:611`), at every pin and clamp, and with no bubble. It is not a constant.
  - Its size and place change only while nothing is drawn.
  - While a view shows, a bubble drag or a screen change keeps the stage at the same offset from the window:
    the window and the web view move together, position only [H-C7].
  - When the next view's frame does not lie inside a stage kept that way, R-17 applies: the old view goes at
    once, and the stage is placed again for the bubble's place before the new view draws.
  - The part of the stage outside the window is not on screen and takes no click.
- **R-16** The page shall lay out every view (pill, card, Draft, sheet) inside a stage box of the size Rust
  sends, at the place in the stage that the view's payload names [G-C4d]. It never lays out against the
  viewport's size. It shall ignore a click outside the capsule's or card's current box, so a click in a
  strip the capsule has left, or not yet reached, does nothing [H-C8, D-10].
- **R-17** When a new view's visible frame does not lie inside the window's current frame, and does not
  hold it either, HyperMe shall apply the new frame at once and drop the old view at once, with no motion
  and no wait [H-C1]. Examples are the sheet beside the bubble and a pill centred over it, in either order,
  and a dictation that replaces the open sheet (`runtime.rs:1474`). It never takes the union of the two
  frames, which would cover Hyper's cell.

R-2, R-3, R-8 to R-11 and R-13 stay as approved on 21 December 2026, with "panel" for the window. R-4 to
R-7, R-12 and R-14's frame parts are rewritten for the clip design. R-15 to R-17 are new.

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

On a GitHub-hosted `macos-26` runner, measured by machine, in a throwaway harness. It holds a WKWebView in
a pill-sized `NSPanel`, pinned by R-7's own block (no autoresizing, the explicit origin, the
`CATransaction`). Its numbers go into `docs/results/<date>-pill-clip-slice-0b.md`. The thresholds and the
fallback below are fixed now, before the run.

- **(a) Memory, CPU and paint at the worst-case stage** [H-A4, H-C5].
  - The stage is the worst case: room-height cards and the sheet at `limits().max` on the largest display
    the app supports. The harness sets that size whatever the VM's screen.
  - `scripts/measure-idle.sh` counts every process: the app and every WebKit helper (WebContent, GPU,
    Networking). `idle-compare.sh` is not used: it reads the main process only (`:12`, `:141`).
  - It runs at rest (hidden), and with a pill shown, the working shimmer included, each with the web view at
    the stage's size and again at the window's size. It reads memory and CPU.
  - **Pass:** the WebKit helpers' footprint at the stage's size is within 10 MB of the same page at the
    window's size (more means WebKit tiles beyond the window). The app's measured idle total plus that
    difference is under 100 MB. Idle CPU at rest stays near 0%: no more than the window-size run plus its
    own spread.
  - **Paint:** the harness also says whether WebKit paints the whole stage or only the part the window
    shows. If it paints only the visible part, a grow can show an unpainted strip for a frame. (b)'s capture
    looks for that strip.
- **(b) The native layer lands with the window** [H-A3, H-C5].
  - After each block, the harness captures the window once with `CGWindowListCreateImage` of its window id,
    on the display tick after the block. It finds the capsule's column and compares it with where the stage
    puts it. That is one capture per event, so it does not depend on the stream's frame rate.
  - It runs at the centre pin (grow and shrink), the end pin, and a change from a centred frame to a clamped
    one.
  - **Fail:** a capsule more than 1 pt from its place, a blank or unpainted strip in the newly shown part,
    or a `resize` event or a change in `innerWidth` or `innerHeight` in the page.
  - **Said beforehand:** the VM's display stalls (gaps of 33 to 93 ms in run 50900645137) may make a
    capture land later than the tick after the block. The harness records each capture's time against the
    block. A capture more than two ticks late counts as inconclusive, never as clean. If (b) is
    inconclusive, the proof of the native step rests on the spike's evidence: in run 50900645137 the lag
    frames showed native geometry in step with the window frame. It stays a residual risk, outside D-8.
  - It notes `clipsToBounds`: it defaults to false since macOS 14, so it is the window that clips.
- **The real stack.** The harness is a plain WKWebView. AC-5's e2e checks on the real app are the proof for
  the real stack (wry, `tauri-nspanel`, the shadow, Svelte) [H-C5].
- **If (a) or (b) fails**, the spec goes back to the gates. The fallback for (a), named now: one stage per
  kind of view (pill, card, sheet), the web view taking the next kind's stage only while nothing is drawn.
  WebKit's private clip-to-visible-rect setting is not a fallback: it is private and unverified.

### The payload [A1, C1]

`stage`, `pill`, `pill-hidden` and `card` carry what the page lays out [R5]:

```rust
pub struct Stage { pub width: f64, pub height: f64 }   // geometry::stage(place, area), R-15
pub struct Pill { #[serde(flatten)] pub view: View, pub motion: Option<Motion> }
pub struct PillHidden { pub motion: Option<Motion> }
pub struct Card {
    #[serde(flatten)] pub card: pill::Card,
    pub motion_serial: Option<u64>,
    pub frame: Option<geometry::Rect>,   // the card's frame in the stage, in points (R-16)
    pub window: Option<geometry::Rect>,  // the window's visible frame in the stage [H-A11]
}
pub struct Motion {
    pub serial: u64,           // the panel's generation; the page's answer names it
    pub frame: geometry::Rect, // the view's frame in the stage, from grow_from [H-A10]; 14 wide for the bead [C10]
    pub window: geometry::Rect,// the window's visible frame in the stage now: the held one while a shrink waits [H-A11, H-C12]
    pub x: geometry::Anchor,   // Start | Centre | End: the scale's origin on entry and exit only [H-C6]
    pub y: geometry::Pin,      // Top | Centre | Bottom (Edge already exists, geometry.rs:106) [N8]
    pub at_once: bool,         // R-11, R-17: no motion
    pub full_opacity: bool,    // R-1: recording and locked
}
```

- `View` does not change; it is built in 135 places. The sheet is a `View` too, so its place comes in
  `Motion.frame`.
- `frame` and `window` are computed in Rust apart from each other: `frame` from `grow_from`, `window` from
  the gate's last frame sent. So the page check of AC-3 has a frame of its own to hold the capsule to.
- `Stage` is emitted before the first view and returned by `pill_view` for a page that loaded late. The page
  sizes its stage box to it, so a stray change of the viewport never moves a view.
- A payload with no `motion` (or a card with no `frame`) draws as today, at once, filling the window. That
  covers the existing page checks and the slices before the stage lands [C10, H-C2].
- `PillHidden` goes from a unit struct to an object, and `Card` gains three fields, so the typed bindings
  (spec 257) are regenerated (`bindings.rs:194`).
- `pill::Card::Command` already carries its own `serial` (`pill.rs:870`), which the page sends back on every
  click. So the card's motion field is `motion_serial`, never `serial` [N5], and a bindings test holds the
  two apart.
- `card-keys` is emitted from the worker today (`runtime.rs:2143`). Slice 4 moves it onto the same
  main-thread path, after `card`, so `showCard`'s reset of the key state cannot overtake it [N8].

### One gate for frames and paints [A2, A3]

- **The gate.** Every pill and card emit and every frame change goes through
  `paint_in_order(generation, …)`, as cards do today. That includes the emit at `runtime.rs:690` [A6].
  The gate keeps the last visible frame sent beside `PAINTED` (`Mutex<(u64, Option<Rect>)>`). That frame is
  `old` for the choice between grow, shrink and R-17, and it is `Motion.window`.
- **The choice** for a new visible frame `new` against `old`: `new` holds `old`, so it applies at once;
  `new` lies inside `old`, so it waits (R-4, R-6); neither, so R-17 applies it at once and drops the old
  view. A pure function, `pill::step(old, new)`, makes the choice, and `geometry::tests` lists the bubble
  places where the sheet's and a pill's frames are not nested [H-C1].
- **The waiting step.** It lives in `Shared` as `pending: Option<Pending { generation, frame, order_out }>`.
  `frame` is the window's visible frame still to apply; the web view's origin is computed from it and the
  stage when it applies. It is never a size for the web view. It is set or cleared in the same critical
  section that bumps `generation`.
- **One panel state, lock-free** [R1, R2, N3]. `PANEL_SHOWING` becomes `PANEL_STATE`, one `AtomicU8`:
  `Hidden`, `Showing` or `Leaving`. A single store moves it, so the main thread can never read a hidden
  panel between two stores. It is written in the same critical sections as `pending`.
  - It is `Leaving` only while an exit waits: a step whose `order_out` is set [N1]. A shrink or a card
    giving way to a smaller card waits with the state still `Showing`. Its shadow and its clicks on the
    capsule are unchanged.
  - **The strip** [G-C7, H-A8, H-C8, D-10]. During a shrink's wait, for up to `SETTLE_WAIT`, the strip the
    capsule no longer covers is still in the window, and during an entry the strip the capsule has not yet
    reached is too (180 ms). A click there goes to the panel, not to the app below, and the page ignores it
    (R-16). Today only the shrink to the bead holds such a strip, for 200 ms. AC-3 holds it with page and
    live checks.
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
- **A moved bubble.** `place_current` while a view shows moves the window and the stage together, position
  only (R-15). While a step waits it updates `pending.frame` by the same offset instead of cutting the exit
  [A6, C3, H-C7]. Frames are computed before the lock, because `screen()` waits on the main thread.
- **The web view at the stage's size** [D-6, H-A2]. wry 0.57.4 makes a `WryWebViewParent` the window's
  content view, not flipped, with a width- and height-sizable mask, and gives the WKWebView the same mask
  (`wkwebview/mod.rs:549`, `:735` to `:743`). AppKit applies masks inside `setFrame:`, so any mask would move
  the web view again after its origin is set. So the parent stops resizing its subviews, and the web view's
  frame is set only by R-7's block, through a closure variant of `on_panel`. wry's `set_bounds` does nothing
  for a web view that is not a child (`mod.rs:1109`), so nothing else moves it.
- **`setFrame`.**
  - It reuses `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`).
  - It runs in R-7's block: a `CATransaction` with actions disabled; the web view's origin (the stage's
    AppKit origin minus the window's new AppKit origin); `setFrame:display:`; the emit.
  - It converts with `native_bubble::to_appkit`, reading the flip height inside the closure from
    `NSScreen.screens()[0]`, never from `main_height()`.
  - Other systems keep setting the size, then the position, and their web view still follows the window.
- **A seam for AC-5.** The existing `PanelOps` trait (`pill.rs:384`: order, ignore_mouse, shadow_off) gains
  `set_frame(visible, web_view_origin)` and `emit`, and a recording fake keeps them in order [N8]. Neither
  takes a size for the web view, so no step can ask for one [G-C3]. On macOS the real implementation calls
  AppKit; tests use a recording fake.

### The page

- **The stage box.** One box of the `Stage` size holds every view. The body no longer centres anything.
- **Pinning.** Each view is placed in the stage box at its payload's `frame`. `transform-origin` is the
  R-5 point from `x` and `y`.
- **Motion.** Entry and exit are CSS animations of `transform` and `opacity`. A width step follows R-4: each
  end cap by `translateX` from its old x to its new x, the middle by `scaleX`, the labels by opacity [G-A7,
  H-C6]. No layout property is animated, so WebKit lays out nothing during a motion.
- **Clicks.** A click outside the capsule's or card's current box (its animated box, read from the DOM) does
  nothing (R-16).
- **The look, judged by machine** [H-A12, H-C11, D-7]:
  - `pages-look.yml` makes images of a grow and a shrink at the start, centre and end pins, paused at 0, 50
    and 100% with the animations' `currentTime`.
  - The design pass judges them by named criteria: no seam between the caps and the middle; nothing in the
    middle stretched (the shimmer, the border); the caps keep their radius; both labels readable halfway;
    the last frame equals `pill.png`.
  - Frames: a frame probe in the pages job (`pages::pill-motion-frames`) counts the animation frames of the
    same steps and is compared with its own run on the base commit, on the same runner. It fails when head
    drops more frames than base plus base's spread. Hosted headless WebKit draws about 23 frames a second
    (PR 1196), so the probe holds the motion to no worse than today, not to 60 fps; the 60 fps of
    `docs/results/2026-12-21-perf-fluidity.md` were measured on the owner's Mac, and no machine check here
    claims them.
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
| `:1474`, a dictation replaces the open sheet | R-17: the pill's frame at once, the sheet dropped |
| `:1512`, the 200 ms timer | removed; the step waits (R-4) |
| `:1524`, the native sheet takes the slot | at once, with `at_once` (R-11) |
| `:1559`, a grow | in the gate: panel ordered in, R-7's block (R-7, R-8) |
| `:1598` to `:1602`, `place_current` | in the gate; window and stage move together; `pending.frame` moves by the same offset (R-15) |
| `:3243`, `shadow` | two invalidations from the motion's start, and after each step (R-12) |
| `:3308` `hide_as`, `:3370` | the step waits (R-2, R-6) |
| `:2002` and `:2324`, through `set_card_frame` (`:2336`) | in the gate; R-7's block; a smaller card inside waits (R-6), one beside applies at once (R-17) |
| `:3199` `place` | R-7's block; the web view keeps its size |
| `:4322` `place_sheet` | R-7's block; the web view keeps its size |

### Slices

Master never breaks between slices [H-C2]. No step waits until the page answers `pill_settled`, and the
page lays out in the stage only in the pull request that gives the web view the stage's size.

0. Done: the spike and the pixel sampler (above).
0b. The M-sized check of the clip design (above). If (a) or (b) fails, the spec goes back to the gates.
1. The payload with `Stage`, `frame` and `window`, `geometry::stage` and `pill::step`, `PANEL_STATE`, the
   gate, and the `PanelOps` seam, with their unit tests (`pill::motion::*`, `geometry::tests::*`). Every
   step still applies at once, as today, and the page ignores the new fields.
2. The web view at the stage's size, R-7's block, and the page's stage box with every view at its `frame`,
   in one pull request, with R-17 and the click rule of R-16. No motion and no wait yet. The e2e checks of
   AC-5 land here.
3. The page's motion (R-1, R-2, R-4) and its answers, together with `pending`, `pill_settled` and
   `SETTLE_WAIT`, so a wait goes in only with the answer that ends it. The page checks
   (`pages::pill-motion-*`) and the look images. Re-approve `pill.png` [C11].
4. Cards with `motion_serial`, `card-keys` on the main-thread path, the shadow (R-12), and the live checks.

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
- **AC-3** Width, the frame and the strip [G-A7, G-C6, G-C7, H-A11, H-C8, H-C12]:
  [check: pages::pill-motion-width, pages::pill-motion-frames, pages::pill-motion-inside-the-frame, pages::pill-strip-click-does-nothing, pill::motion::a_shrink_waits_and_a_grow_does_not, live::pill_strip_click_does_nothing]
  - page DOM: during a width step only `transform` and `opacity` animate on the capsule and its parts, no
    `width` or other layout property changes, each end moves from its old x to its new x, and the two
    labels cross-fade. It fails if any layout property is animated;
  - page frame probe: the same steps drop no more frames than the base commit plus its spread, on the same
    runner;
  - page DOM: at every animation frame of a scripted sequence (entry, grow, shrink, a centred-to-clamped
    step, exit, at each pin), the capsule's animated box lies inside the latest payload's `window`, which
    Rust computes apart from `frame`. It fails on the first frame a box crosses an edge;
  - page DOM: a click in the strip beside a shrinking or entering capsule calls nothing;
  - unit, on the `PanelOps` fake: a grow sets the frame before the emit, a shrink after the answer;
  - live: during a shrink's wait, a click on the strip the capsule left reaches neither `pill_clicked` nor
    the app below, and the page does nothing.
- **AC-4** Pinning, for steps with a still side [H-C6]: that side stays at the same point of the stage
  before and after the step; the scale of entry and exit starts from the side and edge facing the bubble.
  Each edge, each clamp and a narrow area that shrinks the frame to its room are covered [H-A10].
  [check: geometry::tests::the_pill_grows_from_the_side_that_stays_still, geometry::tests::a_narrow_area_shrinks_the_pill_to_its_room, pill::motion::the_capsule_is_pinned_toward_hyper, pages::pill-motion-pinned]
- **AC-5** One step, and the web view never resized [G-A9, G-C3, G-C6, H-C5]:
  [check: pill::motion::one_set_frame_then_the_event, pill::motion::the_web_view_size_never_changes, e2e::pill_page_never_resizes, e2e::pill_web_view_size_is_fixed]
  - unit, on the `PanelOps` fake: `place`, `set_card_frame` and `place_sheet` each make one `set_frame` on
    the panel, with the web view's origin, and the event goes after it;
  - unit, on the `PanelOps` fake: across a scripted sequence of pill states, a card, a smaller card, a
    Draft, the sheet and back to rest, no step asks for a web view size, and every visible frame lies
    inside the stage;
  - e2e: from load to the end of a session of pill states, cards, a Draft and the sheet, the page records
    no `resize` event and `innerWidth` and `innerHeight` never change. It fails on the first event or
    change;
  - e2e: the test copy writes the web view's frame to the rig's event log after each frame change. Across
    the same session its size never changes, and its place on screen changes only when the bubble moves.
  - These run the real app, so they are the proof for the real stack; slice 0b's harness is a plain
    WKWebView.
- **AC-6** A card, a Draft at the sheet's frame and the web sheet keep their visible frame until the page
  answers that it no longer draws them, or until `SETTLE_WAIT`, when the new frame lies inside theirs. This
  covers a leave to a pill and a leave to a smaller card.
  [check: pill::motion::a_card_leaves_before_the_panel_shrinks, pill::motion::a_smaller_card_waits, pages::pill-motion-card-leaves, bindings::card_motion_serial_is_not_the_command_serial]
- **AC-7** Stale answers and views during a wait:
  [check: pill::motion::a_stale_answer_changes_nothing, pill::motion::a_recording_drops_the_wait, pill::motion::a_view_during_an_exit_is_a_change, pages::pill-motion-interrupted-exit]
  - an answer for an older serial, one after a newer view, and one after a recording came change nothing,
    and the newer view's own frame stays;
  - a view during an exit continues from what the page draws, with no restart from 0, and a recording or
    locked view that arrives during an exit draws its first frame at opacity 1 (R-14).
- **AC-8** When the native panel takes the slot, the pill goes at once (`at_once`), with no wait.
  [check: pill::motion::the_native_panel_takes_the_slot_at_once]
- **AC-9** Key-down to recording keeps its meaning and its budget [H-A6]:
  [check: pill::motion::the_engine_never_waits, pages::pill-motion-recording-visible-first-frame, live::pill_drawn_after_key_down] [record: docs/results/<date>-pill-motion-key-down.md]
  - the engine never waits on the page;
  - the recording state's first frame is drawn at full opacity, so `pill_drawn`'s mark for `measure-pill.sh`
    still marks the first frame that shows the dictation (spec 391 R-50);
  - slice 4's pull request runs `measure-pill.sh` on the base and the head on the same hosted runner, and
    the results file records both. It fails when the head's median is over the base's median plus the base's
    spread.
- **AC-10** The shadow is computed again twice during each motion, timed from its start, and after each
  applied step and each entry's answer; it is off from the start of each exit.
  [check: pill::motion::the_shadow_is_computed_again_during_a_motion, pill::motion::the_shadow_is_computed_again_after_a_step, pill::motion::the_shadow_is_off_during_an_exit]
- **AC-11** The keyboard: while a step waits, the hand-back passes the key on and never orders the panel
  out. Keystrokes typed during a sheet's exit reach the app that had them.
  [check: pill::tests::key_back_passes_on_while_leaving, live::keys_reach_the_app_during_a_sheet_exit]
- **AC-12** The stage [G-C4b, G-C5, H-A1, H-C3, H-C7]:
  [check: geometry::tests::every_frame_fits_the_stage, geometry::tests::the_stage_keeps_its_offset_on_a_drag, pages::pill-stage-layout]
  - every visible frame a view can take at a bubble place (each pill width at each pin, each card up to its
    room, the Draft and the sheet up to `limits().max`) lies inside `geometry::stage` for that place. The
    cases cover the left, middle and right thirds of the top and bottom edges, both side edges, each clamp,
    a narrow area, and no bubble;
  - while a view shows, a bubble drag keeps the stage at the same offset from the window;
  - the page lays each view out at its payload's `frame` in the stage box; a viewport of another size moves
    no view.
- **AC-13** Memory and CPU with the web view at the stage's size [H-A4, H-A5]: slice 0b (a) passes its
  thresholds, and slice 2's pull request runs `scripts/measure-idle.sh` (every WebKit helper counted) on the
  base and the head on the same hosted `macos-26` runner. It fails when the head's idle footprint is over the
  base's by more than 10 MB, or its idle total reaches 100 MB, or its idle CPU is over the base's plus the
  base's spread.
  [record: docs/results/<date>-pill-clip-slice-0b.md] [record: docs/results/<date>-pill-clip-idle.md]
- **AC-14** A view whose frame is not nested with the current one applies at once and drops the old view at
  once, never the union: the sheet beside the bubble after a pill, a pill after the sheet, and a dictation
  over the open sheet [H-C1].
  [check: pill::motion::a_view_outside_the_held_frame_applies_at_once, geometry::tests::the_sheet_and_the_pill_are_not_nested_here, pill::motion::a_dictation_over_the_sheet_draws_at_once]

## Prior art and reuse

- `paint_in_order` and `PAINTED` (#707).
- The Draft leave's answer and wait in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`).
- `pill_drawn` (spec 1049 R-11) and `measure-pill.sh` (spec 391 R-50).
- `scripts/measure-idle.sh`, which counts the WebKit helpers (#194).
- `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`). The spike of spec 391 (`spike391.rs:355`)
  proved the call works on the pill panel, not how WebKit draws after it [G-C7].
- Slice 0's spike harness is a plain WKWebView in an `NSPanel`: no wry, no `tauri-nspanel`, no shadow, no
  Svelte. The real app does more on each resize, so the stale frames it showed carry over to the app in the
  direction that matters: the app can only be worse [G-C7].
- wry's web view parent and autoresizing mask (`wkwebview/mod.rs`, wry 0.57.4), which slice 2 turns off for
  the pill panel only.
- `native_bubble::to_appkit` (`native_bubble.rs:189`). `quick_panel.rs:553` has another one, for the
  native panel, and this spec does not use it.
- `pill::key_back` and `KeyBack::PassOn` (`pill.rs:370`), `pill::panel_sync` (`pill.rs:354`).
- `hyperme_core::geometry::grow_from`, `room`, `limits` and `native_bubble::card_room`, which
  `geometry::stage` builds on; the new `anchor` with its `Anchor` enum.
- `scripts/rig-windows.swift frames` (window bounds). The pixel sampler of PR 1201 stays as a smoke check.
- The motion tokens, and today's two shadow invalidations (`runtime.rs:3243`).

No new crate. `NSAnimationContext` is not needed: the page draws the motion.

## Non-goals

- Today's task rows: the owner chose their hover (#1048).
- Entry and exit motion of their own for cards, the sheet and the Draft. They keep their rise and only stop
  being clipped.
- The pill panel following the bubble's 180 ms glide. That is a follow-up, `NSAnimationContext` over
  `GLIDE_MS`.
- The native quick panel's motion, which belongs to spec 1049.
- The sheet's grip (#410). R-7 says what it must keep.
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
- "The recording pill was drawn outside the sheet-sized window and nobody saw it start" [H-C1]: R-17 and
  AC-14.
- "Every shrink waited 400 ms after slice 1": no wait goes in before the page answers (Slices) [H-C2].
- "A card grew past the stage": the stage is the bounding box per place, with cards up to their room
  (R-15, AC-12) [H-A1, H-C3].
- "Autoresizing moved the web view half the step again at the centre pin": no mask, the explicit origin,
  one `CATransaction` (R-7) [H-A2, H-C4].
- "WebKit tiles the whole stage at idle": slice 0b (a) measures it at the worst-case stage with every
  helper, and AC-13 holds the budget in the pull request.
- "WebKit painted only the visible part, and each grow showed a blank strip": slice 0b (a) and (b) look for
  it.
- "The native layer lags the window": slice 0b (b) captures it per event. If the VM leaves it inconclusive,
  it stays a named residual risk (D-8).
- "After a drag with a pill shown, the next view jumped": the stage keeps its offset during a drag and is
  placed again only through R-17, with the old view dropped first (R-15).
- "A click beside a shrinking pill went nowhere": that is D-10's default, held by AC-3.
- "E2E checks that read the DOM got slower or flaky": the pill-label waits are `page_has pill`
  (`rig-e2e-lib.sh:4668`) and `card_gone` (`rig-live.sh:202`). Both retry. A label that lingers for 180 ms
  on an exit must still pass them, and slice 3's pull request runs `e2e.yml` and the live checks to show it.

## Decisions

- **D-1** `Change::Clear` plays the exit [C5]. It is the most frequent hide with Hyper, and the owner asked
  that the pill hide with motion. The architect proposed hiding at once. The fading label sits beside
  Hyper's recording for 180 ms. Default with veto for the owner, on the decision card.
- **D-2** Motion goes in the payload, not in an event of its own [A1, C1].
- **D-3** The width changes by transform and opacity: each end moves from its old x to its new x and the
  text cross-fades (R-4). It is not a px `width` transition, nor `clip-path` [A9]: both animate what the
  theme's rule forbids (owner, 21 December 2026) [G-A7]. The owner chose this on 22 December 2026 (D-7). The
  design pass judges the look on the paused images of the pages job, and the frame probe holds it to the
  base (The page) [H-A12, H-C11].
- **D-4** Recording and locked enter with scale only, at full opacity, so the key-down budget keeps its
  meaning [R3]. The other option was to fade them and measure at an opacity threshold, which changes what
  the budget means. Default with veto for the owner, on the decision card.
- **D-5** Slice 0 refuted the first R-7: one `setFrame` of a web view whose size changes is not clean
  [G-A1, G-C1, G-C3]. So the spec came back to draft with a new frame design (D-6), as the old D-5 said it
  would, for a fresh architect and critic pass. The visible frames stay those of today, per state, so the
  new design changes nothing the owner sees, apart from D-9 and D-10, which go to him as defaults.
- **D-6** The clip design (the coordinator, 22 December 2026) [G-C5]. The pill panel's WKWebView has the
  stage's size and place, with no autoresizing; Rust tells the page the stage, and every view lays out inside
  it; `setFrame:display:` only changes how much of an unchanged web view the window shows, so WebKit has
  nothing to lay out again and its stale frame equals the current one. The coordinator chose it because it
  changes nothing the owner sees and adds no area that can swallow clicks beyond D-10's strip. It keeps the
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
  - **Rejected: a constant stage** (the second draft's `geometry::STAGE`): the sheet beside the bubble and a
    pill centred over it need a box wider than either, and cards grow to their room [H-A1, H-C3].
  - **Rejected: the union of the old and new frames** while a step waits: it would cover Hyper's cell
    [H-C1].
  - **Not needed with D-6:** the pointer monitor and its idle cost [G-A5], CSS shadows [G-A6], and
    `pending` for the sheet and Draft only [G-A10].
- **D-7** The owner's answer on the width (22 December 2026, by button through the coordinator): "Bordes
  deslizan, texto funde". The pill's ends slide to the new width while the old text cross-fades to the new,
  with transform and opacity only, and no `width` animation, as his rule of 21 December in the theme says
  (R-4, D-3) [G-A7].
- **D-8** The owner's answer on the proof (22 December 2026, by button through the coordinator) [H-C9]. His
  card said the machine checks prove the page never changes size during motion, not a filmed proof on
  screen, and he chose that ("Con las pruebas automáticas", 22 December 2026). So there is no filming run on
  his Mac and no Screen Recording grant [G-C6].
  - **What the machine checks prove:** the page sees no `resize` and no change of its inner size; the web
    view's size never changes; every frame change is one `setFrame:display:` after the web view's origin and
    before the emit; the capsule's box stays inside the window's frame at every animation frame; only
    `transform` and `opacity` animate (AC-3, AC-5, AC-12).
  - **What they do not prove** [H-A3, H-C5]: that the window's edge and the web view's layer land on
    screen in the same composited frame. Slice 0b (b) tries to catch it per event; if the VM leaves that
    inconclusive, it stays a residual native risk, outside D-8.
  - Rule 976 holds: each behaviour has its machine check, and the owner accepted those checks as the proof.
- **D-9** The shadow during motion (the coordinator, 22 December 2026; default, owner may veto) [H-A7]. The
  shadow is computed again twice during each motion, timed from the motion's start as today (40 and
  220 ms), and after each step (R-12). It may lag a moment and catch up. The design pass judges it on
  machine images. The other option, computing it at every frame of a motion, was not measured.
- **D-10** The click strip (the coordinator, 22 December 2026; default, owner may veto) [H-A8, H-C8]. For up
  to 0.4 s beside a shrinking pill, and for 180 ms beside one growing in, a click is caught by HyperMe and
  ignored, instead of reaching the app underneath: the page ignores clicks outside the capsule's current
  box (R-16). Today only the shrink to the bead does this, for 0.2 s.

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Idle memory, every process, with the web view at the worst-case stage | under 100 MB (`CLAUDE.md`), and within 10 MB of the base | slice 0b (a), then `measure-idle.sh` base against head (AC-13) |
| Idle CPU, same | near 0%, no more than the base plus its spread | same |
| Key-down to recording | under 50 ms; head's median within base's median plus its spread | `measure-pill.sh` base against head (AC-9) |
| The pill's motion | no more dropped frames than the base plus its spread, on the same runner | `pages::pill-motion-frames` (The page) |
