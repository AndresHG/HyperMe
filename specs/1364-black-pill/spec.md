# Hyper as the old black pill while dictating (issue 1364)

**Status:** draft. Not approved: the architect and critic passes on this spec have not run. Slice 0 comes
first and only measures.

Size L: a new native window on the live dictation path. The look is drawn in
[the prototype](../../docs/ux/hyper-black-pill.html) and its [pictures](../../docs/ux/hyper-black-pill/); the
ways to draw it and their costs are in [the research note](../../docs/research/2026-12-24-black-dictation-pill.md).

## 1. Problem

While dictating, Hyper lies down and becomes a white and violet pill about 83 pt wide. The owner prefers "the
old one, the black one with red on the left and then white bars" (6 December 2026), and hands-free "a bit
wider, just slightly".

He chose on 24 December 2026 (relayed by the coordinator): try the black pill. Hyper turns into it in its own
place, near a screen edge too, never at the centre of the screen, with the old widths of 120 and 140 pt. He is
not sure of the place and calls it a try. So the look must be easy to change and easy to take back.

**The costly failure:** dictation starts later, or a press on ✕ or ✓ is lost.

## 2. Words used here

- **Black pill**: what this spec adds. **Glass pill**: today's white and violet one, drawn by Hyper.
- **Web pill**: the pill's own web panel. It shows states with words and cards beside Hyper, and the whole
  dictation when Hyper is hidden. It does not change.
- **Cell**: Hyper's 96 pt window. **Held**: the key is down. **Hands-free**: the Locked status.
- **Recording**: from the Recording status to the end of held or hands-free, the last seconds included.

## 3. Requirements

### The look

- R-1. While a dictation records and Hyper is shown, HyperMe shall show one black pill in Hyper's place, and
  neither Hyper nor the web pill's recording look.
- R-2. Held, the pill shall be 120 by 32 pt: a flat red dot at the left and eleven white bars that follow the voice.
- R-3. Hands-free, it shall be 140 by 32 pt: ✕ at the left, eleven bars, ✓ at the right on its green wash.
- R-4. In the last seconds, the digits shall stand in the bars' place in white, with no change of width.
- R-5. When recording ends, for any reason, the black pill shall close and Hyper shall come back at once with
  today's look for what follows: working, done, error or rest (default; section 10, D-3).

### The place

- R-6. The pill shall be centred on the cell, at the height of today's glass pill, and slide only as far as needed to stay
  12 pt inside the usable area. The cell and Hyper's saved place shall not change.
- R-7. Where the panel, a Draft or a card stays open at Hyper's side, the pill shall keep 8 pt from it and slide away from
  it. It shall get narrower only if the room is smaller than its width; on a side edge or in a corner the room is 96 pt,
  and it then has seven bars held and five hands-free. The open window shall not move.
- R-8. When what was at Hyper's side goes away while recording, the pill shall keep its frame until it becomes
  hands-free or ends, so it never grows by itself.
- R-9. When the screens change while recording, the pill shall go with Hyper to its new place at once.

### The change

- R-10. The change shall take 180 ms. The first frame shall already show the black pill, as wide as Hyper's body, with flat
  bars. The pill opens while Hyper fades; its red dot fades in once the opening edge has passed it.
- R-11. A change cut short shall turn back from where it is, without a jump.
- R-12. Where Reduce motion is on, nothing shall grow or move: the pill fades in and out in 120 ms.

### Mouse, keyboard and VoiceOver

- R-13. While held, a press on the pill shall do nothing and shall not reach the app under it, as today on Hyper.
- R-14. Hands-free, ✕ shall cancel and ✓ shall finish and paste, each once, with their hover colours. The rest of the pill
  shall do nothing. The 0.4 s of quiet after a button stays, on the pill and on Hyper.
- R-15. Where the panel is open, a click on the pill away from its buttons shall do what a click on Hyper does today: close the panel
  (`sheet_panel::on_click`).
- R-16. The pill shall never take the keyboard, never be dragged, and never make HyperMe the active app.
- R-17. While hands-free, VoiceOver shall find "Cancel dictation" and "Done, paste" at the buttons' place on screen.

### Cost, and taking it back

- R-18. The recorder shall never wait on the pill. Nothing about the pill shall run between key-down and the
  Recording status (spec 391, R-52).
- R-19. Out of a dictation the pill shall have no animation and no timer, and let every click through.
- R-20. The black pill and the glass pill shall be chosen by one constant in one file. With the glass pill chosen, HyperMe
  shall look and act as before this spec, and create no pill window.

## 4. Every state and card that can meet the pill

Read in `app/src-tauri/src/pill.rs`, `status_panel.rs`, `sheet_panel.rs` and `runtime.rs` at `b7b5aca`. "Hyper
shown" in all rows but the last two.

**Already on screen when the key goes down:**

| What | What it does | With the black pill |
| --- | --- | --- |
| The panel | Stays; its keys are let go; its line says "Listening…" | R-7 |
| A Draft | Stays, the same | R-7 |
| Any other card: an answer, still streaming or not, a command, the morning card, an alert | Stays, the same. It opens 8 pt from the cell, so on a side edge the pill would lie on it | R-7, with the card's frame |
| Words from the last dictation ("Pasted · via …", "Raw text", "… · Retry", "Nothing heard") | Leave at the Recording status (`Change::Clear`) | Nothing: they are leaving, so they do not narrow the pill |
| Hyper's hover label | Leaves; none while dictating (391 R-7) | Nothing |
| The amber mark on Hyper | Hidden on the glass pill, back after | The same: it goes with Hyper |

**Wanting to show while recording:**

| What | What it does | With the black pill |
| --- | --- | --- |
| A new card: alert, morning, a connection that needs an OK, an edited text, a command's notice | Refused while busy (`card_may_show`); one that rose on its own leaves its mark | Never meets it |
| The panel, by click or shortcut | Does not open while busy | Never meets it |
| A finished Draft; the fallback and permission notices | Parked, or wait for the end (`notice_waits`) | Never meets it |
| An update of a card already up (an answer that streams) | Shows; the card may grow, away from Hyper | The pill keeps its frame: the card's near side does not move |
| The speech bubble of spec 1276 (not built) | An alert waits for the end (its R-22); one already up stays | R-7, with the bubble's frame; its slice 2 must pass it |

**After recording, when Hyper is back:**

| What | With the black pill |
| --- | --- |
| "Question", "Action", "Editing…", then an answer or a command's card; "Raw text", "Copied", "Nothing heard" | Beside Hyper, as today. They need the transcript, so they normally come after the pill has closed |
| A failure while recording, with its words ("Connection lost · Retry") | Beside Hyper at once. On a side edge it can meet the closing pill for part of the 180 ms: the words' window is above the pill's, so they are never covered |
| "Still working" (a key pressed while the last one works), "Not available in password fields" | No recording starts, so no black pill |
| Cancelled | No words; Hyper comes back |
| Hyper hidden ("Show while idle" off), Linux, Windows | The web pill draws the whole dictation, as today |

## 5. Prior art and reuse

- **Reused from Hyper:** the bars, digits, ✕ and ✓, the hit test, the level (at most 30 a second, nothing between), the
  countdown, `HandsFreeElement`, `afterButtonQuiet`, `Tokens.swift`. They move out of `HyperLayer` into one layer both looks
  use; they are not copied.
- **Reused from the web pill:** its sizes and colours (`Pill.svelte`, `voice.ts`, `--color-pill-*`, `--color-recording`,
  `--color-done-soft`), and the ripple, one bar for each level, with no timer.
- **Reused from the native panel:** a child window of Hyper's (`QuickPanelController`), and the window's name for the test rig.
- **Reused in Rust:** `Rect::overlaps`, `MARGIN`, `GAP`, `Place::cell` and `card_frame_for`. No existing function slides a shape over the cell
  away from another, so one is added.
- **Libraries:** none. It is a capsule and eleven bars in Core Animation, already in use.
- **The choice of how to draw it** (full table in the note, section 3): today's glass pill is the baseline.

| Way | Verdict |
| --- | --- |
| 1. The web pill moved over Hyper | Out: its panel also holds the cards and the words beside Hyper, and it was slower in the same run (80.1 against 66.6 ms, medians, `docs/results/2026-12-04-hyper-gate-3.md`) |
| 2. Hyper's window always 184 pt wide | **Fallback** |
| 3. Hyper's window widened at key-down | Only if 4 and 2 fail |
| **4. A small native window, child of Hyper's** | **Chosen, if slice 0 confirms it** |

## 6. Design

**The one place for the look.** A new file,
`crates/hyperme-platform/swift/HyperMeBubble/Sources/HyperMeBubble/PillLook.swift`, holds and nothing else repeats:

- which look is on: `dictating = .black` or `.glass` (R-20);
- the widths, the height, the bars (count, width, gap, height, and the counts when narrow), the dot, the buttons, the
  digits and the times;
- which colour token each part takes. The colours' values stay in `tokens.css`, where every colour of the app is.

The place needs the screens and what is open, which only Rust knows. It is one function,
`hyperme_core::geometry::dictation_pill(cell, area, beside, width)`. Rust does not repeat the widths: it reads them once,
at start, through `hm_bubble_pill_widths`. So a change of width, bars or colour is one line in `PillLook.swift`, and a change
of place is that one function.

**The window** (way 4). `DictationPill.swift`: a borderless panel that never becomes key or main, at Hyper's level, a child
ordered above Hyper's, named "Dictation pill". It is as big as the pill and no bigger, with macOS's own shadow. It is made
with Hyper, ordered out at rest, and ordered in at Recording. If slice 0 finds that slow, it stays on screen, empty and
letting clicks through.

**The mouse.** Hyper's window stays under the pill, 96 pt, and handles its presses as today. The pill's window takes the
mouse while it shows and passes presses to the same code in `BubbleController`, so there is one set of rules.

**The order of commands.** On the main thread, at Recording and at Locked, Rust works out the frame and sends
`hm_bubble_set_pill_frame`, then the activity, as today. The frame is sent again only when the screens change. Swift
decides no geometry (391 R-47).

**The change.** The window takes its final frame first and the capsule opens inside it. From held to hands-free the window
takes 140 pt, then the capsule opens. Hyper's fade is one opacity on its own layer. Closing is the reverse, and the window is
ordered out at the end unless a new dictation has started.

**With way 2** the same `PillLook`, layer and geometry function are used, and the pill is drawn in Hyper's own window. Every place that takes that
window's frame as the cell gets an offset: hover, click, drag, glide, drop, the panel and the rig's `bubble_window`. The
spec comes back to the architect first.

## 7. Slice 0: the timing spike

No product code merges from it. It runs on the maintainer's Mac only when the CI session calls, unattended, with nothing
else running. Until then it is only written.

**What is written** on the branch `spike/1364-black-pill`:

| File | Change |
| --- | --- |
| `.../Sources/HyperMeBubble/PillSpike.swift` (new, inside `#if HYPER_SPIKE`) | The black pill drawn two ways, picked by `HYPERME_PILL_WAY`: `today` (default), `child` (way 4), `wide` (way 2). Bottom centre only, no buttons |
| `.../Hyper.swift`, `HyperSpike` | The mark "hyper listening" goes to `HYPERME_PERF_LOG` after the turn that shows the black pill is flushed: for `child`, after the window is ordered in and drawn. The same point for all three ways |
| `scripts/gate-391.sh` | `--pill today\|child\|wide`, passed on as the variable and written in the report's title; the screen's refresh rate in the report |
| `scripts/pill-spike.sh` (new) | The nine runs below, one report |

**The steps:**

```
git switch spike/1364-black-pill
CARGO_INCREMENTAL=0 cargo build --release -p hyperme-app --features custom-protocol,gate391
sh scripts/pill-spike.sh --out docs/results/<date>-pill-spike.md
```

`pill-spike.sh` runs `gate-391.sh --only hyper --watch --pill <way>` nine times on that one build, in the order today,
child, wide, wide, child, today, child, today, wide. Each run is 20 taps, then memory and CPU at rest, alive and listening, about 6 minutes, so
about 55 minutes in all. A test copy with Hyper shows in the middle of the screen; it is stopped by its own pid and the test
copies' config is put back. It needs the Microphone permission the gate already has. It is stopped with Ctrl-C.

**Condition 5 below needs captures**, so it runs apart, on a hosted Mac, with the same build: `screencapture -v` over ten
dictations for each way, on light and dark. The frames are read by a person or an agent, by the rule.

**The rule, written before any run.** "Today" is the glass pill in the same session. "The spread" is the largest difference between the medians of
today's three runs.

1. Key-down to recording: median not above today's by more than the spread. For reference, the last gate read 53.5 ms
   median (`docs/results/2026-12-05-hyper-gate-96.md`) and real use 73 ms over 47 dictations
   (`docs/results/2026-12-21-perf-fluidity.md`, section 1); the target is 50 ms and the miss is accepted (391, D-10).
2. Key-down to the pill's first frame: median at most 87.0 ms (391, D-21), and at most one frame above today's. One frame
   is 8.3 ms, a 120 Hz screen's, whatever the rate of the screen used.
3. At rest: memory at most 2 MB above today's, CPU not above by more than the spread.
4. While listening: CPU not above today's by more than the spread.
5. No captured frame shows an empty window, two pills, or neither Hyper nor a pill.
6. Way 4 is built if it passes all. If it fails and way 2 passes, way 2. If both fail, way 3 is tried by the same rule. If none
   passes, the numbers go to the owner and nothing is built.
7. If only the order-in fails condition 2 for way 4, it is tried once more with the window kept on screen, three runs
   between two of today's.

A run in which another app used the processor heavily, or fewer than 18 of 20 taps were timed, is thrown away and repeated;
the report says so. The spread, not a wish, decides "no difference".

## 8. Taking it back

- **To change the look:** `PillLook.swift`. **To change the place:** `geometry::dictation_pill`.
- **To go back:** set `dictating` to `.glass` and ship. No pill window is made and Hyper lies down as today. The glass look,
  its code and its reference images stay in the repository, and its tests keep running, until the owner says he keeps the
  black pill. Only then slice 4 removes them.
- It is not a setting for the user. He asked for a try, not for a choice in Settings.

## 9. Lines of other specs this amends

Written into those specs in slice 3, when the look is turned on, each marked "Amended by spec 1364".

| Where | Today | Becomes |
| --- | --- | --- |
| 391 R-51 | Dictating is "the recording pill in its glass", bars beside a dot that pulses; hands-free fits 83 pt with seven bars and a dark ✓ | The black pill of this spec. Working, done and error stay |
| 391 D-11, D-12, D-14 | The bars and the pulsing dot, the glass, "the purple ball to red" | A line under each: while recording, spec 1364. The red stays |
| 391 D-18, D-19 | One pill; ✕ in the dot's place | Stay |
| 391 R-7 | ✕ and ✓ "on Hyper's pill (R-51)" | On the black pill. The rest stays |
| 391 R-46, R-47 | One 96 pt window; the list of commands | The cell stays 96 pt. Add the pill's window and its frame as a command |
| 391 R-48 | Hyper's own pill draws the recording | Add R-6 and R-7 here: its place, and its width beside an open window |
| 391 R-50, R-52, D-21 | First listening frame is Hyper's | The black pill's first frame. The limits stay |
| 391 AC-20 | Listening and hands-free are rendered at the cell | They are rendered at the pill's size |
| 1276 R-1 | Any move ends "and show the recording pill" | Stays. The pill is this one |
| 1276 AC-1 | Dictating leaves "only the pill's layers" | Only the pill's window, with Hyper faded and nothing running on it |
| 1276 R-26 | The speech bubble opens where the pill opens | Stays. Add: its frame counts for R-7 here |
| `docs/DESIGN.md`, "Only the pill may be transparent" | Names the web pill's panel | Names the black pill's native window too |

1276 R-3, R-22, R-23a and R-32 speak of dictations and do not change. Spec 1192 does not change: it moves the web pill.

## 10. Acceptance criteria

New names below are written in the slice that section 11 gives. `DictationPillTests` and `DictationPillRenderTests` are Swift
tests of the bubble's package. The live checks read the window named "Dictation pill" and join `rig/live-checks.txt`.

- AC-1 (R-1 to R-4): the black pill matches approved images, light and dark: held, hands-free, each button hovered, the last seconds held and hands-free, and both 96 pt widths. [check: DictationPillRenderTests::*]
- AC-2 (R-1, R-5): a held dictation on the runner shows one "Dictation pill" window of 120 by 32 pt over Hyper, with the red dot and white bars and no words pill; after it ends the window is gone and Hyper is back. [check: live::black_pill_held]
- AC-3 (R-3, R-14): hands-free the window is 140 pt wide; a real click on ✓ pastes once into the fixture; in a second dictation a real double click on ✕ pastes nothing and opens no panel; a click between the buttons does nothing. [check: live::black_pill_buttons]
- AC-4 (R-4): a dictation held to its limit counts down in the pill, whose window keeps its size, and the count goes with it. [check: live::bubble_countdown]
- AC-5 (R-6, R-7): from every edge, corner and the middle of two screens, for both widths, with nothing, the panel, a Draft or a card open: the frame is inside the usable area by 12 pt, never overlaps, keeps 8 pt, and is narrower only when the room is; the cell never changes. [check: geometry::tests::the_dictation_pill_fits_everywhere, geometry::tests::the_dictation_pill_keeps_off_what_is_open]
- AC-6 (R-7, R-15): with Hyper on a side edge and the panel open, a real dictation goes into the ask box, the two windows do not overlap and the panel's frame is the same before and after; a click on the pill closes the panel. [check: live::black_pill_beside_panel]
- AC-7 (R-7, R-8): with an answer card up on a side edge, a second dictation shows the pill clear of the card; the card closed in the middle leaves the pill's frame as it was; an old "Retry" does not narrow it. [check: native_bubble::tests::the_pill_keeps_off_a_kept_card, native_bubble::tests::the_pill_keeps_its_frame_when_a_card_goes, live::black_pill_beside_card]
- AC-8 (R-9): a screens change while recording sends the new place and then the pill's new frame, once. [check: native_bubble::tests::the_pill_follows_a_screens_change]
- AC-9 (R-10, R-11): the first frame has the black pill at the body's width with flat bars and no red dot; letting go, cancelling and starting again at 40 and 90 ms each turn back from the shown width and end with exactly one of Hyper or the pill. [check: DictationPillTests::testFirstFrame, DictationPillTests::testCutShort, DictationPillRenderTests::*]
- AC-10 (R-12): with Reduce motion only opacity is animated. [check: DictationPillTests::testReduceMotion]
- AC-11 (R-13, R-16): with the fixture in front, a real click on the held pill changes nothing in the fixture or in HyperMe; the fixture keeps the keyboard and its selection all through held and hands-free. [check: live::black_pill_keeps_focus]
- AC-12 (R-17): the two buttons are found with their labels at the frames drawn, only while hands-free. [check: DictationPillTests::testVoiceOver]
- AC-13 (R-18): the order Recording, frame, activity holds, and nothing is sent between key-down and Recording. [check: native_bubble::tests::the_pill_frame_goes_before_the_activity, native_bubble::tests::nothing_reaches_the_bubble_before_recording]
- AC-14 (R-18, R-19): the limits of section 7 hold for the build that turns it on, against the build before. [needs his Mac: M] [record: docs/results/<date>-black-pill-gate.md]
- AC-15 (R-19): after every way a dictation ends, the pill has no animation, takes no mouse and is out. [check: DictationPillTests::testLeavesNothing]
- AC-16 (R-20): with `.glass` no pill window is made and today's listening and hands-free images match unchanged; no width is written in Rust. [check: DictationPillTests::testGlassMakesNoWindow, HyperRenderTests::*, BubbleRenderTests::*]
- AC-17 (section 4): with Hyper hidden the web pill draws held, hands-free and the last seconds as before, and every status with words still shows beside Hyper. [check: e2e::a_dictation_at_its_limit_counts_down, e2e::a_hands_free_dictation_counts_down, pill::tests::*]
- AC-18 (taste): the owner uses it, and says whether the look and the place stay. [needs a person: P3]

**The hands-on step** (AC-18's machine half): dictate held and hands-free with Hyper at the bottom, at a side edge and in a corner.
`[run: live::black_pill_buttons]`

**The rig needs, in slice 2:** `dictation_window` in `scripts/rig-live-lib.sh`, by name. `panel_window` takes the app's only window that is not
square, so it must leave the new window out by name, or `live::native_look` turns red. `live::bubble_countdown` reads Hyper's
window today and moves to the pill's in slice 3.

## 11. Slices

Each is one small pull request. Slices 1 to 3 touch the live dictation path, so each gets two independent reviews.

| Slice | What | Criteria | Waits for |
| --- | --- | --- | --- |
| 0 | The spike and its report. No product code | section 7 | the CI session's call |
| 1 | The bars, digits, buttons and hit test leave `HyperLayer` for one shared layer. Nothing changes on screen: every reference image stays the same | AC-16's images | approval of this spec |
| 2 | `PillLook.swift`, still on `.glass`; `DictationPill.swift`; the geometry function; the frame command; the rig's window by name | AC-1, AC-5, AC-7 to AC-10, AC-12, AC-13, AC-15, AC-16 | 0, 1 |
| 3 | `.black` turned on; the live checks; section 9's lines; the design pass on the machine's images; then the owner | AC-2 to AC-4, AC-6, AC-7's live half, AC-11, AC-14, AC-17, AC-18 | 2 |
| 4 | Only once he keeps it: the glass pill, its images and the constant go | AC-1 to AC-15 again | his answer after use |

Slice 1 is worth keeping even if the try is taken back.

## 12. Not in this spec

- The place at the centre of the screen: the owner ruled it out.
- The web pill, and the dictation look on Linux, on Windows and with Hyper hidden.
- Hyper's looks for working, done and error.
- A faster key-down: that has its own work.

## 13. Pre-mortem

| It failed because | What stops it |
| --- | --- |
| Dictation felt slower to start | Slice 0's rule before any product code; AC-14 before it ships |
| Hyper and the pill showed together, or neither | Condition 5; AC-9 |
| The pill lay on a card at the edge | Section 4; AC-5, AC-7 |
| The window fell behind Hyper after a change of Space or in full screen | It is Hyper's child with the same settings; looked at in slice 0's captures. Full screen has no check yet, so slice 3 adds one with `live::full_screen_is_seen` if spec 1276 has built it, and otherwise says so |
| The shadow lagged while the pill opened | Looked at in slice 0's captures; if it does, the shadow comes on at the end |
| ✕ was pressed on the part outside the cell and nothing happened | AC-3 clicks at the buttons' real frames, which are partly outside the cell |
| He did not like it and going back took a week | R-20; AC-16 keeps the glass look tested |
| Hard to see on a dark desktop | Known: only a faint line round it, as the old one had. He has seen it in the pictures; AC-18 |

## 14. Decisions

| # | Decision | Who |
| --- | --- | --- |
| D-1 | The black pill, as a try, instead of today's look a little wider in hands-free | Owner, 24 December 2026, relayed by the coordinator |
| D-2 | In Hyper's own place, near a screen edge too, never at the centre of the screen; 120 and 140 pt. He is not sure of the place | Owner, the same |
| D-3 | After letting go, Hyper comes back at once, as today. The other choice: the black pill stays, with a violet light, until the text lands | Default and veto; he did not speak about it |
| D-4 | Beside an open window on a side edge the pill is 96 pt with fewer bars, instead of covering it | Default and veto |
| D-5 | A click on the held pill does nothing, as today; letting it through to the app under it was dropped | Design review, 24 December 2026 |
| D-6 | Way 4, with way 2 as the fallback | Proposed; slice 0 decides by the rule in section 7 |
| D-7 | One constant to go back, and no setting for the user | Proposed |
