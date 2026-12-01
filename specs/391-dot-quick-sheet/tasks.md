# The bubble and the quick sheet: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, and passes fmt,
clippy and tests before it merges. Everything sits behind the 0.2 preview switch, with a test for
each state. No slice starts before the spec is approved and its questions answered; slices tied
to a question (QS-n) change with its answer. Issues are opened in the 0.2 milestone on approval.

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 | Spike, then bubble hooks: on the owner's Mac (one short test copy, stopped by pid) check that the panel's tracking area fires while another app is in front, that a window drag started from the bead and a context menu from the panel leave HyperMe inactive; then wire hover (R-3), right-click (R-5), the 0.1 branch unchanged with the preview off. If the spike fails, stop and bring design.md's option B to the owner | AC-1, AC-2, AC-3 (hover and menu half) | M | none |
| 2 | Sheet model in `hyperme-core`: `SheetView` per tab from the task store, calendar mirror, history, chats and waiting sources; counts; empty lines; opening tab; no network | AC-5, AC-6, AC-7 | M | none (parallel to 1) |
| 3 | The sheet on screen: `View.kind = "sheet"`, one resize then the spring, `Sheet.svelte` with the four tabs from the tokens, the card-keys tap extended (↑, ↓, ⌘1 to ⌘4, ⌘↑), close causes with the click-outside monitor, mark done with ⌘Z, pop-out targets including Chat by thread id, screenshots | AC-8, AC-10, AC-11, AC-15 (sheet images) | M | 1, 2 |
| 4 | The ask box: the panel becomes key only when the box is clicked (spike (a), else (b) in design.md), typed text through the command router, dictation into the box, Esc gives the keyboard back | AC-3 (ask half), AC-9 | M | 3 |
| 5 | Ring and pop-ups: ring state with emitters for each waiting source, cleared per R-13, Home's dot from the same state; which events pop a card and which only ring | AC-12, AC-14, AC-15 (bubble images) | S | 3 |
| 6 | Moving the bubble (QS-3): drag past 4 pt, snap, saved place per screen arrangement, every card and the sheet grown from the bubble's side, Reset position | AC-4, AC-15 (top-edge image) | M | 1, 3 |
| 7 | Answer to thread: "Open in Chat ⌘O" on every answer card, ⌘O by thread id | AC-13 | S | none (can land first) |
| 8 | Shortcut: the quick-sheet shortcut in Settings → Shortcuts with a clash check, default per QS-4, opening with the cursor in the ask box | AC-17 | S | 4 |
| 9 | Live check on the owner's Mac: AC-3 in full, 20 clicks to first frame, a 30 s drag, idle footprint and CPU with the bubble, the ring and the sheet; numbers to `docs/results/` | AC-3, AC-16 | S | 3 to 8 |

Slices 1, 2 and 7 can start in parallel once the spec is approved. Slice 7 alone already answers
the owner's first ask (getting from an answer to its thread) and is the smallest.
