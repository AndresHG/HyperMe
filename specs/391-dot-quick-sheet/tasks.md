# The bubble and the quick sheet: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, and passes fmt,
clippy and tests before it merges. Everything sat behind the 0.2 preview switch, with a test for each
state, until it was removed (#497, 4 December 2026). Slices tied to a question (QS-n) follow the owner's answers of 2 December 2026; slice 9
follows the owner's QS-11 answer (B, the logo pill) and slice 6b his QS-12 answer (the bubble stays
and the pill opens beside it), both of 2 December 2026 (amended 4 December 2026: see the note below).
Rewritten the same day for the native Swift bubble (D-8): slice 1 is now the Swift skeleton.

**PR 405** (the first slice 1, on hold at 5b5c697). Recommended: **cut it, then merge it**. Keep
what the sheet and the native bubble still need: the decision module, the menu without
activation, `show_hint`'s single lock, the grip's local event monitor and resize loop, the
non-resizable pill panel, the spike's numbers and its debug-only harness. Remove the bead's
tracking area, press hit-test and window drag, and the page's hover capsule. Rejected: closing it
(loses the sheet's resize work and the evidence); merging it whole (lands code slice 1b deletes at
once); keeping it as the macOS fallback (the fallback, if ever needed, is a native bubble in Rust
with the same interface, not the bead in the pill's page). Details in design.md, "What happens to
PR 405".

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 | **Swift bubble skeleton, build and CI.** First prove a clean link on Xcode 27.1 (`llvm-tools`, design.md). The `HyperMeBubble` Swift package (static), `hyperme-platform`'s `build.rs` linking it with `swift-rs`'s `SwiftLinker` when `CARGO_CFG_TARGET_OS` is macOS and failing if the `hm_bubble_*` symbols are not global, the C interface of design.md (commands in through `MainThreadMarker` wrappers, events out through one callback that only queues and catches panics), the non-activating, never-key, non-resizable panel at the saved place drawing a plain placeholder in a 60 pt cell (22 pt until the owner found it far too small, 3 December 2026), the `Bubble` trait with the native and web-bead implementations, preview off creates nothing. So the owner never sees two bubbles or a dead click: with the native bubble the pill's page draws no bead at rest and its empty panel stays on screen, letting clicks through (amended 3 December 2026: ordered out, the first pill frame was slower than 0.1, R-50); until slice 6b places them beside it, the pill and cards open with the merged `Growth::Beside` rule (above a bottom-edge bubble, 8 pt away), so they never cover it; nothing is sent to the bubble between key-down and recording start; a click keeps the 0.1 branch (Settings → General) until slice 3. CI adds `llvm-tools`, the macOS job builds the package and runs `swift test`, the Linux job builds without it | AC-1 (native part), AC-2, AC-20 (flags, events, commands), AC-21 (click), AC-22 (Linux build, no bubble call before recording) | M | none |
| 1a | **Native drag and the owner's gate.** Past 4 pt the window server drags the bubble (amended 3 December 2026: Swift's own tracking loop felt slow to the owner), one drag started and one drag ended per drag, commands during a drag applied after it; drag end placed where let go (snapping is slice 6). **Measured on the owner's Mac before 1 and 1a merge** (one test copy, stopped by pid): idle footprint and CPU against the 0.1 bead, drag lag at the display's rate against R-33, focus at each gesture and 300 ms later with TextEdit in front, key-down to recording and to the pill's first frame against 0.1 | AC-20 (click and drag), AC-21 (drag end), AC-23 | M | 1 |
| 1b | **Hover and menu on the native bubble.** PR 405's decision module (as cut and merged) fed by the native events: the 400 ms label drawn by Swift with Rust's text, the menu shown at the reported point without activating the app, no lock held while the menu runs | AC-1, AC-3 (hover and menu half), AC-21 (right-click) | S | 1a, PR 405 cut and merged |
| 2a | Geometry in `hyperme-core` (pure). **Merged**, PR 397 | AC-4 (geometry half), AC-18 (geometry) | S | done |
| 2 | Sheet data (D-7): each tab reads the data Home's pages already load (Today's blocks and next event, the chat thread, History's page) with a limit; one small waiting-items read shared with Home's Home page; counts, empty lines and the opening tab as pure functions; no network | AC-5, AC-6, AC-7 | S | none (parallel to 1) |
| 3 | The sheet on screen, in the pill's panel beside the native bubble. First, move Home's task rows, next-event line, chat thread and history rows into shared pieces that Home and the pill's page both use, with Home's screenshots unchanged (AC-19); then `View.kind = "sheet"`, one resize (saved size, fitted) then the spring, the sheet 8 pt beyond the bubble's own panel, a click event from the bubble closing it (R-43), `Sheet.svelte` with the four tabs from the tokens, the card-keys tap extended (↑, ↓, ⌘1 to ⌘4, ⌘↑), close causes with the click-outside monitor, mark done with ⌘Z, pop-out targets including Chat by thread id, screenshots | AC-8, AC-10, AC-11, AC-15 (sheet images), AC-19 | M | 1, 2, 2a |
| 3b | **Moved to 0.2.1** (owner, 7 December 2026, by button: "No, do it in 0.2.1: 0.2 is ready with the fixed-size panel; resizing comes with the feedback round."). Resizing the sheet: the grip drawn in its corner, PR 405's local event monitor and tracking loop on the pill's panel (from the cut PR 405), the "press ended" message, saved size and double-click reset, only the grip resizes (the spike found no resize cursor while another app is in front), live reflow as the owner chose | AC-2 (resize), AC-15 (sizes, grip corners), AC-18 | M | 3, PR 405 cut and merged |
| 4 | The ask box: the pill's panel becomes key only when the box is clicked (spike (a), else (b) in design.md), typed text through the command router, dictation into the box, Esc gives the keyboard back | AC-3 (ask half), AC-9 | M | 3 |
| 5 | Ring and pop-ups: ring state with emitters for each waiting source, cleared per R-13, sent to the native bubble as `ring(on, breathe)` and, on Hyper, `set_waiting(kind)` (D-16, amended 5 December 2026), and to Home's dot from the same state (Home's dot left to issue 536); which events pop a card and which only ring | AC-12, AC-14 (including cards held while the sheet is open, R-53) | S | 1, 3 |
| 6 | Moving the bubble (QS-3): drag end snapped through `geometry::snap` and glided into place, the saved place and edge per screen arrangement, `screens_changed` re-placing it, every card and the sheet grown from the bubble's edge, Reset position | AC-4, AC-15 (top-edge image), AC-21 (screen change) | M | 1a, 2a, 3 |
| 6b | Pill and cards beside the bubble (QS-12): `Growth::Alongside` in `hyperme_core::geometry` with tests for every edge, both ties and corners on both usable areas; the pill's panel framed from it; the pill's page sliding the pill out from the bubble's side and back; `activity(listening | working | idle)` sent from `show_statuses` after the Recording status, so the recorder never waits; look B's listening and working states drawn in Swift (amended 4 December 2026: see the note below) | AC-4 (pill and cards), AC-20 (listening, working), AC-22 | M | 1, 2a |
| 7 | Answer to thread: "Open in Chat ⌘O" on every answer card, ⌘O by thread id | AC-13 | S | none (can land first) |
| 8 | Shortcut: the quick-sheet shortcut in Settings → Shortcuts with a clash check, ⌥Space by default, or None (QS-4, changed 4 December 2026), opening with the cursor in the ask box | AC-17 | S | 4 |
| 9 | The look (QS-11, B the logo pill): drawn with Core Animation at rest, hovered (started by a label), ringed, with the sheet open, light and dark, Reduce motion; reference images; `geometry::CELL` becomes a width and height (look B plus room for its ring and listening trails), and R-39's, AC-18's and AC-4's beside figures recomputed in their tests (amended 4 December 2026: see the note below) | AC-18 (new cell), AC-4 (beside frames with the new cell), AC-20 (images, no animation at rest) | S | 1, 6, 6b |
| 10 | Live check on the owner's Mac: AC-3 in full, 20 clicks to first frame, a 30 s drag, a 10 s resize, idle footprint and CPU with the native bubble, the ring and the sheet, the bubble and pill together over 20 dictations; numbers to `docs/results/` | AC-3, AC-16, AC-23 (again, with everything in) | S | 1 to 9 |

Slice 4's leftover, the ask box's microphone (R-16, D-17 3A; the owner's "Only once it works",
5 December 2026): drawn and wired in one pull request (`feat/391-ask-box-mic`). A click puts the
cursor in the box and sends the hotkey's own key-down into the engine (`runtime::ask_mic`); a
second click sends the key-up; Esc cancels. A dictation the microphone started is the box's
(`sheet_panel::box_latch`), so its words land in the box or, with the sheet gone, are only copied;
the sheet going while it listens ends it. Left: the owner's live check and the style
coordinator's look at it.

Slice 3's first pull request (#425) checks AC-19 by pixels for the task row, meeting line, chat
turn and dictation text. The Waiting tab's row (`app/web/src/lib/pieces/WaitingRow.svelte`) has no
twin in Home yet: it joins that check when Home's Home page lists the waiting items
(`home_waiting`) with the same piece.

Slice 3's second pull request (#445) wires the sheet to the native bubble. Until slice 3b saves a
size, the sheet opens at the default 420 × 520 pt fitted to the room (R-41). A card that would
rise on its own while the sheet is open still replaces it; holding it back is slice 5 (R-53).

Slices 6b and 9 with Hyper (4 December 2026; spec D-12 to D-15). The logo pill (QS-11) is replaced
by Hyper:

- PR 469 delivered Hyper's look in `Hyper.swift`: more volume, no feet, the done and error looks,
  the dot circling the head while working, the poses for the open sheet in each direction, and
  Reduce motion.
- PR 483 put Hyper in the real bubble, delivering 6b's listening and working states and most of
  9: the bubble draws its state through Hyper; the dot is red while dictating; Hyper is built on
  first show; nothing runs while hidden; reference renders were at the 60 pt cell then; the owner's
  gate at 60 pt is in `docs/results/2026-12-04-hyper-gate-60.md`. It wired the open sheet with
  Hyper presenting it straight up, since Rust sent no side yet.
- PR 487 sends the sheet's side with the sheet-open command, so Hyper presents the sheet where it
  opens (R-54); PR 504 made the cell 96 pt (D-15) and recorded the bubble's references at 96 pt,
  with the sheet open up and to the left and below; the gate at 96 pt is in `docs/results/2026-12-05-hyper-gate-96.md`.
- Still open for the look:
  - the mark's look (D-16, the amber mark with an icon): drawn by PR 534 and wired by PR 535
    (`setWaitingMark` on every draw, `playWaitingMoment` when the ring turns on with breathe); the
    ring placeholder is no longer drawn on Hyper;
  - the hover label's look (as #456 left it);
  - the ask box's look;
  - the two sets of bars while dictating (Hyper's pill and the web pill beside it), which the
    owner found "a bit weird" on 5 December 2026: PR 506 proposes that while Hyper shows the web
    pill draws neither the recording look nor the plain working look, only states with words or
    buttons and cards (R-48 and AC-22 proposed, waiting for the owner; `pill::change_with`).
    Hands-free is Hyper's own since 5 December 2026 (owner: "when I do the double FN. It only
    works on the old pill. The new pill doesn't work. We should. You can also ask the style
    coordinator to create the style for this or create it yourself. Just mimic, like just copying
    what we have. But yes, we definitely need to fix this."): Hyper's pill shows the web pill's ✕
    and ✓ (R-7, R-51 amended), and while Hyper shows the web pill shows no hands-free view and
    gets no level (PR 515). Left: the style coordinator's review of the look, and the owner's live
    check (double Fn, ✕ cancels, ✓ pastes, hover);
  - measured at 96 pt on 5 December 2026 (`docs/results/2026-12-05-hyper-gate-96.md`); the owner's review of it.

Deferred from the reviews of #446, each to a later slice or an issue:

- The sheet's exit: it closes at once instead of shrinking back into the bubble (R-26).
- A click in HyperMe's own windows (Home, Settings) does not close the sheet: the bubble's monitor
  sees only presses in other apps.
- A pill page that dies while the sheet is open leaves Rust thinking it is open until a close
  cause comes; an optional `sheet_drawn` acknowledgement would catch it.
- Open question: a dictation hotkey chord that uses ⌘1 to ⌘4, ⌘↑, ↵ or Esc would meet the sheet's
  keys while it is open.

Slices 1, 2 and 7 can start in parallel. Slices 1 and 1a carry the owner's gate: memory and
smoothness of the native bubble measured before they merge (slice 1 must not merge before 1a's numbers are in; they merge together). Slice 7 alone already answers the owner's first ask
(getting from an answer to its thread) and is the smallest.
