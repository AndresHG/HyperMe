# The bubble and the quick sheet: reaching HyperMe from the dot

**Status:** approved by the owner, 2 December 2026 ("Approve, start building"). He answered QS-1
to QS-10 the same day (below), and later that day chose that the sheet is built from the Home
app's own pieces (D-7, R-44; [research](../../docs/research/2026-12-02-bubble-and-home.md)).
Later still that day he chose that on the Mac the bubble is a native Swift piece, and everything
else stays in Rust and the current interface (D-8, replacing QS-8's outcome and D-2). This
amendment records that choice; he answered its two new questions the same day: the logo pill for
the look (QS-11) and a bubble that stays while the pill opens beside it (QS-12). He read and approved the amended spec on 2 December 2026, after seeing
the bubble-and-pill mockup ("Approve, start building", relayed by the 0.2 coordinator and
confirmed by him directly): R-45 to R-53, AC-20 to AC-23 and the rewritten slices are approved.
Amended on 3 December 2026 by slices 1 and 1a (PR 413), for what the skeleton and the gate
taught: the native bubble's cell is 60 pt (R-9, R-46; the owner, after dragging the skeleton:
"the bubble that I'm moving, it's extremely small and also like how it moves, feel like flacky,
like slow following my drag", relayed by the 0.2 coordinator, who said he wants a big animated orb
of about 56 to 64 pt); the window server drags the bubble (R-47, design.md; the same words); the
pill's empty panel stays on screen at rest (R-50; the gate measured the first frame); and the
bubble sits under the Dock and the menu bar (R-45; review of PR 413). The look itself is being
redesigned, so QS-11's answer stands until that work replaces it.
Amended on 4 December 2026 for Hyper's look, from the owner's own words (D-12 to D-15; R-35, R-46,
R-51, the new R-54 and AC-20). Hyper, the companion, replaces QS-11's logo pill (D-9).
Amended on 5 December 2026 for the mark when something waits (D-16, R-12), for the owner's
three picks after his hands-on checks of that day (D-18 to D-20: one pill, the ✕, straight up),
and when slice 5 agreed the waiting command (R-12, R-47).
Amended on 6 December 2026 for R-50's first frame, measured on the frame that shows the
dictation, Hyper's while Hyper draws it (D-21).
Amended by spec 1364 (the black dictation pill, a try the owner asked for on 24 December 2026): R-7,
R-46 to R-48, R-50 to R-52, D-11, D-12, D-14, D-21 and AC-20.
**Issue:** [#391](https://github.com/AndresHG/hyperme/issues/391). **Size:** L (a new surface,
new pointer and keyboard behaviour, a change to what a click on the dot does, and a change to
where the dot lives). **Version:** 0.2 ([RELEASES.md](../../docs/RELEASES.md)), behind
the "0.2 preview" switch ([plan](../../docs/plans/2026-11-29-v0-2.md)); the 0.2 preview switch was removed on 4 December 2026 (owner: "the default code should be 0.2"), so on the
Mac the native bubble is always created.
**Traces to:** [PRD](../../docs/PRD.md) 7 (the dot and the quick sheet, P0, U-8 and U-10),
principle 6 (never take focus); [UX.md](../../docs/UX.md) "One shape that grows", "The quick
sheet", "Alerts", "The dot at rest" and decisions U-8, U-10, U-13; spec
[271](../271-chat/spec.md) (answer card, Chat, follow-ups; its non-goal "the quick sheet's Ask
field" is taken up here); spec [92](../92-daily-tasks/spec.md) (Today, morning card, nudges,
R-14, R-21 to R-23, R-36; slice 8's "Today row in the quick sheet"); spec
[27](../27-voice-commands/spec.md) (the command router and its cards); spec
[98](../98-home-window/spec.md) (Home targets, R-6); spec [166](../166-gmail-approvals/spec.md)
(connectors that need an OK).
**Design:** [design.md](design.md), with the native-or-web question answered.
**Slices:** [tasks.md](tasks.md).
**Mockups:** [docs/ux/quick-sheet-0-2.svg](../../docs/ux/quick-sheet-0-2.svg) (the sheet, its
tabs, the bubble's states, hover, right-click and moving it),
[docs/ux/native-bubble-looks.svg](../../docs/ux/native-bubble-looks.svg) (three looks for the
native bubble, QS-11),
[docs/ux/native-bubble-and-pill.svg](../../docs/ux/native-bubble-and-pill.svg) (the bubble with the
pill and a card beside it, QS-12), [docs/ux/hyper.html](../../docs/ux/hyper.html) and
[docs/ux/hyper-round-5.html](../../docs/ux/hyper-round-5.html) (Hyper, D-12) and
[docs/ux/answer-to-thread.svg](../../docs/ux/answer-to-thread.svg) (a spoken question, its card,
and the way into the thread).

## Problem

The owner said on 2 December 2026 that he likes the small bubble at the bottom but does not know
how he reaches things from it: the thread of a question he asked, his daily tasks, what he has
today and what is next, the to-do list. He wants it in 0.2. He asked for an opinion, not a
transcription of earlier ideas: Swift or not, whether the bubble should be draggable, whether
things pop up from it, whether there is an alert mark, and how chats, tasks and commands are
reached, with 0.3 (email) already being built.

He also shared a picture of another app he uses, as an idea of how the bubble could work, "not
the interface we have, because we have a very cool interface now, but the idea of the bubble and
the idea of how to interact with HyperMe". What it shows, in words only (the picture holds his
work data and stays out of the repository): a round bubble he can drag anywhere, always in front,
built natively; a click opens a large dark panel above it with tabs (a chat, "needs you" with a
count, a to-do list with a count, meetings, dictation), a running thread of the assistant's
messages, cards of things that need him with Open, Ask and Mark done, one message box with a
microphone at the bottom of every tab, and a button to pop out to a full window.

What exists today (full list with `file:line` in [design.md](design.md), "What exists"):

- The **bead at rest** is built and on by default ("Show while idle", Settings → General): a still
  14 pt glass bead at the bottom centre of the main screen, drawn by the pill's own web view on
  the pill's non-activating panel. It cannot be moved.
- **A click on the bead opens Settings → General**, a stopgap. No quick sheet, hover, right-click,
  shortcut or dragging exist.
- The bead never shows that something waits: "something new in Today" lights a dot on Home's
  sidebar only.
- An **answer card** offers "More in Chat ⌘O" only past four lines; once the card has gone, the
  answer is reached only through the menu bar → Open HyperMe → Chat.
- **Today** is reached from the once-a-day morning card, from Home, or by asking "Hyper, what's on
  today?". Nothing lets the owner glance at it without opening Home.

## Goal

One rule: **talk with Fn, glance and pick up with a click, settle in Home.**

- Click the bubble (or press the shortcut) → a dark sheet rises from it with four tabs: **Today**
  (what is next and today's tasks), **Waiting** (what needs a yes, with its count), **Chat** (the
  latest thread, continued right there) and **Dictations** (the last few). One ask box sits at the
  bottom of every tab: type or hold Fn. **Open in HyperMe ⌘↑** pops out to the Home window at the
  same place. The app you were typing in keeps focus until you click into the ask box.
- After a spoken question the answer card always offers **Open in Chat ⌘O**, and the thread waits
  in the sheet's Chat tab.
- The sheet starts medium (420 by 520 pt); the owner drags its grip to any size he likes, and it
  keeps that size (QS-2).
- When something new needs the owner, the bubble's violet halo breathes three times and stays as
  a still ring (U-13) until he looks (on Hyper, the amber mark, D-16). Cards rise on their own only for the few things that cannot
  wait (R-30).
- The owner can drag the bubble anywhere; it stays where he lets it go (kept inside the screen;
  #590, it no longer snaps to the nearest edge), and the pill, cards and sheet grow from wherever
  it is (QS-3). It starts at the bottom centre.
- On the Mac the bubble is a small native piece: the HyperMe logo pill, bigger than today, with
  short effects (QS-11). It stays on screen while you dictate and shows it is listening, and the
  pill and its cards open beside it (QS-12). The pill, cards and sheet stay as built (D-8).
- With the 0.2 preview switch off, nothing changes from 0.1.

## Words used here

- **Bubble:** the dot at rest. Bubble, bead and dot are the same thing; the owner says bubble. On
  the Mac with the preview on it is the **native bubble** (R-45); with the preview off, and on Linux
  and Windows, it is today's 14 pt glass bead drawn by the pill's page (U-13 option B).
- **Native bubble:** the bubble drawn by a small Swift component in its own panel, inside
  HyperMe's own process (R-45 to R-53, D-8).
- **Hyper:** the companion the native bubble draws (D-12).
- **Quick sheet (the sheet):** the dark panel that rises from the bubble (U-10).
- **Ring:** the still violet ring on the bubble while something new waits; **halo:** its three
  slow breaths when something new arrives (U-13). On Hyper both become the amber mark with an icon
  for what waits (D-16); the bead on Linux and Windows keeps the violet ring.
- **Waiting item:** something that needs the owner's yes or answer before it goes on (R-17).
- **Sheet keys:** the sheet answers ↑, ↓, ↵, Esc and its ⌘ keys without taking focus, as cards do
  ("keys until you type", [UX.md](../../docs/UX.md) principle 2).
- **Ask box:** the one text field at the bottom of the sheet.
- **Grip:** the small diagonal lines in one corner of the sheet that resize it (R-38).
- **Usable area:** the screen's visible frame, without the menu bar and the Dock.

## Requirements

EARS form. "The app" is HyperMe on macOS. Every requirement except R-1 and R-37 applies only while
the 0.2 preview switch is on. Requirements marked *(QS-n)* follow the owner's answer to that
question (2 December 2026).

### The bubble

- R-1. While "Show while idle" is on and nothing else is shown, the app shall show the bubble, on
  every space and above full-screen apps, at the bottom centre of the main screen's usable area
  (with the preview on, where the owner put it, R-9). With the switch off it shows nothing at rest.
  With the preview on, on the Mac, the bubble is the native bubble (R-45). (Preview on or off.)
- R-2. The bubble shall never become the key window and never activate the app: a hover, click,
  right-click or drag on it leaves the app in front, its focused field and its selection as they
  were.
- R-3. When the pointer rests on the bubble for 400 ms, the app shall show a small label beside
  it (drawn by the native bubble, with text from Rust), "Hold Fn to talk · Click to open" (the user's own hotkey name in place of Fn); while
  something waits, "2 waiting · Click to see". The label goes when the pointer leaves.
- R-4. When the user clicks the bubble, the app shall open the quick sheet on the tab of R-14; a
  click on the bubble while the sheet is open closes it.
- R-5. When the user right-clicks (or Control-clicks) the bubble, the app shall show the menu-bar
  menu beside it, with the same items, without activating the app.
- R-6. When the user presses the quick-sheet shortcut, the app shall open the sheet with the
  cursor in the ask box, or close it if open, even while "Show while idle" is off. The shortcut is
  set in Settings → Shortcuts, with None to turn it off; ⌥Space by default (QS-4, changed by
  the owner on 4 December 2026). The app in front does not receive it (#1493; spec 1049, 5.4).
- R-7. While a dictation records or works, the bubble shall not respond to hover, click, drag or
  the shortcut: the pill is on screen (in its place with the 0.1 bead; beside the native bubble,
  R-48). *Amended 5 December 2026 (owner: "when I do the double FN. It only works on the old pill. The new pill doesn't work. We should. You can also ask the style coordinator to create the style for this or create it yourself. Just mimic, like just copying what we have. But yes, we definitely need to fix this."):* the one exception is
  hands-free (the Locked status): the ✕ and ✓ on Hyper's pill (R-51) take hover (their hover
  colours, no movement) and clicks; the rest of the bubble still ignores them, and it is never
  dragged. *Amended by spec 1364:* the ✕ and ✓ are on the black pill, in its window over Hyper, which takes
  every press on it; with the panel open, one beside the buttons closes the panel (its R-12).

### Moving the bubble *(QS-3)*

- R-8. When the user drags the bubble, it shall follow the pointer anywhere on any screen, with no
  lag behind the pointer, and a press shorter than 4 pt of movement counts as a click, not a drag.
- R-9. When the user lets go, the bubble shall stay where it was let go, on the screen under its
  centre (or the nearest screen, if it was let go off every screen), kept inside that screen's
  usable area: at least 12 pt in from every edge of it, so clear of the menu bar and the Dock. A
  bubble let go partly outside, or closer than 12 pt to an edge, glides (180 ms) the shortest way to
  the nearest place 12 pt in, keeping where it was let go along that edge; it is never pulled to an
  edge. A bubble let go fully inside gets one place command at the frame it was let go at, so
  nothing visibly moves. The app shall remember that place for that screen arrangement and use it
  after a restart. *Proposed, the coordinator's reading, not the owner's words, until he answers
  (#590 PR, "Owner to confirm"):* what opens from the bubble (R-10, R-48) takes its direction from
  the edge of the usable area nearest the bubble's centre (bottom on a tie with any other, then
  top, then left; so the dead centre of a landscape screen counts as the bottom, and on a portrait
  screen the nearest edge can be a side); the sheet is centred above the bubble only at the
  default bottom-centre place (D-20). With that screen gone, the bubble goes back to the main screen's bottom
  centre. *Amended 6 December 2026, #590 (owner, 5 December: "when I move Hyper, it automatically
  goes to the closest edge of the screen. I don't like that ... I would like to be able to put Hyper
  in the middle of the screen"; 6 December: "Stay where dropped"). It replaced: "glide (180 ms) to
  the nearest edge ... 12 pt in from that edge ... In a corner it snaps to the nearer of the two
  edges (bottom on a tie with a side, top on a tie with a side)".* Distances to the bubble in this spec are to its panel cell: the bubble plus the
  room its ring needs (`geometry::CELL`). The cell was 22 pt square around today's 14 pt bead; it
  is 96 pt since 4 December 2026 for the native bubble, which alone uses it (D-15, the owner: "Yes,
  96 pt"; 60 pt from 3 December), and the figures in R-39 and AC-18 are computed from it in
  `geometry`'s tests. A bubble wider than it is tall
  stays horizontal on every edge, and the 12 pt margins are measured to its cell's nearest side.
- R-10. The pill and every card shall grow from the bubble, away from the edge it is on (since
  #590, the edge of the usable area nearest it, R-9):
  up from the bottom edge, down from the top edge, right from the left edge, left from the right
  edge; centred on the bubble along that edge and slid along it only as far as needed to stay 12 pt
  inside the usable area. The pill and cards take the bubble's place with the 0.1 bead, as today;
  beside the native bubble they follow R-48 instead. The sheet leaves the bubble showing: it opens
  8 pt from the bubble, never over it. There is never a pointer or tail between them (U-8). Where
  the sheet opens is the owner's rule of 4 December 2026 ("Yes, that rule (Recommended)", which
  replaced "centred on the bubble along that edge" for the sheet): the sheet opens diagonally toward the screen's middle, beside Hyper's head: bottom right → up
  and left; bottom left → up and right; top right → down and left; top left → down and right; at
  the middle of an edge it goes up (or down), leaning to the side with more room; always fully on
  screen, never over Hyper. (His reason: Hyper usually sits at the bottom right, so a panel up and
  to the left does not block his view.) *The coordinator's reading, not the owner's words, for him
  to change after trying it on the install:* on the bottom or top edge the outer thirds
  are the corners, where the sheet sits beside the bubble toward the middle with their bottoms (or
  tops) level; in the middle third it goes straight up (or down), lined up with the bubble's side
  on the side with less room (the left on a tie, as at the top centre) and sliding along the edge
  only once that side meets the margin; on a side edge it sits beside the bubble toward the
  middle, rising from the lower half (the middle included) and dropping from the upper half. The
  side is sent to the native bubble with the sheet-open command, so Hyper can look at it (R-47).
  *Decided by the owner, 5 December 2026 ("Straight up", chosen from options after his hands-on checks of build 8ce53d9, D-20):* at the exact
  bottom centre (the default place, R-11) the sheet and the pill's cards open straight up,
  centred above Hyper, 8 pt from it, instead of leaning to the left. Every other place on an edge
  keeps the rule above, and the shape stays fully on screen.
- R-11. "Reset position" in the right-click menu and in Settings → General shall put the bubble
  back at the bottom centre.

### The ring and the halo

- R-12. When something arrives that the owner has not seen, the bubble shall show the violet halo,
  breathing three times (3.2 s each), then a still ring while anything unseen remains (U-13). No
  number on the bubble. "Something" is: a new item in Today (a task captured by voice, a task
  newly unblocked, an item from a sync; today's signal for Home's sidebar dot, spec 92 R-21), and
  each new waiting item of R-17. Spec 92 R-21 was amended on 5 December 2026 (owner, 5 December
  2026, picked "Since you last looked"): with no morning card today, a new item in Today is one
  that arrived after the last look at Today, or after Day start with no look yet, so the mark
  shows on weekends and before the card too.
  Amended 5 December 2026 (D-16): on Hyper (the native bubble) the halo and the ring are an amber
  mark with an icon for what waits (a task, a meeting, a connector, or something else), beside
  Hyper's head, with a short finite moment when something arrives during the run (the ring's
  breaths) and then still; what already waits when the bubble starts shows still, with no moment;
  still no number on the bubble. The bead on Linux and Windows keeps the violet halo and ring.
  Rust tells the bubble what waits with one more command of R-47, `hm_bubble_set_waiting(kind)`
  (agreed by the behaviour and style sides on 5 December 2026, slice 5): 0 nothing unseen waits, 1
  task (a task rolled over that asks keep, pick a day or drop; a new item in Today; a morning card
  or task nudge left unanswered, R-31), 2 meeting (a meeting nudge left unanswered or held, R-31,
  R-53), 3 a connector needs a yes (spec 166), 4 other (dictionary suggestions, proposals; 0.3
  mail drafts). When several are unseen, Rust sends the single most urgent kind: connector, then
  meeting, then task, then other. It sends the kind only when it changes, before the ring, and the
  ring (`ring(on, breathe)`) still carries the mark being on and the moment: breathe is true while
  anything that arrived during this run is unseen, item by item. The moment plays when breathe
  turns on: when something arrives and nothing that arrived earlier is still unseen. A more urgent
  arrival while it is already on only swaps the icon, with no moment; once what arrived has been
  seen, the next arrival plays it again, even if older items still wait (review of PR 535). On
  Hyper the mark's moment replaces the ring's breaths: the ring is not drawn (PR 535). Swift
  stores the kind and draws it; it decides nothing.
- R-13. The ring shall clear when everything unseen has been shown: Today's new items when the
  sheet's Today tab or Home's Home page is shown (which also clears their "new" marks, as Home
  does, spec 92 R-21), waiting items when the Waiting tab or Home's Home page is shown. Home's
  sidebar dot follows the same state.
  *Note (slice 5, review of PR 535):* until Home's Home page lists waiting items, showing it
  clears only Today's part, so a connector's OK is never cleared unseen. Since issue 536, Home's
  sidebar dot follows the whole mark: it stays on while a waiting item is unseen, until the
  Waiting tab is shown.

*Note:* while a meeting is recorded (0.4), the ring will be red and steady whatever else waits
(UX.md safety rule). Nothing in 0.2 sets it.

### The quick sheet

- R-14. The quick sheet shall open on **Waiting** when the ring is on, otherwise on the tab it was
  last closed on, and on **Today** the first time each day.
- R-15. The sheet shall open 420 pt wide and 520 pt tall the first time, then at the size the user
  left it (R-40) *(QS-2)*, dark in both appearances, with
  the pill's card radius and macOS's own shadow, and rise from the bubble with the one 180 ms
  spring (cross-fade with Reduce motion).
- R-16. The sheet shall show, top to bottom: a header with the date and **Open in HyperMe ⌘↑**;
  four tabs, each with its count when it has one (**Today 3**, **Waiting 2**, **Chat**,
  **Dictations**), switched by click or ⌘1 to ⌘4; the tab's content; and the ask box with its
  microphone.
- R-17. A waiting item in 0.2 shall be one of: a connector that needs the owner's OK (spec 166),
  tasks rolled over three times that ask keep, pick a day or drop (spec 92, R-14), dictionary
  suggestions to accept, and proposals the morning card counts (always none in 0.2: nothing makes a
proposal yet). 0.3 adds mail drafts.
- R-18. **Today** shall show the next calendar event today that has not ended (time, "in 12 min"
  when under an hour, a Join link when it has one; absent without a calendar), then today's open
  tasks, overdue and timed first, each with a box to mark it done (⌘Z undoes it while the sheet is
  open), then today's done tasks folded into one line ("3 done").
  Marking done a task mirrored from GitHub asks, in the sheet's note line, the question Home's
  Today asks ("Close … in GitHub too?") with **Yes ↵**: ↵ or Yes closes the issue there; any
  other key, a tab switch or closing the sheet leaves the offer unanswered and the issue open.
  Nothing is closed in GitHub without that yes, and the sheet never answers No for the owner
  (owner, 4 December 2026, choosing "Ask in the panel (Recommended)": a short line in the panel,
  "Close it in GitHub too? ↵ Yes").
- R-19. **Waiting** shall show each waiting item, newest first, with its source, a one-line
  summary and **Review**, which opens the place where its preview or question lives (Settings
  account page, Today, Dictionary, the draft's preview card). The sheet itself never approves,
  sends or creates anything (`CLAUDE.md`: anything that leaves the app shows a preview and waits).
- R-20. **Chat** shall show the newest thread from Home → Chat (spec 271), its turns as plain text,
  and a line "Older chats in HyperMe" that opens Home → Chat. A question asked in the ask box from
  this tab continues the thread shown (spec 271, R-5 and R-11); **New** starts a thread.
- R-21. **Dictations** shall show the last ten dictations, one line each; a click copies one, ⌘↵
  pastes it again into the app in front, and a failed one shows **Retry**.
- R-22. A tab with nothing to show shall say one line instead ("Nothing for today yet. Ask
  "Hyper, add a task …"", "Nothing waiting", "No chats yet", "No dictations yet").
- R-23. The ask box shall take what is typed and send it to Chat, where it opens or continues a
  thread on the Chat tab, without calling the command router; only text that starts with the name
  ("Hyper, …", the same check as dictation, spec 27) goes through the router, and a command shows
  its card from the sheet (owner, 8 December 2026, issue 617; this replaces "every typed text
  through the router as if spoken after the name"). Words after the name that come to no card
  (a question, no command, a router that failed or ran past its limit) go to Chat as a question
  with the name taken off, never as an error, and leave no failed command row (owner, 8 December
  2026, issue 722: "Yes, fall back to Chat"); holding Fn while the box has the cursor puts the dictated words in the
  box instead of pasting them elsewhere (spec 271, R-10).
  ↵ while a dictation into the box is listening (started by the microphone or held with the key)
  ends it, as a second click on the microphone does: its words land in the box when they are
  written, and nothing is sent. ↵ while they are being written ("Writing…"), while a question or
  command spoken into the box still runs, or between a microphone click and the start of
  listening, waits and sends nothing; a held ↵ counts once. Once the words are in the box, ↵
  sends the box as usual. The rule covers the whole sheet: while the box's dictation runs, the
  sheet's ↵ and ⌘↵ (R-25) never act on the selected row. Esc while it listens cancels it, and
  nothing lands in the box (owner, 5 December 2026, picked "Stop, words in box").
- R-24. Only the ask box shall take keyboard focus, and only when the user clicks into it or opens
  the sheet with the shortcut (R-6); the app is not activated and keeps its place in the window
  order. Esc in the box, or closing the sheet, gives the keyboard back to the app that had it.
- R-25. While the ask box does not have the cursor, the sheet shall take sheet keys without focus:
  ↑ and ↓ move between rows, ↵ does the selected row's main action (on a task: mark it done, with
  ⌘Z to undo), ⌘↵ its second, ⌘1 to ⌘4 switch tabs, ⌘↑ pops out, Esc closes. Space and letters
  are never sheet keys: they count as typing for the app in front. The first key typed into the app in
  front releases them; the sheet then answers clicks and says "Click to choose".
- R-26. The sheet shall close on Esc, a click on the bubble, a click outside it, popping
  out, the start of a drag of the bubble, a command card from the ask box (R-53), or 2 minutes with neither a key, a resize nor the pointer
  over it. It shrinks back into the bubble.
  *Amended 6 December 2026 (owner, "Yes, build it", issue 561):* a dictation no longer closes the
  sheet or a card. "Nothing closes, and your words go where your cursor is (the task edit box, or
  the ask box), otherwise to the app in front, with nothing opening on its own." The sheet or card
  stays from key-down to the end; Hyper draws the dictation, and with "Show while idle" off the
  sheet says "Listening…" and "Writing…" under its ask box while a card shows nothing (owner, Q-2,
  "Sheet stays"). A state with words (copied, raw text, nothing heard, a failure, an edit's
  messages) shows Hyper's error or done look; its message goes under the sheet's ask box, or shows
  as its pill once a card closes (owner, Q-1, "Keep it open"). "Any message starting with Hyper
  should always be a command" (owner, Q-3), even while a draft is being edited: its card takes the
  draft's place, and the draft, parked with its edits as typed, comes back in its Edit form once
  the panel is free. The
  dictation's target is fixed at its first status: the ask box when it has the cursor (R-23), a
  draft's Edit form when it holds the keyboard (spec 381 R-18; its words go in at the cursor of the
  focused field), else the app in front. Words meant for a field that has gone are only copied, and
  words for the app in front are only copied while a field of HyperMe's panel holds the keyboard,
  so they never land in HyperMe's own page. At the first status the sheet's and card's held keys
  let go: Esc reaches only the dictation and cancels it, and the sheet and card answer clicks
  afterwards ("Click to choose"). The sheet's two quiet minutes and a card's own timer wait while
  a dictation runs. A dictation's own result (a command's, a question's or an edit's card) takes the
  panel as before, as R-53 does for the ask box. The sheet's Today rows have no edit box (R-24);
  "the task edit box" is Home's rename field, where a paste already lands.
- R-27. **Open in HyperMe ⌘↑** shall open the Home window on the matching place: Today → the Home
  page, Waiting → the Home page, Chat → the thread shown, Dictations → History (Home's targets,
  spec 98 R-6), and close the sheet.
- R-28. The sheet's content shall be read through the same data Home's pages already load, limited
  to what the tab shows, from the local stores, when it opens and when a tab is shown (task store, calendar mirror, history, chats, connector states); nothing leaves the Mac to
  open it or switch tabs. Only a question or command from the ask box goes to a provider, under
  the rules of specs 27 and 271.
- R-44. The sheet's tabs shall be built from the same pieces as the Home window: Today from Home's
  task rows and next-event line, Chat from Home's chat thread, Dictations from Home's history rows,
  Waiting from the same rows Home uses for things that wait for the owner. A tab is a short slice of
  the matching Home page, laid out compactly when the sheet is small and as in Home when it is large;
  nothing in the sheet is a second copy of a Home piece. **Open in HyperMe ⌘↑** opens that page at
  the same place (R-27). *(D-7)*

### Resizing the sheet *(QS-2)*

> Moved to 0.2.1 (owner, 7 December 2026, by button): "No, do it in 0.2.1: 0.2 is ready with the
> fixed-size panel; resizing comes with the feedback round." Until then the sheet opens at its
> default size. The rules below stand for that slice (3b).

- R-38. The sheet shall have a grip in the corner farthest from the bubble, opposite the corner
  beside it that R-10 places (at the bottom centre, see below) (amended 4 December 2026 with the owner's rule; the corners are
  unchanged: top-left for a bubble at the bottom centre and at the bottom-right corner, top-right
  at the bottom-left corner, and so on, as AC-18 lists). Dragging the grip, the far edge, or the
  side edge at the grip resizes the sheet. The corner beside the bubble never moves and the grip
  stays under the pointer; straight above or below the bubble, once the sheet's leaning side
  reaches its limit (12 pt inside the usable area), the sheet slides along the edge and the grip
  stops there. At the bottom centre, where the sheet is centred above the bubble (D-20), its
  bottom never moves and it widens or narrows evenly on both sides, so it stays centred, the grip
  under the pointer. The sheet so stays where R-10 puts it, and reopens exactly where it was left.
- R-39. The sheet shall be at least 360 pt wide and 400 pt tall (the four tabs with their counts,
  three rows and the ask box fit), and at most the room R-10 gives it: the usable area of the
  bubble's screen, 12 pt in from every edge, on the sheet's side of the bubble and 8 pt from it
  (straight up or down: the full width; beside the bubble: the width toward the middle and the
  height from the bubble's bottom up, or its top down).
  The grip stops at the limits. The content reflows to the new size (more rows, wider lines);
  nothing is scaled. Where even the smallest size does not fit in that room (for a bubble on the
  bottom edge's middle third, a usable area under 528 pt tall with the 96 pt cell: 12 + 96 + 8 +
  400 + 12; in its corners, where the height counts from the bubble's bottom, 424 pt), the sheet takes all the
  room there is: the minimum gives way,
  never the bubble or the screen's edge.
- R-40. When the user lets go of the grip, the app shall remember that size (one size for the
  sheet, not per tab or per screen) and open the sheet at it from then on, also after a restart. A
  double-click on the grip returns the sheet to 420 by 520 pt and remembers that.
- R-41. When the remembered size does not fit where the sheet opens (a smaller screen, or the bubble
  on an edge with less room), the sheet shall open at the largest size within R-39 that fits,
  without changing the remembered size. When the bubble has moved to another edge or screen, the
  next sheet opens on the bubble's new side with the grip in its new far corner (R-38).
- R-42. Resizing shall not change which window is key or activate the app (R-2, R-24); the sheet's
  edge shall follow the pointer at the display's frame rate. The grip is always drawn; the pointer
  shows the resize cursor over the grip and those two edges if the slice 1 spike shows macOS allows
  it while another app is in front, and otherwise only the grip resizes (design.md).
- R-43. While the sheet is open, the bubble shall stay in its own panel beside the sheet's panel: a
  click on the bubble closes the sheet (R-4), and a click anywhere else outside the sheet closes it
  (R-26) and reaches what is below as usual. There is no transparent strip beside the bubble (D-8;
  this replaces the strip that one shared panel needed).

*Note:* R-38 to R-43 sit here by topic, and AC-17 and AC-18 were added after AC-11 and AC-16;
numbers are kept stable rather than in order. R-45 to R-53 and AC-20 to AC-23 came with D-8 and
its answers.

### The native bubble on the Mac *(D-8)*

- R-45. While the preview is on, on macOS, the bubble shall be drawn by a native Swift component in
  its own non-activating panel (AppKit `NSPanel`: never key or main, on every space and over
  full-screen apps, not resizable, just below the Dock's level so a revealed auto-hide Dock and
  the menu bar stay above it and keep their clicks), inside HyperMe's process. The pill, every card and the sheet
  stay the existing web page in the pill's panel, opened next to the bubble (R-10); the sheet stays
  built from Home's pieces (R-44). With the preview off, the native bubble is never created and the
  0.1 bead is drawn as today (R-37).
- R-46. The native bubble shall be much bigger than today's 14 pt bead: a 60 pt cell (amended
  3 December 2026: the 24 to 36 pt of the mockups was "extremely small" to the owner, who wants a
  big animated orb of about 56 to 64 pt), in the look the owner picks (QS-11,
  [mockups](../../docs/ux/native-bubble-looks.svg); being redesigned). It is
  still at rest; its effects run only on an event (hover, the halo of R-12, appearing, listening
  and working of R-48), each finite or lasting only while that state lasts, and with Reduce motion
  each becomes a fade or a still state. *(QS-11: B, the logo pill; replaced by D-12.)* Amended 4 December 2026
  (D-11): while waiting, Hyper may make one short movement (a shake, a lean left or right, a hop,
  about a second) every 20 to 60 s at random, with nothing running between movements; none while
  dictating, none while hidden, none with Reduce motion. Amended 4 December 2026 (D-12, D-13): the
  bubble is Hyper, drawn with more volume and no feet (round five); it waits alive (breath, blink,
  the dot floating, the scarf swaying, the hands floating), plus the small movements, which
  replaces "still at rest" above; with Reduce motion it holds a still pose. While the bubble is
  hidden nothing runs: no animation attached, no timer armed. Hyper's layers are built on the
  bubble's first show, so a bubble that is never shown never builds them. The cell is 96 pt since
  PR 504 (D-15, R-9). *Amended by spec 1364:* the cell stays 96 pt while a dictation records; the
  black pill is a window of its own over it, which may be wider than the cell.
- R-47. The native bubble shall decide nothing about what HyperMe does. It reports events to Rust
  (pointer entered, pointer left, click, right-click with its point, drag started, drag ended with
  the bubble's frame and screen, screens changed) and takes commands from Rust (show or hide, place
  at a frame with or without the 180 ms glide, the label's text or none, the ring on or off with or
  without its breaths, what waits (the kind of R-12, D-16), the sheet open or closed with the side it lies on (R-10), the activity: idle, listening or working). What a click does, where the
  bubble lands (`hyperme_core::geometry`, R-9), the label's words and the ring's state stay in Rust.
  The hover effect starts when Rust sends a label, not on the pointer's entry, so it shares the
  400 ms of R-3. A press that
  moves less than 4 pt is a click; past it the window server drags the bubble, so it moves with
  the cursor in the same frame (amended 3 December 2026, after the owner found Swift's own loop slow
  to follow); every drag gives exactly one drag started and one drag ended (design.md says how).
  A drag end is placed by Rust (R-9, slice 6). Commands that arrive during a drag are applied when it ends,
  except the activity and the voice level, which are applied at once, and a place, which is
  dropped: Rust answers the drag end with the bubble's place, and a place queued during the drag
  (a screen change's) applied after it would pull the bubble back (#518). *Approved by the owner,
  4 December 2026 ("Yes, those timings", asked by the 0.2 coordinator):* the activity also has done (briefly after a pasted or copied dictation, held
  900 ms) and error (after a failed one, held 1500 ms), each followed by idle; and the voice
  level of R-51 is a command, sent only while the bubble shows listening. *Amended by spec 1364:*
  the activity command also carries the black pill's rectangle, which Rust computes
  (`hyperme_core::geometry`).
- R-48. While the native bubble is shown, the bubble shall stay on screen when the pill's panel
  shows a pill state or a card (a dictation's pill, its done, error or retry states, or any card,
  including those that rise on their own, R-30). The pill or card opens beside the bubble, 8 pt
  from its cell, never over it (the edge here is the one nearest the bubble, R-9): on a side
  edge, away from the edge; on the bottom or top edge, to
  the side of the bubble with more room along that edge (to the right on a tie), so in a corner it
  goes toward the screen; at the exact bottom centre it goes straight up, centred above the
  bubble (owner, 5 December 2026, "Straight up", D-20; until slice 6b every pill and card on the
  bottom edge goes straight up, centred on the bubble and slid to stay inside, as geometry's
  `Beside`). Across, it is centred on the bubble and slid only as far as needed to stay
  12 pt inside the usable area, so on the top edge the tops line up, and on the bottom edge the
  bottoms line up and a taller card grows
  upward. A shape larger than the room on that side shrinks to fit it. The pill's page slides out
  from the bubble's side and back into it. The sheet keeps R-10. *(QS-12, owner, 2 December 2026.)*
  *Proposed 5 December 2026 (the owner's report on the installed build: "I see the old black pill
  and the new Avatar transformed into a dictation pill. So it's a bit weird."); approved by the
  owner the same day ("Yes, one pill", chosen from options after his hands-on checks of build 8ce53d9, D-18):* while the native bubble shows,
  Hyper's own dictation look (R-51) is the only one: the pill's panel shows no recording pill (dot and bars)
  and no plain working pill (bars with no words); it opens beside Hyper only for a state with words
  (done, raw, copied, nothing heard, errors and retry, "Still
  working", "Editing…", "Question", "Action") and for cards. With Hyper hidden ("Show while idle"
  off), and on Linux and Windows, the pill is as in 0.1. *Hands-free decided by the owner,
  5 December 2026 (quoted in R-7):* Hyper's own pill has the ✕ and ✓ (R-51), so while Hyper shows
  the pill's panel shows no hands-free pill either and the page gets no voice level. *Amended by
  spec 1364 (its R-6 and R-7):* the black pill is not beside Hyper but centred on his cell, slid
  sideways only as far as needed to stay 12 pt inside the usable area; where something is open it is
  96 pt wide, as the cell, so it never covers what is open.
- R-51. While a dictation records, the native bubble shall show that it is listening: with look B,
  its two trails come out, its violet dot glows and a thin violet line runs round the capsule;
  while the dictation works, the dot breathes slowly; at the end it settles back to rest. These
  are states Rust sets (idle, listening, working), not a level sent many times a second; the voice
  itself shows in the pill (with Hyper on screen, in Hyper's own pill, as R-48 says). With Reduce motion the working dot is still. Amended 4 December 2026
  (D-11): with Hyper, dictating is the recording pill in Hyper's glass, with rounded bars beside
  the violet dot that follow the voice level and the dot pulsing with it. The level is one number
  from 0 to 1, set at most 30 times a second; each setting draws once and nothing runs between. *Approved by the owner, 4 December 2026 ("Yes, those timings"):* Rust also sets done
  and error (R-47); every dictation still ends idle. How done and error look is the style
  coordinator's; until drawn they look like idle. Amended 4 December 2026 (D-12, D-14): while
  dictating, Hyper is the recording pill in its glass, with the bars following the voice level and
  the dot red, the pill's recording red, pulsing with the voice, which replaces "violet" in the
  dictating sentence above (D-14); while working, Hyper looks up and the violet dot circles its
  head, which replaces "the dot breathes slowly"; done and error are drawn now, each a short
  finite look (done: happy eyes, a spark and a hop; error: a worried face and a short shake) whose
  pose is held while Rust holds the activity (900 ms and 1500 ms, R-47); an effect under way
  finishes after it (done's spark lasts about 1.4 s). With Reduce motion each is a still pose
  reached by a fade. *Amended 5 December 2026 (owner, quoted in R-7: double Fn worked only on the
  old pill):* Rust also sets hands-free, from the Locked status. Hyper stays the recording pill and
  shows the web pill's ✕ at the left and ✓ at the right (`app/web/src/pill/Pill.svelte`: the same
  symbols, the dark circle `--color-pill-hover`, the ✕'s grey symbol and the ✓'s green
  `--color-done`, and the lighter `--color-pill-pressed` circle on hover). What gives way to fit
  them, since Hyper's pill is about 83 pt wide against the web pill's 140: the ✕ takes the red
  dot's place (the web pill shows no dot while hands-free; kept by the owner, 5 December 2026,
  "Keep ✕", chosen from options after his hands-on checks of build 8ce53d9, D-19), the ✓ mirrors it, the buttons are
  about 19 pt rather than 20, the bars keep their middle seven between the buttons (same width,
  colours and level), and the ✓ has the ✕'s dark circle rather than the web's pale green wash,
  which reads too weak on Hyper's light glass (style coordinator, 5 December 2026; the look is
  the style coordinator's to confirm). A click on the ✕ cancels and one on the ✓ finishes and
  pastes, through the same command as the web pill's buttons (`runtime::pill_hands_free`); a
  press that slides off its button is a plain click, which Rust ignores while hands-free. Esc and
  Fn work as before. Review of PR 515: a ✕ or ✓ acts only while the bubble still shows
  hands-free, so a late click never cancels a dictation already sent for transcription; the second
  click of a double-click on a button (within 0.4 s) is dropped, so it never opens the sheet; and
  VoiceOver finds the two as buttons with the web pill's labels ("Cancel dictation", "Done,
  paste") and tooltips ("Cancel (Esc)", "Done, paste") while they show. The buttons and the dot change within the existing transaction (0.18 s
  between held and hands-free); with Reduce motion at once; nothing runs while hidden.
  *Amended by spec 1364:* while a dictation records, the black pill, in a window of its own over
  Hyper, replaces the pill in Hyper's glass, held and hands-free, and Hyper is not drawn under it.
  The recording red stays, and so do working, done and error, on Hyper as above.
- R-52. Key-down to recording shall stay under 50 ms: the recorder never waits on the bubble or
  the pill. Both react to the Recording status the engine sends after recording has started
  (`show_statuses`, `runtime.rs:708`), and the pill's frame is computed in Rust from the bubble's
  saved place, with no round trip to Swift. *Amended by spec 1364:* so is the black pill's; the
  limit stays.
- R-49. On Linux and Windows the bubble shall be today's fixed bead at the bottom centre of the main
  screen, and a click opens the Home window, whatever the preview switch (the owner's suggestion
  for Windows, "you just open the Tauri UI", 2 December 2026, applied to Linux too); on the Mac
  with the preview off the bead keeps the 0.1 click of R-37;
  no drag, sheet, ring or Swift. The choice sits behind a platform trait or a `cfg(target_os)`
  module, so the core does not change per platform. In 0.2 the pill itself is macOS only, so this
  is the seam, not a shipped feature.
- R-50. The native bubble shall keep the budgets: idle memory and CPU per R-34 and R-35 with the
  native bubble shown, dragging per R-33, key-down to recording under 50 ms (the bubble is not on
  that path), and key-down to the pill's first frame no slower than 0.1. To keep that, the pill's
  empty panel stays on screen at rest with the native bubble, transparent, without its shadow and
  letting every click through, at the pill's size beside the bubble (amended 3 December 2026: with
  the panel ordered out the first frame took 158 ms against 112 ms for the bead, because WebKit is
  slow to wake an ordered-out panel; kept on screen, 87 ms against 94 ms). Amended 6 December 2026
  (D-21): the first-frame criterion is measured on the first frame that shows the dictation on
  screen: Hyper's first listening frame while Hyper draws the dictation (as built on 6 December
  2026, where the web pill draws nothing, R-48), or the pill's first frame where the pill draws
  it; either way key-down to that frame is no slower than the 0.1 pill's first frame, 87.0 ms
  median as measured on 4 December 2026 (`docs/results/2026-12-04-hyper-gate-3.md`) (owner,
  6 December 2026). *Amended by spec 1364:* the first listening frame is the black pill's, drawn at
  its own size; the limits stay. They are measured on the owner's Mac before the native bubble
  merges (owner, 2 December 2026). The Swift part is built by `cargo build` on macOS, also in CI's
  macOS job, and needs no Apple Developer account: it is linked into the same binary and signed as
  today (`docs/RELEASING.md`).

### After a spoken question

- R-29. The answer card shall always show **Open in Chat ⌘O** in place of today's "More in Chat
  ⌘O", whatever the answer's length; ⌘O opens that thread (by its id) in Home → Chat. The thread
  is also the sheet's Chat tab until a newer one exists. Amended by spec 922, R-13a: beside a note
  such as "Copied, not pasted" the button does not show ⌘O, which still works, so that the note is
  read whole (a default: on the agent's card, shown to the owner 2 January 2027, no veto yet; on
  Chat's own card, not shown to the owner yet). This amends spec 271 R-2 and AC-2 (the
  button only past four lines) once this spec is approved; spec 271 itself is not edited (specs
  README).

### Pop-ups from the bubble

- R-30. A card shall rise from the bubble on its own only for: a command just spoken or typed
  (spec 27), an answer just asked for (spec 271), the morning card (spec 92, R-15), the two nudges
  of the day (a meeting in a few minutes, a task due soon; spec 92, R-22), the alert that a job
  failed twice (spec 92, R-36), and the "Needs your OK" alert of a connector, at most once a day per
  account (spec 166, R-8). Every other new thing only rings the bubble (R-12) and waits in the
  sheet and Home, as spec 92 R-22 already asks ("no card or sound").
- R-31. A card that rose on its own and was not answered shall shrink back into the bubble (beside
  the native bubble, slide back into its side) as its ring, and its item stays in the sheet (UX.md,
  "Alerts").
  *Note (slice 5):* "answered" includes Close (Later until 25 December 2026, #1291) and ✕. A connector's "Needs your OK" leaves no
  mark of its own (its item already waits in Waiting), and the alert that a job failed twice
  leaves none (it has no item in the sheet; Settings shows it).
- R-53. While the sheet is open, a card that would rise on its own (R-30) shall not show: it rings
  the bubble, its item is in the sheet, and it rises when the sheet closes only if it still applies
  (a nudge whose meeting has begun does not). A command card from the ask box (R-23) closes the
  sheet and opens beside the bubble, as R-48 places it.
- R-54. While the sheet is open, Hyper shall turn towards the side the sheet-open command carries
  (R-47, PR 487; where the sheet opens, R-10), look at it and present it with the hand on that
  side, with one short flourish when it opens; it holds that pose while the sheet stays open and
  eases back when it closes. As a fallback, a sheet-open command with no side makes Hyper present
  straight up. While recording
  (listening) there is no reaction, and the side is kept for when recording ends; while working,
  done or in error Hyper keeps its head turned to the open sheet (done also holds the hand out to
  it). With Reduce motion only the held pose shows, with no flourish or movement. *(D-12; round
  five, "when the panel opens".)*

### Budgets

- R-32. Click on the bubble to the sheet's first frame with content under 100 ms at the median on
  the owner's Mac; the spring runs beside the content, never before it. A tab switch under 50 ms.
- R-33. While dragging, the bubble shall stay under the pointer at the display's frame rate (no
  visible lag on a 120 Hz screen).
- R-34. Idle memory with the bubble shown, ringed or not, shall be within 2 MB of today's bead;
  with the sheet open, at most 20 MB more; 30 s after it closes, within 2 MB of before.
- R-35. Idle CPU with the bubble shown, ringed or not, shall stay at 0.0% over 100 s outside the
  three breaths. At rest nothing animates or ticks, and the only native work is the panel's
  pointer tracking. Amended 4 December 2026 (D-11): Hyper's
  small movements while waiting (R-46) are allowed; between them nothing runs, and still stays at
  near 0% (gate of 4 December 2026: 0.060% for the app with one movement in 100 s). Amended
  4 December 2026 (D-13), replacing "At rest nothing animates or ticks, and the only native work
  is the panel's pointer tracking": while waiting, alive's loops (the breath, the blink, the dot's
  float, the scarf's sway, the hands) run in Core Animation's render tree; in HyperMe's own process
  nothing runs per frame, and the only timer is the one-shot timer of the next small movement.
  Nothing at all runs while the bubble is hidden, and with Reduce motion nothing loops. Measured at
  60 pt (`docs/results/2026-12-04-hyper-gate-60.md`): the app's CPU was 0.090% still over 100 s
  and 0.087% alive over 80 s, both above the 0.062% of D-10. They were shown to the owner on
  4 December 2026 before he chose "Breathe and blink", and he made no remark on them. Not measured:
  the render server's cost of the loops. At 96 pt (`docs/results/2026-12-05-hyper-gate-96.md`): 0.040% still, 0.062% alive.
- R-36. The bubble shall add no process at rest: the native bubble is a static library linked into
  HyperMe's own binary and runs on its main thread, with no helper app (D-8, design.md).

### With the preview switch off

*Retired: the 0.2 preview switch was removed on 4 December 2026 (owner: "the default code should be 0.2"). R-37 and D-3's "preview off" no longer apply; the page's bead stays for Linux,
Windows, and a Mac where the native bubble cannot be created.*

- R-37. While the 0.2 preview switch is off, the bubble shall behave exactly as in 0.1: fixed at
  the bottom centre (any saved place ignored), a click opens Settings → General, and no hover label,
  menu, drag, ring, shortcut or sheet (so no grip, and no saved size read), and no native bubble is
  created; Settings shows no shortcut row and no "Reset position". (Preview off only.)

## Acceptance criteria

*(fake)* runs in CI without a window or with the page under fixtures; *(page)* runs in the UI
screenshot tests (`app/ui-tests`); *(live)* is checked on the owner's Mac, numbers to
`docs/results/`.

- AC-1 *(fake)*: Preview off: a click opens Settings at General; no hover label, menu, drag, ring
  or shortcut, and Settings has no shortcut row or Reset position; the bubble's place is the bottom
  centre whatever was saved. Preview on: a click opens the sheet and a second click closes it; a
  hover of 399 ms shows no label and one of 400 ms does, with the waiting count when something
  waits. Preview off: the sheet's saved size is never read, no grip exists and the native bubble
  is never created (a fake bubble records no call). (R-3, R-4, R-37, R-45)
- AC-2 *(fake)*: The pill's panel keeps the non-activating style and may become key only while
  the ask box has the cursor (R-24; false at rest, for the pill, a card and the bead); the native
  bubble's panel is non-activating, never key or main, not resizable, on every space and over
  full-screen apps (a Swift test reads its flags); hover, click, right-click, drag and a resize
  from the grip call nothing that activates the app or makes a panel key, and the shortcut makes
  the pill's panel key only for the ask box, never activating the app (a fake panel and a fake
  bubble record the calls). (R-2, R-5, R-24, R-42, R-45)
- AC-3 *(live)*: In TextEdit with text selected and the cursor mid-word: hover the bubble, drag it,
  open the sheet by click, resize it from its grip, switch tabs with ⌘1 to ⌘4, move with ↑ ↓,
  close with Esc, right-click and dismiss the menu. TextEdit stays frontmost, the selection is unchanged, typing goes on in
  TextEdit. Then open with the shortcut, type a question, press Esc: the keyboard is back in
  TextEdit at the same place. (R-2, R-24, R-25, R-42)
- AC-4 *(fake)*: Placement, on usable areas of 1512 by 913 and 1920 by 1050 pt: for bubbles let
  go in each corner, on each edge, at the centre, between two screens and off every screen, the
  place and edge follow R-9 as amended for #590 (a drop inside stays exactly there, one near an
  edge, in a corner or off-screen is clamped 12 pt inside, never snapped; the nearest-edge tie rule); the sheet opens toward
  the screen's middle as R-10 says, and the pill and every card size open beside the bubble as R-48 says
  (away from a side edge; on the bottom and top edges toward the side with more room, right on a
  tie; at the exact bottom centre the sheet and every card straight up, centred on the bubble; slid across to stay 12 pt inside; shrunk when the room is short), never over the bubble and
  inside the usable area; the sheet
  is 8 pt from the bubble and never over it (the 4 pt click rule is AC-20's); a saved place for a missing
  screen falls back to the bottom centre. (R-8 to R-11, R-48)
- AC-5 *(fake)*: The sheet's data, read through Home's data with fixture stores and a limit, gives each tab its rows in R-18 to
  R-21's order with the right counts, the empty lines of R-22, and the opening tab of R-14.
  (R-14, R-16, R-18 to R-22)
- AC-6 *(fake)*: Waiting items come from each R-17 source in the fixture; each Review resolves to
  its place; the sheet's model offers no command that approves, sends or creates. (R-17, R-19)
- AC-7 *(fake)*: Reading a tab's data from 10 000 tasks, 1 000 dictations and 200 threads takes under
  20 ms per tab, and no network request is made (a test server fails the test if called). (R-28,
  R-32)
- AC-8 *(fake)*: Marking a task done from the sheet changes it through the command Home uses; ⌘Z
  restores it. (R-18, R-25)
- AC-9 *(fake)*: Typed in the ask box, "when is the dentist?" opens a thread on the Chat tab, a
  follow-up continues it, and "add a task call the bank" shows the task command's card, both
  through the router with a fake provider; a dictation while the box has the cursor lands in the
  box. (R-20, R-23)
- AC-10 *(fake)*: Sheet keys map as in R-25, through the card-keys tap extended with ↑, ↓, ⌘1 to
  ⌘4 and ⌘↑; Space or a letter releases them and is not taken; while the ask box has the cursor no
  sheet key is taken. (R-24, R-25)
- AC-11 *(fake)*: Each close cause of R-26 closes the sheet once and settles the bubble; holding
  the hotkey with the sheet open (cursor not in the box) leaves the sheet on screen (issue 561,
  AC-1 there); while recording
  or working, hover, click, drag and the shortcut do nothing; a resize resets the 2-minute timer; a
  click event from the native bubble while the sheet is open closes it. (R-7, R-26, R-43)
- AC-17 *(fake)*: The shortcut opens the sheet with the cursor in the ask box, closes it when
  open, works with "Show while idle" off, and a shortcut that clashes with the dictation hotkey is
  refused in Settings. (R-6, R-24)
- AC-12 *(fake)*: A new Today item and each R-17 source set the ring; showing the Today tab clears
  Today's part and its "new" marks, the Waiting tab clears the waiting part, Home's Home page clears
  both, and Home's sidebar dot follows; the native bubble (a fake) receives `ring(on, breathe)` with
  the breaths only for something not seen before, and on Hyper `set_waiting(kind)` once per change.
  (R-12, R-13) *Slice 5 delivers all but Home's part; issue 536 makes Home's sidebar dot follow
  the whole mark. Home's Home page still clears Today's part only, until Home lists waiting items.*
- AC-13 *(fake)*: An answer card of one line with no note shows "Open in Chat ⌘O", and ⌘O opens Home at that
  thread even when a newer typed thread exists. (R-29)
- AC-14 *(fake)*: Each kind of R-30 shows a card, a connector's "Needs your OK" at most once a day;
  a task arriving and a dictionary suggestion only set the ring; an unanswered morning card or nudge leaves the ring and its
  item in the sheet; with the sheet open, a morning card only rings and rises after the sheet closes,
  a nudge whose time has passed does not rise, and a command card from the ask box closes the sheet
  and opens beside the bubble. (R-26, R-30, R-31, R-53)
- AC-15 *(page)*: Screenshots of each tab with content and empty, the 0.1 bead with the preview
  off, the sheet opening downward from a top-edge bubble, and the answer card (the native bubble's
  images are AC-20's);
  each tab at the smallest size (360 by 400 pt) and at a large one (900 by 800 pt) with nothing
  clipped or overlapping, the grip in each of its four corners; the layout check passes and every
  style uses the tokens. (R-3, R-10, R-15, R-16, R-22, R-29, R-38, R-39)
- AC-16 *(live)*: On the owner's Mac: 20 clicks for click to first frame; a 30 s drag recorded at
  the display's rate with the bubble's lag behind the pointer measured; idle footprint with the
  bubble, with the ring, with the sheet open and 30 s after it closes; idle CPU over 100 s with the
  ring on; a 10 s resize from the grip recorded at the display's rate with the edge's lag behind
  the pointer measured, TextEdit still frontmost. Numbers to `docs/results/`. (R-32 to R-36, R-42)
- AC-18 *(fake)*: Resize geometry on usable areas of 1512 by 913 and 1920 by 1050 pt. The sheet's
  side (amended 4 December 2026, the owner's rule of R-10): up and left from the bottom-right
  corner, up and right from the bottom-left, down and left from the top-right, down and right
  from the top-left, straight up from the middle third of the bottom edge and down from that of
  the top edge, and on a side edge toward the middle, up from the lower half and down from the
  upper half; at the bottom centre it opens straight up, centred above the bubble (D-20),
  and at the bottom-right corner beside the bubble with their bottoms level; on every place 8 pt
  from the bubble and fully inside. Grip corner:
  top-left for a bubble at the bottom centre and at the bottom-right corner; top-right at the
  bottom-left corner; bottom-left at the top centre and the top-right corner; bottom-right at the
  top-left corner; top-right for the left edge at or below the middle; bottom-right for the left
  edge above it; top-left for the right edge at or below the middle; bottom-left for the right edge
  above it. During a grip drag the corner beside the bubble does not move and the grip stays
  under the pointer; straight above the bubble a sheet that reaches the margin on its leaning side
  slides along the edge; at the bottom centre the sheet's bottom and middle do not move, so it
  stays centred. The size stops at 360 by 400 pt and at R-39's largest, and
  the sheet never overlaps the bubble or leaves the usable area. On a 420 pt-tall usable area with
  the bubble on the bottom edge, the sheet takes all the room above the bubble. The size let go is
  saved and the next open puts the sheet at the same frame; a double-click on the grip restores 420
  by 520. With the bubble at the bottom centre, a saved 1600 by 900 opens at 1488 by 785 with the 96 pt cell (all the
  room above the bubble) on the smaller area and at 1600 by 900 on the larger, and stays saved as
  1600 by 900. After
  the bubble moves from the bottom edge to the right edge, the next sheet opens to its left with
  the grip in the new corner. A drag of the bubble with the sheet open closes the sheet.
  (R-26, R-38 to R-41)
- AC-19 *(page)*: The sheet's Today, Chat, Dictations and Waiting tabs render Home's own row,
  thread and history pieces (a check fails if the sheet holds its own copy of one), and each piece
  in the sheet at Home's width matches its screenshot in Home. (R-44)
- AC-20 *(fake, macOS CI)*: The Swift package's tests (`swift test`) check the panel's flags; that
  each event reaches the registered callback with its fields; that a press moving under 4 pt is one
  click and a longer one gives exactly one drag started and one drag ended; that a command received
  during a drag is applied after it; that each command changes the drawn state and nothing else;
  and render the bubble's layer offscreen at rest, hovered, with the ring, with the sheet open,
  listening and working, in
  light and dark appearance and with Reduce motion, against reference images with a tolerance
  (looks under reference test use shapes, gradients and shadows only, which offscreen rendering
  draws). After each command and a 1 s spin of the run loop, no animation runs on the layers but
  the halo's three breaths and, while working, the dot's breath. (R-45 to R-47, R-51) *Amended
  4 December 2026 (D-12 to D-14), to what the tests check, replacing the 1 s rule above:* the bubble's drawing is rendered
  offscreen at rest, listening, working, done, error, with the sheet open up and to the left, with
  the sheet open below and with the waiting mark (a task, sent as the kind then the ring; the ring
  placeholder is no longer drawn, PR 535), at the 96 pt cell, light and dark (16 references,
  `BubbleRenderTests.swift`), and Hyper alone in each state, each panel
  direction, the waiting mark (D-16) and four Reduce motion cases at 72 and 96 pt (`HyperRenderTests.swift`; 36 references for the mark: its four kinds, while working with the dot behind it and beside it, done with the spark on the left, and the sheet open above and up and to the right; its Reduce motion case compared with the still one). After each
  command, once its finite effects have ended, exactly the state's allowed repeating animations
  remain, by key: alive's loops while waiting, the orbit while working, none in still, none while
  listening, done or in error, none while hidden, and none with Reduce motion
  (`BubbleTests.swift`, `HyperTests.swift`; the measuring build's phases and size switch in
  `HyperSpikeTests.swift`). Hovered is not a rendered state; the hover wave is checked by key.
  *Amended 5 December 2026 (R-7, R-51, hands-free):* Hyper is also rendered hands-free, plain and
  with each button hovered, at 72 and 96 pt, light and dark; `HandsFreeTests.swift` checks that the
  buttons show only while hands-free on the pill, sit at its ends with seven bars between, are hit
  where they are drawn, take the hover colours, change at once with Reduce motion, and that a click
  on each reports cancel or finish (bytes 9 and 10; hands-free is activity byte 5), which the Rust
  side turns into `pill_hands_free(false)` and `pill_hands_free(true)`. *Amended by spec 1364:* the
  listening and hands-free looks a user sees are the black pill's, rendered at its own size
  (`DictationPillRenderTests.swift`, `Tests/HyperReferences/pill-*`).
- AC-21 *(fake)*: With a fake bubble, the Rust side turns each event into the right action (a click
  opens or closes the sheet, a right-click shows the menu at the reported point, a drag end is
  placed through `hyperme_core::geometry` (R-9) and sends one place command with the glide, a screen change
  places it again) and sends only the commands of R-47; the event callback returns without taking
  a lock or running an effect (effects run after it returns). (R-4, R-5, R-9, R-47)
- AC-22 *(fake)*: With the native bubble shown, a dictation's pill and a card shown by `show_card`
  with no dictation are placed beside the bubble (AC-4's frames) and send no command that hides the
  bubble; the recording, hands-free and plain working statuses show no pill while the native bubble shows and
  the same pill as 0.1 without it (approved by the owner, 5 December 2026, "Yes, one pill", R-48,
  D-18; hands-free decided by the owner the same day); the bubble gets `listening` on the Recording status, `hands-free` on Locked, `working` on Transcribing and `idle`
  when the dictation ends, cancelled or failed included; no bubble or pill command is sent between
  the hotkey's key-down and recording start, and the recorder is started before any pill or
  bubble work (fake recorder and fake bubble record the order). The Linux CI job builds without
  Swift and its bubble is the fixed bead whose click opens Home. (R-48 to R-52)
- AC-23 *(live)*: On the owner's Mac, before the native bubble merges: idle footprint and CPU over
  100 s with the native bubble shown, ringed and not, against the 0.1 bead; a 30 s drag recorded at
  the display's rate with the bubble's lag behind the pointer; 83 hovers, clicks, drags and menus
  with TextEdit frontmost and the focus checked at each and 300 ms later, as in the slice 1 spike;
  key-down to recording and key-down to the pill's first frame with Hyper hidden
  (`scripts/measure-pill.sh`; with Hyper shown no recording pill is drawn, as R-48 says) over 20
  dictations against 0.1. Numbers to `docs/results/`. (R-2, R-33 to R-36, R-50)

## Non-goals (0.2)

- **Meetings and a calendar tab.** Meetings are 0.4 and Calendar is a Home section in 0.3 (#232);
  the Today tab shows only the next event. A Meetings tab joins the sheet in 0.4 (design.md).
- **Side chats, attachments, memory notes** ("learned: …"), as in the reference: Chat stays short
  threads (spec 271 non-goals), memory is after 1.0.
- **Mark done or "not important" on waiting items.** In 0.2 every waiting item is answered where it
  lives (R-19); dismissing from the sheet can come when there are many kinds.
- **Running work** ("Now"): nothing runs in the background in 0.2.
- **A sheet that opens as large as the reference's.** It starts medium; the user may resize it up to
  the screen (R-39).
- **Moving the sheet apart from the bubble.** It always grows from the bubble (R-10, R-38).
- **Updating PRD 7 and UX.md's "One shape that grows" text.** They still say the dot sits at the
  bottom centre; they change when this spec is approved. UX.md's U-8 row already records the
  owner's answer.
- **Linux and Windows beyond the seam.** The pill is macOS only in 0.2. R-49 names what they get
  (the fixed bead that opens Home) and keeps it behind the platform seam; design.md says what
  carries over.

## Pre-mortem

It is three months later and this failed. Why?

| Why it failed | What prevents it |
| --- | --- |
| Clicking the bubble pulled focus, and a stray ↵ or space went into the sheet | Non-activating panel; only the ask box takes the keyboard, on a click or the shortcut (R-2, R-24), AC-3 |
| The sheet grew into a second Home nobody opens | Four tabs, no settings, Older chats and pop-out lead to Home (R-16, R-20, R-27) |
| The bubble pulsed all day and the owner turned it off | Hyper does breathe and blink all day, by the owner's choice after seeing both alive and still in a test copy (D-13); Reduce motion stills it; the ring still breathes only three times, only for things that wait for him (R-12, R-30) |
| Every task and proposal popped a card over his work | Cards rise only for what he just asked for, the morning card, two nudges and failures (R-30), AC-14 |
| A resized sheet ended off-screen or over the bubble when the bubble moved, or on a smaller screen | The grip sits in the corner away from the bubble, the near edges stay put, and the size is fitted to each screen without losing the saved one (R-38 to R-41), AC-18 |
| A dragged bubble ended half off-screen, or its cards opened off the edge | Kept 12 pt inside the usable area (#590; it snapped to an edge before), cards grow toward the screen, fallback when a screen goes (R-9, R-10), AC-4 |
| The bubble lagged behind the pointer while dragging | A native tracking loop in Swift, measured against R-33 before merge; the window-server drag is the fallback (design.md), AC-23 |
| The bubble cost memory or CPU at rest | In HyperMe's own process; while waiting Hyper is alive only in Core Animation's render tree, with one one-shot timer for the small movements and nothing at all while hidden (R-34 to R-36, R-46, D-13), AC-23 |
| The answer he wanted to read again was gone | Open in Chat on every card, the Chat tab (R-20, R-29), AC-13 |
| The sheet approved something without a preview | Review only opens the place where the preview lives (R-19), AC-6 |
| The Swift bubble grew into a second interface and stalled 0.2 | Only the bubble is Swift; pill, cards, sheet and every decision stay in Rust and the web page, across a narrow interface (R-45, R-47) |
| The pill or a card covered the bubble, or opened off-screen next to a bubble in a corner | They open beside it on the side with more room, slid and shrunk to stay inside (R-48), AC-4 |
| Showing the bubble's listening state slowed the start of a dictation | The recorder never waits; bubble and pill react to the Recording status after it starts (R-52), AC-22, AC-23 |
| The Swift build broke CI or the Linux build | Swift is built only on macOS, behind `cfg(target_os)`; the Linux job builds without it and CI's macOS job builds it (R-49, R-50), AC-22 |
| The native bubble cost more memory than the bead | Measured before it merges, against the 0.1 bead (R-50), AC-23 |

## Questions for the owner

Decided by the owner, 2 December 2026, through the 0.2 coordinator, who quoted his replies. For
QS-1, QS-4 to QS-7, QS-9 and QS-10 he said to use the recommendations (option A). These are answers
to questions, not approval of the spec. QS-8's answer was replaced later that day by the owner's
choice of a native Swift bubble; QS-11 and QS-12 came with it, and he answered both that day.

| # | Question | Options | Answer |
| --- | --- | --- | --- |
| QS-1 | A box to type to Hyper, at the bottom of the sheet | A: yes, on every tab, as in your picture; it takes the keyboard only when you click into it or use the shortcut. B: no box; hold Fn to ask, type only in Home | Decided by the owner, 2 December 2026: A |
| QS-2 | How big the sheet is | A: medium, about a third of a laptop screen's width and half its height, with tabs (420 by 520 pt). B: small, one page with no tabs, as planned on 26 November. C: large, most of the screen, as in your picture | Decided by the owner, 2 December 2026: A, and resizable: "the idea of the scenario is that we can resize… You can change the size to whatever you prefer every time." Medium is the starting size; R-38 to R-42 |
| QS-3 | Where the bubble lives | A: you can drag it anywhere; it snaps to the nearest edge and stays; everything grows from it; bottom centre to start. B: fixed at the bottom centre (as decided on 26 November, U-8). C: draggable along the bottom edge only | Decided by the owner, 2 December 2026: A, starting at the bottom centre. This changes U-8's "bottom centre"; its "one shape, one place to look" holds. *Amended 6 December 2026 (#590, owner: "Stay where dropped"): it no longer snaps to the nearest edge; it stays where it is let go, kept inside (R-9)* |
| QS-4 | The keyboard shortcut that opens the sheet with the cursor in the box | A: ⌃⌥Space, changeable. B: ⌥Space (often taken by launchers; unverified for any one app). C: none by default | Decided by the owner, 2 December 2026: A. Changed by the owner, 4 December 2026, "⌥Space instead (Recommended)" (relayed by the 0.2 coordinator), because ⌃⌥Space is macOS's "Select next source in Input menu" with two keyboard layouts, so both would fire: ⌥Space by default, HyperMe warns of a clash, changeable in Settings, with a None choice |
| QS-5 | What pops up from the bubble without being asked | A: only the morning card, the two nudges (meeting soon, task due) and failures; the rest rings the bubble. B: also a card for each new thing that needs you. C: nothing; everything rings | Decided by the owner, 2 December 2026: A |
| QS-6 | The alert mark on the bubble | A: the violet ring, no number on the bubble; the count shows on the Waiting tab and when you hover. B: a small red number on the bubble, as in your picture | Decided by the owner, 2 December 2026: A. Changed on 5 December 2026 by D-16: an amber mark with an icon, still no number |
| QS-7 | Mark tasks done from the sheet | A: yes, with ⌘Z to undo. B: read only; open Today to change anything | Decided by the owner, 2 December 2026: A |
| QS-8 | Build the bubble natively (Swift) | A: no: keep it in the current panel and page, with a native window drag. B: a native bubble that opens the current sheet. C: everything native | Decided by the owner, 2 December 2026: B, "Native Swift bubble (Recommended)": on the Mac the bubble is a small native Swift piece, floating, draggable, a bit bigger, the HyperMe logo with live effects; everything else stays in Rust and the current interface; Linux and Windows keep today's fixed bubble that opens the full app; memory and smoothness measured before it merges (D-8). This replaces the earlier "open for later" |
| QS-11 | What the native bubble looks like ([mockups](../../docs/ux/native-bubble-looks.svg)); this changes U-13's 14 pt bead on the Mac | A: a bigger glass bead (24 pt) with the logo's pill inside; the violet halo as today. D (not drawn): the same bigger glass bead with no logo, today's bead only larger. B: the speed pill itself, the logo on its dark tile (36 by 22 pt); on hover it moves forward and its trails appear; when something waits its violet dot glows with each breath and a ring stays; it widens into the recording pill. C: a violet orb (28 pt) with the logo's pill inside and a glow | Decided by the owner, 2 December 2026, after seeing the mockups (relayed by the 0.2 coordinator, who quoted him): "B: the logo pill (Recommended)". It was recommended because it is the logo and the same shape as the recording pill |
| QS-12 | While you dictate, what the native bubble does | A: it hands over: the recording pill (today's) takes its place and the bubble hides until the pill has gone. B: it stays on screen beside the pill and shows the recording and working states itself, while the pill shows the words. C: the pill is rewritten in Swift too, so one native shape does everything | Decided by the owner, 2 December 2026 (relayed by the 0.2 coordinator, who quoted him): "I think the floating bubble should stay and we add the pill or something similar with a good look por positioning in the side". So B, against the recommended A: the bubble stays and shows it is listening (R-51), and the pill and its cards open beside it on the side with more room (R-48, [mockup](../../docs/ux/native-bubble-and-pill.svg)) |
| QS-9 | Which tab the sheet opens on | A: Waiting when something waits, otherwise where you left it, Today first each day. B: always Today. C: always Chat | Decided by the owner, 2 December 2026: A |
| QS-10 | The pop-out key | A: ⌘↑ "Open in HyperMe" opens the Home window on the same place. B: a button only | Decided by the owner, 2 December 2026: A |

The picture the coordinator first lacked was received the same day (described above, not stored).

## Decisions

| # | Decision | Source |
| --- | --- | --- |
| D-1 | One shape; the bubble at rest is option B (glass that breathes); a click opens a small quick sheet with a way into Home | Owner, 26 November 2026, U-8, U-10, U-13 |
| D-2 | *Replaced by D-8.* Was: the bubble and sheet stay in the existing pill panel and page, with native code only for panel hooks; a native bubble stays open until the owner has used it. The sheet, its grip and its resize loop stay in the pill's panel and page as D-2 said | Owner, 2 December 2026; design.md |
| D-3 | Every new surface behind the 0.2 preview switch; preview off is 0.1 exactly | Owner, 29 November 2026 (0.2 plan) |
| D-4 | The reference picture is an idea of how to interact, not a look to copy; HyperMe's own look stays, and nothing in the repository shows or names the reference app | Owner, 2 December 2026, relayed by the 0.2 coordinator; U-8 |
| D-5 | The bubble can be dragged anywhere, snaps to the nearest edge and starts at the bottom centre; this changes U-8's "bottom centre", and UX.md's U-8 row records it (QS-3). *Amended 6 December 2026 (#590, owner: "Stay where dropped"): it no longer snaps; it stays where it is let go, kept inside (R-9)* | Owner, 2 December 2026, relayed by the 0.2 coordinator |
| D-6 | The sheet starts at 420 by 520 pt and the user resizes it freely from a corner grip; the size is remembered (QS-2) | Owner, 2 December 2026, relayed by the 0.2 coordinator |
| D-8 | On the Mac the bubble is a native Swift piece: an `NSPanel` of its own in HyperMe's process, floating, draggable, a little bigger, the HyperMe logo with effects. Everything else stays in Rust and the current interface: the pill, cards and the sheet (built from Home's pieces, D-7), every decision, and the geometry in `hyperme-core`. Linux and Windows keep today's fixed bubble, which opens the full app. Memory and smoothness are measured before it merges. Replaces D-2 and QS-8's earlier outcome | Owner, 2 December 2026, relayed by the 0.2 coordinator, who quoted him: "Whenever it's built on Swift, it's super nice... The majority of the users and myself, for a while, will be just macOS... I like that it's floating, that it's slightly bigger, maybe with a HyperMe logo or something, doing some effect... it's just a component, right, just a visual component. Ideally, everything else will remain in Rust and Tauri... Maybe in Windows, in the future, the first version is what we currently have right now: just the small static bubble below the middle of the screen, and you just open the Tauri UI." His choice: "Native Swift bubble (Recommended)" |
| D-9 | *Replaced by D-12 for the look (Hyper replaces the logo pill); the rest stands.* The native bubble is the logo pill (look B). It stays on screen while you dictate and shows it is listening; the pill and its cards open beside it on the side with more room, not in its place (QS-11, QS-12) | Owner, 2 December 2026, relayed by the 0.2 coordinator, who quoted him: "B: the logo pill (Recommended)"; "I think the floating bubble should stay and we add the pill or something similar with a good look por positioning in the side" |
| D-11 | While waiting, Hyper makes a small movement now and then (a shake, a lean left or right, a hop), every 20 to 60 s at random, none with Reduce motion (R-35, R-46); dictating shows rounded bars beside the violet dot, which pulses with the voice, instead of the three waves (R-51). *Amended by spec 1364:* dictating shows the black pill instead; the small movements stay | Owner, 4 December 2026: "on waiting, I would like to include some Hyper small movement from time to time (small move and only from time to time), but some shake or small movement to left or right, or like moving the feet or something like that. Just to show that it is alive" (relayed by the 0.2 coordinator); of four options on the Hyper page, "B. Bars" (said directly in the avatar session); after seeing both in a test copy, "Good as they are" (same day, relayed) |
| D-10 | Hyper merges with the numbers of its gate (`docs/results/2026-12-04-hyper-gate.md`): alive costs 0.062% CPU instead of 0.0% (R-35), and key-down to recording is about 60 ms against 50 ms (R-50, R-52), a miss that was there before Hyper (66.8 ms on 3 December 2026); a separate task works on getting recording under 50 ms. Still stays at near 0% | Owner, 4 December 2026, relayed by the 0.2 coordinator: "Accept both (Recommended)" |
| D-7 | The sheet and Home stay two surfaces, but the sheet is built from Home's own pieces (rows, thread, history rows) and data, so it looks exactly like the app; one click opens the full app at the same place (shape C). Tabs, sizes, focus rules and resizing are unchanged | Owner, 2 December 2026, relayed by the 0.2 coordinator: "Small panel, app's pieces (Recommended)" |
| D-12 | Hyper's look is round five's: more volume, no feet, dictating keeps the bars, when the sheet opens Hyper looks at it and presents it with a hand, and while working the dot circles its head (R-46, R-51, R-54). *Amended by spec 1364:* dictating shows the black pill; the rest of the look stays | Owner, 4 December 2026, said directly to the style coordinator; his words are in the [research note](../../docs/research/2026-12-03-companion-avatar.md), "Decided by the owner, 4 December 2026 (round five)" |
| D-13 | Hyper waits alive (breath and blink) with the small movement every 20 to 60 s (R-35, R-46) | Owner, 4 December 2026, said directly to the style coordinator: offered "Decide in the test copy (Recommended)", "Breathe and blink all day" or "Still, small movements only", he first chose "Decide in the test copy (Recommended)"; after the test copy, asked which he preferred, "Breathe and blink" |
| D-14 | While dictating, Hyper's dot is red, the pill's recording red, and nothing else changes (R-51). *Amended by spec 1364:* the red dot is the black pill's | Owner, 4 December 2026, said directly to the style coordinator while watching the test copy: "when we are dictating, we should change the purple ball to red one. the other things can remain the same way" |
| D-15 | Hyper's cell is 96 pt (R-9, R-46), since PR 504, which recomputed the figures that follow from the cell in R-9, R-39, AC-4 and AC-18 | Owner, 4 December 2026, said directly to the style coordinator: watching the 60 pt run, "if the test I am seeing are with midium size, we definitely want the bigger size."; after seeing 72 and 96 pt, "96 pt, the bigger one"; also "Yes, 96 pt" to the 0.2 coordinator (relayed) |
| D-16 | On Hyper the mark for something waiting is an amber mark with an icon for what waits (round six's option B in amber: by the head, top right), with a short finite moment when something arrives and then still; the count stays in the hover label and the Waiting tab, no number on Hyper. Replaces QS-6's violet ring on the native bubble (R-12). Rust tells the bubble what waits with `hm_bubble_set_waiting(kind)`, agreed by the behaviour and style sides on 5 December 2026 (R-12, R-47; slice 5, PR 535). The owner's pick reached this spec through the style coordinator, who asked him on the round six page; the behaviour side built on it without asking him again. Which amber was left open ([round six](../../docs/ux/hyper-round-6.html), section 1). *Amended 5 December 2026:* the owner left the style for later ("On style used red or amber or whatever, I don't care now. Things should work and I will provide more feedback when I start using it.", relayed by the General Coordinator, not said to the style coordinator directly), so the style coordinator's defaults apply, open to his feedback after daily use: the deep amber #d97706, one fixed colour in both appearances, and 1b A, the dot's orbit while working passes behind the mark, which stays shown. The style coordinator's reading, confirmed by PR 535: on Hyper the mark's moment is the three breaths of R-12 and R-35; it replaces the ring's breaths and does not add to them. The style coordinator's defaults from the reviews of PR 534: while the mark shows, done's spark plays mirrored on the left of the head; the mark sits at (89, 22) in the 120-unit drawing, 3 higher than the page drew it, so the right hand raised for a sheet straight above clears it by at least 3 units (the flourish may pass behind it). Hand-over, done: PR 534 (the drawing) merged first; PR 535 (the behaviour side) wires it, calls `playWaitingMoment()` in `draw` beside the ring's breaths and not inside `breathe()` (which returns early with Reduce motion, so the mark's fade would never play), stops drawing the ring placeholder on Hyper (removing its colours if unused, and updating the "with the ring" bubble references and AC-20's wording), and resolves the R-12 and D-16 conflicts keeping its agreed command and these amendments | Owner, 5 December 2026, said directly to the style coordinator by clicking options: "B: red mark with an icon", then, asked which colour, "Same mark, in amber" (the others were "Red, as drawn" and "Same mark, in violet"); see the [research note](../../docs/research/2026-12-03-companion-avatar.md), "Decided by the owner, 5 December 2026 (round six)". The defaults: his words relayed by the General Coordinator, not said to the style coordinator directly, in the research note's "[Defaults taken by the style coordinator, 5 December 2026](../../docs/research/2026-12-03-companion-avatar.md#defaults-taken-by-the-style-coordinator-5-december-2026)" |
| D-17 | The quick sheet's look, from the polish page (`docs/ux/quick-sheet-polish.html`, PR 509): 1A the tabs as one segmented control, counts plain; 2A every text on the date's edge, in the sheet only (Home's pieces unchanged, AC-19); 3A a 28 pt ask box with a readable placeholder, "Writing…" in the box, and the note line above it only when it has something (an error in red on up to two lines, the GitHub offer in the same line; the rows' area then shrinks by 24 pt, 28 for a two-line error); 4A "New" a small button and "Click to choose" readable; 5A a quiet grip (`--color-label-secondary`), the sheet's colour and edge as today. The microphone in the box comes only once it works, and the grip is drawn with resizing (slice 3b) | Owner, 5 December 2026, said directly to the style coordinator: the owner picked 1A, 2A, 3A and 4A; on 5: "I'm happy to go towards your recommendation, the one you lean to." and, asked whether the five stand for the small panel, "whatever you recommend"; on the microphone the owner picked "Only once it works" |
| D-18 | One pill while dictating: with Hyper shown, only Hyper's pill shows; the pill's panel shows no recording, hands-free or plain working pill (R-48, AC-22). *Amended by spec 1364:* the one pill while recording is the black one, over Hyper | Owner, 5 December 2026, chosen from options after his hands-on checks of build 8ce53d9 (all five checks passed), relayed by the 0.2 coordinator: "Yes, one pill" |
| D-19 | Hands-free on Hyper shows the ✕ in place of the red dot, the ✓ mirroring it (R-51). *Amended by spec 1364:* on the black pill, ✕ at its left end and ✓ at its right | Owner, 5 December 2026, chosen from options after his hands-on checks of build 8ce53d9 (all five checks passed), relayed by the 0.2 coordinator: "Keep ✕" |
| D-20 | At the exact bottom centre the sheet and the pill's cards open straight up, centred above Hyper, instead of leaning left; every other edge place keeps leaning, always fully on screen (R-10, R-38, R-48, AC-4, AC-18) | Owner, 5 December 2026, chosen from options after his hands-on checks of build 8ce53d9 (all five checks passed), relayed by the 0.2 coordinator: "Straight up" |
| D-21 | R-50's first-frame criterion is measured on the first frame that shows the dictation: Hyper's first listening frame while Hyper draws the dictation, or the pill's first frame where the pill draws it, no slower than the 0.1 pill's first frame (87.0 ms median, 4 December 2026). Since PR 506 the web pill draws nothing while Hyper shows, so the rule as first written could not be measured (`docs/results/2026-12-05-hyper-gate-96.md`). The dictation look is under review by the owner (relayed, not decided), and the rule is written to hold either way (R-50). *Amended by spec 1364:* the first listening frame is the black pill's, drawn at its own size; the limit stays | Owner, 6 December 2026, said directly to the style coordinator by picking an option: asked whether the rule should now be about Hyper's first frame, he picked "Yes, measure Hyper" (the other options were a tighter 60 ms figure and dropping the rule) |
