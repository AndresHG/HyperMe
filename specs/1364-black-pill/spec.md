# Hyper as the old black pill while dictating (issue 1364)

**Status:** its three details were answered by the owner on 24 December 2026 (section 14, D-2 to D-4). The merge no longer waits
for him, only for the gates and the Mac turn after 0.3.5. It goes in 0.4. Slice 0 comes first and only measures.

Size L: a new native window on the live dictation path. The look is drawn in
[the prototype](../../docs/ux/hyper-black-pill.html) and its [pictures](../../docs/ux/hyper-black-pill/); the
ways to draw it are in [the research note](../../docs/research/2026-12-24-black-dictation-pill.md).

## 1. Problem

While dictating, Hyper lies down and becomes a white and violet pill about 83 pt wide. The owner prefers "the
old one, the black one with red on the left and then white bars" (6 December 2026), and hands-free "a bit
wider, just slightly".

He chose on 24 December 2026 (relayed by the coordinator): try the black pill, in Hyper's own place, near a
screen edge too, never at the centre of the screen, with the old widths of 120 and 140 pt. He is not sure of
the place and calls it a try. So this is a simple first version, easy to change and easy to take back.

**The costly failure:** dictation starts later, or a press on ✕ or ✓ is lost or lands in the app under it.

## 2. Words used here

- **Black pill**: what this spec adds. **Glass pill**: today's white and violet one, drawn by Hyper.
- **Web pill**: the pill's own web panel. It shows states with words and cards beside Hyper, and the whole
  dictation when Hyper is hidden. It does not change.
- **Cell**: Hyper's 96 pt window. **Held**: the key is down. **Hands-free**: the Locked status.
- **Recording**: from the Recording status to the end of held or hands-free, the last seconds included.
- **Something open**: the panel, a Draft or any other card is on screen. Words that are leaving do not count.

## 3. Requirements

**The look**

- R-1. While a dictation records and Hyper is shown, HyperMe shall show the black pill in Hyper's place, and
  neither Hyper nor the web pill's recording look.
- R-2. Held, the pill shall be 120 by 32 pt: a flat red dot at the left and eleven white bars that follow the voice.
- R-3. Hands-free, it shall be 140 by 32 pt: ✕ at the left, eleven bars, ✓ at the right on its green wash.
- R-4. In the last seconds, white digits shall stand in the bars' place, with no change of width.
- R-5. When recording ends, for any reason, Hyper shall come back at once with today's look for what follows.

**The place**

- R-6. The pill shall be centred on the cell and slide sideways only as far as needed to stay 12 pt inside the
  usable area. The cell and Hyper's saved place shall not change.
- R-7. Where something is open, the pill shall be 96 pt wide, as the cell, with seven bars held and five
  hands-free. It then never leaves the cell, so it cannot touch what is open, which does not move.
- R-8. The width shall be decided when recording starts and when it becomes hands-free, and at no other time. The place
  shall be decided then too, and again if the screens change, so the whole pill stays on screen.

**The change**

- R-9. The pill shall fade in while Hyper fades out, and the reverse at the end, in 120 ms, for everybody.
  Nothing grows or moves. A change cut short shall go on from the opacity shown. Held to hands-free changes at once.
  *Amended by #1435:* so it is with Reduce motion. Without it Hyper becomes the pill as «El visor», in 180 ms: his
  visor grows into the capsule and his eyes become two bars; the last 20 pt of hands-free open in the same time.

**Mouse, keyboard and VoiceOver**

- R-10. While held, a press on the pill shall do nothing and not reach the app under it, except as R-12 says.
- R-11. Hands-free, ✕ shall cancel and ✓ shall finish and paste, each once, with their hover colours. The rest
  of the pill shall do nothing, except as R-12 says.
- R-12. Where the panel is open, a click on the pill away from its buttons shall close the panel, as a click on Hyper
  does today (`sheet_panel::on_click`). The dictation goes on. Words meant for the panel's box are then only
  copied, as today (`sheet_panel::words_go`).
- R-13. After hands-free ends, for any reason, the pill's window shall stay where it was, empty to the eye, and
  take and drop every press until 0.4 s after the end or after the last press, whichever is later.
- R-14. The pill shall never take the keyboard, never be dragged and never make HyperMe the active app.
- R-15. While hands-free, VoiceOver shall find "Cancel dictation" and "Done, paste" where the buttons are.
- R-16. No hover label shall come up because the pill went away: Hyper reports the pointer's entry again
  only once the pointer moves.

**Cost, and taking it back**

- R-17. Nothing about the pill shall run between key-down and the Recording status (spec 391, R-52).
- R-18. Except for the 0.4 s of R-13, the pill shall be out when nothing records: no window on screen, no
  animation, no timer.
- R-19. One constant shall choose the black pill or the glass pill. With the glass pill HyperMe shall look and act as
  before this spec, and make no pill window.

## 4. Every state that can meet the pill

Read at `b7b5aca` in `dictation.rs` (`Status`), `pill.rs`, `status_panel.rs`, `sheet_panel.rs`, `runtime.rs`
and `Bubble.swift`. Hyper is shown, except in the last row.

| When | What | With the black pill |
| --- | --- | --- |
| Open at key-down | The panel, a Draft (beside Hyper, or where the panel was, #1316), an answer that streams or not, a command's card, the morning card, an alert | Stays. R-7: 96 pt |
| | Words from the last dictation; Hyper's hover label | Leaving: they do not count |
| | The amber mark | Goes with Hyper and comes back with it |
| | The panel closing: its picture fades for 140 ms (#1309) | It no longer counts, so the pill may lie over its last 140 ms |
| While recording | A new card, an alert, the panel by click or shortcut, a finished Draft, a notice | Refused, parked or waiting while busy, as today |
| | A card already up that grows, or goes away | R-8: the pill does not change until hands-free |
| | The screens change | Hyper is put in its place, as today, and Rust sends the rectangle again for that place, with the same width (R-8) |
| **Started during a drag** | Swift holds every command but the activity until the drop | The pill's frame comes inside the activity, so it shows at once, on the Hyper being dragged. If it is let go while still dictating, Hyper goes back to its place, as today, and the pill with it |
| **Started during a glide** | Hyper is still on its way | The same: the pill sits at its offset from Hyper's frame and travels with it |
| Recording, Locked, Ending | | The black pill: held, hands-free, digits |
| After it | Transcribing, Cleaning, Pasting, Done, "Pasted · via …", Raw text, Cancelled, Nothing heard, Failed with and without Retry | Hyper is back, words beside it, as today |
| | Editing, Replaced, Edited, SelectTextFirst, NotAnEdit, SelectionTooLong, Question, Answered, Action, Acted, Copied | The same |
| No recording starts | StillWorking, SecureInput | No black pill |
| Hyper hidden, Linux, Windows | | The web pill draws the whole dictation, as today |

**What the pill covers.** Of Hyper's animations it covers one look: lying down as the glass pill, with its red dot, voice
bars, digits, ✕ and ✓, and the 0.35 s of lying down and getting up. That look is not removed or changed (R-19); with
`.black` it does not show. Every other one plays as today: breathing, blinking and the small moves at rest, the wave, working,
done, error, turning to the panel and the waiting mark. Those that would play under the pill are off while it covers Hyper (section 6).

## 5. Prior art and reuse

- **Shared with Hyper's code, not copied:** the ✕ and ✓ glyphs, the digits' outline, `HandsFreeElement`,
  `afterButtonQuiet` and the press rule (down and up on the same button). `HyperLayer` is not refactored; what
  only the glass pill uses goes when the glass pill goes.
- **Taken from the web pill:** its sizes and colours (`Pill.svelte`, `voice.ts`, `--color-pill-*`, `--color-recording`,
  `--color-done-soft`) and its ripple, one bar for each level, with no timer.
- **Same shape as the native panel:** a child window of Hyper's (`QuickPanelController`), found by name in the rig.
- **Libraries:** none. It is a capsule and eleven bars in Core Animation, already in use.

| Way to draw it | Verdict |
| --- | --- |
| Baseline: today's glass pill | Stays in the code |
| 1. The web pill moved over Hyper | Out: its panel also holds the cards and the words beside Hyper |
| 2. Hyper's window always 184 pt wide | Fallback: every place that takes that window as the cell needs an offset. Back to the architect first |
| 3. Hyper's window widened at key-down | Out of slice 0: it resizes a window on the live path at every dictation |
| **4. A small native window, child of Hyper's** | **Chosen, if slice 0 confirms it** |

## 6. Design

**Two named places.** Size and place: `hyperme_core::geometry::dictation_pill(cell, area, hands_free, open)`,
beside its widths 120, 140 and 96. Look: `PillLook.swift`, next to `Bubble.swift`: the constant of R-19, the
bars, dot, buttons, digits and the fade. Swift takes the number of bars from the width it gets. Colour values stay in `tokens.css`.

**The order.** At Recording and at Locked the status loop, not the main thread, works out the pill from Hyper's place
and what is open. It sends the rectangle **relative to the cell, in the same command as the activity**, as today
after the Recording mark. Swift keeps that offset and always puts the pill at **`panel.frame.origin` plus the offset**, in a
drag too: the window server holds a child at its offset from the parent's frame as AppKit has it. Placed from the press
plus the pointer's move, the quick panel was 6.6 pt off; placed from the frame it was exact
(`docs/results/2026-12-18-quick-panel-slice-0.md`, the third answer). Swift applies the offset again after a drop, a place and
the end of a glide. When the screens change while recording, Rust sends the place and then the same activity with the
new rectangle; an activity sent again keeps the level and the countdown.

**The window.** `DictationPill.swift`: a borderless panel that never becomes key or main, at Hyper's level, with Hyper's
Spaces settings, a child ordered above it, named "Dictation pill", as big as the pill, with macOS's shadow. It is made with
Hyper, ordered in at Recording and out by R-18.

**The mouse.** By default a clear pixel of a clear window lets a click through. So the window sets
`ignoresMouseEvents = false` itself, which makes it take the mouse over its whole frame, drawn or not. For R-13
its contents and shadow go and the window stays, with one 0.4 s timer that each press starts again; a new
recording takes the window over and stops the timer. The fade, in and out, is on the window's contents, never on its
`alphaValue`, which stays 1, so the window takes presses all through the fade. AC-5 must confirm this on a real Mac. If it
fails, the empty window is filled at 1% black instead. For those 0.4 s a press on that strip of Hyper is dropped too.
A press away from the buttons goes out as Hyper's `.click`; Rust decides, as today.

**Hyper under the pill: the state `covered`.** Hyper stands, with its loops, gestures, effects, bars, buttons, hit test and
accessibility off. The level and the countdown go only to the pill. The panel's side, the waiting mark and the ring are
recorded and not animated; Hyper shows them, still, when it comes back. The fade is on `BubbleView.drawing`, never on
`HyperLayer`. While covered, and until the pointer moves after it, `BubbleView` reports no entry, so Rust's 400 ms label timer never starts (R-16).

## 7. Slice 0: the timing spike

No product code merges from it. It runs once, unattended, on the maintainer's Mac, when the CI session calls, with
nothing else running. It is based on #1316, for its `DrawnMark`, on the branch `spike/1364-black-pill`.

**Written for it:** `PillSpike.swift` (inside `#if HYPER_SPIKE`; `HYPERME_PILL_WAY` = `today`, `child` or `wide`; bottom centre,
held only); `--pill <way>` and `--only taps` in `scripts/gate-391.sh`; `scripts/pill-spike.sh`, which runs it all and writes one
report. `PillSpike` also takes over the "listening" phase and its made-up level: today that phase keeps the activity idle, so
it would measure the glass pill for every way. Each run logs the app's windows, by name and size, at the first tap and in that
phase; a run with the wrong window up does not count. The dictation sounds are off in every run.

**The marks**, the same for all three ways: `recording`; `pill told` and `pill in`, before and after the order-in; and
`drawn pill`, a `DrawnMark`. That is the same kind of mark as the web pill's behind the 87.0 ms limit (391, D-21).

**The runs, about 55 minutes:**

| Part | Runs | Reads |
| --- | --- | --- |
| Timing, about 20 min | 4 blocks of the three ways, 40 taps each, the order turned in each block | Taps pooled per way. Each run's first tap is reported apart, and each block's difference is printed |
| Cost, about 36 min | 2 of today's six-minute gate runs per way | "Footprint, app" and "CPU, app": the pill lives in the app's own process |

**The rule, written before any run.** "Difference" is a way minus today's pill. Its interval is 95%, by resampling taps within
each run. The limits are proposed here; the approval of this spec fixes them.

| Read | Passes only if |
| --- | --- |
| `drawn pill` from key-down, median | Upper end of the difference under 8.3 ms (one frame at 120 Hz), and the way's own median at most 87.0 ms |
| The same, 90th percentile | Upper end of the difference under 16.7 ms |
| Memory at rest | At most 2 MB above today's pill, in both runs |
| CPU | At most 0.10% at rest and 1.0% listening, in both runs (the last gate's app alone: 0.040 to 0.062% and 0.683%, `docs/results/2026-12-05-hyper-gate-96.md`) |

1. "Cannot tell" is an interval wider than its limit, or blocks whose differences lie further apart than that limit. The four
   timing blocks then run once more and are pooled. If it still cannot tell, that way has not passed. Opposite signs are
   printed, but alone they are not "cannot tell": two equal ways give them by chance.
2. Each run records the one-minute load average before and after. Over a quarter of the logical cores, fewer than 38 of 40 taps
   timed, or the wrong window: the run is repeated once, and the report says so. A repeat still over the load limit is "cannot tell".
3. If today's pill breaks an absolute limit (87.0 ms, or the CPU) in the same session, that limit rejects nothing: the session is
   repeated, or the numbers go to the owner.
4. `recording` is only a guard: it is written before the bubble is told, so it cannot see the pill's cost. If the upper end of its
   median difference is over 8.3 ms, something else is wrong, and the run stops for a look.
5. **One retry, before any choice:** if `child` misses only the drawn time and `pill told` to `pill in` is over 8.3 ms median, it
   runs four more blocks against today's pill with its window kept on screen, empty and letting clicks through.
6. **The choice:** `child` if it passes; else `wide` if it passes; else nothing is built and the numbers go to the owner. `child`
   by the retry, like `wide`, goes back to the architect first: R-18, AC-2 and AC-4 would change.

**What stays unmeasured:** when the light leaves the screen (the mark is two refreshes after the hand-over); the 120 ms of fade that
follow; the window server's own memory and CPU; whether the two windows change in the same frame. The last is looked at on
slice 2's captures.

## 8. Taking it back

He asked for a try, so it is a constant and not a setting. To change the size or place: `geometry::dictation_pill`. To change the
look: `PillLook.swift`. **To go back, exactly this changes:**

1. The constant in `PillLook.swift`, to `.glass`.
2. The lines of section 9, back to what they said.
3. The hands-on step of AC-15.

Nothing in Rust changes: Swift ignores the rectangle. No reference image changes: both sets stay and both are tested, because
the look is passed to `BubbleController`, with the constant as its default. No live check changes: the app logs its look at
start ("dictation look: black"), and each check reads that line and asserts that look. Only when the owner
keeps the black pill does slice 3 remove the glass one.

## 9. Lines of other specs this amends

Written in slice 2, each marked "Amended by spec 1364".

| Where | Becomes |
| --- | --- |
| 391 R-51, D-11, D-12, D-14 | While recording, the black pill. Working, done, error and the red stay |
| 391 R-7 | ✕ and ✓ are on the black pill |
| 391 R-46, R-47 | The cell stays 96 pt; add the pill's window, and its rectangle in the activity command |
| 391 R-48 | Add R-6 and R-7 here |
| 391 R-50, R-52, D-21, AC-20 | The first listening frame is the black pill's, drawn at its own size. The limits stay |
| 1276 AC-1 | "Only the pill's layers" becomes only the pill's window, with Hyper `covered` |
| 1276 R-26 | Add: an open speech bubble counts as something open |
| `docs/DESIGN.md`, "Only the pill may be transparent" | Names the black pill's window too |

## 10. Acceptance criteria

`DictationPillTests` and `DictationPillRenderTests` are new Swift tests. The live checks join `rig/live-checks.txt`.

- AC-1 (R-2 to R-4, R-7): the pill matches approved images, light and dark: held, hands-free, each button hovered, digits, at full width and at 96 pt. [check: DictationPillRenderTests::*]
- AC-2 (R-1, R-5): a held dictation shows one "Dictation pill" window of 120 by 32 pt over Hyper and no words pill; after it the window is gone and Hyper is back. [check: live::black_pill_held]
- AC-3 (R-3, R-11): hands-free it is 140 pt; one click on ✓ pastes once, one on ✕ pastes nothing, each at a point outside the cell; a click between them does nothing. [check: live::black_pill_buttons]
- AC-4 (R-4): a dictation held to its limit counts down in the pill, which keeps its size; the window being gone counts as the count's end. [check: live::bubble_countdown]
- AC-5 (R-13, R-18): on ✕ and then on ✓, at a point outside the cell, a second click about 250 ms after the first: the fixture records no mouse-down and its selection does not change; the same with Reduce motion on. A click 1 s after the end does reach it. [check: live::black_pill_second_click]
- AC-6 (R-13): the window takes presses for 0.4 s after hands-free ends by a button, the time limit or a failure; a press starts the 0.4 s again; a press that goes down on ✓ before the time limit and up after it is dropped too; all through the fade the window's alpha is 1; a held dictation leaves none; a new recording takes the window over. [check: DictationPillTests::testStaysToDropPresses]
- AC-7 (R-6 to R-8): from every edge, corner and the middle of two screens the pill is 12 pt inside the area at 120 and 140 pt; with something open it is 96 pt and inside the cell; a card that goes while recording changes nothing until hands-free; leaving words do not count. A screens change that moves Hyper from one side edge to the other sends the place and then the new rectangle, with the same width and inside the area, and the digits stay. If the recording ends between the screens change and that send, nothing is sent. [check: geometry::tests::the_dictation_pill_fits_everywhere, native_bubble::tests::the_pill_is_decided_at_its_moments, native_bubble::tests::a_screens_change_sends_the_pill_again, DictationPillTests::testAnActivitySentAgainKeepsTheCountdown]
- AC-8 (R-7, R-10, R-12): with Hyper on a side edge and the panel open, a dictation lands in the ask box, the windows do not overlap and the panel does not move. In a second one a click on the pill closes the panel, the dictation goes on, and its words are on the clipboard and in no field. [check: live::black_pill_beside_panel]
- AC-9 (section 4): a recording that starts during a drag, and one during a glide, put the pill at its offset from `panel.frame`, with nothing held back, and again after the drop and the glide's end; on a real drag the pill's window keeps that offset from Hyper's within 1 pt. [check: DictationPillTests::testStartsDuringADrag, DictationPillTests::testStartsDuringAGlide, live::black_pill_dragged]
- AC-10 (R-9, section 6): with Reduce motion only opacity is animated (#1435); letting go, cancelling and starting again at 40 and 90 ms each end with exactly one of Hyper or the pill. Once the pill is in, Hyper has no animation and no accessibility child, and gets no level and no countdown; a panel's side, a waiting mark and a ring sent then start no animation and show when it is back. [check: DictationPillTests::testCutShort, DictationPillTests::testHyperIsCovered]
- AC-11 (R-10, R-14): a real click on the held pill, in its outer part outside the cell, changes nothing in the fixture or in HyperMe; the fixture keeps the keyboard and its selection through held and hands-free. [check: live::black_pill_keeps_focus]
- AC-12 (R-15, R-16): the two buttons are found with their labels at the frames drawn, only while hands-free; with the pointer still where the pill was, no entry is reported and no label shows until it moves. [check: DictationPillTests::testVoiceOver, DictationPillTests::testNoEntryUntilThePointerMoves]
- AC-13 (R-17): nothing is sent to the bubble before Recording, and the rectangle goes in the activity command. [check: native_bubble::tests::nothing_reaches_the_bubble_before_recording] The limits of section 7 hold for the build that turns it on. [needs his Mac: M] [record: docs/results/<date>-black-pill-gate.md]
- AC-14 (R-19): with `.glass` no pill window is made and today's images match unchanged. With Hyper hidden the web pill draws the whole dictation. [check: DictationPillTests::testGlassMakesNoWindow, HyperRenderTests::*, BubbleRenderTests::*, e2e::a_dictation_at_its_limit_counts_down, e2e::a_hands_free_dictation_counts_down]
- AC-15 (R-1, taste): the pill shows over a full-screen fixture and after a change of Space, above Hyper. [check: live::black_pill_full_screen] The owner uses it and says whether the look and the place stay. [needs a person: P3]

**The hands-on step** (AC-15): dictate, held and hands-free, with Hyper at the bottom, at a side edge and in a corner. `[run: live::black_pill_buttons]`

**New in the rig:** `dictation_window` by name; `panel_window` leaves that name out, or `live::native_look` turns red; the fixture logs
mouse-downs and can go full screen; a gesture that clicks twice at a given gap; one that holds the key during a drag.

## 11. Slices

| Slice | What | Criteria |
| --- | --- | --- |
| 0 | The spike and its report | Section 7 |
| 1 | The pill, whole, with the constant on `.glass`; Hyper's `covered` state; the rectangle in the activity | AC-1, AC-6, AC-7, AC-9's tests, AC-10, AC-12, AC-13's test, AC-14 |
| 2 | `.black` on; the live checks; section 9; the design pass on the machine's captures; then the owner | The rest |
| 3 | Only once he keeps it: the glass pill, its images, its half of `HyperLayer` and the constant go | AC-1 to AC-13 again |

Slices 1 and 2 touch the live dictation path: two independent reviews each. **Slice 1 waits** for these open pull requests:

| Pull request | Where it meets this |
| --- | --- |
| #1316 | `perfMark` and `DrawnMark` in `Hyper.swift`; where a Draft opens |
| #1302 | `BubbleView.draw`: it splits "on screen" from "moving", and `covered` must fit in |
| #1232 | `native_bubble::place` and the drag in `Bubble.swift` |
| #1309 | The panel's 140 ms fade-out, and who shows in its place |
| #1307, #1308 | `runtime.rs` and `quick_panel.rs`, and the rig's scripts |

## 12. Not in this spec

- **Its own piece, after this one (#1435):** animations made for the pill: Hyper becoming it, opening, closing, listening and going
  back. The owner chooses from recordings before one is built.
- Widths between 96 and 140.
- The centre of the screen, which he ruled out; the web pill, Linux, Windows; Hyper's working, done and error looks.

## 13. Pre-mortem

| It failed because | What stops it |
| --- | --- |
| Dictation felt slower to start | Section 7's rule before any product code; AC-13 before it ships |
| A double click on ✓ clicked in his document | R-13; AC-5 on a real Mac |
| The pill showed in the wrong place, or late, after a drag | Section 4's two rows; AC-9 |
| Hyper and the pill showed together, or neither | AC-10; slice 2's captures |
| Going back took a week | Section 8; AC-14 keeps the glass pill tested |

## 14. Decisions

| # | Decision | Who |
| --- | --- | --- |
| D-1 | The black pill as a try, in Hyper's own place, 120 and 140 pt, never at the centre of the screen | Owner, 24 December 2026, relayed by the coordinator |
| D-2 | The change is a quick fade. Animations made for the pill are a piece of their own, after this one (#1435) | Owner, 24 December 2026 (below) |
| D-3 | With a window open beside Hyper, the pill is as wide as Hyper and has fewer bars | Owner, the same answer |
| D-4 | On letting go, Hyper comes back at once. It does not wait for the text | Owner, the same answer |
| D-5 | "Something open" is not asked which side it is on, so a card above Hyper narrows the pill too | Coordinator's one place rule |
| D-6 | Way 4, with way 2 as the fallback | Section 7's rule decides |
| D-7 | Hyper's animations of today stay as they are (section 4, "What the pill covers") | Owner, the same answer |

His words, relayed by the coordinator: "si a todo, entiendo que con eso podemos mantener las animaciones actuales. si a todo, pero
quizá avisa al hilo de las animaciones para que prepare una nuevas con el nuevo diseño y que quede bien".

**The gates**, all on 24 December 2026:

| Pass | On | Answer |
| --- | --- | --- |
| Design review of the note and prototype | `f91383b` | FIX FIRST; answered in `93c0068` |
| Architect, first pass | `8f541c2` | CHANGE FIRST; answered in `9a094e8` |
| Critic, first pass | `8f541c2` | FIX FIRST; answered in `9a094e8` |
| Critic, second pass | `9a094e8` | MERGE |
| Architect, second pass | `9a094e8` | CHANGE FIRST, on how the pill is placed in a drag; answered in `bda377d` |
| Architect, on the answer | `bda377d` | FITS; its one note is in AC-7 |
