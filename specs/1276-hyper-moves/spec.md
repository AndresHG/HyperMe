# Hyper's moves and its speech bubble (issue 1276)

**Status:** approved by the owner on 23 December 2026, by button, after the architect, critic and design
passes (section 12). Slice 0 comes first and only measures. Amended on 24 December 2026 for
[spec 1291](../1291-alerts/spec.md), which says when alerts fire (D-12).

Size L: a new native window, a wider interface between Rust and Swift, and work next to the live
dictation path. The moves are drawn in [round seven](../../docs/ux/hyper-round-7.html); the inventory,
the field and the owner's picks are in [the research
note](../../docs/research/2026-12-23-hyper-animations.md).

## 1. Problem

Hyper is alive but says little. New mail and a new to-do look the same; a meeting about to start does
nothing on Hyper; a typed question that takes ten seconds shows nothing on it. An alert opens a 360 pt
card that ignores Hyper, cuts long words at one line, and goes after a minute with no sign that it will.

The owner asked on 23 December 2026 for an entertaining experience that sets HyperMe apart, on two
conditions: it fits the native Hyper, the native quick panel and the rest of HyperMe, and it stays light,
checked as each move is added.

**The costly failure:** a character that distracts, uses battery while idle, or makes dictation start
later.

## 2. Words used here

- **Move**: one finite animation (a bell, a somersault). It ends and leaves nothing running.
- **State**: a look that lasts as long as something is true (typing, searching, asleep, headphones).
- **Prop**: what a move or state adds to Hyper (letter, bell, laptop).
- **Speech bubble**: the small window beside Hyper with an alert's words.
- **Time line**: the thin line that shows how long a card or bubble stays.
- **Dictating**: from the key going down until the text is pasted, refused or failed. A spoken question or
  command stops being dictation when its words are understood; what follows is work.

## 3. What happens, and when

**Moves.** A lower rank number wins.

| Move | The exact event | Rank | Lasts | Criterion |
| --- | --- | --- | --- | --- |
| Checks its watch | a meeting's alert rises (`nudges.rs`) | 1 | 3.4 s | AC-15 |
| Rings a bell | a to-do's alert rises | 1 | 3.2 s | AC-15 |
| Holds up a sign | a connection asks for permission or a fix while the user was not looking; never for a command's card that waits for Enter (owner) | 2 | 3.4 s | AC-10 |
| Drops its dot | something the user asked for fails: a dictation, an answer, a draft, a command; never a sync or other background work (owner) | 2 | 3.6 s | AC-10 |
| Party | the user's tick leaves no open to-do for today, at least three done today; once a day | 3 | 3 s | AC-11 |
| Catches the letter | a sync brings mail that needs an answer | 4 | 3.3 s | AC-8 |
| Writes a note | a to-do is added, by the user or a sync | 4 | 3.2 s | AC-8 |
| Writes in its book | a word enters the dictionary by learning, not a suggestion that still waits | 4 | 3.6 s | AC-11 |
| Has a coffee | the morning card rises by itself, once a day | 4 | 4 s | AC-11 |
| High five | the user ticks a to-do, once per to-do and day | 4 | 1.7 s | AC-11 |
| Pulls the panel | the panel opens or closes | 4 | 0.6 s | AC-14 |
| Stretches | the pointer wakes it | 4 | 2.3 s | AC-12 |
| Somersault, plays with its dot | at rest, a few times a day | 5 | 1.9 s, 3.6 s | AC-12 |

**States**, the first that is true: dictating (as today); being dragged; searching the web; typing; in a
meeting (0.4); asleep; awake at rest. A move plays over any state but the first two, and then the state that is still
true comes back.

Unchanged: the hop after each dictation, the wave on hover, the breath, the blink, the small movements
every 20 to 60 s while awake, and what clears the amber mark.

## 4. Requirements

### Rules for every move

- R-1. When a dictation starts, Hyper shall end any move or state at once, props included, and show the
  recording pill; the recorder shall never wait on Hyper.
- R-2. While a move plays, a request of the same or a higher number shall be dropped, never queued; one of a
  lower number shall end the move and play. One exception: a newer alert ends an older alert's move, also when the newer has no move of its own (R-21). A dropped arrival still shows its mark, if it has one.
- R-3. While dictating or while Hyper is dragged, no move shall play or be kept for later, except the move of an alert
  that waits (R-22).
- R-4. While Hyper is hidden, the screen is locked or the display is off, no move, state or timer of either shall
  run, and nothing missed shall be replayed.
- R-5. Where Reduce motion is on, a move shall be its approved still pose, coming and going by opacity in 0.2 s;
  the party's is upright. At-rest moves, the swing, the stretch and sleep shall not happen.
- R-6. When a move ends or is ended, its props, layers, animations and timers shall be removed.
- R-7. Every move shall be drawn inside Hyper's 96 pt window; no prop is cut, and a glow by at most 1 pt.
- R-8. While the panel is open, only the high five, the party without its somersault, the dropped dot, the sign,
  the pull and the work states shall play, and then Hyper shall present the panel again.
- R-9. When one sync brings several things, Hyper shall play one move: the letter if there is mail that
  needs an answer, otherwise the note. What was already there when HyperMe started plays nothing.

### What each one waits for

- R-10. The amber mark shall have an envelope for mail that needs an answer, after meeting and before
  task. The letter or the note replaces the mark's own moment and plays on each sync that brings something new.
  HyperMe reads mail on a schedule: the letter comes with the sync, not when the mail is sent.
- R-11. When work the user asked for (an answer, a draft, a summary, a command, typed or spoken) has run
  for 3 s, Hyper shall type until its first words show, it ends, it fails or the user closes it. Until those 3 s,
  a spoken question keeps today's circling dot. Cleaning a dictation always keeps today's look.
- R-12. While an answer runs a web search tool, Hyper shall look with the magnifying glass, at once.
  No answer can search today (`chats.rs`, `AppTools`): this ships with the change that lets Chat use a search connector.
- R-13. The day of the party, the coffee and the high five shall be the to-do list's day, and what already played shall
  survive a restart. The party counts as played only if it was shown.
- R-14. At rest, a somersault or the game shall play at most 4 times a day, at least 90 minutes apart, at a random
  time, never within 10 s of the user's last key or click, over an app in full screen, in a meeting being transcribed, or in
  Low Power Mode.
- R-14a. While an app is in full screen, an alert shall come with its move and its bubble, and an arrival (mail, to-do, learned
  word) shall play nothing and leave only its mark, still, without the mark's own moment (owner). A learned word has no mark, so it shows nothing. No arrival wakes Hyper then.
- R-15. When 10 minutes pass with no use of HyperMe (a dictation, a click or key in the panel, a card or Home, the pointer on Hyper, an alert, an arrival, work), Hyper shall fall asleep: eyes closed, a slow breath, the Zs for the first
  8 s only, no small movements; its mark stays. The pointer, a dictation, an alert, an arrival (not in full screen, R-14a) or
  work shall wake it; only the pointer makes it stretch.
- R-16. While dragged, the body shall swing with the pointer and land with a squash; the window shall
  follow the pointer exactly as today.
- R-17. The panel shall open and close in the time it takes today; the pull is drawn beside it and never delays it.
- R-18. The hover label shall say how many unseen things the mark stands for ("2 waiting"), left unfinished by spec 391 R-3. New things in Today are counted one by one; today they are a single yes or no.
  One thing counts once: a to-do or meeting and its unanswered alert are one, and an unanswered morning card adds nothing when what it lists is counted.

### The speech bubble

- R-20. Every alert card with no text to copy shall be a speech bubble beside Hyper, dark on any desktop, with its main
  button and, for to-dos, Later. Where the native Hyper is not shown (hidden, Linux, Windows), today's card stays.
- R-20a. Later, once spec 1291 slice 4 is built, shall open the choices of its R-24 as a state of the same bubble window, never a new one. Until then, and on a
  meeting, the second button is Close.
- R-21. The bubble and its move are one: a newer alert replaces both, and the older one stays as its mark, as today. The
  bubble shall appear 0.5 s after its move starts, or at once if no move plays. It scales and fades in on the
  tokens' durations; with Reduce motion it only fades, in 0.2 s.
- R-21a. From spec 1291 slice 2 on, to-dos and meetings share one alert (its R-6): a newer moment joins it in place and plays its own move, the meeting is named
  first, and the alert leaves when none is left. It takes another card's place only as spec 1291 R-6 says. Another card may replace it, and its open
  moments come back after that card (its R-9). Between two other cards R-21 stays.
- R-22. When an alert rises while the user dictates or drags Hyper, it shall wait and rise when that is over, with its move and its minutes worked out
  again, if it still applies (owner; today it only leaves its mark). While the panel or a Draft holds the place, it waits as today;
  an alert of to-dos and meetings, from spec 1291 slice 2 on, as its R-6 says.
- R-23. The bubble shall keep what the card does: the buttons, ↵ and Esc and when it may hold them, updates in
  place, being withdrawn, never taking focus. Its hint line, above the buttons with its height always kept, says "↵ Join · esc
  Close", "↵ Open · ⌘K Later · esc Close" for a to-do (without "⌘K Later" until R-20a's Later is built), "Click to confirm" or "Keys need Accessibility · click".
- R-23a. From spec 1291 slice 2 on, an alert shall hold no keys until someone is there, and shall take clicks only when it is up during a dictation or rises within 30 s after one ended, or when the first input after nobody was there is a key (its R-13).
  When what ↵ would do changes, the alert shall take a new serial and hold its keys anew (its R-9); only a joining moment that brings a move of its own plays one (R-21a).
- R-24. The title shall be the time and the detail the name: "In 15 min · 10:00–10:30" and "Weekly planning"; "Due in 10 min ·
  16:00" and "Call Ana". The red "!", which every alert shows today, stays only
  on alerts about a fault: a missing permission, a provider that keeps failing, a limit reached, a failed job. One that asks for the user's OK is not a fault.
- R-25. The text shall keep one size. The bubble shall be as wide as its words, from 184 to 300 pt, up to two
  lines for each part and then "…"; cut words are whole in its tooltip and its accessibility label.
- R-26. The bubble shall open inside the usable area, on the side the pill opens. While Hyper is dragged it goes along at a fixed
  distance, and at the drop it is placed again. If Hyper is hidden or its screen goes away, today's card takes over with
  the time that was left. *Amended by spec 1364:* an open speech bubble counts as something open, so a dictation's pill is then
  96 pt wide.
- R-27. The mark shall appear when the bubble leaves unanswered, not beside it. The hover label shall not
  show while the bubble does.
- R-28. When a meeting ends or a to-do is closed, its bubble shall leave; the minutes shall be right while it shows.

### The time line

- R-30. While a card or bubble will leave by itself, a thin line along its bottom shall fill and be full when
  it leaves: 60 s, or 30 s for an answer. An answer's time starts when the answer is complete.
- R-31. While the pointer is on it, the line and the time shall stop, and go on after. The pointer counts only once it has moved
  over the card, not when the card appears under it. Whatever the pointer does, ↵ and Esc are let go when they are today.
- R-32. While a dictation runs, the line and the time shall stop, and start again in full when it is over.
- R-33. An update shall not send the line back. A card that does not leave by itself shows no line.
- R-33a. From spec 1291 slice 2 on, on an alert of to-dos and meetings, in place of R-32 and R-33: the line shows the moment that has most time left. It starts at the first input when nobody was there, stops
  during a dictation and while the choices of R-20a are open, and then goes on with what was left. It goes back only when a moment joins.
- R-34. The line shall move in steps of 1 s, by transform, on the web cards and in the bubble.

### The cost

- R-40. Slice 0 shall measure one build against itself on a quiet hosted Mac: the app, its helpers and the window server, awake
  and asleep. The limits are that spread plus 0.02 points of CPU and 1 MB, written here before slice 1.
- R-41. Every slice shall be within those limits of slice 0's build, so small rises cannot add up unseen.
- R-42. If the window server's noise hides the cost, these shall hold as well: asleep runs fewer repeating animations than awake; none are left after a move;
  one one-shot timer at most; no display link and no polling.
- R-43. Key-down to recording shall be within 5 ms of slice 0's build at rest, in the middle of a move, asleep, and
  while the first bubble is being made.
- R-44. Starting a move, ending one, and showing the first bubble shall each hold the main thread for at most 8 ms at the
  95th percentile.
- R-45. After 200 moves the app's memory shall be within 2 MB of before, 30 s later.

## 5. Design

**Who decides.** Rust decides what happened and asks; Swift draws, applies the ranks and times rest and sleep, because only it
knows what is on screen, as it already times the small movements. The rules are one pure struct, `HyperMoves`, that takes the
time as input and is tested without a window. Rust keeps the day's counts. This amends spec 391 R-47.

**Interface.** The dictation keeps its own command, `hm_bubble_set_activity`, untouched.

| Command | Meaning | While dragged |
| --- | --- | --- |
| `hm_bubble_play(move)` | play this move, a numbered byte | dropped |
| `hm_bubble_set_work(kind)` | none, typing, searching; from slice 5, answering (today's circling dot, before R-11's 3 s); later, in a meeting. A field of its own, so a dictation neither erases it nor is replaced by it | applies |
| `hm_bubble_set_awake(on)` | on only while the Mac is awake, unlocked and its display is on; off ends and blocks everything | applies |
| `hm_bubble_rest(allowed)` | whether at-rest moves may play (full screen, Low Power Mode, a meeting, the day's four already played) | applies |
| (Rust) | in full screen Rust does not ask for an arrival's move, and sends its mark without `breathe` (R-14a) | |
| `hm_bubble_used()` | HyperMe was used somewhere Swift does not see: the sleep starts counting again. At most one a minute | applies |
| `hm_bubble_say(json)` | show or update the bubble, with its move: serial, move, title, detail, fault, button, keys state, side, usable area, time left, running or stopped | waits for the drop, an update or a new one that crossed the drag's start; Rust sends no new one once it knows of the drag (below) |
| `hm_bubble_hush(serial)` | take it away, and drop an update of that serial that still waits | applies |

**An alert during a drag** has one owner: Rust holds a new one from `dragStarted` to `dragEnded`, as it does during a dictation, and works
it out again (R-22). One that crossed the start is worked out again at the drop as well, and holds no keys until then. **A move plays once per serial**: an update never plays it again. Two exceptions come from spec 1291: a serial that is new only because ↵ changed (R-23a) carries no move, and a moment that joins (R-21a) carries its own.

Events back, through today's callback, each with the serial (an old serial is ignored): main button, Later,
pointer on or off; "played" for the party; and "rare move due", which Rust answers with `play` or not at all.

**Moves.** `HyperMoves.swift` holds one table: length, rank, still pose, prop and keyframes, built as `HyperEffect`
builds its own. Clean-up walks the table, not a list written by hand. Props are layers made at the start and released at the end; no
image files. The error's hold (`ERROR_HOLD`, 1.5 s) stays for the pill; the dropped dot plays after it.

**Edges the player keeps to.**

- *Dictating* in the rules is listening, hands-free, and all the work on a dictation until its text is pasted, refused or failed: transcribing,
  cleaning and pasting. The hop of "done" and the hold of "error" are not: a move may play over
  them. Rust asks for the dropped dot when the hold ends.
- A spoken question stops being dictation when its words are understood: Rust then sends the activity idle and a work kind of its own that draws
  today's circling dot, until R-11's 3 s. Slice 5 adds that kind; until then a question keeps today's look and drops moves.
- With Reduce motion a still pose lasts as long as its move. When the setting is turned on in the middle of one, it changes to its still pose for the time
  left; the stretch and the at-rest moves end.
- The panel's state is set before the pull is asked for, so a move that R-8 does not allow has ended. Over one that it allows, R-2 decides, and
  the pull may be dropped; the panel opens and closes the same.
- Awake is read once at launch (the lock and the displays), and a dictation or a click on Hyper proves that someone is there and sets it on.

**What Rust must learn for it.** `PresenceEvent` says wake, sleep, lock and unlock; it gains display off and on, and its one stream, read only by the
scheduler today, is shared and starts at launch even when daily tasks cannot. A wake while still locked is not awake. Low Power Mode has
its own observer, because `PowerChanged` also means a battery under 20% and is not sent when one of the two changes while the other holds. Slice 1 brings
the awake signal with its Rust tests; slice 7 brings rest and used.

**Rest and sleep.** One one-shot timer set for the sooner of the next small movement, the next rare move and the sleep. When a rare move is
due, Swift says so and Rust reads the seconds since the last input (`presence.rs`, once, no polling). Rust keeps the count and the 90 minutes. If it
refuses, Swift asks again 10 minutes later, and the refusal does not count; no `play` is a refusal. When Swift asks again after the day's
fourth, Rust answers with `hm_bubble_rest(false)`, never together with the fourth's `play`, which it would cut; it allows rest again the next
day. Swift does not ask while rest is not allowed. Asleep, Swift does not ask; it asks after waking. `hm_bubble_used` while asleep changes nothing.

**Swing.** It follows the pointer, not the window's frame, which AppKit reports late during a drag, and only while dragging. Nothing in it waits on Rust.

**Speech bubble.** A small non-activating panel, made for the first alert, a child window of Hyper's, sharing the panel setup and
text measuring of `LabelPanel`. Rust sends the side and the usable area; Swift measures the words and clamps. Rust keeps the card's
slot, serial, keys, time and mark; the web page is told not to draw that card, as for the native panel.

- Look: tokens only. Title `title3`, detail `body` in `pillLabelSecondary`, hint `footnote`; padding 12, 8 between buttons; radius
  `sheet`; `pillBg` with 1 pt `pillBorderStrong`; native shadow. Buttons are the native panel's, `controlHeight` high, main first.
- Tail: one path with the body, 16 wide and 8 deep, its tip 4 from Hyper's window, at the middle of Hyper's body; when the bubble is
  above or below, at Hyper's centre and at least 20 from a corner. The bubble grows away from Hyper's feet.
- Time line: 2 pt, `pillAccentText` on `pillPressed`, 8 below the buttons and 8 above the edge, inset to the text.
- `docs/DESIGN.md` gains two exceptions: a transparent window for the bubble, and a line slower than the motion tokens.

**Time left.** `TimeLeft` in `hyperme-core`, one per card slot, replaces the sleep in `runtime.rs` and the drafts' key window. It is driven by events (dictating, pointer, updated,
complete, closed) and tells the surface only when something changes: time left, running or stopped.

**Work.** A counted guard, like `Pending` in `chats.rs`, with `done()` for the first words or a cancel, and `Drop` for every other end. It owns its 3 s
timer. It is taken by typed and spoken questions, Home's Chat, summaries, draft writes and commands.

## 6. Prior art and reuse

- **Reused:** `HyperEffect`'s sampled keyframes, `HyperMode`, the mark, `scheduleGesture`, `LabelPanel`, the native panel's button and JSON pattern, `OwnCard` and
  its held rules, `AlertView`, the card-keys tap, `Tokens.swift`, `presence.rs`, `idle-compare.sh`, `hyper-spike.sh`, `keydown-turns.sh`.
- **Libraries** (research note): the baseline is Core Animation, in use, with no new dependency. Rive was turned down for its
  runtime; lottie-ios (Apache-2.0) is the way out only if slice 0 shows a move cannot be drawn well by hand.
- **Where to draw the speech bubble:**

| Option | For | Against |
| --- | --- | --- |
| **A small native window (chosen)** | exact size from the real words; moves with Hyper | one more window; its memory is measured in slice 0 |
| Today's web card, restyled | less new code | Rust guesses lines at 46 characters each; spec 1192 is changing its frame and motion |
| The native quick panel, extended | native already | behind a switch, can take the keyboard, has a panel's life |
| Keep today's card | nothing to build | not what the owner chose |

## 7. Not in this spec

- When alerts fire, how far ahead, how they are set, and snoozing: [spec 1291](../1291-alerts/spec.md). The bubble shows whatever minutes the alert gives.
- Moves the owner did not choose, among them following the pointer, showing a meeting's notes and the dot's errand.
- A ring around Hyper: he likes the idea for later, for work whose length is known; nothing has that today.
- Sounds. A switch to turn the moves off: Reduce motion and hiding Hyper exist. Linux and Windows.
- The magnifying glass and the headphones are designed here and built with Chat's search and with meetings (0.4).

## 8. Acceptance criteria

Slice 1 first adds `GET /rig/hyper`: moves asked for, played and dropped, the state, the mark, its count and whether its moment played,
the bubble's words, frame, side and keys, and the time left. The first of slices 2 and 4 adds `POST /rig/full-screen/on` and `/off` for the end
to end tests, and `live::full_screen_is_seen`, where the fixture really enters and leaves full screen.

**Owed before slice 1 is done.** The awake signal's rules and its relay to the scheduler have unit tests; where the app uses them does not yet:
the read at launch, `DisplaysOn` after a late build and on a screen change, awake sent to a bubble built late, and the reset by a dictation, a click, a
right-click or a drag. `GET /rig/hyper` checks those that the rig can cause; a real lock, sleep and display change are a live check.

- AC-1 (R-1, R-3, R-4): from every move and state, dictating leaves only the pill's window, with Hyper `covered` (*Amended by spec 1364*; it said "only the pill's layers"), in the same turn; a move asked for while dictating, dragged, hidden or locked is dropped; at-rest moves alone stop when rest is not allowed.
  [check: HyperMovesTests::testDictationEndsEverything, HyperMovesTests::testNothingPlaysWhenItMayNot]
- AC-2 (R-1): the dictation key in the middle of a bell, asleep, and with a bubble showing records and pastes as usual. [check: live::dictation_during_a_move]
- AC-3 (R-2): every pair of ranks gives R-2's result, two alerts included; work, then a bell, then typing again; work, dictation, typing again; typing, searching, typing.
  [check: HyperMovesTests::testRanks, HyperMovesTests::testStatesComeBack]
- AC-4 (R-6, R-42): after every move, and when one is cut in the middle, layers, animations and timers are the same as before; asleep has fewer repeating animations than awake.
  [check: HyperMovesTests::testEveryMoveLeavesNothing, HyperMovesTests::testAsleepRunsLess]
- AC-5 (R-5): with Reduce motion every move is its still pose with only opacity animated, and rest moves, stretch and sleep do not happen. [check: HyperMovesTests::testReduceMotion]
- AC-6 (R-7): each move's start, key moment, end and still pose match approved images, on light and dark, with nothing drawn past the window. [check: HyperMoveRenderTests::*]
- AC-7 (R-8): with the panel open only R-8's moves play and the presenting pose returns. [check: HyperMovesTests::testPanelOpen]
- AC-8 (R-9, R-10): two mails in one sync give one letter and the envelope mark; a second sync gives a second letter; a tracker's issue gives the note; nothing at launch; in full screen (R-14a) the mark comes with no move and no moment, which `GET /rig/hyper` reports.
  [check: e2e::hyper_catches_the_letter, live::full_screen_is_seen]
- AC-9 (R-11): a typed and a spoken question held for 5 s start typing after 3 s and stop at the first words; a failed one and a draft closed by the user stop too; a slow cleanup never types.
  [check: e2e::hyper_types_on_long_work, work_guard::tests::*]
- AC-10 (section 3): a connection that needs an OK gives the sign and a command's card does not; a failed answer and a failed dictation drop the dot and a failed sync does not. [check: e2e::hyper_sign_and_dropped_dot]
- AC-11 (R-13, section 3): ticks from the panel, Home and voice give a high five; tick, untick and tick give one; the last of three gives the party once, not again after a restart; a sync's close gives nothing; a learned word gives the book, a suggestion does not; the morning card gives the coffee once.
  [check: e2e::hyper_celebrates, e2e::hyper_book_and_coffee, played_today::tests::*]
- AC-12 (R-14, R-15): over simulated days: at most 4 rare moves, 90 minutes apart, at different hours, none within 10 s of input or when rest is not allowed; asleep at 10 minutes, use of Home counted, the Zs stop, each cause wakes it, only the pointer stretches.
  Rust sends awake, rest and used for a lock, a wake while locked, the display, Low Power Mode, full screen and a click in Home, and refuses a rare move 5 s after a key; none is asked for asleep; the fourth plays to its end, and after the first refusal that follows it none is asked for until the next day.
  [check: HyperMovesTests::testRareMoves, HyperMovesTests::testSleepAndWake, hyper_signals::tests::*]
- AC-13 (R-16): a 10 s drag moves the window as before; the body leans while dragged and is level and clean 0.8 s after the drop. [check: live::hyper_drag_swings]
- AC-14 (R-17): the panel's opening and closing take the same time, and the pull starts, ends and returns to the presenting pose. [check: QuickPanelTests::testPullKeepsTheTimes]
- AC-15 (R-14a, R-20 to R-24, R-27, R-28): a to-do's alert rings the bell and shows the bubble 0.5 s later; ↵ opens Today, Esc leaves, unanswered it leaves its mark; a meeting's alert plays the watch and its main button opens the meeting's link; one meeting and one to-do 1 s apart, in both orders, show the newer with its own move (from spec 1291 slice 2 on, one alert with both, the meeting first, and the newer's move); a closed to-do takes its bubble away; one updated in place keeps its serial and does not ring again; a failed job's alert, which has no move, ends the bell; an old serial does nothing; in full screen an alert still has its move and its bubble.
  [check: e2e::nudge_speaks_in_a_bubble, e2e::two_alerts_one_bubble]
- AC-16 (R-22): an alert during a dictation, and one during a drag, rises after it with its move and the right minutes; one that no longer applies does not, a to-do closed in the middle of the drag among them. [check: e2e::alert_waits_for_dictation, live::alert_waits_for_drag]
- AC-17 (R-23): with the fixture in front, the bubble shows and is clicked, and the fixture keeps focus and gets no key meant for the bubble. [check: live::speech_bubble_keeps_focus]
- AC-18 (R-24, R-25): very short, usual, long name, one unbroken word, Spanish accents, emoji, right to left, a fault, every hint and every real alert text of the app: size within limits, nothing outside or cut in half, the time and buttons whole, full words in the label and tooltip.
  [check: SpeechBubbleTests::testWordsFit, SpeechBubbleRenderTests::*]
- AC-19 (R-26): from every edge and corner of two screens the bubble opens inside the usable area with its tail on Hyper; dragged to an edge and dropped, it is inside again. [check: SpeechBubbleTests::testPlacement]
- AC-20 (R-20, R-26): with Hyper hidden, before or during, today's card shows, with the time that was left once slice 3 is in; an edited text keeps its card. [check: e2e::alert_card_without_hyper]
- AC-21 (R-30 to R-34): the time runs, stops and starts again as written, an update or a streaming answer never sends it back (on an alert of to-dos and meetings, from spec 1291 slice 2 on, as R-33a says), a resting pointer does not hold it, the keys go on time; each web card's line matches and a draft has none.
  [check: time_left::tests::*, pages::time_line, e2e::time_line_on_a_bubble]
- AC-22 (R-40, R-41): on every slice's pull request, the build against slice 0's within the limits, awake, asleep and with a bubble; over a limit is red. [job: Hyper's cost against the baseline]
- AC-23 (R-43): the key-down comparison at rest, mid-move, asleep and at the first bubble, for slices 1, 2 and 7, in the coordinator's slot. [needs his Mac: M] [record: docs/results/<date>-hyper-moves-keydown.md]
- AC-24 (R-44, R-45): 200 moves in a row within the time and memory limits; the first bubble of 20 fresh starts within the time limit. [check: live::two_hundred_moves, live::first_bubble_time]
- AC-25 (R-18): with two mails brought by one sync the label says "2 waiting"; a new to-do whose alert went unanswered says "1 waiting". [check: e2e::hover_label_counts]
- AC-26 (R-12, later): an answer that calls the stand-in search shows the magnifying glass, then typing or its words. [check: e2e::hyper_searches]
- AC-27 (taste): the owner watches every move in recordings a machine made, in one batch. [needs a person: P3]

## 9. Slices

Each is a pull request with its own cost job. One that breaks a limit does not merge until it is fixed or its move is cut. The last column is the version
the coordinator proposed on 23 December 2026. The owner has not confirmed it; 0.3.5 takes them after its agreed items.

| Slice | What | Criteria | Waits for | Proposed for |
| --- | --- | --- | --- | --- |
| 0 | **Measure and try, no product code.** The spread of R-40, the window server included; the cost job; in the spike build, the letter, the sleep, the swing and an empty bubble. Finds out whether full screen can be told cheaply (R-14, R-14a); if not, back to the owner | sets R-40 | nothing | 0.3.5 |
| 1 | The rules, the player, clean-up, Reduce motion, `GET /rig/hyper`; the dropped dot and the sign | AC-1 to AC-7, AC-10, AC-22; AC-12's awake signal (`hyper_signals::tests::*`: lock, wake while locked, display); AC-2 and AC-23 at rest and mid-move; AC-24's moves | 0 | 0.3.5 |
| 2 | The speech bubble with the bell and the watch, and alerts that wait for a dictation or a drag | AC-15 to AC-20; AC-2, AC-23 and AC-24 with the first bubble | 1, and spec 1192 slice 3 | after the pill work (spec 1192) |
| 3 | `TimeLeft` and the line, on the bubble and every card that leaves by itself; images of each card first | AC-21 | 2 | with slice 2 |
| 4 | The letter, the note, the envelope and the hover label's count | AC-8, AC-25 | 1 | 0.3.5 |
| 5 | The laptop | AC-9 | 1 | 0.3.5 |
| 6 | High five, party, book, coffee | AC-11 | 1 | 0.3.5 |
| 7 | Somersault, the game, sleep | AC-12; AC-2 and AC-23 asleep | 1 | 0.3.5 |
| 8 | The swing | AC-13 | 1, and spec 1049 slice 6 | once the native panel is on |
| 9 | The pull | AC-14 | 1, and spec 1049 slice 7 | once the native panel is on |
| 10 | The owner's look, in one batch | AC-27 | 2 to 9 | with the last of them |
| Later | The magnifying glass with Chat's search; the headphones with meetings | AC-26; the meetings' spec | those | the magnifying glass with Chat's search; the headphones in 0.4 |

AC-1 and AC-3 to AC-7 are tests over the whole table of moves, so each later slice adds its rows to them.

**What it changes elsewhere, in the same pull requests:** spec 1192's images of alert cards (slice 2); spec 1049 R-6 and Q-11, where a card closes when Hyper is dragged: the bubble goes along (slice 2).

## 10. Pre-mortem

It is three months later and this failed. Why?

| Why | What holds it |
| --- | --- |
| Funny for a week, then in the way | ranks, one move per sync, at most 4 rare moves a day; the frequent hop stays small; AC-27 |
| It moved while he was presenting | in full screen no arrival and no at-rest move plays (R-14, R-14a); alerts, the morning card's coffee and answers to what he does still do, inside 96 pt. A shared screen that is not full screen is not detected: known gap |
| The app looked idle and the window server was not | R-40 to R-42 measure it, and count animations where it cannot be measured |
| A move left a layer behind each time | R-6, AC-4, AC-24 |
| Dictation felt slower | R-1, R-43, AC-2, AC-23 |
| Bubbles came out odd: cut, empty, off screen | the real words are measured; AC-18, AC-19 |
| Hyper kept typing after the work was closed | the guard's `done()` and `Drop`; AC-9 |
| It clashed with the pill or panel being rebuilt | the "Waits for" column |
| An alert was missed because the bubble is smaller | the move draws the eye, the mark stays, and one that comes during a dictation now waits |

## 11. Decisions

| ID | Decision | Who |
| --- | --- | --- |
| D-1 | The moves of section 3, at round seven's level of movement | Owner, 23 December 2026 |
| D-2 | An alert's words in one speech bubble in place of the card, with the move | Owner, 23 December 2026 |
| D-3 | The time left as a thin line, over a circle and a ring around Hyper | Owner, 23 December 2026, by button |
| D-4 | Coffee, magnifying glass, sign and book; for 0.4, only the headphones | Owner, 23 December 2026, by button |
| D-5 | An alert that comes during a dictation rises after it, if it still applies | Owner, 23 December 2026, by button |
| D-6 | The sign only when something is stopped and he was not looking at it | Owner, 23 December 2026, by button |
| D-7 | The dot drops when something he asked for fails, dictations included | Owner, 23 December 2026, by button |
| D-8 | Changes to earlier decisions: "nothing else moves while it waits" (391 D-13, R-46), the shake on error, Hyper still while dragged, "never a pointer or tail" (391 R-10, U-8) for the bubble only, the mark's kinds and moment (391 R-12, D-16), and 391 R-47 as in section 5 | Owner, 23 December 2026, with the spec |
| D-9 | Defaults: the party needs three done; 4 rare moves a day; 10 minutes to sleep; the bubble goes along when Hyper is dragged; the time first in an alert's title; what plays with the panel open; the order of importance, and that a move missed is not replayed; no switch to turn moves off; typing starts after 3 s; the red "!" only on faults; no rare moves in full screen, Low Power Mode or a transcribed meeting; sharing a window is not detected | Owner, 23 December 2026, with the spec; the main ones were named in the question, the rest are here |
| D-11 | In full screen, alerts move and speak; mail and new to-dos only leave their mark | Owner, 23 December 2026, by button |
| D-10 | The speech bubble is a small native window | Owner, 23 December 2026, with the spec; slice 0 can overturn it |
| D-12 | Changes for spec 1291: R-20 (Later only for to-dos), R-20a, R-21a, R-22, R-23a and R-33a, the hint line of R-23 (Esc closes, it never meant later), a move once per serial (section 5), AC-15 and AC-21 | Owner, 23 December 2026, by approving spec 1291, whose section 7 asks for them; what Later and Esc do was in the question, the rest was not named in it |

## 12. Design review

23 December 2026, on the first version, each in a clean context by a general agent that followed the project's gate file. All must-fix findings are answered above.

| Pass | Answer | What changed |
| --- | --- | --- |
| Architect | CHANGE FIRST | Work has its own command, so it cannot replace the recording pill. Time left driven by events. What happens during a drag, per command. The bubble's serial, keys and updates. States come back after a move. Limits from a measured spread. The bubble waits for spec 1192 slice 3 |
| Critic | FIX FIRST | The cost check is a job that can go red. Key-down measured mid-move, asleep and at the first bubble. The magnifying glass waits for Chat's search. An exact event and a criterion for every move. Locked screen, full screen, Low Power Mode. AC-13 and AC-14 prove the move itself |
| Design | DIFFERS | The bubble on the tokens, one outline with its tail, the hint line, the time first, the tooltip. Letter, confetti and dot inside the window. Still poses corrected. The page was redrawn |

A fresh critic read the second version and answered FIX FIRST, with ten findings: signals Swift lacked for lock, use and rare moves, two alerts of one rank, an alert during a drag, and slices whose criteria needed later ones. All ten are answered above.

A third critic, also fresh, read only those answers and what they touch: FIX FIRST, eight findings, none of which changes what the owner approved. Answered above: one owner for an alert during a drag, a move once per serial, what `PresenceEvent` lacks, a Rust test for the new signals, no moment of the mark in full screen, criteria moved to the slice that can prove them, and new things in Today counted one by one. A fourth, on those edits: FIX FIRST, five findings, again none that changes what the owner approved. Answered above: the awake signal and its tests come in slice 1, full screen can be set and really tried in the tests, one thing counts once, an alert that crosses the start of a drag, and sleep at two edges. The same critic read those answers and said MERGE.

Not taken: moving the swing and the pull to a second spec (critic, optional). They stay as the last slices, so nothing waits for them.
