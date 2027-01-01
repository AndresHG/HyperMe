# Hyper, the panel and the look

## What it is

Everything the user sees outside Home: Hyper (the native bubble at the bottom of the screen), the
pill, the cards, the quick sheet and the big panel beside Hyper; and the look of every page, the
design system. On the Mac the bubble is a native Swift piece
(`crates/hyperme-platform/swift/HyperMeBubble`); everything else is Rust and web pages. The
design gate (`.claude/agents/design.md`) reads this file's rules.

Not here: what a card or a page does, which belongs to the theme of its feature.

## Decisions

- One shape at the bottom centre: dot, pill, card and quick sheet ([UX](../UX.md)).
- A draggable bubble and a resizable sheet; the bubble is native Swift (owner, 2 December 2026,
  "Approve, start building", [spec 391](../../specs/391-dot-quick-sheet/spec.md), D-8).
- The quick panel becomes native Swift, a child window of Hyper's, and moves with it on a drag;
  Home stays web (owner, 17 December 2026, [#1049](https://github.com/AndresHG/hyperme/issues/1049)).
  The owner approved [spec 1049](../../specs/1049-quick-panel-native/spec.md) on 17 December 2026,
  with one To do tab in place of Today and Waiting,
  with its scope rule ("glance and act on one thing in the panel; compose, configure, browse, edit
  and review in Home") and mockups in `docs/ux/quick-panel-native/`.
  Slice 0 (18 December 2026, [results](../results/2026-12-18-quick-panel-slice-0.md)), on the
  macOS 26 runner: the child window follows Hyper's window-server drag in the same frame, and can be
  re-framed mid-drag to the point when placed from Hyper's frame as AppKit holds it
  (`hyper.frame`); placed from press plus pointer or the window server it held the gap to AppKit's
  frame (2 to 7 pt). Slice 1 builds the child-window path; whether the hide-and-show fallback is
  needed waits for the owner's run B. Linking SwiftUI costs under 0.1 MB at rest, so 7.3 allows
  it, with AppKit still the default.
  It is the quick panel for everyone from 0.3.5; `HYPERME_NATIVE_PANEL=0` at launch is the way back
  to the web one until 0.5.1 removes both ([#1379](https://github.com/AndresHG/hyperme/issues/1379)).
  Who owns whether the panel is open: `PANEL` in `quick_panel.rs`, by the view's generation; a
  close touches only an older opening, and its commands are queued with that state held, so the
  window follows in order ([#1271](https://github.com/AndresHG/hyperme/issues/1271)). A new way to
  open or close goes through `open_in` and `close_in`, and what ends a fade early through
  `make_way_in`, under the same lock.
  ⌥Space is heard by the listen-only tap, as before, and held back from the app in front by a shared
  `RegisterEventHotKey` beside it (`HeldChord`, started only in `global_keys.rs`). Both report each
  press, and `Presses` (`hotkey/mod.rs`) counts it once, matching macOS's report to the press the tap
  told of, up to 60 s before (1 s with secure input on): that report waits for the main thread, and its own time says when it
  was taken, not when the key was pressed. Both are needed, as a tap hears
  nothing in a password field, nor with a stale Input Monitoring grant
  ([#1493](https://github.com/AndresHG/hyperme/issues/1493)).
- Hyper, the companion, replaced the logo pill (spec 391, D-9;
  [research](../research/2026-12-03-companion-avatar.md)).
- The mail Draft opens in the panel beside Hyper, not as a card (owner, 6 December 2026: "Spec
  577 approved", [spec 577](../../specs/577-draft-in-sheet/spec.md)). Draft panel titles: he said
  yes on 8 December 2026 ([#652](https://github.com/AndresHG/hyperme/issues/652)).
- Svelte 5, TypeScript and Vite for the pages (approved 28 November 2026,
  [spec 257](../../specs/257-ui-framework/spec.md)).
- Hyper's moves, a speech bubble in place of the alert card, and a thin line for the time a card has left
  (owner, 23 December 2026, by button; [spec 1276](../../specs/1276-hyper-moves/spec.md), approved,
  [round seven](../ux/hyper-round-7.html)). Not chosen: following the pointer, a circle in the corner; a
  ring around Hyper is kept as an idea for work whose length is known.
- The logo is the speed pill (owner, 26 November 2026, `docs/brand/`).

## Rules

[DESIGN.md](../DESIGN.md) is the design system and a test holds every page to its tokens. These
rules came out of specs 391 and 577 and the look reviews, and are not in it yet
([#683](https://github.com/AndresHG/hyperme/issues/683) moves them there):

- **Motion moves with transform and opacity only, on the tokens** (owner, 21 December 2026,
  feedback item 49, [#1190](https://github.com/AndresHG/hyperme/issues/1190)): every transition
  and animation runs over `--duration` or `--duration-fast` with `--easing`, so Reduce motion
  stops it; no layout property (`left`, `width`, `height`, margins) is animated; a size that must
  change without a transform changes at once. Colour and shadow fades are allowed, on the same
  tokens. The black pill's capsule and the two bars that are Hyper's eyes change size as it opens
  (#1435), for the same reason as the first of these. Two named exceptions on the pages: the walkthrough's microphone level bars grow by `height`, on the
  tokens, because a scaled bar flattens its round ends and one drawn in parts shows seams while it
  moves (review of #1195; 24 small bars on a screen shown once); and a looping indicator (the busy
  dot) has no token for its period and stops under Reduce motion. The native quick panel has two
  more, from spec 1049 (5.1 to 5.3, approved 17 December): it closes in 140 ms, ease-in; and the grip's
  double-click springs the panel's size over `--duration`, at once with Reduce motion. The
  page checks `motion-*` in `app/ui-tests/pages.spec.mjs` hold the walkthrough, the shared
  controls and Chat's field to it; the pill's motion is rewritten by its own thread.
- **The big panel beside Hyper is drawn as the quick sheet** (`.sheet-frame`, dark scheme),
  never as a wider pill card. The native panel too: flat, with the sheet's tokens for the
  background, lines, fills and text, never the pill's (spec 1049, 7.3; default, 25 December 2026,
  owner may veto). On the sheet's grey the pill's raised colour is darker than the panel.
- **Opening the panel**: the frame is cut, then the sheet rises. No size morph between a card
  and the panel.
- **Every state keeps the same frame, header and bottom bar**; only the middle changes. A
  state's words sit at the top of the middle, on the text edge, never centred.
- **Waiting is still text, no spinner.** A failure is red text with Retry as the accent button.
  A disabled main button drops the accent.
- **Bottom bar order**: main, secondary, More, and a destructive button alone at the right.
  Text edge 16 pt, lines 20 pt.
- **Key hints sit in the note line** above the bottom bar, never inside a button, and leave by
  opacity; no button moves (spec 577). The quick sheet still puts key hints inside its buttons:
  an inconsistency not yet fixed ([#683](https://github.com/AndresHG/hyperme/issues/683)), not a pattern to copy.
- **Hyper waits alive**: breath, blink and a small movement every 20 to 60 s, the owner's
  choice of 4 December 2026 ("Breathe and blink", spec 391, D-13 and R-46). Nothing else moves
  while it waits, and nothing runs while it is hidden. With Reduce motion it holds a still pose
  and changes are by opacity only. The amber mark's moment plays once per arrival, never for
  something the user parked. Spec 1276 changes "nothing else moves" once it is built.
- **A sheet in Home holds the keyboard** (`lib/ui/Sheet.svelte`, [#662](https://github.com/AndresHG/hyperme/issues/662)):
  Tab and Shift+Tab go round the controls of the sheet on top only, buttons included, and focus
  that falls to the page goes back to the control in it that last had it. A page still gives
  each sheet its default control the focus when it opens.
- **A look is judged on a screenshot a machine made**, and the owner is shown looks in a
  batch, on real screenshots, after the design gate
  ([how we build](../research/2026-12-08-how-we-build.md), sections 3.1 and 3.3; the batch is
  the style coordinator's lesson from spec 577, where ten defaults were judged in one look).
- **The native panel's To do** (spec 1049 slice 3, to the approved mockups, frames A and C, and
  the design gate of 19 December 2026; `QuickPanel.swift`, `QuickPanelRows.swift`):
  - The header holds today's date in bold, written by Rust, and "Open in HyperMe ⌘↑" in the
    accent text colour, which does what ⌘↑ does. The tabs sit in a segmented track, with a tab's
    count inside its segment ([#1127](https://github.com/AndresHG/hyperme/issues/1127)), shown
    only when there is a number. Each segment is as wide as its name and a two-digit count, so
    no tab moves when a count comes or goes (section 5.8). A separator runs under the tabs and one above the ask box.
  - One title edge for every row: a task row has its done circle, then the source icon; the
    other rows leave the circle's slot empty and put their icon in the same column. A mail row's
    buttons start on the same edge.
  - The next event is a two-line card in the accent tint: the time large on the left, the title
    with "in 1 h 30 min" under it in the accent text colour, and Join on the right.
  - The GitHub offer sits in its row's note place, on the row's own line, never on a line under
    it. The row's title gives way before the question does; Rust sends the short question,
    still with the issue's number ("Close #350 in GitHub?", "Close ENG-42 in Linear?"), so it
    fits at 360 pt; the full question is its VoiceOver label and tooltip. The title always keeps
    one character and its "…", and about four ("Fix…") when there is room; on a narrow row the
    ⏎ hint goes first.
  - A task overdue or due today ("overdue", "due 16:00") has its note in `orangeText`; other
    notes stay secondary grey. Rust says which (`warn`); Swift never matches the words.
  - Retry shows on the red line only when To do could not be read; a failed action's line has
    none, and never says "try again". The red line is one line cut with "…", its whole text in
    the tooltip; its words are short enough to be whole at 360 pt. Under the rows when rows show;
    with no rows it sits, with Retry, where the empty line's words go, at the top of the middle.
  - Every state keeps the panel's frame, header and bottom bar: with rows, with nothing to do,
    and after a read that failed, the list's place keeps its height.
  - With no row drawn selected, the list sits at its top, so the event card is never cut under
    the separator. A jump to the selected row lands on a row's top edge: a row at the top is
    wholly shown or wholly hidden, never a sliver.
  - A waiting row shows Review alone on its right, with no note.
  - The main buttons (Join, Draft, Yes, Retry) fill with `accentStrong` under `onAccent`: white on
    `accent` is 4.35:1, below WCAG AA's 4.5:1 at 12 pt, and `accentStrong` gives 5.44:1. The
    web's main button still fills with `accent` at rest and `accentStrong` only when pressed, so
    the two differ until [#683](https://github.com/AndresHG/hyperme/issues/683) settles it.
  - Review is quiet text, not a raised button; Reply, ⋯ and Not now stay raised.
  - "+ n more in HyperMe · n done" is one quiet line on the rows' leading inset (the "·" only
    when both show), and "Click to choose" sits directly under the last row.

## Open questions

- Tab now moves between the buttons inside a sheet as well as its fields (#662, PR 705). It was
  shown to the owner by the General Coordinator on 8 December 2026 as default-and-veto; he has raised no objection so far. Calendar's j, k, t and d keys still act while Settings
  is open (an older gap, noted in PR 705).
- The native bubble has no off-screen snapshot test, so its look needs the owner's screen. The
  test rig is to add one ([#671](https://github.com/AndresHG/hyperme/issues/671)).
  Its choices are pure functions tested on fakes instead: Reset position's glide and what it
  forgets (only the place saved for this screen arrangement) are `native_bubble::reset_with`
  ([#587](https://github.com/AndresHG/hyperme/issues/587)).
- The look of Hyper's dictation pill is the owner's pick and holds the first listening frame
  step ([#573](https://github.com/AndresHG/hyperme/issues/573)).
  He chose to try the old black pill in Hyper's place (#1364, 24 December 2026); it is built, see below:
  [draft spec](../../specs/1364-black-pill/spec.md), [note](../research/2026-12-24-black-dictation-pill.md), [prototype](../ux/hyper-black-pill.html).
- On the [owner's feedback list](README.md#the-owners-feedback-list), started on 17 December 2026; an item gets its issue when its turn comes: tags
  for the kind of to-do, row buttons that move on hover, a stale "Show while idle" sentence,
  the amber mark's defaults.
- Open work: placement ([#600](https://github.com/AndresHG/hyperme/issues/600)), the
  resize grip ([#410](https://github.com/AndresHG/hyperme/issues/410)), card keys on other layouts ([#403](https://github.com/AndresHG/hyperme/issues/403), [#344](https://github.com/AndresHG/hyperme/issues/344)),
  spec 391 leftovers ([#465](https://github.com/AndresHG/hyperme/issues/465), [#406](https://github.com/AndresHG/hyperme/issues/406), [#503](https://github.com/AndresHG/hyperme/issues/503),
  [#530](https://github.com/AndresHG/hyperme/issues/530)).

- The black dictation pill (spec 1364, a try the owner asked for on 24 December 2026) draws a
  dictation while it records, in a window of its own over Hyper: `dictationLook` in `PillLook.swift`
  is `.black`, and `.glass` goes back to Hyper's own pill. Its width and place are
  `geometry::dictation_pill`. It comes and goes as «El visor», his choice of 27 December 2026
  (#1435): Hyper's visor grows into it and his eyes become two of its bars, in 180 ms
  (`PillVisor.swift`); with Reduce motion, a 120 ms fade. The app
  says the look once at start ("dictation look: black"), and the live checks assert that look
  (`live::black_pill_*`, `live::bubble_countdown`), so going back changes none of them.
- A Dictionary tab in the quick panel is only an idea (owner, 17 December 2026; spec 1049,
  section 13). The panel's tabs are To do, Chat and Dictations.

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| The bubble at rest | idle memory and CPU as the app's budgets | spec 391, R-50; `scripts/gate-391.sh` |
| Key-down to recording with the bubble | under 50 ms | spec 391, R-52 |

Gate results: `docs/results/2026-12-05-hyper-gate-96.md` and the files beside it. The web quick
panel's baseline, which spec 1049 R-18 to R-21 are held against:
`docs/results/2026-12-18-quick-panel-slice-0.md` (`scripts/quick-panel-spike.sh`). The
performance and fluidity review of feedback item 49 (21 December 2026) has the frames of the web
pages and the pill in headless WebKit, and the budgets again:
`docs/results/2026-12-21-perf-fluidity.md`. Its findings wait on the owner before any fix starts.

## Links

- Specs: [391 bubble and quick sheet](../../specs/391-dot-quick-sheet/spec.md) with its
  [design](../../specs/391-dot-quick-sheet/design.md), [577 draft in the sheet](../../specs/577-draft-in-sheet/spec.md),
  [257 UI framework](../../specs/257-ui-framework/spec.md).
- [DESIGN.md](../DESIGN.md), `app/web/src/lib/ui/tokens.css`, [UX.md](../UX.md), mockups in
  `docs/ux/`, page tests in `app/ui-tests`.
- Research: [bubble and Home](../research/2026-12-02-bubble-and-home.md).
