# Hyper's moves and its speech bubble (issue 1276)

**Status:** draft. Not approved; no production code before the owner approves it.

Size L: it adds a native window, changes the interface between Rust and Swift, and moves next to the
live dictation path. The moves are drawn in [round seven](../../docs/ux/hyper-round-7.html); the
inventory, the field and his picks are in [the research
note](../../docs/research/2026-12-23-hyper-animations.md).

## 1. Problem

Hyper is alive but says little. New mail and a new to-do look the same; a meeting about to start does
nothing on Hyper; an answer that takes ten seconds shows nothing on it. An alert opens a 360 pt card
that ignores Hyper, cuts long words at one line, and goes after a minute with no sign that it will.

The owner asked on 23 December 2026 for an entertaining experience that sets HyperMe apart, on two
conditions: it fits the native Hyper, the native quick panel and the rest of HyperMe, and it stays light,
checked as each move is added.

**The costly failure:** a character that distracts, uses battery while idle, or makes dictation start
later.

## 2. Words used here

- **Move**: one finite animation of Hyper (a bell, a somersault). It ends and leaves nothing running.
- **Loop**: a move that lasts as long as a state (typing, searching, asleep, headphones).
- **Prop**: what a move adds to Hyper (letter, bell, laptop).
- **Speech bubble**: the small window beside Hyper with an alert's words.
- **Time line**: the thin line that shows how long a card or bubble stays.

## 3. What happens, and when

| When | Hyper | Rank | Lasts |
| --- | --- | --- | --- |
| A dictation records or is being cleaned | as today; ends any move | 1 | as today |
| A meeting is about to start (today's nudge) | checks its watch, with the speech bubble | 2 | 3.4 s |
| A task is due soon (today's nudge) | rings a bell, with the speech bubble | 2 | 3.2 s |
| An action waits for the user's OK | holds up a sign | 3 | 3.4 s |
| Something fails | drops its dot and puts it back | 3 | 3.6 s |
| Work over 3 s | types on its laptop | 4 | while it works |
| The answer is searching the web | looks with a magnifying glass | 4 | while it searches |
| Mail that needs an answer arrives | catches the letter, which becomes an envelope mark | 5 | 3.3 s |
| A to-do is added | writes it on a note, which becomes the tick mark | 5 | 3.2 s |
| It learns a word | writes it in its book | 5 | 3.6 s |
| The morning card opens | has a coffee | 5 | 4 s |
| The user ticks a to-do | high five | 5 | 1.7 s |
| The last to-do of the day is ticked | party, once a day | 5 | 3 s |
| The panel opens or closes | pulls it out, pushes it away | 5 | 0.6 s |
| Nothing for 10 minutes | falls asleep; wakes stretching | 6 | until something happens |
| At rest, a few times a day | somersault, or plays with its dot | 6 | 1.9 s, 3.6 s |
| The user drags it | swings, and lands with a squash | the drag | while dragged, then 0.8 s |
| A meeting is transcribed (0.4) | headphones on, a steady red light | 4 | the meeting |

Unchanged: the hop after each dictation, the wave on hover, the breath and the blink, the small
movements every 20 to 60 s, the amber mark and what clears it.

## 4. Requirements

### Rules for every move

- R-1. When a dictation starts, Hyper shall end any move or loop at once, props included, and show
  the recording pill; the recorder shall never wait on a move.
- R-2. While a move plays, a request of the same or a lower rank shall be dropped, never queued; one of a
  higher rank shall end the move and play. The mark of a dropped arrival still shows.
- R-3. While a dictation records or is cleaned, no move shall play, nor be kept for later.
- R-4. While Hyper is hidden, no move, loop or timer of a move shall run.
- R-5. Where Reduce motion is on, a move shall be one still pose with its prop that appears and leaves by
  opacity; at-rest moves, the swing and the stretch shall not play, and asleep is closed eyes only.
- R-6. When a move ends or is ended, its props, layers, animations and timers shall be removed.
- R-7. Every move shall be drawn inside Hyper's 96 pt window.
- R-8. While the panel is open, only alerts' marks, the high five, the party (without the somersault), the
  dropped dot and rank 4 loops shall play, and Hyper shall go back to presenting the panel after them.
- R-9. When several things of one kind arrive in one sync, Hyper shall play one move for them all.

### What each one waits for

- R-10. When a sync brings mail that needs an answer, the mark shall be an envelope, a new kind between
  meeting and task in urgency. HyperMe reads mail on a schedule, so the letter comes with the sync and not
  the moment the mail is sent.
- R-11. When work the user asked for (a draft, an answer, a summary, a command) has run for 3 s, Hyper shall type
  until it ends, fails or shows its first words. Cleaning a dictation keeps today's look however long.
- R-12. While an answer runs a tool of the user's search connector, Hyper shall look with the magnifying
  glass, at once and without the 3 s. A user with no search connector never sees it.
- R-13. When the user ticks a to-do in the panel, in Home or by voice, Hyper shall give a high five; a to-do closed
  by a sync gets none.
- R-14. When a tick leaves no open to-do for today, and at least three were done today, Hyper shall play the
  party instead, at most once a day, also across a restart.
- R-15. At rest, a somersault or the game with the dot shall play at most 4 times a day, at least 90 minutes
  apart, and never within 10 s of a key press anywhere.
- R-16. When 10 minutes pass with no dictation, alert, arrival, work, pointer on Hyper or open panel, Hyper
  shall fall asleep; its mark stays. Any of them shall wake it. It stretches only when woken by
  the pointer; for anything else it opens its eyes and does that thing.
- R-17. While dragged, the body shall swing from the pointer; the window shall follow the pointer exactly as
  today, and the panel with it.
- R-18. When the panel opens or closes, it shall take the time it takes today; the pull is drawn beside it.

### The speech bubble

- R-20. When an alert rises, its words shall come in one speech bubble beside Hyper, with its main
  button and Later, in place of today's alert card. Where the native Hyper is not shown (hidden, Linux,
  Windows), today's card stays.
- R-21. When the alert has a move, the bubble shall appear 0.5 s after the move starts; with Reduce motion, with
  Hyper hidden or for an alert without a move, at once.
- R-22. The bubble shall keep everything an alert card does: the buttons, ↵ and Esc and when it may hold them, held
  while the panel is open or a dictation records, the mark if it is missed, never taking focus.
- R-23. The text shall keep one size (14 pt title, 13 pt detail). The bubble shall be as wide as its words,
  from 150 to 300 pt, with up to two lines for each part and "…" after. The time shall never be cut: it comes first in
  the title when the name is long. Its full words shall be its accessibility label.
- R-24. The bubble shall stay inside the usable area, on the side the pill opens, with its tail towards Hyper, and
  move with Hyper when dragged.
- R-25. An edited text that could not be pasted keeps today's card: it is a text to read, not an alert.

### The time line

- R-30. While a card or bubble will leave by itself, it shall show a thin line along its bottom that fills
  and is full when it leaves: 60 s for an alert, a command or the morning card, 30 s for an answer.
- R-31. While the pointer is on it, or a dictation runs, the line shall stop and the card stay. After a
  dictation the time starts again, as today; after the pointer leaves, it goes on.
- R-32. A card that does not leave by itself shall show no line. With Reduce motion the line moves in ten
  steps.

### The cost

- R-40. Awake at rest, after the last slice, the app shall use at most 1 MB and 0.02 points of CPU more than
  the build before the first slice, measured in turns on one machine.
- R-41. Asleep, the app and the window server shall not use more CPU than awake.
- R-42. Ten seconds after any move the app's memory shall be within 1 MB of before it, and after 200 moves
  still within 1 MB.
- R-43. Key-down to recording shall be no worse than before, also when the key is pressed in the middle of a
  move and while asleep.
- R-44. Starting a move shall hold the main thread for at most 8 ms at the 95th percentile.
- R-45. The time line shall not raise the app's CPU by more than 0.1 point while a card shows.

## 5. Design

**Who decides.** Rust decides what happened and asks for a move; Swift draws it (spec 391, R-47). Swift
also applies the ranks and times the at-rest moves, because only it knows what is on screen, as it
already times the small movements.

**Interface.** Two new commands and one new value:

| Command | Meaning |
| --- | --- |
| `hm_bubble_play(move)` | play this move, a numbered byte; unknown ones are ignored |
| `hm_bubble_say(json)` and `hm_bubble_hush(serial)` | show or take away the speech bubble: serial, title, detail, buttons, side, delay, time left |
| `hm_bubble_set_activity` | new values: typing, searching; later, in a meeting |

Events back, through the existing callback: the bubble's main button, Later, and pointer on or off, each with its serial.

**Moves.** A new file `HyperMoves.swift` holds one table: a row per move with its length, rank, still
pose, prop and keyframes, built as `HyperEffect` builds its own. One player starts, ends and cleans
up. Props are layers made when a move starts and released when it ends. No image files.

**At rest.** The one-shot timer of `scheduleGesture` also picks the rare moves and starts the sleep: no
second timer and no polling. Asleep replaces the breath, blink, dot, scarf and hand loops by two: a slower
breath and the Zs. If R-41 fails, the Zs stop after 30 s.

**Swing.** `sampleDrag` already reads the window's place while dragged; it feeds a damped swing on Hyper's
layer. Nothing is added when not dragging.

**Speech bubble.** A native panel in the same Swift package, made for the first alert, a child window of
Hyper's. Swift measures the words and sizes itself. Rust keeps the card's life (`shared.card`, serial, keys,
linger, held) and only changes who draws, as spec 1049 R-14b does for the panel. The web page draws nothing meanwhile.

**Time left.** The linger loop in `runtime.rs` becomes one small type, `TimeLeft` in `hyperme-core`: total, left,
paused. It tells the surface "left, running or stopped"; the surface only draws. The web cards move a
`transform` on the line in 1 s steps; the bubble uses one Core Animation.

**Longer work.** A guard, `LongWork`, is held by the work's own future: after 3 s it asks for typing, and
when dropped, for any reason, it stops. With two at once, the last one dropped stops it.

## 6. Prior art and reuse

- **Reused:** `HyperEffect`'s sampled keyframes, `HyperMode`, the mark and its moment, `scheduleGesture`,
  `sampleDrag`, `ActivityFollower`, `OwnCard` and the held rules, `AlertView`, the card-keys tap, `Tokens.swift`,
  the native panel's child-window and JSON pattern, `idle-compare.sh`, `hyper-spike.sh`.
- **Libraries** (research note): Rive was turned down for its runtime; lottie-ios (Apache-2.0) stays as the way
  out if slice 0 shows a move cannot be drawn well by hand. Baseline: Core Animation, already in use, with no new dependency.
- **Where to draw the speech bubble:**

| Option | For | Against |
| --- | --- | --- |
| **Native panel (chosen)** | exact size from the real words; moves with Hyper as a child window; does not touch the pill's stage | a new small window to keep; memory to measure |
| Restyled web card | less new code | Rust guesses lines at 46 characters each (`wrapped_lines`); its window and motion are being rebuilt by spec 1192 |
| Keep today's card | nothing to build | not what he chose |

## 7. Not in this spec

- When alerts fire, how far ahead and how they are set, and snoozing: the coordinator has them as their own
  item. The bubble shows whatever minutes the alert gives.
- Moves the owner did not choose: following the pointer, showing the meeting's notes, the dot's errand,
  and round seven's others.
- A ring around Hyper. He likes the idea for later: it fits work whose length is known, and nothing has that today.
- Sounds, an off switch for the moves (Reduce motion and hiding Hyper exist), Linux and Windows.
- The headphones are designed here and built with meetings, in 0.4.

## 8. Acceptance criteria

Rig first: slice 1 adds `GET /rig/hyper`, the moves asked for, the bubble's words, frame and side, and the time left.

- AC-1 (R-1, R-3): entering dictation from every move and loop leaves only the recording pill's layers, in the
  same turn; a move asked for while dictating is dropped. [check: HyperMoveTests::testDictationEndsEveryMove,
  HyperMoveTests::testNothingPlaysWhileDictating]
- AC-2 (R-1, R-43): live: the dictation key pressed in the middle of a bell and while asleep records and pastes
  as usual. [check: live::dictation_during_a_move]
- AC-3 (R-2): each pair of ranks gives the result of R-2, and nothing plays afterwards from a dropped request.
  [check: HyperMoveTests::testRanks]
- AC-4 (R-4, R-6): after every move, and when hidden in the middle of one, layers, animations and timers are the
  same as before it. [check: HyperMoveTests::testEveryMoveLeavesNothing,
  HyperMoveTests::testHiddenRunsNothing]
- AC-5 (R-5): with Reduce motion every move is one pose with only opacity animated, and at-rest moves do
  not play. [check: HyperMoveTests::testReduceMotion]
- AC-6 (R-7, look): each move at its start, key moment and end matches its approved image, on light and dark, and
  no prop is cut by the window. [check: HyperMoveRenderTests::*]
- AC-7 (R-8): with the panel open, only the moves of R-8 play and the presenting pose comes back.
  [check: HyperMoveTests::testPanelOpen]
- AC-8 (R-9, R-10): two mails in one sync give one letter and the envelope mark; a tracker's issue gives the note.
  [check: e2e::hyper_catches_the_letter]
- AC-9 (R-11): an answer held for 5 s by the stand-in starts typing after 3 s and stops at its first words; one that
  fails or is closed stops too; a slow cleanup never types. [check: e2e::hyper_types_on_long_work,
  long_work::tests::*]
- AC-10 (R-12): an answer that calls the stand-in search connector shows the search, then stops.
  [check: e2e::hyper_searches]
- AC-11 (R-13, R-14): ticks from the panel, Home and voice each ask for a high five; the last of three asks for the party
  once, not again the same day after a restart; a sync's close asks for nothing.
  [check: e2e::hyper_high_five_and_party, moves::tests::party_once_a_day]
- AC-12 (R-15, R-16): with a moved clock, a day gives at most 4 rare moves, 90 minutes apart, none within 10 s of a key;
  asleep at 10 minutes; each cause wakes it, and only the pointer stretches.
  [check: HyperMoveTests::testRareMoves, HyperMoveTests::testSleepAndWake]
- AC-13 (R-17): live: a 10 s drag moves the window as before the swing, within the same limits.
  [check: live::hyper_drag_swings]
- AC-14 (R-18): the panel's opening and closing times equal spec 1049's with the pull on.
  [check: QuickPanelTests::testPullKeepsTheTimes]
- AC-15 (R-20 to R-22): a task's nudge rings the bell and shows the bubble 0.5 s later; ↵ opens Today, Esc leaves, and
  unanswered it leaves the mark; held behind the panel, it rises after. [check: e2e::nudge_speaks_in_a_bubble]
- AC-16 (R-22): live: with the fixture in front, the bubble shows and is clicked, and the fixture keeps focus and
  gets no key meant for the bubble. [check: live::speech_bubble_keeps_focus]
- AC-17 (R-23): very short, usual, long title, long detail, no detail, one unbroken word, Spanish accents,
  emoji and right-to-left words: size within limits, no text outside, no line cut in half, the time whole, buttons
  whole, full words in the label. [check: SpeechBubbleTests::testWordsFit, SpeechBubbleRenderTests::*]
- AC-18 (R-24): from every edge and corner of two screens the bubble is inside the usable area, its tail points at Hyper, and
  it follows a drag. [check: SpeechBubbleTests::testPlacement]
- AC-19 (R-20, R-25): with Hyper hidden, and for an edited text, today's card shows.
  [check: e2e::alert_card_without_hyper]
- AC-20 (R-30 to R-32): the time left runs, stops and starts again as R-31 says; each web card's line matches it, and a
  draft shows none. [check: time_left::tests::*, pages::time_line]
- AC-21 (R-40, R-41, R-45): the last build against the one before slice 1, on a hosted Mac: awake, asleep, and a card
  on screen; app, helpers and window server. [record: docs/results/<date>-hyper-moves-cost.md]
- AC-22 (R-40, R-43, the owner's Mac): the same comparison for memory, idle CPU and key-down, unattended, in the coordinator's slot.
  [needs his Mac: M] [record: docs/results/<date>-hyper-moves-mac.md]
- AC-23 (R-42, R-44): 200 moves in a row: memory within 1 MB of the start, main-thread time per start within
  8 ms at the 95th percentile. [check: live::two_hundred_moves]
- AC-24 (taste): the owner watches every move in recordings a machine made, in one batch. [needs a person: P3]

## 9. Slices

In order; each is a pull request with its own cost comparison against the build before it. A slice that breaks a limit
of R-40 to R-45 does not merge until it is fixed or its move is cut. The coordinator places them in a version.

| Slice | What | Criteria |
| --- | --- | --- |
| 0 | **Measure and try, no product code.** Baseline of idle, window server and key-down. In the spike build: the letter, the sleep, the swing, and an empty native bubble that measures its words. Decides lottie or not, the Zs, and the native bubble's memory | baselines of AC-21, AC-22 |
| 1 | The player, ranks, cleaning up, Reduce motion, `GET /rig/hyper`; first move: the dropped dot | AC-1 to AC-7 as moves come |
| 2 | The speech bubble with the bell and the watch | AC-15 to AC-19 |
| 3 | The time line on every card that leaves by itself | AC-20 |
| 4 | Mail and to-do: letter, note, envelope mark, and the count in the hover label ("2 waiting", left unfinished by spec 391 R-3) | AC-8 |
| 5 | Work: laptop, magnifying glass, the sign for an OK | AC-9, AC-10 |
| 6 | High five, party, the book, the coffee | AC-11 |
| 7 | At rest: somersault, the game, sleep | AC-12 |
| 8 | The swing, after the panel's drag is finished (spec 1049 slice 6) | AC-13 |
| 9 | Pulling the panel, after the native panel is on for everyone (spec 1049 slice 7) | AC-14 |
| 10 | The whole measured: 200 moves, his Mac, his look | AC-21 to AC-24 |

Slices 8 and 9 touch files of spec 1049, and slice 3 the pill's page of spec 1192: each waits for that work to merge.

## 10. Pre-mortem

It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| It was funny for a week, then in the way | ranks, once per arrival, at most 4 rare moves a day; frequent things keep the small hop; AC-24 |
| It moved while he was presenting or in a call | the moves stay in 96 pt; in a meeting (0.4) only alerts play. Screen sharing without a transcribed meeting is not detected: known gap |
| Battery: the app looked idle and the window server was not | R-41 and AC-21 measure the window server too |
| A move left a layer behind each time | R-6, R-42, AC-4, AC-23 |
| Dictation felt slower | R-1, R-43, AC-2; the recorder never waits on Hyper |
| Bubbles came out odd: cut, empty, off screen | Swift measures the real words; AC-17, AC-18 |
| The laptop kept typing after the work died | the guard stops it when dropped, whatever the reason; AC-9 |
| It clashed with the panel or the pill being rebuilt | the order of slices 3, 8 and 9 |
| An alert was missed because the bubble is smaller than the card | the move draws the eye, the mark stays, the time line shows it is leaving |

## 11. Decisions

| ID | Decision | Who |
| --- | --- | --- |
| D-1 | The moves of section 3, at round seven's level of movement | Owner, 23 December 2026, by button and in words |
| D-2 | An alert's words in one speech bubble in place of the card, with the move | Owner, 23 December 2026 |
| D-3 | The time left as a thin line, over a circle and a ring around Hyper | Owner, 23 December 2026, by button |
| D-4 | New moves now: coffee, magnifying glass, sign, book; for 0.4, only the headphones | Owner, 23 December 2026, by button |
| D-5 | It changes earlier decisions: "nothing else moves while it waits" (spec 391 D-13, R-46), the error's shake, Hyper still while dragged, and "never a pointer or tail" between Hyper and a card (spec 391 R-10, U-8), for the speech bubble only | Follows from D-1; stated for his approval |
| D-6 | The speech bubble is a native window | This spec, for his approval; slice 0 can overturn it |
| D-7 | Defaults of this spec: party needs three done; 4 rare moves a day; 10 minutes to sleep; the pointer stops the time | This spec, for his approval |
