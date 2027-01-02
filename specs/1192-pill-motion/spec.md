# The pill moves in and out, in one step, from Hyper's side (issue 1192)

**Status:** approved by the owner on 22 December 2026 ("Sí, apruébala", by button through the
coordinator), after he was shown the five changes in "What changed since you approved it". This is the
clip design (D-6), eleventh and final draft. It answers both gates' passes on the tenth draft ([P-A1] to
[P-A10], [P-C1] to [P-C12]) with the coordinator's decisions of 22 December 2026, all inside design B:
there is no `Cut` and nothing is hidden while a view shows.

- **History.**
  - The owner approved the first design on 21 December 2026 ("Sí, así", by button through the
    coordinator), with D-1 and D-4 as written, on condition that slice 0 pass.
  - Slice 0's spike did not prove one `setFrame` clean and showed two stale frames, so the spec went back
    to the gates (D-5).
  - The second draft (PR 1209, `9abff98`) brought the clip design. The third (`bcb88cc`) answered the
    gates on it, and the fourth (`4b3caa5`, with the coordinator's `027cce8` and `56967e7`) answered them
    again. The fifth (`3c4f168`) hid the web view's layer for a cut. Each time the architect answered CHANGE
    FIRST and the critic FIX FIRST.
  - **Design B** (the coordinator, 22 December 2026): the `Cut` and the union step are removed. A switch
    between views whose frames are not nested applies the new frame at once and crossfades inside the one
    stage, the old view clipped by the new window. A re-stage happens only at rest or with no view shown.
    The sixth draft (`0519704`) wrote it in; the seventh (`7683315`), eighth (`77fa3d2`), ninth (`6959fbc`),
    tenth (`b654f52`) and eleventh fix it inside design B.
- **Behaviour approved** by the owner on 21 December 2026, through the coordinator, for feedback item 49:
  "Eso y también lo pequeño".
  - His answers of 22 December 2026, by button through the coordinator, are D-7, D-8, D-10 and D-12.
  - His answer of the same day on the blank of a cut, "Sí, me vale", is kept in D-15 as the earlier answer,
    superseded by design B.
  - The coordinator's defaults of the same day, which the owner may veto, are D-9, D-11, D-14 and D-15,
    and the strips D-10 lists apart from his three answers.
  - D-13 and D-17 go to him only if slice 0b fails as they say.
- Size L: it touches the live dictation path, the keyboard hand-back, and the page–Rust interface.
- **Gates.** All passes are posted on issue 1192 or on PR 1209:
  - the architect pass on the first design, tagged [A1] to [A10] below;
  - the critic pass, tagged [C1] to [C11];
  - the re-check of this spec's first draft, tagged [R1] to [R8];
  - a narrow check of those answers, tagged [N1] to [N8];
  - after slice 0, the architect's return pass, tagged [G-A1] to [G-A10], and the critic's, tagged
    [G-C1] to [G-C7];
  - on the second draft, tagged [H-A1] to [H-A12] and [H-C1] to [H-C12];
  - on the third draft, tagged [I-A1] to [I-A11] and [I-C1] to [I-C15];
  - on the fourth draft, tagged [J-A1] to [J-A16] and [J-C1] to [J-C13];
  - on the fifth draft, tagged [K-A1] to [K-A14] and [K-C1] to [K-C12];
  - on the sixth draft, tagged [L-A1] to [L-A11] and [L-C1] to [L-C10];
  - on the seventh draft, tagged [M-A1] to [M-A9] and [M-C1] to [M-C7];
  - on the eighth draft, tagged [N-A1] to [N-A10] and [N-C1] to [N-C7];
  - on the ninth draft, tagged [O-A1] to [O-A12] and [O-C1] to [O-C7];
  - on the tenth draft, tagged [P-A1] to [P-A10] and [P-C1] to [P-C12].

  Each asked for changes, and they are answered here. Decisions lists the findings not taken.

## What changed since you approved it (21 December 2026)

In plain words, for you as the user, against the version you approved:

- **Switching views looks different.** When one view replaces another and neither fits inside the other
  (for example starting a dictation with the sheet open at a corner), the new view appears at once and the
  part of the old one still showing fades out in about 0.2 s. You approved a cut-and-fade; that one could
  leave the panel blank for a moment, so it is gone.
- **Dragging Hyper looks the same as today.** The pill or card follows Hyper to the new spot at the same
  size, and the sheet still closes when you start a drag.
- **A rare jump after a drag.** If after a drag the next view does not fit where things were laid out, it
  appears at once with no motion, and may flicker for one frame, as every view does today. After that,
  views move smoothly again.
- **You get a veto with pictures.** Before the crossfade ships (slice 3), you see side-by-side images of
  both options, the fading piece and the whole sheet going at once, and you can choose the second.
- **Clicks and keys only act on the card you see.** A click or a key press meant for a card that has just
  gone never acts on the card that replaced it, and a click on a card that is only updating (a streaming
  answer) still works.
- **One check is not automated yet.** Whether a view that fills at once leaves an unpainted strip on its
  first frame cannot yet be checked by a machine (#1216). If a later check finds the strip, you get a card
  to decide on.
- **What stayed the same:** entries, exits and width changes move from Hyper's side in one step as you
  approved; the recording pill shows as fast as today; Reduce motion is honoured; and nothing about
  dictation, keys or the sheet's own look changes.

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
  - The same holds for any change of the web view's size. That is why the stage changes only at rest, with
    no view shown (R-18) [I-A1, I-C1, J-C3]. Moving the window and the web view together, position only,
    changes no size and lays out nothing (R-15) [K-A6].

## Requirements

All of R-1 to R-18 are for macOS. On Linux and Windows the page gets no `Motion` and no `Stage` and draws as
today, filling the window [I-C15].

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
  has passed. An exit always waits, whatever the frames: it never goes through `pill::step` [I-C4]. Cards,
  the Draft and the sheet keep this exit; only their entry stays their own rise [I-C13]. R-11 wins over this:
  when the native quick panel takes the slot, the exit is cut at once.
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
- **R-5** Each view's place shall come from the frame `hyperme_core::geometry::grow_from` returns, rounded
  the same way as the frame the window takes (`native_bubble::beside` rounds, `native_bubble.rs:432` to
  `:445`) [H-A10, I-C10]. In a narrow area the window takes today's frame: `pill::frame_beside`
  (`pill.rs:1360` to `:1384`) keeps the view's full size at `grow_from`'s clamped origin, and does not
  shrink it to the room. `stage`, `step` and their tests are built on that frame, so narrow areas behave
  as today [N-A9]. The page gets that place in
  points (R-16), never only a side [G-C4d]. The scale of R-1 and R-2 starts from the point facing the bubble
  [C2, H-C6]:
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
- **R-12** The macOS shadow shall be computed again twice during each motion, at 40 and 260 ms from the
  motion's start (two sleeps, of 40 and then 220 ms), as today's `shadow` does from a resize
  (`runtime.rs:3243` to `:3255`) [L-A9], and after each
  frame a step applies [A5, C8, H-A7, D-9]. The shadow is turned off when an exit starts, with or without the
  bubble, through `apply_sync`: `Leaving` ignores the mouse, and ignoring the mouse turns the shadow off
  (`pill.rs:390` to `:397`) [I-A6]. A `Switch` is a motion like any other: its frame applies at once, so
  the shadow is computed again right after that frame and by the same two timers from the switch's start,
  which cover the crossfade. Until the page's answer or the second timer, the shadow is that of what was
  drawn at the last invalidation: in a switch, the old piece's rectangle inside the window [L-C6]. Nothing
  is hidden, so the mouse setting and the shadow are never turned off for
  a shown view [K-C4, K-A2].
- **R-13** The dictation engine shall never wait for the page. A view's paint is never deferred: its event
  goes at once [A10, I-A1, I-C1]. Only a shrinking frame waits (R-4, R-6), and an exit (R-2). Nothing is
  ever hidden while a view shows, so the recording pill's `pill_drawn` stays the mark that key-down to
  recording is measured to, as today (AC-9) [K-C2, K-A12, K-C11].
- **R-14** When a view arrives while a step waits (a shrink or a card leave), HyperMe shall drop the waiting
  step and treat the view as a change from what the page draws now [R4]. A view during an exit cancels the
  exit and is a change from the exit's frame:
  - **Rust:** `pill::step` (R-17) decides from the last visible frame sent. The web view's size is never
    part of the choice (R-7).
  - **Page:** it cancels the exit and animates from the capsule's current transform and opacity to the new
    state, and never restarts from 0. Opacity also continues from where it is, except for recording and
    locked, whose first frame is drawn at opacity 1, as on entry [N4]. Every card, alerts included, also
    draws its first frame at opacity 1, as today; the sheet and the Draft keep their rise [M-C2]. A Draft
    that arrives during the sheet's exit does not continue the sheet's opacity: it is another view, so it
    enters by its own rise. Its frame is the sheet's (420 × 520 pt), so `pill::step` alone would return
    `Grow`, and the page would drop the half-faded sheet. So during an exit Rust sets `Motion.switch` when
    the arriving view is of another family than the leaving one, the families being pill, card, Draft and
    sheet: a card during a pill's exit, a pill during a card's exit, a Draft during the sheet's exit, and so
    on. A view of the same family (a pill during a pill's exit) continues as above, with no switch. The
    window's step still comes from `pill::step` (a pill during a card's exit is a `Shrink`); only the page's
    old view keeps fading out from its current opacity under the new view
    (`pill::motion::a_draft_during_the_sheets_exit_is_a_switch`,
    `pill::motion::a_pill_during_a_pills_exit_is_no_switch`) [O-C6, O-A11, P-A9, P-C9]. The
    Draft holds keys yet rises from opacity 0; that is today's behaviour and stays so [follow-up]. During a `Switch` (R-17), only the
    newest view continues; an older view still fading keeps fading out from its current opacity. A `Snap`
    draws at once in its end state.
- **R-15** The stage shall be `geometry::stage(place, area)`: the bounding box of the room-clamped frames
  every view can take at that bubble place [H-A1, H-C3, I-A2]. It is not a constant. With cards up to
  their room, it is close to the screen's size. It holds, at every pin and clamp and with no bubble:
  - each pill width, from the bead to 420 pt;
  - each card, up to its room (`native_bubble::card_room`), and the Draft;
  - the sheet at its fitted default frame (`sheet_panel::frame`, `SHEET_DEFAULT`) until #410, then up to
    `limits().max` (`geometry.rs:611`). With the native quick panel on, the web sheet is never drawn, so
    the stage need not hold it.

  How it changes:
  - its size changes only through R-18, at rest or with no view shown, or in a `Snap` (R-17);
  - while a view shows, a bubble move shifts the window and the web view together by the delta of today's
    frame for that view: today's `place_current` (`runtime.rs:1591`) frame at the new place minus the one at
    the old [H-C7, L-C5, M-A3]. Per view:
    - a pill or a card: `native_bubble::beside` (`native_bubble.rs:433`), that is
      `grow_from(.., Beside)` (`geometry.rs:345`), so it stays clamped 12 pt inside the area by `slide`
      (`geometry.rs:301`), exactly where today puts it;
    - a Draft: its own frame at the sheet's place, `sheet_panel::frame_for` (`sheet_panel.rs:442`), through
      `place_card`, as today (spec 577 R-17);
    - the web sheet: never moved, because it is never shown while Hyper moves. As today it closes when a drag
      starts (`DragStarted` gives `CloseSheet(Close::Drag)`, `native_bubble.rs:255`), and `Place` and
      `Glide` call `close_sheet(Close::Moved)` (`:857`). A move meets it only during its exit [N-C6, N-A10].

    Its size never changes in this move, so the page lays out nothing; it is the one change of place
    allowed while a view shows [K-A6].
  - **When Rust hears of a move.** Rust gets one move per drag, at the drop: `bubble_moved` runs only for
    `DragEnded`, `Place` and `Glide` (`native_bubble.rs:258`, `:757` to `:787`) [M-C5]. So "during a drag"
    means that one move. Any `place_current` while a view shows (a drop, `ScreensChanged`, `Place`) whose
    frame for the view has another size is a `Snap` (R-17). One that changes only the edge, at the same
    size, shifts the window and the stage together, as today, with no resize and no flicker; the next view
    that does not fit the shifted stage then snaps [N-A2]. Today a drop never resizes a pill or a card
    (`place` keeps `width_for` × 32, a card keeps `card.size()`).
  - **While the panel is `Leaving`**, `place_current` only computes the exit's rest frame again for the new
    place, and makes no `set_frame`: the rest branch (`runtime.rs:1601`, `place(PILL_SIZE)`) would otherwise
    resize the panel in the middle of the exit. The panel stays until the exit ends [N-A10, N-C6].
  - **The room shrinking during a drag.** Today the view keeps its size while the drag lasts, since Rust
    hears nothing, and is resized at once at the drop. With this spec the same: at the drop a smaller room
    gives another size, which is a `Snap`, at once with no motion. What the owner sees is the same as today,
    including today's flicker of a frame on that resize [M-A3];
  - during a drag at rest, the empty panel moves with the bubble as today, and the stage re-places only at
    the drop [L-C10];
  - the part of the stage outside the window is not on screen and takes no click.
- **R-16** The page shall lay out every view (pill, card, Draft, sheet) inside a stage box of the size Rust
  sends, at the place in the stage that the view's payload names [G-C4d]. It never lays out against the
  viewport's size. It shall ignore a click outside the capsule's or card's current box, so a click in a
  strip the view has left, or not yet reached, does nothing [H-C8, D-10]. The outgoing view of a `Switch` is
  `inert`, with `pointer-events:none`, from the switch's first frame [L-A1, L-C1]. On that frame it also
  unsubscribes its `on(...)` listeners, `sheet-key` among them (`QuickSheet.svelte`), and its `window`
  pointer and blur listeners, and the old sheet's focused element is blurred, because `inert` stops none of
  these [M-C6, M-A6]. A click on its fading piece would otherwise act on the new view: `card_action` calls
  `act_on_card(app, None)`, which acts on Rust's current card (`runtime.rs:2567` to `:2576`), and the
  sheet's piece could tick a task. The new view sits on top of it. A click already in flight is also caught
  (slice 3) [M-A6, N-A7, N-C5, O-A4, O-C4]:
  - **a card serial of its own** [P-A1, P-C1]. The key tap's serial cannot serve: `card_shown_when` bumps it
    on every hold of keys (`hyperme-platform/src/card_keys/mod.rs:424`), `hold_card_keys` runs after the
    card's emit (`runtime.rs:2007`), and the Edit form and `end_edit` bump it again (`:3057`, `:3115`), so a
    click on a key-holding card would carry a stale serial. So `CardSlot` gains a card serial that only
    `show(card, false)` (a new card, not an update) and `clear()` bump. Updates of the same card (a
    streaming answer, the morning card's sync, similar issues) keep it, and another card makes it stale.
    The key tap keeps its own serial, and #545 is unchanged;
  - the `Card` payload and every `card-keys` carry the card serial, and clicks check it with
    `answers_click(serial)`. `card_action`, `card_dismiss` and `card_open_today` go through
    `act_on_card(app, Some(serial))` and the matching `Some(serial)` paths. `card_mail_reply` and
    `card_mail_draft` gain the check: `answers_click(serial)` under the lock that reads the card, then
    `settle_for(Some(serial))` [P-A7, P-C8];
  - `answer_open`, `answer_copy`, `answer_paste`, `answer_paste_words` (by the card's title, spec 922 R-13a) and `answer_retry` check the card's kind themselves
    (`chats.rs:1599`) and act on the card on screen, as today, and `card_command_*` and `card_similar_open`
    already carry the command's serial (`pill::Card::Command`, `pill.rs:870`), so they need no change
    [O-C7, O-A8];
  - the native panel calls none of these.
- **R-17** For each new shown view, HyperMe shall choose the step with
  `pill::step(old, new, stage) -> Grow | Shrink | Switch | Snap`, on rounded frames [H-C1, I-C1, I-C2,
  I-C3, I-C4, I-C10, design B]:
  - `stage` is the gate's kept web view rectangle on screen, not a freshly computed `stage(place, area)`
    [L-A2]. `old` is the window's last visible frame for a shown view. It is `None` at rest, with the panel
    ordered in and empty at the rest frame beside the bubble, and while the panel is ordered out with no
    bubble [J-A10, J-C4].
  - `Snap` first, when `new` does not lie inside `stage`, whatever `old` is: a grow can hold `old` and still
    leave the kept stage [L-C4]. This happens only for the first view after a drag or an area change while
    a view showed, and at a move that changed the view's size (R-15); an edge change at the same size is
    a shift [N-A2]. The native panel switched on or off while the app runs makes the sheet arrive as a
    `Snap` too [follow-up]. One block:
    `PanelOps::set_stage` to `stage(place, area)`, the window's `new` frame (R-7's block), `Stage` with a new
    serial, then the view at its end state, with no motion (`at_once`); any old view still fading is
    removed [L-A3, L-C3]. The owner may then see what he sees today: the page's last layout, shifted, for
    about a frame (Problem). The stage is then current, so the next view fits and moves again, and the
    stage re-places at the next rest (D-14).
    - **Not during an exit.** A drop or a `place_current` during an exit makes no `Snap` and no `set_frame`:
      the exit runs on, its rest frame is computed again for the new place, and its end re-stages (R-18)
      [M-A5, N-A10].
    - **During a held shrink**, `pending` is dropped and the `Snap` applies [M-A5].
  - `Grow` when `new` holds `old` (or `old` is `None`): the window takes `new` before the emit.
  - `Shrink` when `new` lies inside `old`: the window keeps `old` until the page answers (R-4, R-6).
  - `Switch` when neither holds the other. The window takes `new` at once, in R-7's block, and nothing
    waits. The page fades the old view out and brings the new one in, both in the stage box, for about
    180 ms: a pill state by R-1; every card, alerts included, at opacity 1 from its first frame, as today,
    because its keys may be held (`hold_card_keys`) and a Return must never confirm a card the user barely
    sees; the sheet and the Draft by their own rise [M-C2]. The old view is clipped by the new window while it fades: outside the new frame it is gone
    at once, inside it fades. The web view, its layer and its stage do not change, and nothing is hidden.
    There is no union, so no strip over Hyper's cell [K-C5]. When the old view's part inside the new window
    is small or empty, a switch looks like an entry (R-1) [L-C6]. D-15 lists every switch.
  - Exits never go through `step` (R-2).
- **R-18** The stage shall change only at rest or with no view shown [I-A1, I-C1, design B]:
  - **Triggers**, each only while nothing is shown, and only when `stage(place, area)` differs from the
    gate's kept rectangle [J-A9, J-C7, K-A7, M-A5, follow-ups]:
    - the bubble dropped at rest (the end of a drag, never each move);
    - an exit's end, if the stage changed meanwhile;
    - a change of the usable area (the Dock, displays rearranged, a resolution);
    - the bubble built after launch (`bubble_built`, #602);
    - the native bubble switched on or off.
  - **The block.** One main-thread block: `PanelOps::set_stage`, the window's rest frame (R-7's block),
    then the `Stage` event. Nothing is drawn, so the page's `resize` and WebKit's frame of its last layout
    show nothing.
  - **No hide.** The layer and the window are never hidden, at rest or while a view shows. Should a hide
    ever be added, it uses `NSView setAlphaValue:` on the WKWebView, never `setHidden:` (WebKit throttles a
    hidden view) [K-A10, K-C7].
  - **The serial.** `Stage.serial` comes from a stage counter of its own, not the panel's generation
    [L-A10].
  - **The answer.** The page answers the `Stage` serial once it has laid out its stage box. Rust waits on
    nothing: the answer marks the end of the re-stage in the rig's event log (AC-5). While the panel is
    ordered out (no bubble), a re-stage needs no answer and the page answers when it next draws [K-A8].
  - **A view before the answer** shows on the new stage at once, with no wait. Its event comes after `Stage`
    on the same path, so the page lays it out against the stage it got last.
  - **An exit before the answer** has nothing to do for the re-stage: the re-stage holds no waiting state,
    so the exit runs as any exit (R-2) [K-A9].
  - **After a drag or an area change while a view shows**, the stage moved with the view (R-15) and the
    re-stage waits for rest. The next view that fits the kept stage moves as usual. Only the first one that
    does not fit is a `Snap` (R-17): it shows at once with no motion, as today. The `Snap` makes the stage
    current, so no second view snaps, and the stage re-places at the next rest. What the owner sees: after
    he drags Hyper with a pill or card on screen, the next view usually moves as usual; now and then it
    appears at once, as it does today, with today's flicker of a frame (D-14).
  - **No new state on the key, click or shadow paths.** `panel_sync`, `key_back`, `pill_clicked` and
    `hold_card_keys` see no re-stage, because none happens while a view shows [K-A1, K-C3, K-C6].

R-2, R-3, R-8 to R-11 stay as approved on 21 December 2026, with "panel" for the window. R-4 to R-7, R-12
to R-14 are rewritten for the clip design. R-15 to R-18 are new.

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

On a GitHub-hosted `macos-26` runner, measured by machine. Its numbers go into
`docs/results/<date>-pill-clip-slice-0b.md`. The thresholds and the fallbacks below are fixed now, before
the run.

- **(a) Memory and CPU at the worst-case stage, on the real app** [H-A4, I-A2, I-C14, J-A2, J-A8, J-C10].
  - **What runs:** a rig build of the app in the release profile, on both sides of the comparison. The
    test-only variable `HYPERME_STAGE=worst` exists only under `#[cfg(feature = "rig")]`, as
    `sheet_panel.rs` gates `HYPERME_RIG_SHEET_IDLE_MS`, and `release_build.rs` (spec 671 AC-6) checks that a release
    build has neither it nor `HYPERME_RIG_HOLD_SETTLED`. It gives the pill panel's web view the worst-case
    stage: the stage for the largest supported display (3008 × 1692 pt), with cards up to their room and
    the sheet at its fitted default frame. The harness sets that size whatever the VM's screen. The stage is
    then close to the screen's size.
  - **The VM's scale.** The hosted runner's display is 1024 × 768 at scale 1.00 (slice 0's results). At
    scale 2 a tiled backing costs four times as much, so the pass rule multiplies the VM's difference by 4.
  - **The tool:** `scripts/idle-compare.sh`, with these changes, brought forward from slice 2 [K-A3]:
    - it takes the same bundle on both sides, with a variable set on one side only, so the one rig build
      runs with `HYPERME_STAGE=worst` set and unset in alternating rounds;
    - it can pass `HYPERME_PILL_DEMO` to both sides, for the working state below;
    - it counts the WebKit helpers (WebContent, GPU, Networking) through `sample-lib.sh`'s helper finder,
      and records the helpers found. Zero helpers found means inconclusive, because a copy with no web view
      has no helpers (`idle-compare.sh:17`).
  - **Two states:**
    - at rest: the panel ordered in and empty at the rest frame, as `panel_sync` leaves it (R-52 of
      spec 391);
    - with the working pill shown and its shimmer running for the whole round. A speech stand-in cannot hold
      it: Speechmatics and AssemblyAI give up after 30 s (`speechmatics.rs:33`, `:247` to `:262`;
      `assemblyai.rs:46`). So `HYPERME_PILL_DEMO` (`runtime.rs:3210`) gains `working`, which shows that
      state at launch and holds it [K-A3].
  - **Rounds:** as `idle-check.yml` runs them: 3 rounds per side of 180 s, plus 1 unmeasured round first.
    The spread is the largest round mean minus the smallest.
  - **Pass:**
    - the helpers' footprint with the variable set, minus the footprint without it, times 4, is under
      10 MB. More means WebKit tiles beyond the window;
    - idle CPU at rest is under 0.5% (`measure-idle.sh`'s AC-19), and no more than the run without the
      variable plus its spread;
    - the 100 MB budget is checked against the owner's Mac total, 76.5 to 79.4 MB with every process
      (`docs/results/2026-12-04-hyper-gate-2.md`), plus the converted difference. That sum mixes two
      machines, and the results file says so.
  - **Fallback, named now:** one stage per kind of view (pill, card, sheet). Going from a pill or card to the
    sheet would then be a `Snap`, with today's flicker of a frame. The owner would see that, so it goes to
    him as D-13 if (a) fails.
- **(b) The native layer lands with the window** [H-A3, H-C5, I-A3, I-C6].
  - **The harness:** a throwaway WKWebView in a pill-sized `NSPanel`, pinned by R-7's own block (no
    autoresizing, the explicit origin, the `CATransaction`).
  - **The pattern:** its page paints a known opaque pattern over the whole stage. On the first frame after
    each block, an exposed region without the pattern fails as an unpainted strip. The pattern's offset
    gives the alignment to 1 pt at every pixel.
  - **The capture:** ScreenCaptureKit, as `rig-windows.swift` uses on `spike/1192-setframe`. Either an
    `SCStream` on the window that keeps the first frame whose `SCStreamFrameInfo` display time is after the
    block, or `SCScreenshotManager` with each capture's own time. `CGWindowListCreateImage` is obsoleted in
    the macOS 15 SDK and does not build on `macos-26`.
  - **Cases:** the centre pin (grow and shrink), the end pin, a change from a centred frame to a clamped
    one, a `Switch` between frames that are not nested (the sheet at a corner third and a pill), and a move
    of the window and web view together, position only (a drag).
  - **No hidden measurement remains** (design B), so the drawing-while-hidden part of the fifth draft is
    gone [K-A4].
  - **Fail:** an exposed region more than 1 pt from its place, an unpainted strip, or a `resize` event or a
    change in `innerWidth` or `innerHeight` in the page during any of these cases.
  - **Said beforehand:** this is likely inconclusive on the VM. Its capture gaps were 0.2 to 1.2 s in run
    50900645137. A frame whose display time is more than two ticks after the block counts as
    inconclusive, never as clean.
  - **If the capture is inconclusive** (fixed now) [J-A13]: the slices go ahead. Paint then rests on D-12
    and on AC-5's e2e checks, unless the run actually saw an unpainted strip or a misaligned frame, which
    sends the spec back to the gates.
  - **What it cannot see:** a window capture can fail on the origin arithmetic, which (b) checks. It cannot
    fail on "the same composited frame": a capture of the window does not show the window's edge and the
    layer landing in different composited frames. That stays a residual risk, "not automated yet, #1210",
    which the owner accepted (D-12) [I-C7].
  - **Fallback for an unpainted strip, named now.** A pill's grow cannot show one: the strip is transparent
    until the capsule reaches it, 180 ms later. Pill states other than recording and locked enter from
    opacity 0, so they cannot either. Only `.sheet-frame` rises in (`pill.css:16` to `:20`); command and
    alert cards appear at once at full opacity, as recording and locked do (D-4) [L-A4]. If (b) shows an
    unpainted strip, those views' first frame in a `Grow` or a `Switch` is drawn at opacity 0, which costs
    one frame. That touches what the owner sees, so it goes to him as D-17.
  - **If (b) is inconclusive**, no check sees that first frame on screen: "not automated yet, #1216" on
    D-17 [L-C8].
  - It notes `clipsToBounds`: it defaults to false since macOS 14, so it is the window that clips.
- **The real stack.** AC-5's e2e checks on the real app prove that the real stack (wry, `tauri-nspanel`,
  the shadow, Svelte) never resizes the web view while a view shows, outside a `Snap`. They do not prove paint;
  only (b) speaks to paint [H-C5, I-A4].
- **If (a) or (b) fails**, the spec goes back to the gates with its fallback. WebKit's private
  clip-to-visible-rect setting is not a fallback: it is private and unverified.

### The payload [A1, C1]

`stage`, `pill`, `pill-hidden` and `card` carry what the page lays out [R5]:

```rust
pub struct Stage { pub serial: u64, pub width: f64, pub height: f64 }   // serial: the stage counter (L-A10); R-15, R-18
pub struct Pill { #[serde(flatten)] pub view: View, pub motion: Option<Motion> }
pub struct PillHidden { pub motion: Option<Motion> }
pub struct Card {
    #[serde(flatten)] pub card: pill::Card,
    pub motion: Option<Motion>,          // as a pill's: frame, window, switch, at_once [L-C2]
}
pub struct Motion {
    pub serial: u64,           // the panel's generation; the page's answers name it
    pub frame: geometry::Rect, // the view's frame in the stage, from the kept stage's origin (L-A2): the rounded frame the window takes [H-A10, I-C10]
    pub window: geometry::Rect,// the window's visible frame in the stage now, from the same origin: the held one while a shrink waits [H-A11, H-C12]
    pub x: geometry::Anchor,   // Start | Centre | End: the scale's origin on entry and exit only [H-C6]
    pub y: geometry::Pin,      // Top | Centre | Bottom (Edge already exists, geometry.rs:106) [N8]
    pub at_once: bool,         // R-11, R-17's Snap: no motion
    pub switch: bool,          // R-17's Switch: the old view fades out, clipped, while this one enters
    pub full_opacity: bool,    // R-1: recording and locked
}
```

- `View` does not change; it is built in 135 places. The sheet is a `View` too, so its place comes in
  `Motion.frame`.
- `frame` comes from `grow_from`, rounded as the window's frame is. `window` comes from the gate's last
  frame sent.
- **`Stage` is set before the page loads** [J-A7, J-C11]. wry builds a non-child web view at 0 × 0 and grows
  it by the mask (`wkwebview/mod.rs:442` to `:466`), and `main.rs:571` to `:611` builds the panel and then
  hides it. The order at launch is:
  1. build the panel hidden, at the stage's size;
  2. turn autoresizing off;
  3. `setFrame` to the rest frame;
  4. only then order it in for the first time.

  **The stage at launch** [K-A7]. The bubble is built after the panel (`bubble_built`, `runtime.rs` near
  `:3257`, #602), so at launch the place is not known, and with the display off there may be no screen. The
  launch stage is the no-bubble stage on the main screen's usable area, read in the build closure. With no
  screen at all, it is the worst-case stage of slice 0b (a), which holds every view. `bubble_built` then
  re-stages at rest (R-18). AC-5's e2e check allows these two `set_stage` lines at launch.

  `Stage` is also emitted before the first view, returned by `pill_view` for a page that loaded late, and
  emitted on each re-stage (R-18). The page sizes its stage box to it, so a stray change of the viewport never moves a
  view.
- **Every macOS emit carries a `Motion` from slice 2** [M-A4, M-C3, N-A6, N-C3]: a pill, a card, the
  sheet, `PillHidden` (`paint_hidden`, `runtime.rs:2368`), the `OpenInBox` re-emit, and what the late page
  pulls. Where nothing moves it is `at_once`. A payload with no `motion` fills the window as today only off
  macOS (Linux and Windows) and before slice 2. The fake checks every one of these
  (`every_macos_emit_carries_a_motion`, AC-5) [C10, H-C2, I-C15].
  - **The `OpenInBox` re-emit** (`runtime.rs:680` to `:691`) is the sheet's `ask` view sent again once the
    box takes the cursor. It is no step and no new generation: `at_once` at the current frame, with no
    replay of the sheet's rise [N-A6, N-C3].
  - **What the late page pulls.** `pill_view` (`runtime.rs:4192`) returns `Option<View>` and `pill_card`
    (`:2407`, `Pill.svelte:55`) a bare `Option<pill::Card>`, neither with a `Motion` or a `Stage`. Slice 2
    gives them return types that carry both: `PillViewNow { stage: Stage, view: Option<Pill> }` and
    `PillCardNow { stage: Stage, card: Option<Card> }`. They are added to the bindings list
    (`bindings.rs:194`) and tested directly (`bindings::pill_view_and_pill_card_carry_the_stage`).
  - **A pull older than a live emit.** `pill_view` and `pill_card` are two calls under two locks, so a live
    emit can reach the page before a pull's reply. `Motion`, `PillViewNow` and `PillCardNow` carry the
    paint number (the gate), and the page ignores a pull whose paint number is older than the last one it
    applied (`pages::pill-ignores-an-older-pull`) [O-A7, P-C7]. The generation cannot serve: moves and
    settled steps reuse it.
- `PillHidden` goes from a unit struct to an object, `Stage` is new, `Card` gains `motion` and the card
  serial (R-16), and `card-keys` gains the card serial, so the
  typed bindings (spec 257) are regenerated (`bindings.rs:194`).
- `pill::Card::Command` already carries its own `serial` (`pill.rs:870`), which the page sends back on every
  click. The card's answers name `motion.serial`, the panel's generation, never the command's `serial`
  [N5, L-C2], and a bindings test holds the two apart.
- `card-keys` is emitted from the worker today (`runtime.rs:2143`). Slice 2 moves it onto the same
  main-thread path, after `card`, so `showCard`'s reset of the key state (`Pill.svelte:94`) cannot overtake
  it. Slice 2 posts the card on the main thread, so leaving `card-keys` on the worker until slice 4 would
  lose the Return and Esc hints while keys are held [N8, N-C4].

### One gate for frames and paints [A2, A3]

- **The gate.** Every pill and card emit and every frame change goes through
  `paint_in_order(generation, …)`, as cards do today. That includes the emit at `runtime.rs:690` [A6].
  **To be proven by the interleaving tests on the fake in slices 1 and 2.** Each of those tests is shown to
  fail first, and slices 1 and 2 each get two independent code reviews [coordinator, 22 December 2026].
  **One critical section for take, compute, record and post** [M-A2, N-A1, N-C1, N-C2, O-A1, O-A5, O-C2].
  The last visible frame sent and the web view's rectangle on screen (the kept stage) live in `Shared`,
  beside `pending`. Every path that changes a frame, `pill_settled` and `SETTLE_WAIT`'s task included:
  1. takes `Shared`;
  2. checks that its generation is still `shared.generation`, and otherwise does nothing: it records
     nothing and posts nothing;
  3. reads the bubble's place (below), computes its step and frames;
  4. records them in `Shared`, with a new paint number;
  5. posts the block while still holding `Shared`.

  So the order is always `Shared`, then `SPOT`, and `Shared` never records a frame the window will not take.
  The paint closure only posts R-7's main-thread block and never waits on it.
  - **`PAINTED` can no longer refuse** [P-A10]. With step 2's check under `Shared`, a path that reaches
    step 5 always holds the newest generation, so `paint_in_order`'s `<` test (`pill.rs:1585`) never fails.
    `PAINTED` is removed in slice 2, where the paint number replaces it; slice 1 keeps it as today.
  - **Where each path takes its generation** [O-A1]:
    - a pill view, `hide_as`, `show_when` and `paint_hidden`: in the same section that records and posts;
    - a card (`show_card_as`, `runtime.rs:1913`): it bumps the generation in a first section and runs
      `close_for_draft` outside the lock. In a second section, only if the generation is still its own, it
      checks again that the command is current (`command.current()`, `runtime.rs:1990`, folded in), reads
      `spot()`, computes `pill::card_frame(card, place, area)`, records and posts [P-A2, P-C3]. Only
      `primary_work_area` and `close_for_draft` stay outside the lock. If the spot changed between the two
      sections, the Draft that `close_for_draft` closed is already gone, and the card's frame is computed at
      the new spot in the second section, so nothing lands at the old place;
    - `pill_settled(serial)` and `SETTLE_WAIT`'s task: from `pending.generation`, checked against the serial
      and `shared.generation` in the same section that applies the step;
    - a move: from `shared.generation` itself. It works from the view and the frame `Shared` recorded: its
      delta is the frame at the new place minus the recorded frame, zero if the view already landed there
      [P-A3]. So a view whose section ran between `set_spot` and the move is not shifted twice.
  - **The paint number, and a full state in each block** [O-A3, O-C1, P-C2]. Tauri's `run_on_main_thread`
    runs the closure on the spot when it is called on the main thread (tauri-runtime-wry 2.12.5,
    `lib.rs:259` to `:269`). So a worker's block can be queued, a main-thread section can then run its own
    block inline, and the worker's older block would run after it. Each paint therefore carries a rising
    paint number taken under `Shared`. The block applies only if its number is above an atomic last-applied
    value, read and set on the main thread when the block runs; otherwise it does nothing. Each block
    applies the full state recorded at its number:
    - the stage's rectangle and serial, when they changed since the last applied paint;
    - the window frame;
    - the web view's origin;
    - the current view's event with its `Motion`.

    So a newer paint fully replaces any older one it skipped: a skipped `Snap`'s stage, a skipped view's
    event and a skipped frame all arrive with the newer block. No two paints share a number, so no
    same-number paint runs inline on the main thread, and a skipped paint can never drop a newer view's
    emit [P-A4].
  - **What the block locks.** None of HyperMe's locks (`Shared`, `PAINTED`, `SPOT`); only Tauri's and
    AppKit's own, which no HyperMe path holds while it takes `Shared` [P-C10]. On the main thread it runs
    inline inside the section that holds `Shared`, so it must not take it. `card-keys` is posted on its own
    after the section ends, and `hold_card_keys`' locked work (`runtime.rs:2051`, which takes `Shared`)
    stays out of the block. Each `card-keys` carries the card serial (R-16), and the page drops a hint for
    another card than the one it shows [P-C5].
  - **The same inversion exists today** for cards: #707 checks the generation when the block is posted,
    not when it runs. #1217 (which follows #707) tracks it. **Slice 2 fixes it**, with R-7's block [P-A6,
    P-C4]. Slice 1 cannot carry it cleanly: today a paint is `set_size`, `set_position` and `emit_to` sent
    as separate messages from the caller (`runtime.rs:2000` to `:2005`, `:2336` to `:2341`). Fixing it in
    slice 1 would need a temporary single main-thread block and `card-keys` moved with it, which is slice
    2's own work; done twice, it would let `card-keys` beat its card in between.
  - **The bubble's place, read inside the section** [O-A2, O-C3, P-A2]. With the bubble, a pill's and a
    card's section reads `native_bubble::mac::spot()` (a plain mutex, `native_bubble.rs:519` to `:525`,
    which never waits on the main thread). The lock order is `Shared`, then `SPOT`. A drop calls `set_spot`
    before `bubble_moved` (`:854` to `:867`), so a view whose section runs after `set_spot` lands at the new
    place, and the move then shifts it by zero. Only `primary_work_area`, for the case with no bubble, is
    read before the lock, because `screen()` waits on the main thread.
  - **The rule on the main thread.** No path waits on the main thread while it holds `Shared` or `SPOT`.
    The non-async Tauri commands run on the main thread, and those that reach the gate lock `Shared`. The
    list below is taken from the `#[tauri::command]` attributes without `(async)` [O-A10, P-C11]; the rule
    covers any command not listed:
    - in `runtime.rs`: `pill_view` (`:4192`), `pill_card` (`:2407`), `card_open_today` (`:2414`),
      `card_mail_reply` (`:2431`), `card_mail_draft` (`:2446`), `card_action` (`:2567`), `card_dismiss`
      (`:2610`), `card_command_main`, `card_command_second`, `card_command_pick`, `card_command_more`
      (`:2964` to `:3022`), `card_draft_edit` (`:3032`), `card_draft_edit_cancel` (`:3121`),
      `card_draft_apply` (`:3136`), `card_draft_open_thread` (`:3181`), `pill_hands_free` (`:4215`) and
      `pill_clicked` (`:4226`);
    - in `chats.rs`: `answer_copy`, `answer_paste`, `answer_paste_words`, `answer_retry` and `answer_regenerate`;
    - in `sheet.rs`: `sheet_open` and `sheet_today`.

    `answer_open` and `card_similar_open` are async. The bubble's `handle` and `reset_position` run on the
    async runtime, not on the main thread (`native_bubble.rs:753`, `:882`), so they are not on the list
    [P-A4]. All of this is safe because nothing holding a lock waits on the main thread, and the block that
    may run inline locks none of HyperMe's locks.
  - **Tests, deterministic on the fake** [O-A6, O-C5, P-A5, P-C6, P-C2, P-A3]. The fake runs each path's
    section as a step the test orders; nothing holds a lock while it waits. Each test is shown to fail
    first:
    - `an_older_generation_records_nothing`: A and B take generations, B's section runs, A's section
      records and posts nothing;
    - `a_card_after_set_spot_lands_at_the_new_place`: `set_spot`, then a card's second section, then the
      move's section; the card lands at the new place once, not shifted twice;
    - `a_queued_block_after_an_inline_one_is_a_no_op`: a worker's block is queued, a main-thread section
      runs its block inline, the queued block then runs and applies nothing;
    - `a_drop_before_settled_applies_the_shifted_frame`: a drop's section shifts `pending.frame`, then the
      settled section applies the shifted frame;
    - `a_drop_after_settled_shifts_the_applied_frame`: the settled section applies, then the drop's section
      shifts the applied frame;
    - `a_queued_snap_then_an_inline_exit`: a `Snap` is queued, an exit runs inline; the stage arrives with
      the exit's block;
    - `a_queued_view_then_an_inline_drop`: a view is queued, a drop runs inline; the view's event arrives
      with the drop's block.

    Each one asserts that the fake's stage, last applied frame, web-view origin and last emitted view equal
    what `Shared` records.
  - The last frame is `old` for `pill::step` (R-17) and is `Motion.window`. The kept stage is set only by
    launch, R-18 and a `Snap`, and a move shifts its origin under `Shared`, as it shifts `pending.frame`.
    It is `step`'s `stage`, and the origin that `Motion.frame` and `Motion.window` are measured from.
  - **Follow-up.** `pill_card` called between `show_card_as`'s two sections returns the new card with the
    old `Motion`; the second section's emit corrects it [follow-up].
- **The choice.** `pill::step(old, new, stage)` is a pure function on rounded frames [I-C2]. Its
  `geometry::tests::the_switch_pairs` splits the place classes as D-15 does [M-A9]: the exact default
  place apart from the rest of the middle third; the corner thirds; the top edge; each side edge; no
  bubble. In the whole middle third of the bottom edge the sheet shares the pill's bottom edge, 8 pt above
  the cell's top; only at the exact default place is the sheet also centred over the cell horizontally
  (`geometry.rs:517` to `:528`), which is why only there are they nested [N-C7].
- **The waiting step.** It lives in `Shared` as
  `pending: Option<Pending { generation, frame, order_out }>`.
  - `frame` is the window's visible frame still to apply; the web view's origin is computed from it and
    the stage when it applies. It is never a size for the web view.
  - The fifth draft's `hidden` field is gone with the hide (design B). So are the faults found in it: a
    flag behind the mutex read on the main thread [K-A1], a hide outliving its cap [K-C1], a command card
    hidden while its keys are held [K-C6], and the last layout shown at the cap [K-C8].
  - It is set or cleared in the same critical section that bumps `generation`.
- **One panel state, lock-free** [R1, R2, N3]. `PANEL_SHOWING` becomes `PANEL_STATE`, one `AtomicU8`:
  `Hidden`, `Showing` or `Leaving`. A single store moves it, so the main thread can never read a hidden
  panel between two stores. It is written in the same critical sections as `pending`.
  - It is `Leaving` only while an exit waits: a step whose `order_out` is set [N1]. A shrink or a card
    giving way to a smaller card waits with the state still `Showing`. Its clicks on the view are unchanged.
  - **The strips** [G-C7, H-A8, H-C8, I-C8, D-10]. While the window shows more than the view covers, a
    click there goes to the panel, not to the app below, and the page ignores it (R-16). These are:
    - during a shrink's wait, the strip the capsule left, up to `SETTLE_WAIT` (0.4 s);
    - during an entry, the strip the capsule has not reached yet, about 180 ms;
    - during a width grow, the strip the ends slide into, about 0.2 s and up to 300 pt (120 to 420 pt);
    - when a card, a Draft or the sheet gives way to a pill or a smaller card (R-6), the card's former
      area, up to 0.4 s on a slow page;

    A `Switch` holds no strip: the window takes the new view's frame at once (R-17), so the card-to-pill
    strip comes only from R-6's wait, when the pill lies inside the card.

    Today only the shrink to the bead holds such a strip, for 0.2 s. AC-3 holds them with page and live
    checks.
  - `sync_panel` and the keyboard hand-back read it on the main thread without a lock, as they read
    `PANEL_SHOWING` today:
    - `panel_sync` stays fed by `PAGE_DRAWS`, as today (`runtime.rs:3597`, `:4186`), so the empty pill
      panel never takes a click over the native ask box [K-C3, K-A1]. It gains only the `Leaving` bit:
      `panel_sync(page_draws, leaving, native)`. While leaving, the panel stays ordered in and ignores the
      mouse. It sets the mouse explicitly in both modes [N2], so without the bubble a later state is never
      left ignoring clicks. At rest the empty panel beside the bubble ignores the mouse, as today
      (`with_the_native_bubble_the_empty_panel_stays_on_screen_at_rest`, `pill.rs:2586`).
    - These are reads of atomics on the main thread. Main-thread commands may take `Shared`, but no path
      waits on the main thread while it holds a lock, and the block takes none of HyperMe's locks (the gate)
      [K-A1, N-C2, O-A3, P-C10].
    - `key_back(field, key, state != Hidden)` passes the key on while leaving.
    - `pill_clicked` returns at once while `Leaving`.
    - `panels_key_now` (`runtime.rs:4047`) treats `Leaving` as not key, so a fading sheet never routes keys.
- **The answers.**
  - `pill_settled(serial)` is a `#[tauri::command(async)]`. In one section it takes the step only when
    `pending.generation == serial == shared.generation`, records it and posts it through
    `paint_in_order(serial, …)`, as the gate says [O-A5, O-C2].
  - The drawn answer is needed only twice [K-C2]: the recording pill's `pill_drawn`, the key-down mark, as
    today; and the page's answer to a `Stage` serial (R-18), which Rust only logs. No other view needs a drawn
    answer, because nothing waits to show.
  - An answer with no waiting step, but with the current serial, only invalidates the shadow (an entry,
    R-12).
  - `SETTLE_WAIT`'s task takes, records and posts the step the same way, in one section.
  - These follow the shape of the Draft leave in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`). This spec reads that
    file and does not edit it.
  - **A hold for the live checks** [I-A5]. A rig build with `HYPERME_RIG_HOLD_SETTLED` holds every
    `pill_settled` until `SETTLE_WAIT`. So the strip and exit live checks have the full 400 ms and do not
    race the clock. It exists only under `#[cfg(feature = "rig")]`, and `release_build.rs` checks that a
    release build has none of it [J-A8, J-C10].
- **A moved bubble** [A6, C3, H-C7]:
  - While a view shows, `place_current` moves the window and the kept stage together by the delta of
    today's frame for the view (R-15) [L-C5, M-A3]: `beside` for a pill or card, `frame_for` for a Draft.
    The web sheet is closed by the drag before any move. A frame with another size is a `Snap` instead; an
    edge change at the same size is a shift [M-C5, N-A2].
  - While a shrink waits, a `Snap` drops `pending` (R-17). While `Leaving`, a move only computes the exit's
    rest frame again and makes no `set_frame` [M-A5, N-A10].
  - The drop at the end of a drag re-stages only at rest, and only when `stage(place, area)` changed
    (R-18). A drop with a view shown keeps the moved stage, unless today's frame at the drop has another
    size, which is a `Snap` at the drop; an edge change at the same size is a shift [N-A2]. Otherwise only the next view that does not fit is a
    `Snap`.
  - The move reads the bubble's place inside its section (the gate); only `primary_work_area`, with no
    bubble, is read before the lock, because `screen()` waits on the main thread [O-A2, O-C3].
- **The web view at the stage's size** [D-6, H-A2].
  - wry 0.57.4 makes a `WryWebViewParent` the window's content view, not flipped, with a width- and
    height-sizable mask, and gives the WKWebView the same mask (`wkwebview/mod.rs:549`, `:735` to `:743`).
  - AppKit applies masks inside `setFrame:`, so any mask would move the web view again after its origin is
    set. So the parent stops resizing its subviews.
  - The web view's frame is set only by R-7's block, R-18's `set_stage` and a `Snap`, through a closure
    variant of `on_panel`.
  - Nothing else moves it: wry's `set_bounds` does nothing for a web view that is not a child
    (`mod.rs:1109`), and tauri-runtime-wry calls it on a resize only for web views with bounds
    (`lib.rs:4276` to `:4295`).
- **`setFrame`.**
  - It reuses `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`).
  - It runs in R-7's block: a `CATransaction` with actions disabled; the web view's origin (the stage's
    AppKit origin minus the window's new AppKit origin); `setFrame:display:`; the emit.
  - It converts with `native_bubble::to_appkit`, reading the flip height inside the closure from
    `NSScreen.screens()[0]`, never from `main_height()`.
  - Other systems keep setting the size, then the position, and their web view still follows the window.
- **A seam for AC-5** [N8, I-A1, G-C3].
  - The existing `PanelOps` trait (`pill.rs:384`: order, ignore_mouse, shadow_off) gains
    `set_frame(visible, web_view_origin)`, `set_stage(stage)` and `emit`. It has no hide (design B).
  - Only `set_stage` takes a size for the web view.
  - A recording fake keeps the calls in order. It fails a `set_stage` while a view is shown, unless the step
    is a `Snap`. It fails any change of the window's or the web view's alpha or hidden state, which the seam
    cannot express, so a test asserts the real implementation has none.
  - On macOS the real implementation calls AppKit; tests use the fake.

### The page

- **The stage box.** One box of the `Stage` size holds every view. The body no longer centres anything.
- **Pinning.** Each view is placed in the stage box at its payload's `frame`. `transform-origin` is the
  R-5 point from `x` and `y`.
- **Motion.** Entry and exit are CSS animations of `transform` and `opacity`. A width step follows R-4: each
  end cap by `translateX` from its old x to its new x, the middle by `scaleX`, the labels by opacity [G-A7,
  H-C6]. No layout property is animated, so WebKit lays out nothing during a motion. AC-3's DOM check that
  only `transform` and `opacity` animate is the decisive guard [I-A7, I-C11].
- **The switch** (R-17, design B). For a payload with `switch`, the page keeps the old view in the stage box
  at its frame and fades it to 0 over `--duration`, while the new view enters on top of it: a pill state by
  R-1, every card at opacity 1 from its first frame, the sheet and the Draft by their rise (R-17) [M-C2]. Both are
  in the DOM until the old one's fade ends, then the old one is removed. Outside the new window the old
  view is not on screen; that is the clip. Under Reduce motion the two cross-fade over 120 ms.
  - From the switch's first frame the old view is `inert` with `pointer-events:none`, unsubscribes its
    `on(...)` listeners (`sheet-key` among them) and its `window` pointer and blur listeners, and the old
    sheet's focused element is blurred (R-16) [L-A1, L-C1, M-C6, M-A6]. Svelte 5 may set `inert` on an
    outro itself; the page sets it explicitly either way.
  - The page answers `pill_settled` for a switch once the old view's fade ends and it is removed. Rust
    waits on nothing; the answer only invalidates the shadow (R-12) [L-C10].
- **Clicks.** A click outside the capsule's or card's current box (its animated box, read from the DOM) does
  nothing (R-16).
- **The look, judged by machine** [H-A12, H-C11, D-7]:
  - `pages-look.yml` makes images of a grow and a shrink at the start, centre and end pins, and of a
    `Switch` (the corner-third sheet to the recording pill, and a card to a pill), paused at 0, 50 and 100%
    with the animations' `currentTime`. The switch images are clipped to the fixture's `window`, as the
    window clips on screen.
  - The design pass judges them by named criteria: no seam between the caps and the middle; nothing in the
    middle stretched (the shimmer, the border); the caps keep their radius; both labels readable halfway;
    the last frame equals `pill.png`. For the switch images at 0, 50 and 100% [L-C6]: the new view sits on
    top of the old piece; the old piece ends at the window's edge, with nothing drawn outside it; at 50%
    both are readable and neither is cut inside the window; the 100% image equals the new view's own image.
- **The frame probe, a smoke check** [I-A7, I-C11, J-A12, D-11].
  - `pages::pill-motion-frames` records the animation-frame intervals over a fixed 300 ms after each step
    of a scripted sequence.
  - It fails when the head's frame count is lower, or its longest gap longer, than the base commit's by
    more than the base's spread, on the same runner.
  - The pages job builds only the head today, in the Playwright container on `ubuntu-24.04`
    (`ci.yml:154` to `:156`). The probe's job builds the base's pages too, in the same job.
  - The figure of about 23 frames a second (PR 1196) is headless WebKit on ubuntu, not a hosted Mac. The base
    snaps, so the probe only catches a gross regression. It is not a budget.
- **Fixtures** [I-A10, I-C12, J-A16]. The page tests read `app/ui-tests/fixtures/pill-steps.json`. A Rust
  test (`pill::motion::writes_the_page_fixtures`) builds it from `pill::step` and `grow_from` for each step of
  the scripted sequences. By default it only compares, and fails when the committed file differs; it writes
  the file only with `HYPERME_WRITE_FIXTURES=1`. No fixture frame is written by hand.
- **The answers** [C7]:
  - After each motion's DOM change, the page waits on `capsule.getAnimations()` (the capsule only), for its
    own serial's finite animations to finish or be cancelled. It ignores infinite animations, such as the
    working shimmer. Then it waits one more frame and calls `pill_settled(serial)`.
  - With nothing finite animating (an equal width, a size change under Reduce motion), it answers two
    frames after the change.
  - For a card with a `motion`, it answers two frames after the card is drawn or removed, naming
    `motion.serial` [L-C2].
  - After a `Stage`, it answers the `Stage`'s serial on the second animation frame after its stage box is laid
    out [J-A6, K-C2]. The recording pill's `pill_drawn` stays as today.
  - A newer motion drops the older wait.
- **The page's lines in the rig's log** [L-A11]. `rig.rs` has no channel from the page. The page keeps its
  own `resize` events, with `innerWidth`, `innerHeight` and a time, in a bounded array on `window` (at most
  32 entries), always on, with no command. The e2e lib reads it with its `js` helper
  (`rig-e2e-lib.sh:240`) after each step and merges it with the rig's event log by time. Nothing rig-only
  is in a release build: the array has no reader there.
- **Reduce motion.** The 120 ms fade is the sheet's. `docs/DESIGN.md` (Reduce motion) is amended in slice 3:
  durations become 0, recording and locked appear at once, and the other pill states, cards and the sheet
  cross-fade over 120 ms instead [C7].

### Where each `place` goes [A6]

Line numbers are on master at `c6fb971`.

| Today | Then |
| --- | --- |
| `runtime.rs:690`, a late page's pill emit | in the gate, no motion; `Stage` first |
| `:1474`, a dictation replaces the open sheet | `pill::step` decides: a `Shrink` at the exact default place and on a side edge, where the frames are nested; a `Switch` everywhere else, the middle third off the default place included (D-15) [I-C2, M-A1, M-C1] |
| `:1512`, the 200 ms timer | removed; the step waits (R-4) |
| `:1524`, the native sheet takes the slot | at once, with `at_once` (R-11) |
| `:1543`, `place_sheet` when the sheet opens | `pill::step` decides: a `Grow` where nested; a `Switch` over a pill or card wherever D-15 lists it [J-C6, M-A1, M-C1] |
| `:1559`, a grow | in the gate: panel ordered in, R-7's block (R-7, R-8) |
| `:1598` to `:1602`, `place_current` | in the gate; window and stage move together; `pending.frame` moves by the same offset; a drop at rest re-stages (R-15, R-18) |
| near `:3257`, `bubble_built`; the native bubble switched on or off | a re-stage at rest (R-18) |
| `:3243`, `shadow` | two invalidations from the motion's start, and after each step (R-12) |
| `:3308` `hide_as`, `:3370` | the exit waits (R-2), then the rest frame, then a re-stage only if `stage(place, area)` changed (R-18) |
| `:2002` and `:2324`, through `set_card_frame` (`:2336`) | in the gate; `pill::step`; R-7's block |
| `:3199` `place` | R-7's block; the web view keeps its size |
| `:4322` `place_sheet` | R-7's block; the web view keeps its size |

### Slices

Master never breaks between slices [H-C2, I-A6, I-C5, J-A5, J-C9]:
- no step waits on `pill_settled` before slice 3. Slice 2 has no wait at all: with no hide, it needs neither
  a hide state nor a cap, and `pending` lands in slice 3 with the answer that ends it [K-A11, K-C9];
- the page lays out in the stage only in the pull request that gives the web view the stage's size;
- live checks land with the behaviour they hold (rule 976);
- every slice that touches a show or an emit (2, 3 and 4) runs `measure-pill.sh` on the base and the head
  (AC-9).

0. Done: the spike and the pixel sampler (above).
0b. The M-sized check of the clip design (above). If (a) or (b) fails, the spec goes back to the gates.
1. The payload with `Stage`, `frame`, `window` and `switch`, `geometry::stage` and `pill::step`,
   `PANEL_STATE`, the gate's one section with its generation check, and the `PanelOps` seam, with their unit
   tests (`pill::motion::*`, `geometry::tests::*`) and the page fixtures. Every step still applies at once,
   as today, and the page ignores the new fields. The gate's interleaving tests on the fake that need no
   stage land here, each shown to fail first; this slice gets two independent code reviews.
2. One pull request for the stage:
   - the web view at the stage's size, the launch order and the launch stage, and R-7's block;
   - every macOS emit with a `Motion`, cards with `Card.motion`, `PillHidden`, the `OpenInBox` re-emit and
     the new return types of `pill_view` and `pill_card` included (`at_once` where nothing moves)
     [M-A4, M-C3, N-A6, N-C3];
   - `card-keys` on the main-thread path, posted on its own after the section that posts `card`, with the
     card serial [N-C4, O-A3, P-C5];
   - the paint number, the last-applied check and the full state in each block, which fix #1217's
     inversion with R-7's block; `PAINTED` removed [O-A3, P-A6, P-C4, P-C2, P-A10];
   - the gate's one critical section for take, compute, record and post, the place read inside it (cards'
     second section included), and the rest of its interleaving tests on the fake, each shown to fail
     first [N-A1, N-C1, O-A1, O-A2, O-C3, P-A2, P-C3];
   - two independent code reviews of this slice;
   - `.pill`'s `width` and `height` transition removed (`Pill.svelte:173`): with the web view at the stage's
     size, `width:100%` would now change, so AC-3's DOM guard that no layout property animates lands here
     [M-C4];
   - R-18's re-stage at rest with its triggers, the `Stage` answer, and `Snap`;
   - the page's stage box with every view at its `frame`, and the click rule of R-16;
   - the rig's `POST /rig/bubble-drop/<place>`, the event log's lines and the page's `resize` array (AC-5);
   - the e2e checks of AC-5, the memory check of AC-13, and the hosted `measure-pill.sh` (AC-9).

   No motion and no wait yet: a `Switch` applies at once with no fade until slice 3.
3. The page's motion (R-1, R-2, R-4), the switch's crossfade, and their answers, together with `pending`,
   `pill_settled`, `SETTLE_WAIT` and the rig hold, so a wait goes in only with the answer that ends it. In
   the same pull request:
   - the card serial in `CardSlot` and the `Card` payload, and the five card handlers (`card_action`,
     `card_dismiss`, `card_open_today`, `card_mail_reply`, `card_mail_draft`) checking it with
     `answers_click` [N-A7, N-C5, O-A4, O-C4, P-A1, P-C1, P-A7, P-C8];
   - the switch during an exit for a view of another family (R-14) [O-C6, P-A9, P-C9];
   - the shadow off at an exit's start through `apply_sync`, and the shadow computed again after each
     applied step and twice during each motion, a switch included (R-12);
   - the Reduce motion amendment to `docs/DESIGN.md`;
   - the page checks (`pages::pill-motion-*`, `pages::pill-switch-crossfade`,
     `pages::pill-switch-old-view-takes-nothing`) and the look images;
   - card shrinks (a card giving way to a smaller card) stay at once until slice 4, which brings the
     card's answer, so no card waits the full 0.4 s for an answer that does not exist yet [L-C9];
   - the live checks of AC-2, AC-3 and AC-11, the e2e switch checks of AC-15 and AC-9's switch case, and the
     pill images of `live::pill_shadow_look`, the exit's included, since the shadow off at an exit lands
     here (rule 976) [K-C10];
   - `pill.png` approved again [C11];
   - **before it merges, D-15's veto card goes to the owner** through the coordinator, with the 50% images
     of both options from the pages job: the cut-off piece of the sheet fading where the pill appears, and
     the whole sheet going at once [L-C6]. If he vetoes, the switch's old view is removed on the first
     frame and the pull request changes before it merges.
4. Cards' waits and answers (R-6 for cards, the answer naming `motion.serial`), the card cases of AC-3 and
   AC-6, and the card images of the shadow's live look check (AC-10). `Card.motion` and `card-keys` on the
   main thread are in slice 2 [M-A4, M-C3, N-C4].

## Acceptance criteria

- **AC-1** Entry: from nothing to a pill state, only `transform` animates for recording and locked, at full
  opacity from the first frame. Only `opacity` and `transform` animate for the other states, from the R-5
  point, for `--duration` with `--easing`. Under Reduce motion, recording and locked do not animate and the
  others animate only `opacity`, for 120 ms.
  [check: pages::pill-motion-entry, pages::pill-motion-recording-visible-first-frame]
- **AC-2** Exit, with and without a bubble [C10, I-A5, I-C4, J-A15]:
  [check: pages::pill-motion-exit, pill::motion::an_exit_waits_for_the_page, pill::motion::an_exit_waits_whatever_the_frames, pill::motion::the_wait_ends_at_settle_wait, pill::motion::a_leaving_panel_stays_in_and_ignores_the_mouse, pill::motion::a_click_while_leaving_does_nothing, pill::motion::a_shown_state_takes_clicks_after_an_exit, live::pill_exit_takes_no_click]
  - the capsule, card or sheet scales out toward Hyper and fades to 0, recording and locked included [N7];
  - the panel is not moved, resized or ordered out until `pill_settled` for that serial or `SETTLE_WAIT`,
    also for a corner-third sheet whose frame and the rest frame are not nested;
  - during the exit the panel ignores the mouse and a click acts on nothing;
  - after the exit, the next shown state takes clicks again, with and without the bubble [N2];
  - the live check runs a rig build with `HYPERME_RIG_HOLD_SETTLED`, so the exit lasts 400 ms;
  - `the_wait_ends_at_settle_wait` runs on a paused tokio clock (`tokio::time::pause`), so it never sleeps
    400 ms and never races.
- **AC-3** Width, the frame and the strips [G-A7, G-C6, G-C7, H-A11, H-C8, H-C12, I-A5, I-A10, I-C8, I-C11, I-C12,
  M-C4]. The DOM guard that no layout property animates lands in slice 2, with the removal of `.pill`'s
  `width` and `height` transition; the rest lands in slice 3:
  [check: pages::pill-motion-width, pages::pill-motion-frames, pages::pill-motion-inside-the-frame, pages::pill-strip-click-does-nothing, pages::card-strip-click-does-nothing, pill::motion::a_shrink_waits_and_a_grow_does_not, pill::motion::writes_the_page_fixtures, live::pill_strip_click_does_nothing, live::card_strip_click_does_nothing]
  - page DOM, the decisive guard: during a width step only `transform` and `opacity` animate on the capsule
    and its parts, no `width` or other layout property changes, each end moves from its old x to its new x,
    and the two labels cross-fade. It fails if any layout property is animated;
  - page frame probe, a smoke check: the frame count and longest gap over 300 ms after each step are no
    worse than the base's plus its spread, on the same runner;
  - page DOM: at every animation frame of a scripted sequence (entry, grow, shrink, a centred-to-clamped
    step, a switch, exit, at each pin), the incoming capsule's animated box lies inside the `window` that the
    Rust-written fixture gives for that step. It fails on the first frame a box crosses an edge. A switch's
    outgoing view is exempt: the window clips it by design (R-17);
  - page DOM: a click in a strip beside a shrinking, entering or widening capsule, or in a card's former
    area after it gave way to a pill, calls nothing;
  - unit, on the `PanelOps` fake: a grow sets the frame before the emit, a shrink after the answer;
  - live: during a shrink's wait, and in a card's former area after it gave way to a pill, a click reaches
    neither `pill_clicked` nor the app below. The rig build runs with `HYPERME_RIG_HOLD_SETTLED`.
  - the card cases test a card turning into a pill where the pill lies inside the card (R-6's wait), which the
    owner accepted, and the defaults D-10 lists apart from it [J-C5].
- **AC-4** Pinning, for steps with a still side [H-C6, H-A10, I-C10]:
  [check: geometry::tests::the_pill_grows_from_the_side_that_stays_still, geometry::tests::a_narrow_area_shrinks_the_pill_to_its_room, pill::motion::motion_frame_is_the_rounded_window_frame, pill::motion::the_capsule_is_pinned_toward_hyper, pages::pill-motion-pinned]
  - the still side stays at the same point of the stage before and after the step;
  - the scale of entry and exit starts from the side and edge facing the bubble;
  - the cases cover each edge, each clamp, an odd width at a clamp (the rounded frame, with no half point
    outside the window), and a narrow area that shrinks the frame to its room.
- **AC-5** One step, and the web view's size changed only at rest, with no view shown, or in a `Snap`
  [G-A9, G-C3, G-C6, H-C5, I-A1, I-A4, I-A11, I-C1, J-A4, J-A6, J-C3, J-C7, K-A5, K-A6, K-A7, K-A8, K-A9,
  K-C12, L-A2, L-A3, L-A8, L-A10, L-C3, L-C4, design B]:
  [check: pill::motion::every_macos_emit_carries_a_motion, bindings::pill_view_and_pill_card_carry_the_stage, pill::motion::an_older_generation_records_nothing, pill::motion::a_card_after_set_spot_lands_at_the_new_place, pill::motion::a_queued_block_after_an_inline_one_is_a_no_op, pill::motion::a_drop_before_settled_applies_the_shifted_frame, pill::motion::a_drop_after_settled_shifts_the_applied_frame, pill::motion::a_queued_snap_then_an_inline_exit, pill::motion::a_queued_view_then_an_inline_drop, pill::motion::a_pill_during_a_pills_exit_is_no_switch, pill::motion::an_edge_change_at_the_same_size_shifts, pill::motion::a_drop_during_an_exit_keeps_the_panel_until_the_exit_ends, pill::motion::a_snap_drops_a_held_shrink, pill::motion::a_snap_sends_the_stage_before_the_view, pill::motion::only_the_first_view_after_a_drag_snaps, pill::motion::the_stage_serial_is_its_own_counter, e2e::pill_view_after_a_shown_drop_snaps, pill::motion::one_set_frame_then_the_event, pill::motion::every_visible_frame_lies_inside_the_stage, pill::motion::a_restage_only_at_rest, pill::motion::a_stage_at_rest_is_answered, pill::motion::a_view_before_the_stage_answer_shows_at_once, pill::motion::an_exit_before_the_stage_answer_is_an_exit, pill::motion::an_ordered_out_restage_needs_no_answer, pill::motion::a_drop_with_a_view_shown_keeps_the_stage, pill::motion::a_view_that_does_not_fit_after_a_drag_snaps, pill::motion::bubble_built_restages_at_rest, pages::pill-ignores-an-older-pull, pill::motion::a_draft_during_the_sheets_exit_is_a_switch, e2e::pill_page_never_resizes, e2e::pill_web_view_size_is_fixed, e2e::pill_drop_restages_at_rest]
  - unit, on the `PanelOps` fake: `place`, `set_card_frame` and `place_sheet` each make one `set_frame` on
    the panel, with the web view's origin, and the event goes after it;
  - unit, on the fake: across a scripted sequence of pill states, a card, a smaller card, a Draft, the sheet
    and back to rest, every visible frame lies inside the stage;
  - unit, on the fake: a `set_stage` comes only at rest or with no view shown, or in a `Snap`, for each
    trigger of R-18 (a drop at rest, an exit's end, an area change, `bubble_built`, the native bubble on or
    off). A view before the `Stage` answer shows at once. An exit before it runs as any exit. An ordered-out
    re-stage waits for no answer. A drop with a view shown keeps the moved stage, and the next view that
    does not fit is a `Snap`;
  - unit, on the fake: `a_view_that_does_not_fit_after_a_drag_snaps` covers a grow that holds `old` and
    still leaves the kept stage, which `step` tests first [L-C4]. `a_snap_sends_the_stage_before_the_view`:
    one block of `set_stage`, the frame, `Stage` with a new serial, then the view, any fading old view
    removed. `only_the_first_view_after_a_drag_snaps`: after a shown drag, at most one view snaps, the next
    one moves, and the next rest re-stages to `stage(place, area)`. `the_stage_serial_is_its_own_counter`:
    `Stage.serial` never takes the panel's generation [L-A10];
  - e2e: the stage is set before the page loads. From load to the end of a session of pill states, cards, a
    Draft and the sheet with no drag, the page records no `resize` event and `innerWidth` and
    `innerHeight` never change, apart from the launch stage and `bubble_built`'s re-stage (K-A7). It fails on
    any other event or change;
  - e2e: the rig build writes to the rig's event log the web view's frame, each `set_stage` with whether a
    view is shown, and each `Stage` answer. The page writes each `resize` with its `innerWidth` and
    `innerHeight` into the same log [K-A5, K-C12]. Across the same session the web view's size never changes,
    and its place on screen changes only when the bubble moves, with the window [K-A6];
  - e2e: the rig gains `POST /rig/bubble-drop/<place>`, which runs a real drop's code (a real drag is a live
    gesture, through `rig-live.sh`'s `logged_gesture`). With drops at rest between places, every `set_stage`
    is logged with no view shown, and every page `resize` matches one such `set_stage` by size. The match is
    by size, not by order, because WebKit's `resize` comes on its own channel and may follow a later emit.
    The page's `resize` lines come from its array, read after each step (the page section) [L-A11]. The
    other assertions of AC-5 leave out `set_stage` lines logged as a `Snap` [L-A8];
  - e2e, `pill_view_after_a_shown_drop_snaps` [L-A8, M-A8, N-A8]: with a 120 pt pill shown, a
    corner-to-corner drop on the same edge (the left corner third to the right one), so the pill shifts at
    its size and no `Snap` happens at the drop. The next view is a card, whose frame at the new place lies
    about 240 pt outside the shifted stage, so it snaps. The drop places come from the Rust fixture
    (`app/ui-tests/fixtures/pill-steps.json`), not from the script. No web sheet is involved, so the test
    holds whatever `HYPERME_NATIVE_PANEL` (`quick_panel.rs:257`) defaults to. The log shows one `set_stage` marked `Snap`, its `Stage`, then the
    view; the view after it moves with no `set_stage`; and the next rest re-stages once;
  - unit, on the fake [M-A2, M-A4, M-A5, N-A1, N-A2, N-A6, N-A10, N-C1, N-C3, N-C6]:
    - every macOS emit (pill, card, sheet, `PillHidden`, the `OpenInBox` re-emit, `pill_view`'s and
      `pill_card`'s returns) carries a `Motion`;
    - the gate's seven ordered cases (the gate), each shown to fail first, each asserting that the fake's
      stage, last applied frame, web-view origin and last emitted view equal `Shared`. These prove the
      painting section; slices 1 and 2 each get two independent code reviews [O-A6, O-C5, O-A1, O-A3,
      O-A5, O-C1, O-C2, P-A3, P-A5, P-C2, P-C6];
    - an edge change at the same size shifts the window and the stage with no `set_stage`;
    - one exit test, run for a pill's exit and for the sheet's exit, merges the ninth draft's two
      overlapping ones [O-A9]: a drop during the exit makes no `Snap` and no `set_frame`, the panel stays
      until the exit ends, and the exit's end re-stages;
    - a Draft during the sheet's exit is sent with `switch` set (R-14) [O-C6];
    - a `Snap` during a held shrink drops `pending`;
  - these run the real app, so they prove the real stack never resizes the web view while a view shows,
    outside a `Snap`. They do not prove paint: slice 0b (b) speaks to that, and the same composited frame
    stays "not automated yet, #1210" (D-12).
- **AC-6** A card, a Draft at the sheet's frame and the web sheet keep their visible frame until the page
  answers that it no longer draws them, or until `SETTLE_WAIT`, when the new frame lies inside theirs. This
  covers a leave to a pill and a leave to a smaller card.
  [check: pill::motion::a_card_leaves_before_the_panel_shrinks, pill::motion::a_smaller_card_waits, pages::pill-motion-card-leaves, bindings::card_motion_serial_is_not_the_command_serial]
- **AC-7** Stale answers and views during a wait:
  [check: pill::motion::a_stale_answer_changes_nothing, pill::motion::a_recording_drops_the_wait, pill::motion::a_view_during_an_exit_is_a_change, pages::pill-motion-interrupted-exit, pages::pill-switch-interrupted, pages::pill-motion-card-first-frame-during-an-exit]
  - an answer for an older serial, one after a newer view, and one after a recording came change nothing,
    and the newer view's own frame stays;
  - a view during an exit continues from what the page draws, with no restart from 0, and a recording or
    locked view that arrives during an exit draws its first frame at opacity 1 (R-14);
  - a view during a switch's fade: only the newest view continues from its current transform, and the
    older views keep fading out from their current opacity (R-14) [follow-ups];
  - a command card that arrives during an exit draws its first frame at opacity 1 [M-C2]
    (`pages::pill-motion-card-first-frame-during-an-exit`).
- **AC-8** When the native panel takes the slot, the pill goes at once (`at_once`), with no wait.
  [check: pill::motion::the_native_panel_takes_the_slot_at_once]
- **AC-9** Key-down to recording keeps its meaning and its budget [H-A6, I-A9, I-C5, J-A3, J-A15, J-C13,
  K-A12, K-C11, L-C9]:
  [check: pill::motion::the_engine_never_waits, pages::pill-motion-recording-visible-first-frame, live::pill_drawn_after_key_down, e2e::key_down_to_recording_over_a_corner_third_sheet] [record: docs/results/<date>-pill-motion-key-down.md]
  - the engine never waits on the page. `the_engine_never_waits` fails if the engine's loop stops moving
    on while a fake page never answers;
  - the mark stays the recording pill's `pill_drawn`, as today: nothing is hidden (R-13);
  - e2e, the switch case (it was the hidden cut's case): the rig drops the bubble at a corner-third place
    (`POST /rig/bubble-drop/<place>`), opens the sheet (`/rig/shortcut`), and presses the dictation key
    through the rig's input seam (spec 671), where the recording pill is a `Switch`. The run sets
    `HYPERME_NATIVE_PANEL=0`, so the web sheet opens: with the native quick panel, the default from 0.3.5,
    there is no sheet switch to measure. This case is therefore run and recorded before 0.4 removes the
    web sheet, `HYPERME_NATIVE_PANEL` and this case with them (spec 1049's slice 8, #1379; coordinator,
    24 December 2026 [M-A8]). The same presses run
    from rest. It records key-down to `pill_drawn` in ms, at least 10 pairs, and fails when the median over
    the sheet is more than 33 ms (two frames) over the median from rest. When the median from rest is over
    200 ms, the VM stalled and the run is inconclusive, never green. It is e2e, not live: no real gesture or
    key is needed;
  - the engine's workers waiting on `Shared` while the main thread holds it across `setFrame:display:`
    (the gate): the run also logs, per press, how long the engine's worker waited for `Shared`, and the
    same 33 ms rule applies to it [follow-up, O-C1];
  - the recording state's first frame is drawn at full opacity, so `pill_drawn`'s mark for `measure-pill.sh`
    still marks the first frame that shows the dictation (spec 391 R-50);
  - `measure-pill.sh` is "local only" today (`:19` to `:20`). Slice 2 makes it run on the hosted `macos-26`
    runner:
    - the rig has only `Source::System` today (`rig.rs:229` to `:235`); the replay microphone joins it in
      spec 671's slice 8, and feature `replay` is a capture test backend, not a source;
    - so it runs a rig build with `Source::System` and the Microphone grant that `rig/probe/run-permissions.sh`
      gives on `macos-26`. `HYPERME_PERF_TAPS` sends the hotkey taps where the listener sends them
      (`runtime.rs:705`);
    - if that grant does not hold for the app, slice 2 first builds `Source::Replay` into the rig (rule 976,
      item 1);
    - the self-hosted runner is no way out: its rig guard refuses UI jobs (`docs/RUNNER.md`);
  - slices 2, 3 and 4 each run it with 20 presses on the base and the head on the same hosted runner, and
    the results file records both. The spread is the base's interquartile range over its 20 presses. It
    fails when the head's median is over the base's median plus that spread;
  - this compares base with head. The VM's number is not the 50 ms budget, which is measured on the
    owner's Mac.
- **AC-10** The shadow is computed again twice during each motion, timed from its start, and after each
  applied step and each entry's answer; it is off from the start of each exit, through `apply_sync`
  [I-A6, I-C9, J-C12, K-C4, K-C10].
  [check: pill::motion::the_shadow_is_computed_again_during_a_motion, pill::motion::the_shadow_is_computed_again_after_a_step, pill::motion::the_shadow_is_computed_again_after_a_switch, pill::motion::the_shadow_is_off_during_an_exit, live::pill_shadow_look]
  - unit, on the fake: a `Switch` invalidates the shadow right after its new frame, then at 40 and 260 ms
    from its start, and never turns it off;
  - unit, on the `PanelOps` fake, for the timing and the order;
  - live: `screencapture -l` without `-o` (so the native shadow is in the image) of the pill panel after an
    entry's answer, after a grow, after a shrink's answer, after a switch, and at the start of an exit (the
    shadow gone while the capsule is still opaque), compared with approved images in `rig/look/` as
    `native_look` compares its own. The pill images land in slice 3 with the shadow off at an exit; the card
    images in slice 4 [K-C10];
  - the shadow while a motion runs (the moment it lags, D-9) has no machine check: "not automated yet,
    #1211".
- **AC-11** The keyboard: while a step waits, the hand-back passes the key on and never orders the panel
  out. Keystrokes typed during a sheet's exit reach the app that had them. The live check runs a rig build
  with `HYPERME_RIG_HOLD_SETTLED`, so the exit lasts 400 ms [J-A15].
  [check: pill::tests::key_back_passes_on_while_leaving, live::keys_reach_the_app_during_a_sheet_exit]
- **AC-12** The stage [G-C4b, G-C5, H-A1, H-C3, H-C7, I-A1, I-A2, J-A9, J-A11, L-C5, M-A3, M-C5, N-A9]
  (the frames are `frame_beside`'s, full size at the clamped origin, as today):
  [check: geometry::tests::every_frame_fits_the_stage, pill::motion::the_stage_keeps_its_offset_on_a_drag, pill::motion::a_drag_near_a_corner_keeps_the_view_inside_the_area, pill::motion::a_drag_closes_the_web_sheet, pill::motion::a_drag_moves_a_draft_to_its_own_frame, pill::motion::a_screens_change_with_another_size_snaps, pill::motion::a_drag_that_changes_the_size_snaps_at_the_drop, pill::motion::a_drop_at_rest_restages, pill::motion::a_drop_with_the_same_stage_does_not_restage, pill::motion::an_area_change_restages, pages::pill-stage-layout]
  - every visible frame a view can take at a bubble place lies inside `geometry::stage` for that place. The
    test builds those frames apart from `stage`: each pill width from `width_for`'s range, each card from
    `room(.., Beside)` (`native_bubble::card_room`), the sheet from `geometry::sheet(.., SHEET_DEFAULT)`
    (`sheet_panel.rs:430`), and the Draft. `stage` can then live in `hyperme_core::geometry`. The cases
    cover the left, middle and right thirds of the top and bottom edges, both side edges, each clamp, a
    narrow area, and no bubble;
  - while a view shows, a move shifts the window and the stage by the delta of today's frame for the view:
    `beside` for a pill or card, `frame_for` for a Draft. The web sheet closes when Hyper is dragged, as
    today. A `ScreensChanged` or `Place` whose frame has another size is a `Snap`; an edge change at the
    same size shifts [N-A2, N-C6]. Near a corner, a 420 pt pill and a wide card stay clamped inside the area, 12 pt in, at
    the place today's `place_current` gives, and their size never changes during the drag. A drag whose
    drop gives another size ends in a `Snap` at the drop; one that changes only the edge shifts. A drop at rest
    re-stages once, never on each move, and only when `stage(place, area)` differs from the kept rectangle. A change of the usable
    area re-stages at rest;
  - the page lays each view out at its payload's `frame` in the stage box; a viewport of another size moves
    no view.
- **AC-13** Memory and CPU with the web view at the stage's size [H-A4, H-A5, I-A2, I-A8, J-A2, J-A8,
  K-A13, K-A14]:
  [record: docs/results/<date>-pill-clip-slice-0b.md] [record: docs/results/<date>-pill-clip-idle.md] [check: release_build::rig_variables_are_not_in_a_release_build]
  - slice 0b (a) passes its thresholds;
  - slice 2's pull request runs `idle-check.yml` with the helper counting of 0b (3 rounds per side of 180 s
    plus 1 unmeasured, base against head; the spread is the largest round mean minus the smallest). It
    builds without the rig (`idle-compare.yml:85`), so it has no `HYPERME_STAGE` and measures the real stage
    on the VM's screen. It guards against getting worse; the worst case rests on 0b (a);
  - it fails when the head's helpers' footprint, times 4 for the VM's scale, is over the base's by more than
    10 MB; or its idle CPU is over 0.5% or over the base's plus the base's spread; or no helper was found;
  - `release_build.rs` checks that `HYPERME_STAGE` and `HYPERME_RIG_HOLD_SETTLED` are named only in
    `src/rig.rs`, which only the `rig` feature compiles. A match anywhere else under `src/` fails.
- **AC-14** `pill::step` chooses each step from rounded frames [H-C1, I-C2, I-C3, I-C4, J-A10, J-C4, J-C6,
  K-C5, M-A1, M-A9, M-C1, design B]:
  [check: pill::motion::a_view_outside_the_held_frame_applies_at_once, pill::motion::a_dictation_over_the_sheet_in_a_corner_third_is_a_switch, pill::motion::a_dictation_over_the_sheet_in_the_middle_third_is_a_switch, pill::motion::a_dictation_over_the_sheet_at_the_default_place_waits, pill::motion::a_dictation_over_the_sheet_on_a_side_edge_waits, pill::motion::opening_the_sheet_over_a_pill_in_a_corner_third_is_a_switch, pill::motion::step_from_none_grows_or_snaps, pill::motion::step_from_none_without_the_bubble, geometry::tests::the_sheet_and_the_pill_are_not_nested_here, geometry::tests::the_switch_pairs]
  - a dictation over the open sheet is a `Switch` at a corner third and in the middle third off the exact
    default place (the sheet leans to one side of the cell, the pill is centred on it). The new frame
    applies at once, the sheet is clipped and fades, and the recording pill is drawn at once;
  - at the exact default place, and on a side edge, the same dictation goes through R-6: the sheet's frame
    holds the pill's, so it waits;
  - at a corner-third place, opening the sheet over a shown pill (`runtime.rs:1543`) is a `Switch`;
  - `Snap` is tested before `Grow`: a `new` that holds `old` but leaves the kept stage is a `Snap` [L-C4];
  - `the_switch_pairs`: a table over every pair of kinds (each pill width from the bead to 420 pt, cards up
    to `card_room` and at most 658 pt tall, the Draft, the sheet) [N-A4] and every place class, split as D-15 is: the exact default place;
    the middle third of the bottom edge off it; the corner thirds; the top edge; each side edge; a clamp;
    no bubble. It asserts which pairs are `Grow`, `Shrink` and `Switch`. The `Switch` rows are D-15's
    closed list, disjoint pairs included, and the test fails if `step` makes a `Switch` the list does not
    name [K-C5, L-A5, L-C9, M-A9];
  - `step(None, new)` is a `Grow` when `new` fits the stage and a `Snap` when it does not, with the bubble
    (at rest) and without it (ordered out).
- **AC-15** A switch never hides, and its old view takes nothing [design B, L-A1, L-A6, L-A7, L-C1, L-C6,
  L-C7, M-A6, M-A7, M-C2, M-C6, M-C7]:
  [check: pill::motion::a_switch_never_hides_or_restages, pill::motion::a_card_action_for_another_card_is_dropped, pill::motion::a_click_during_an_update_of_the_same_card_acts, pill::motion::a_click_after_an_edit_acts, pages::pill-drops-card-keys-for-another-card, pages::pill-switch-crossfade, pages::pill-switch-old-view-takes-nothing, pages::pill-switch-card-first-frame-is-opaque, e2e::pill_switch_never_hides]
  - unit, on the `PanelOps` fake: a `Switch` makes one `set_frame` and the emit, no `set_stage` and no
    order-out, and the mouse is never set to ignore. `sync_panel` sets the mouse after every view, so the
    check is on its value, not on whether it was set [M-C7]. The seam cannot hide anything, so the fake's alpha check of the sixth
    draft, which could never fail, is dropped [L-A6, L-C7];
  - page, `pill-switch-crossfade`: for the scripted switches of D-15, paused at 0, 50 and 100% with
    `currentTime`, it counts each view only where its box meets the fixture's `window`. Where the old view
    meets the window, its opacity goes down from 1 and the new one's goes up (or is 1 for recording and
    locked, and for every card), both are in the DOM until 100%, and the new view is on top. Where the old view's part inside
    the window is empty, the switch is checked as an entry (AC-1). It does not claim "never blank": a
    switch with a small or empty old part looks like an entry from opacity 0 [L-C6];
  - page, `pill-switch-old-view-takes-nothing`: from the switch's first frame, the old view is `inert` and
    has `pointer-events:none`. A click on its fading piece (a sheet's task tick, its ask button, a card's
    button) and a key on it call nothing [L-A1, L-C1]. The check also emits `sheet-key` (Enter, then ↑) to
    a fading sheet and asserts that no command is sent, and that the old sheet's focused element is blurred
    [M-C6, M-A6];
  - page, `pill-switch-card-first-frame-is-opaque`: a command card and an alert card entering through a
    `Switch` draw their first frame at opacity 1 [M-C2];
  - unit, `a_click_during_an_update_of_the_same_card_acts` [O-A4, O-C4, P-A1, P-C1]: for a card that holds
    keys, the test takes the card serial from the emitted payload after `hold_card_keys`, then the same
    card is updated (the generation bumped) and its keys held again; a click with that serial still acts;
  - unit, `a_click_after_an_edit_acts` [P-A1, P-C1]: the same, after `card_draft_edit` and `end_edit`;
  - unit, `a_card_action_for_another_card_is_dropped`: a `card_action`, `card_dismiss`, `card_open_today`,
    `card_mail_reply` or `card_mail_draft` whose card serial is stale (another card has been shown) does
    nothing [M-A6, N-A7, N-C5, O-A4, P-A7, P-C8];
  - page, `pages::pill-drops-card-keys-for-another-card`: a `card-keys` carrying another card's serial
    changes no hint [P-C5];
  - e2e: the rig build observes, by key-value observing and the window's occlusion notification, the
    window's `alphaValue`, `isVisible` and `occlusionState` and the WKWebView's `alphaValue` and `hidden`,
    and writes each change to the event log. That code is under `#[cfg(feature = "rig")]`. The observer fires
    inside `setFrame:` on the main thread, while `Shared` is held, so it takes none of HyperMe's locks and
    writes through a lock-free queue [P-A8]. It asserts only
    from each switch's emit to its settle, while a view is shown: from there to there, the log shows none of
    these changes on the pill panel, and no `set_stage`. The launch's `isVisible`, ordering in and out at
    rest, and occlusion changes that hit every window or come from display sleep fall outside those spans
    or are left out [L-A7, M-A7].

## Prior art and reuse

- `paint_in_order` and `PAINTED` (#707).
- The Draft leave's answer and wait in `quick_panel.rs` (`DRAFT_DRAWN_WAIT`).
- `pill_drawn` (spec 1049 R-11) and `measure-pill.sh` (spec 391 R-50); R-18 generalises `pill_drawn`.
- `scripts/measure-idle.sh`, which counts the WebKit helpers (#194), and `sample-lib.sh`'s helper finder,
  which `idle-compare.sh` will use.
- Spec 671's replay microphone, for `measure-pill.sh` on hosted runners.
- `hyperme_platform::bubble::Panel::set_frame` (`bubble.rs:73`). The spike of spec 391 (`spike391.rs:355`)
  proved the call works on the pill panel, not how WebKit draws after it [G-C7].
- Slice 0's spike harness is a plain WKWebView in an `NSPanel`: no wry, no `tauri-nspanel`, no shadow, no
  Svelte. The real app does more on each resize, so the stale frames it showed carry over to the app in the
  direction that matters: the app can only be worse [G-C7].
- `rig-windows.swift`'s ScreenCaptureKit stream on `spike/1192-setframe`, for slice 0b (b).
- `rig-live.sh`'s `native_look` comparison, for the shadow's live look check.
- wry's web view parent and autoresizing mask (`wkwebview/mod.rs`, wry 0.57.4), which slice 2 turns off for
  the pill panel only.
- `native_bubble::to_appkit` (`native_bubble.rs:189`). `quick_panel.rs:553` has another one, for the
  native panel, and this spec does not use it.
- `pill::key_back` and `KeyBack::PassOn` (`pill.rs:370`), `pill::panel_sync` and `apply_sync` (`pill.rs:354`,
  `:390`).
- `hyperme_core::geometry::grow_from`, `room`, `limits`, `GAP` and `native_bubble::card_room`, which
  `geometry::stage` builds on; the new `anchor` with its `Anchor` enum.
- `scripts/rig-windows.swift frames` (window bounds). The pixel sampler of PR 1201 stays as a smoke check.
- The motion tokens, and today's two shadow invalidations (`runtime.rs:3243`).

No new crate. `NSAnimationContext` is not needed: the page draws the motion.

## Non-goals

- Today's task rows: the owner chose their hover (#1048).
- Entry motion of their own for cards, the sheet and the Draft. The sheet keeps its rise (`.sheet-frame`,
  `pill.css:16` to `:20`); command and alert cards keep appearing at once, as today; all of them only stop
  being clipped. Their exit is R-2's [I-C13, L-A4].
- The pill panel following the bubble's 180 ms glide. That is a follow-up, `NSAnimationContext` over
  `GLIDE_MS`.
- The native quick panel's motion, which belongs to spec 1049.
- The sheet's grip (#410). R-7 says what it must keep.
- Follow-ups, both true today [G-C4d, G-C7]: a display scale change re-rasters the web view, and the side
  flipping during a drag re-pins with the frame of before.

## Pre-mortem

- "The hidden page stopped drawing, so every cut waited the full 0.4 s", "a click hit an invisible panel",
  "a command card was confirmed while hidden": nothing is hidden while a view shows (design B, AC-15)
  [J-A1, J-C1, J-C2, K-C1, K-C6].
- "A switch showed a blank panel for a frame": both views are in the DOM through the crossfade, and AC-15's
  page check counts them inside the window. A switch whose old part inside the window is empty looks like
  an entry, as D-15 says.
- "A click on the fading sheet ticked a task" or "acted on the new card": the old view is `inert` with
  `pointer-events:none` from the first frame, drops its `on(...)` and `window` listeners, and its focus is
  blurred (R-16, AC-15) [L-A1, L-C1, M-C6]. A click already in flight carries the card serial, and Rust
  drops it for another card; an update of the same card keeps it (R-16) [M-A6, P-C12].
- "A Return confirmed a command card the user barely saw": every card draws its first frame at opacity 1
  in a switch and during an exit, as today (R-14, R-17, AC-7, AC-15) [M-C2].
- "A drag raced a new view and left two stages", "a later view painted first and the window kept the old
  frame": take, compute, record and post in one critical section under `Shared`, then `SPOT`, and each block
  applies its full recorded state; the seven ordered cases of AC-5 [M-A2, N-A1, N-C1, O-A6, P-C2].
- "A dismissed card came back": a worker's block queued before a main-thread section ran inline. Each
  block carries a paint number and applies only above the last applied; slice 2 also fixes #1217 [O-A3,
  O-C1, P-A6].
- "Close did nothing on a card that holds keys": clicks check a card serial that holding keys does not
  bump [P-A1, P-C1].
- "A card showed another card's Return hint": `card-keys` carries the card serial [P-C5].
- "The main thread locked itself": the block locks nothing, and `card-keys` is posted after the section
  [O-A3].
- "Close did nothing on a streaming answer card": clicks use the card serial, which an update keeps
  [O-A4, O-C4].
- "A no-bubble view landed on the old screen": a `ScreensChanged` with no bubble reads
  `primary_work_area` before the lock and can still race on a stale area; the next `ScreensChanged`
  corrects it. Follow-up, not in this spec [follow-up].
- "A drop at a new edge flickered the pill": an edge change at the same size is a shift, not a `Snap`
  [N-A2].
- "The panel resized to the rest pill in the middle of the sheet's exit": while `Leaving`, a move only
  computes the rest frame again [N-A10, N-C6].
- "The Return hint vanished from a command card": `card-keys` follows `card` on the main thread from
  slice 2 [N-C4].
- "The middle third's dictation over the sheet faded instead of shrinking": it is a `Switch` there by the
  code (D-15), and the card tells him so [M-A1, M-C1].
- "A 420 pt pill slid off screen during a drag near a corner": the window and stage move by the view's own
  frame delta, clamped as today (R-15, AC-12) [L-C5].
- "A slow page's exit ended at `SETTLE_WAIT`, and the re-stage that followed showed the fading view's last
  layout for a frame": named, not prevented. A re-stage at rest assumes nothing is drawn, and an exit ended
  by its cap may still be drawing its last frame. The ghost lasts one frame, only on a page slow enough to
  miss 0.4 s (the architect's residual).
- "The exit left a dead window that ate a click, with no bubble": R-3, `PANEL_STATE`, and AC-2's checks.
- "After the first exit without the bubble, nothing took a click again": `panel_sync` sets the mouse in
  both modes, and AC-2 checks a later click [N2].
- "A newly shown smaller card ignored its buttons for 400 ms": only an exit is `Leaving` [N1].
- "Keystrokes went to a fading sheet": R-8, AC-11.
- "The key-down number stayed green while the pill showed later": R-1 keeps recording at full opacity,
  nothing is hidden (R-13), and AC-9 measures base against head on the same runner and the switch case.
- "Back-to-back dictations still pop": R-2 covers `Clear`, and R-14 covers a new view during an exit.
- "A fast second dictation shows a stale wide panel": R-13, R-14 and AC-7.
- "A throttled WebKit page never answered": R-9's wait, and R-8 orders the panel in first. Nothing waits on
  the `Stage` answer (R-18).
- "The grown pill showed 120 pt to the left for a frame" (slice 0, end pin, step 1) and "the shrunk pill
  vanished for a frame" (bottom pin, step 2) [G-C1, G-C2]: WebKit's stale layout at the web view's
  top-left. R-7 keeps the web view's size and place on screen, so its last layout equals the current one;
  AC-5 holds it.
- "After a drag, the next view showed the old one shifted for a frame" [I-A1, I-C1]: a re-stage happens only
  at rest (R-18), and AC-5's drop e2e holds it. A view that does not fit after a drag with a view shown is a
  `Snap`, which may show it, as today (D-14).
- "A slice of the sheet flashed in the pill's window" (a dictation over the open sheet, the frames
  overlapping by about 128 pt): it is no flash but the sheet fading out, clipped, while the pill comes in
  (R-17, D-15, AC-15).
- "A card gave way to a long pill with no motion": a `Switch` crossfades (R-17, AC-14) [I-C3].
- "A corner-third sheet's exit was cut short": an exit never goes through `pill::step` (R-2, AC-2) [I-C4].
- "Every shrink waited 400 ms after slice 1": no wait goes in before the page answers (Slices) [H-C2].
- "Between slices 3 and 4 the exit faded with a ghost shadow": the shadow moved into slice 3 [I-A6, I-C5].
- "A card grew past the stage": the stage is the bounding box per place, with cards up to their room
  (R-15, AC-12) [H-A1, H-C3].
- "Autoresizing moved the web view half the step again at the centre pin": no mask, the explicit origin,
  one `CATransaction` (R-7) [H-A2, H-C4].
- "The capsule sat half a point outside the window at a clamp": `Motion.frame` is the rounded frame the
  window takes (R-5, AC-4) [I-C10].
- "WebKit tiles the whole stage at idle": slice 0b (a) measures it on the real app at the worst-case stage
  with every helper, and AC-13 holds it in slice 2's pull request.
- "WebKit painted only the visible part, and a larger card showed a blank strip": slice 0b (b)'s pattern
  finds it, and its fallback draws recording's first frame in a switch at opacity 0 (D-17).
- "The window's edge and the layer landed in different composited frames": not automated yet, #1210,
  accepted by the owner (D-12).
- "The live strip check passed by luck because the page answered fast": `HYPERME_RIG_HOLD_SETTLED` [I-A5].
- "A click beside a shrinking pill went nowhere": the owner accepted it (D-10), and AC-3 holds it.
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
  design pass judges the look on the paused images of the pages job; smoothness is D-11.
- **D-4** Recording and locked enter with scale only, at full opacity, so the key-down budget keeps its
  meaning [R3]. The other option was to fade them and measure at an opacity threshold, which changes what
  the budget means. Default with veto for the owner, on the decision card.
- **D-5** Slice 0 refuted the first R-7: one `setFrame` of a web view whose size changes is not clean
  [G-A1, G-C1, G-C3]. So the spec came back to draft with a new frame design (D-6), as the old D-5 said it
  would, for a fresh architect and critic pass. The visible frames stay those of today, per state. So the
  new design changes nothing the owner sees, apart from what D-9 to D-17 put to him.
- **D-6** The clip design (the coordinator, 22 December 2026) [G-C5].
  - **The design:**
    - the pill panel's WKWebView has the stage's size and place, with no autoresizing;
    - Rust tells the page the stage, and every view lays out inside it;
    - `setFrame:display:` only changes how much of an unchanged web view the window shows, so WebKit has
      nothing to lay out again and its stale frame equals the current one;
    - the web view changes size only at rest, with nothing shown (R-18), or in a `Snap` (R-17).
  - **Why the coordinator chose it:** it changes nothing the owner sees, and it adds no area that can
    swallow clicks beyond D-10's strips.
  - **What it keeps:** the window equals the visible frame, so there is no click-through mechanism; the
    native shadow (R-12), the keyboard hand-back and `canBecomeKey` stay as today; and it covers cards and
    the sheet.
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
  - **The union of two frames:** rejected when it covers Hyper's cell [H-C1]; allowed in the third to fifth
    drafts when it stayed off the cell plus `GAP` [I-C3]; removed by design B, since a `Switch` needs no
    union.
  - **Rejected: an acknowledged stage serial before the next view's emit** [I-C1]. It would defer a paint,
    against R-13. R-18 sends the emit at once.
  - **Rejected: hiding the web view for a cut or a re-stage while a view shows** (the fifth draft). The gates
    found it unsafe on the key, click and shadow paths [K-A1, K-A2, K-C1, K-C3, K-C6, K-C8]. Design B
    replaces it with the clipped crossfade (the coordinator, 22 December 2026).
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
  - **What the machine checks prove:**
    - the page sees no `resize` and no change of its inner size while a view shows, outside a `Snap`;
    - the web view's size changes only at rest; its place changes while a view shows only with the window,
      in a drag;
    - a switch never hides anything, and its fading old view takes no click or key (AC-15);
    - every frame change is one `setFrame:display:` after the web view's origin and before the emit;
    - the capsule's box stays inside the window's frame at every animation frame;
    - only `transform` and `opacity` animate (AC-3, AC-5, AC-12).
  - **What they do not prove** [H-A3, H-C5, I-C7]: that the window's edge and the web view's layer land on
    screen in the same composited frame. That is D-12.
- **D-9** The shadow during motion (the coordinator, 22 December 2026; default, owner may veto) [H-A7].
  - The shadow is computed again twice during each motion, timed from the motion's start as today (40 and
    260 ms) [L-A9], and after each step (R-12). It may lag a moment and catch up.
  - The design pass judges it on the live check's images after each step (AC-10).
  - The moment it lags has no machine check: "not automated yet, #1211"
    [I-C9].
  - The other option, computing it at every frame of a motion, was not measured.
- **D-10** The click strips: the owner's answer (22 December 2026, by button through the coordinator), "Sí,
  me vale" [H-A8, H-C8, I-C8]. A click there is caught by HyperMe and ignored, instead of reaching the app
  underneath, because the page ignores clicks outside the view's current box (R-16). He accepted:
  - the shrink: up to 0.4 s beside a shrinking pill;
  - the widening: about 0.2 s, up to 300 pt, beside a pill that widens;
  - a card turning into a pill: up to 0.4 s over the card's former area.

  Not on his card, so each is a default the owner may veto, by the coordinator's decision (22 December
  2026), kept apart from his three answers [J-C5]:
  - a Draft or the sheet giving way to a pill or a smaller card ignores clicks over its former area for up to
    0.4 s, as a card does;
  - a card giving way to a smaller card, over the part it left, for up to 0.4 s;
  - the entry strip: about 0.18 s beside a pill growing in.

  The fifth draft's union strip, including the pill's ends beside a card, is gone with the union (design
  B). The card-to-pill strip of his third answer now comes only from R-6's wait, when the pill lies inside
  the card (a pill of up to 360 pt beside a card, at every place); a card and a pill over 360 pt switch with
  no strip (D-15) [M-C1]. Today only the shrink to the bead
  does this, for 0.2 s.
- **D-11** Smoothness (the coordinator, 22 December 2026; default, owner may veto) [I-A7, I-C11]: "no worse
  than today". The frame probe, a smoke check, measures it against the code before the change on the same
  hosted runner. The limit: the self-hosted runner on his Mac cannot run UI jobs (its rig guard,
  `docs/RUNNER.md`), so no machine measures smoothness on real hardware.
- **D-12** The residual native risk: the owner's answer (22 December 2026, by button through the
  coordinator), "Sí, lo acepto" [I-C7].
  - The window's edge and the web view's layer may land in different composited frames, which would show
    as a gap of one frame between the window edge and the page on screen.
  - Slice 0b (b) checks the origin arithmetic, not this, and no machine check covers it.
  - Under rule 976, item 1, his answer is the acceptance on the item's card, and its hands-on step reads
    "not automated yet, #1210".
- **D-13** The memory fallback's empty moment (the coordinator, 22 December 2026; a conditional decision
  card) [I-A2]. If slice 0b (a) fails, one stage per kind of view would make a pill or card to the sheet a
  `Snap`, with today's flicker of a frame. It goes to the owner only if (a) actually fails; nothing is asked
  now.
- **D-14** The next view after a drag (the coordinator, 22 December 2026; default, owner may veto) [I-C1,
  J-A9, L-C5, M-A3, M-C5, N-A2, N-C6, design B]. The drag looks the same as today.
  - Rust hears of a drag once, at the drop, as today. At that move a pill or card shifts to today's place
    beside the new spot, clamped inside the area, at its size; a Draft goes to its own frame at the new
    place. The web sheet closes when Hyper is dragged, as today.
  - A drop that changes only the edge, at the same size, shifts the window and the stage together, as today,
    with no resize and no flicker.
  - When a move gives the view another size (a smaller room there, a `ScreensChanged`), the view snaps to it
    at once, as today's resize does.
  - Otherwise the stage keeps its moved place and the re-stage waits for rest. Only the first next view that
    does not fit is a `Snap`: it appears at once, with no motion, as every view does today, and may show
    today's flicker of a frame. After it the views move again, and the stage re-places at the next rest.
  - During an exit, a drop changes nothing on screen until the exit ends.
- **D-15** A switch between frames that are not nested: the clipped crossfade (the coordinator, 22 December
  2026; the working default until the owner decides on the images) [J-C6, K-C5, L-A5, L-C6, L-C9, L-C10,
  M-A1, M-C1, design B].
  - **The earlier answer, superseded.** The owner's answer of 22 December 2026, by button through the
    coordinator, was "Sí, me vale" to a blank of a frame or two, up to 0.4 s, at a corner-third `Cut`
    (opening the sheet over a pill, or starting a dictation with the sheet open). It stays in the record.
    Design B replaces that blank, so the blank no longer happens.
  - **The card's words** (the critic's wording, made exact for both directions) [M-C1, N-A3, N-C7]:
    "Everywhere except Hyper's default spot at the bottom centre of the screen:
    - when you start a dictation with the sheet open, the sheet goes at once except the piece behind the
      pill, which fades out in about 0.2 s;
    - when you open the sheet over a pill or a card, the part of the pill or card outside the sheet goes at
      once, and the rest fades out under the rising sheet;
    - when a card replaces the open sheet (for example a command card from the ask box), the sheet goes at
      once except the piece behind the card, which fades out in about 0.2 s.

    With Hyper on the left or right edge, the sheet and a pill shrink or grow into each other instead; a
    card still switches this way, both onto the sheet and replacing it [O-A12]. Without Hyper on screen, the sheet just goes and the pill appears, and the
    other way round; a card crossfades with the sheet, a piece of it fading. At the default spot, the sheet
    and a pill shrink or grow into each other, and so do the sheet and a card, except a card taller than
    the sheet."
    - The new view sits on top of the fading piece.
    - The shadow is the piece's rectangle until the page's answer or the shadow's timer (R-12).
    - When the old view's part inside the new view's frame is small or empty, the switch looks like an entry.
  - **How he decides.** The card carries the 50% images of both options from the pages job: the cut-off
    piece fading, and the whole sheet going at once. He decides between them before slice 3 merges
    (Slices). Until then the clipped fade is the working default, and no question goes to him now. The card
    also says that the native quick panel by default (spec 1049, slice 7) removes most sheet switches, since
    the web sheet is then not drawn.
  - **The closed list of switches**, from the code. These are the `Switch` rows of
    `geometry::tests::the_switch_pairs` (AC-14); every other pair is a `Grow` or a `Shrink`. Pills and cards
    sit beside the bubble by `native_bubble::beside` (`native_bubble.rs:433`), which is
    `grow_from(.., Beside)` (`geometry.rs:345`): centred on the cell along the edge, by `slide`
    (`geometry.rs:301`). The sheet and the Draft sit by `sheet_panel::frame_for` (`sheet_panel.rs:442`),
    which is `geometry::sheet` and its `layout` (`geometry.rs:461`). The default place is
    `Place::bottom_centre` (`geometry.rs:141`).
    - **The corner thirds** of the top and bottom edges (`layout` puts the sheet beside the cell,
      `geometry.rs:470` to `:472` and `:510` to `:512`): the sheet or a Draft to or from each pill width and each card.
      At the top corners too, every pill, the bead included, is a `Switch` [O-A12].
    - **The middle third of the bottom edge, off the exact default place, and the middle third of the top
      edge** [N-C7]: the sheet leans to one side of the cell (`x = cell.right()` or `cell.x`, `geometry.rs:521`
      to `:528`); only the exact default place on the bottom edge centres it (`:517` to `:520`). In the
      bottom middle third the sheet still shares the pill's bottom edge; only the horizontal centring
      differs. A pill or card is centred on the cell. So the sheet or a Draft to or from every pill wider
      than the 96 pt cell (all but the bead; recording is at least 120 pt), and to or from every card.
    - **The side edges** (`layout`'s `beside`, `geometry.rs:478` to `:507`, `:554` to `:555`): a pill lies inside the sheet's
      band, so the sheet or Draft and a pill grow or shrink. The sheet or a Draft to or from every card is a
      `Switch`, since a card is taller than the 96 pt cell and sticks out of the sheet's edge at the cell.
    - **The exact default place**: the sheet or a Draft (420 × 520 pt) to or from a card taller than 520 pt.
      `pill::card_size` (`pill.rs:1943`) is 106 pt plus 20 per line, 32 per to-do and 48 per mail row; the
      to-dos are capped by `MORNING_TODOS` (6, `brief.rs:18`), the mail rows by `MORNING_MAIL` (5,
      `brief.rs:19`), and the lines at six. So the tallest card is 658 pt, and `fit_rows` (`brief.rs:293`)
      fits the rows to the room, never below three of each. This row holds only when the room there is at
      least the card's height; a card fitted to 520 pt or less is nested [N-A4]. Every pill and every other
      card is nested.
    - **No bubble**: the sheet or a Draft to or from every pill, whose frames are disjoint: the pill sits
      44 pt above the area's bottom and the sheet's bottom 116 pt above it, so 72 pt above the pill's top.
      Only the entering view shows, as an entry. And to or from every card: a card's bottom is 12 pt above
      the area's bottom, so it overlaps the sheet's lower part and crossfades with a fading piece [N-A5,
      N-C7].
    - **At every place**: a card to or from a pill wider than the card (over 360 pt). Every pill up to
      360 pt is nested in a card, at every place [N-A5].

    If slice 1's table finds a row this list does not hold, slice 1 stops and the row goes on D-15's card
    before slice 3 merges; the list never grows silently.
- **D-16** Withdrawn with the hide (design B). The fifth draft's conditional card on drawing while hidden no
  longer applies: nothing is hidden.
- **D-17** An unpainted strip for a view that fills at once (a conditional decision card) [L-A4, L-C8]. If
  slice 0b (b) finds that a newly shown part of the web view is unpainted on the first frame, the views that
  fill it at once at full opacity (recording, locked, command and alert cards) draw their first frame in a
  `Grow` or a `Switch` at opacity 0. That costs one frame and touches D-4. It goes to the owner only if (b)
  finds the strip; nothing is asked now. If (b) is inconclusive, no check sees that first frame on screen:
  "not automated yet, #1216".

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Idle memory, every process, with the web view at the worst-case stage | under 100 MB (`CLAUDE.md`; 76.5 to 79.4 MB today on the owner's Mac); the helpers' VM difference times 4 under 10 MB | slice 0b (a), then `idle-check.yml` with helpers counted (AC-13) |
| Idle CPU, same | under 0.5%, and no more than the base plus its spread | same |
| Key-down to recording | under 50 ms on the owner's Mac; hosted, the head's median within the base's median plus its spread | `measure-pill.sh` base against head, hosted (AC-9) |

The hosted numbers are relative only: base against head on the same runner. A VM at scale 1 with a stalling
display measures neither the 50 ms budget nor the owner's memory total [J-C13, J-A2, J-A3].
