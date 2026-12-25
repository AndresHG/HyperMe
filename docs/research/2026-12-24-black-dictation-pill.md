# Hyper as the old black pill while dictating (24 December 2026)

Design input for [#1364](https://github.com/AndresHG/hyperme/issues/1364). Nothing here is built; the draft
spec is [`specs/1364-black-pill/spec.md`](../../specs/1364-black-pill/spec.md), and where the two differ the spec holds. The
owner chose the black pill, as a try, on 24 December 2026 (section 2). The prototype is
[`docs/ux/hyper-black-pill.html`](../ux/hyper-black-pill.html); its pictures are in
[`docs/ux/hyper-black-pill/`](../ux/hyper-black-pill/). The code was read at `b7b5aca`. The app was not
built or run, so every cost below is either an older measurement, with its source, or marked as not
measured.

**After the design reviews** (24 December 2026) the first version is simpler than this note:

- The change is a 120 ms fade for everybody. **The opening from Hyper's body, in the prototype and in
  `turning.png`, is a picture of a later step, if the owner keeps the black pill.**
- With anything open beside Hyper the pill is 96 pt wide, on every side. It does not slide away from it.
- `HyperLayer` is not refactored: only the ✕ and ✓, the digits' outline and the press rule are shared.
- After hands-free the pill's window stays, empty, for 0.4 s, so the second click of a double click never
  reaches the app under it.
- Way 3 is not timed, and the rule of section 5 is replaced by the spec's section 7.

**The ask** (owner, 6 December 2026): "the old one, the black one with red on the left and then white
bars", and the hands-free pill "a bit wider, just slightly". One pill while dictating stays (D-18,
5 December 2026): Hyper becomes the pill.

## 1. What changes for the user

| Moment | Today | Black pill |
| --- | --- | --- |
| Holding the key | White and violet pill, about 83 pt wide, violet bars | Black, 120 pt, flat red dot at the left, eleven white bars |
| Hands-free | The same 83 pt, seven bars | 140 pt, 10 more on each side; ✕, eleven bars, ✓ on its green wash |
| Last 10 seconds | Violet digits in place of the bars | White digits in place of the bars |
| Working, done, error | Hyper stands | The same in version A; see section 2 |
| Height | 32 pt | 32 pt, at the same height on the screen |

- **Which way it grows.** From Hyper's middle, the same to both sides, away from the edges. Hyper's 96 pt window and saved
  place do not change. The pill sticks out of that window by 12 pt a side when held and 22 pt hands-free.
- **At a side edge** it slides to stay 12 pt inside the screen. Hyper's own window already sits on that
  line, so the end at the edge stays still and only the other end moves.
- **With the panel open at Hyper's side**, it stays 8 pt from the panel and grows away from it. In a
  corner or on a side edge the room is exactly 96 pt, so there the pill is 96 pt wide, with seven bars when
  held and five hands-free. A panel above or below Hyper changes nothing.
- **The change, as the prototype draws it (the later step),** takes 180 ms (`--duration`). The first frame already has the black pill, as wide as
  Hyper's body, and flat bars; Hyper's dot turns red in the same frame. The pill opens to its width while
  Hyper fades under it. The pill's own red dot fades in once the opening edge has passed it, so it is never
  cut. Coming back is the reverse.
- **Reduce motion:** nothing grows. The pill fades in over 120 ms, and out the same way.
- **Dark backgrounds:** the black pill has only a faint line round it, as the old one had. It stands out
  less there than today's white one. `states.png` shows both. The white bars and the red dot carry it.

## 2. What is decided and what is default

**The first choice: the look. Decided.** There were two: the black pill, or today's white and violet pill a
little wider in hands-free. The owner chose the black pill (24 December 2026, relayed by the coordinator):
Hyper turns into it in its own place, near a screen edge too, never at the centre of the screen, with the old
widths of 120 and 140 pt. He is not sure of the place and calls it a try, so colours, widths, bars and place
must be easy to change or take back.

**The second: what shows between letting go and the text.** He did not speak about it. A is the default, and
he can veto it:

- **A. Hyper gets up at once.** It looks up and the dot circles, as today. It tells the user at
  once that it stopped listening, it keeps the owner's choice of 4 December (D-12), and a state with words
  ("Still working") still has its usual place beside Hyper.
- **B. The black pill stays** until the text lands, with the old violet light running on a line. Closer to
  the old pill and one change less to look at, but Hyper's working look is lost for dictations, and a
  state with words needs a new place or must send the pill away first.

Also default and veto: the 96 pt pill beside an open window, and the quick fade as the change.

## 3. How to draw it

The pill is wider than Hyper's window, and a layer cannot draw outside its window. Four ways:

| Way | For | Against |
| --- | --- | --- |
| 1. The old web pill, moved over Hyper | It exists, with every state | **Left out.** Its panel also shows the states with words, the cards and the sheet beside Hyper, so it would jump between two places, and it cannot be over Hyper while it holds an open sheet or card |
| 2. Hyper's window always wider | One window; the pieces are already there | To slide at both edges it must reach 44 pt past the cell on each side, 184 pt in all. Hover, clicks, drag, glide, the saved place and the panel all take the window's frame as Hyper's cell today; each needs an offset. It hangs over the screen's edge |
| 3. Hyper's window widened at key-down | Nothing changes at rest | Resizes a window on the live path at every dictation, twice when it becomes hands-free. The window and what it holds must change in the same frame |
| **4. A small native window for the pill, over Hyper** | Hyper's window, clicks, drags, panel and cards stay as they are | One more window; its order-in time and memory are not measured |

**Recommended: 4**, with 2 as the fallback. It is a proposal to confirm with a short spike (section 5),
because no candidate has been timed with this look.

How it would work:

- **Reuse.** The bars, the digits, the ✕ and ✓, the voice level and the hit test move out of `HyperLayer`
  into one pill layer; they are not copied. Hyper's lying half (`Layout`'s `lie` values, the
  lying branch of `apply`) goes only once the owner keeps the try. Colours come from the generated `Tokens` (`pillBg`, `recording`, `pillHover`, `doneSoft`),
  sizes from `Pill.svelte` and `voice.ts`.
- **The bars** redraw once per level, at most 30 times a second, as now. The old ripple moves out one
  bar every 1/30 s, so each level can shift it by one bar with no timer.
- **Place.** One pure function in `hyperme_core::geometry` gives the pill's frame from Hyper's place, the
  screen, the width wanted and the open panel's frame. Rust sends it; Swift computes no geometry (R-47).
- **The window** is as big as the pill and no bigger, never key or main, at Hyper's level, and a child of
  Hyper's window. Its shadow is macOS's own, as the web pill's (`docs/DESIGN.md`, "Windows").
- **The growth** is inside a window that already has its final size: the capsule opens and what it holds
  stays in place. From held to hands-free the window takes its 140 pt first, then the capsule opens.
- **At rest** the window is ordered out. If the spike shows that ordering it in is too slow, it stays on
  screen, empty and letting clicks through, as the web pill's does (R-50).

What a wider pill does to the things around it, with way 4:

- **The mouse.** As today in what it does; only the area changes. Hyper's 96 pt window stays under the pill and
  takes its presses as now. The pill's window takes the mouse too, held and hands-free, and passes a press on to
  the same code. Held: a press does nothing, and does not reach the app under it. Hands-free: ✕ and ✓ act and
  take their hover colour; the rest does nothing. With the panel open, a click on Hyper closes the panel even
  during a dictation (`sheet_panel::on_click`); the pill does the same. The pill covers up to 44 pt more of the
  app under it than Hyper's window. The 0.4 s of quiet after a button stays, or the second click of a double
  click would open the panel. At rest the pill's window is out, or lets every click through.
- **Drags.** None: Hyper is not dragged while dictating (R-7). Hyper's window keeps its size, so the drop and
  the saved place do not change.
- **Panel.** A dictation into the panel's ask box runs with the panel open; that is why the pill stays 8 pt
  from it. The panel never moves.
- **Cards.** They are placed 8 pt from Hyper's cell, so on a side edge a card would lie under the pill if both
  showed. Alerts already wait for the dictation to end (spec 1276, R-22, not built). The spec must check every other
  card and state with words for the time the pill shows; with version B that time is longer.

## 4. Spec lines it would amend

- **Spec 391 R-51**, with D-11, D-12 and D-14 where they say the pill is "in its glass" with violet bars and
  Hyper's red dot. D-14's red stays. The text on the 83 pt pill, its seven bars and the ✓'s dark circle goes; D-19 (the ✕ in
  the dot's place) stays.
- **R-7:** same behaviour; the ✕ and ✓ are on the black pill.
- **`docs/DESIGN.md`, "Windows"**, "Only the pill may be transparent": it now also names the black pill's own
  native window, whose shape is the capsule Swift draws, with macOS's shadow.
- **R-46 and R-47:** the cell stays 96 pt; a line for the pill's own window, and its frame as a command from Rust.
- **R-48:** D-18 stays (one pill). Add the place of the pill, and its width beside an open panel.
- **R-50 and R-52:** the limits stay. The first frame is the black pill's first frame; #573's step in AC-23 can then be
  written.
- **Spec 1276 AC-1:** "only the pill's layers" becomes only the pill's window.
- **Spec 1192:** nothing. It moves the web pill, which shows no dictation while Hyper does.

It is size L: it is on the live dictation path and adds a window. It needs a spec, the architect and the critic
before code, and two reviews after.

## 5. What must be measured before it merges

The first proposal, kept for the record. The rule that holds is in the spec, section 7.

First a spike of ways 4 and 2 against today's pill: the same build, Mac and run, in mixed order. Way 3 is
tried only if both fail; way 1 is out (section 3).

The rule, proposed before any run:

1. Key-down to recording: not slower than today's pill in the same run beyond the spread between two runs of
   today's pill. The target is under 50 ms (R-52); the last gate read 53.5 ms median, a miss already accepted (D-10). In
   real use it is slower: 73 ms median over 47 dictations, none under 50
   (`docs/results/2026-12-21-perf-fluidity.md`, section 1).
2. Key-down to the pill's first frame: median no slower than 87.0 ms (R-50, D-21), and no more than one frame slower
   than today's pill in the same run. One frame is 8.3 ms, a 120 Hz screen's, whatever the screen of the run; the
   report writes down its refresh rate, which the older gates did not.
3. Idle memory: within 2 MB of today (R-34). Idle CPU: no difference beyond the spread (R-35).
4. CPU while listening: not above today's (0.712% in the gate of 5 December, made-up bars) beyond the spread.
5. No frame with an empty window, two pills, or neither Hyper nor the pill, in a capture of the change.
6. Among the ways that pass, the one that changes fewer existing rules wins.

`scripts/gate-391.sh` already times recording and Hyper's first listening frame and reads memory and CPU. The mark
must move to the frame that shows the black pill, not to the command that asks for it. The window server's
cost was not measured for Hyper either; the note with the results says so again if it still is not.

## 6. Proposed acceptance criteria

The first proposal. The spec's section 10 holds.

- **AC-1** Holding the key with Hyper shown: one black pill, 120 by 32 pt, with the red dot and eleven white
  bars, centred on Hyper; no web pill and no Hyper once the change ends.
- **AC-2** Hands-free: 140 pt, ✕ and ✓; each acts once, a double click does not open the panel, and a click
  elsewhere on the pill does nothing.
- **AC-3** The last 10 seconds show in place of the bars, held and hands-free, with no change of width.
- **AC-4** At every edge and corner the pill is 12 pt inside the screen and Hyper's window and saved place
  are the same before and after.
- **AC-5** With the panel open, at every place, the pill and the panel do not overlap, the panel does not move,
  and the words land in the ask box.
- **AC-6** While the key is held, a click on the pill does nothing, as today. The keyboard never leaves the
  user's app, hands-free included.
- **AC-7** Letting go, cancelling, and a second dictation started during the change each end with exactly one
  of Hyper or the pill.
- **AC-8** With Reduce motion nothing grows or moves; only opacity changes.
- **AC-9** Hidden or at rest, the pill has no animation and no timer.
- **AC-10** The limits of section 5 hold on the owner's Mac, with the numbers in `docs/results/`.
- **AC-11** VoiceOver finds "Cancel dictation" and "Done, paste" on the pill, at their place on screen.

Checks: geometry by unit tests; the look by the native test images (`HyperReferences`), replaced and approved;
AC-2 and AC-4 to AC-7 by live checks (`scripts/rig-live.sh`).

## 7. Open risks

- **Two windows may not change in the same frame.** Then Hyper goes before the pill comes, or both show. The pill
  opens over Hyper, which should hide a frame of difference; the spike must show it.
- **Order.** The pill, the panel and Hyper are three windows of one family. The pill must stay above Hyper
  after a panel opens, a change of Space and full screen.
- **Shadow.** macOS makes the shadow from what the window shows, and it can lag while the capsule opens.
- **A screen removed, or another scale**, while dictating: the pill must follow Hyper or go with it.
- **Quick taps.** A dictation of under 180 ms reverses the change half way. It must turn back from where it
  is, not jump.
- **Prototype limits.** It is a drawing in a browser: the shadow is imitated, the voice is made up and its
  timing proves nothing about the app.
