# The bubble and the quick sheet: reaching HyperMe from the dot

**Status:** draft, 2 December 2026. Not approved: the owner's questions QS-1 to QS-10 are open
(below). No production code before approval.
**Issue:** [#391](https://github.com/AndresHG/hyperme/issues/391). **Size:** L (a new surface,
new pointer and keyboard behaviour, a change to what a click on the dot does, and a possible
change to where the dot lives). **Version:** 0.2 ([RELEASES.md](../../docs/RELEASES.md)), behind
the "0.2 preview" switch ([plan](../../docs/plans/2026-11-29-v0-2.md)).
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
tabs, the bubble's states, hover, right-click and moving it) and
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
- When something new needs the owner, the bubble's violet halo breathes three times and stays as
  a still ring (U-13) until he looks. Cards rise on their own only for the few things that cannot
  wait (R-30).
- If the owner says yes to QS-3, he can drag the bubble anywhere; it snaps to the nearest edge,
  stays there, and the pill, cards and sheet grow from wherever it is.
- With the 0.2 preview switch off, nothing changes from 0.1.

## Words used here

- **Bubble:** the dot at rest, U-13 option B, the "glass bead". Bubble, bead and dot are the same
  thing; the owner says bubble.
- **Quick sheet (the sheet):** the dark panel that rises from the bubble (U-10).
- **Ring:** the still violet ring on the bubble while something new waits; **halo:** its three
  slow breaths when something new arrives (U-13).
- **Waiting item:** something that needs the owner's yes or answer before it goes on (R-17).
- **Sheet keys:** the sheet answers ↑, ↓, ↵, Esc and its ⌘ keys without taking focus, as cards do
  ("keys until you type", [UX.md](../../docs/UX.md) principle 2).
- **Ask box:** the one text field at the bottom of the sheet.

## Requirements

EARS form. "The app" is HyperMe on macOS. Every requirement except R-1 and R-37 applies only while
the 0.2 preview switch is on. Requirements marked *(QS-n)* follow the recommended answer to that
question and change with its answer.

### The bubble

- R-1. While "Show while idle" is on and nothing else is shown, the app shall show the bubble, on
  every space and above full-screen apps, at the bottom centre of the main screen's usable area
  (or where the owner put it, R-9). With the switch off it shows nothing at rest. (Preview on or
  off.)
- R-2. The bubble shall never become the key window and never activate the app: a hover, click,
  right-click or drag on it leaves the app in front, its focused field and its selection as they
  were.
- R-3. When the pointer rests on the bubble for 400 ms, the app shall show a small label beside
  it, "Hold Fn to talk · Click to open" (the user's own hotkey name in place of Fn); while
  something waits, "2 waiting · Click to see". The label goes when the pointer leaves.
- R-4. When the user clicks the bubble, the app shall open the quick sheet on the tab of R-14; a
  click on the bubble while the sheet is open closes it.
- R-5. When the user right-clicks (or Control-clicks) the bubble, the app shall show the menu-bar
  menu beside it, with the same items, without activating the app.
- R-6. When the user presses the quick-sheet shortcut, the app shall open the sheet with the
  cursor in the ask box, or close it if open, even while "Show while idle" is off. The shortcut is
  set in Settings → Shortcuts; default per QS-4.
- R-7. While a dictation records or works, the bubble shall not respond to hover, click, drag or
  the shortcut: the pill is on screen in its place.

### Moving the bubble *(QS-3)*

- R-8. When the user drags the bubble, it shall follow the pointer anywhere on any screen, with no
  lag behind the pointer, and a press shorter than 4 pt of movement counts as a click, not a drag.
- R-9. When the user lets go, the bubble shall glide (180 ms) to the nearest edge of that screen's
  usable area, 12 pt in, and the app shall remember that place for that screen arrangement and use
  it after a restart; with that screen gone, the bubble goes back to the main screen's bottom
  centre.
- R-10. The pill, every card and the sheet shall grow from the bubble's place: upward when the
  bubble is in the lower half of the screen, downward in the upper half, centred on the bubble and
  kept inside the screen's usable area. There is never a pointer or tail between them (U-8).
- R-11. "Reset position" in the right-click menu and in Settings → General shall put the bubble
  back at the bottom centre.

### The ring and the halo

- R-12. When something arrives that the owner has not seen, the bubble shall show the violet halo,
  breathing three times (3.2 s each), then a still ring while anything unseen remains (U-13). No
  number on the bubble. "Something" is: a new item in Today (a task captured by voice, a task
  newly unblocked, an item from a sync; today's signal for Home's sidebar dot, spec 92 R-21), and
  each new waiting item of R-17.
- R-13. The ring shall clear when everything unseen has been shown: Today's new items when the
  sheet's Today tab or Home's Home page is shown (which also clears their "new" marks, as Home
  does, spec 92 R-21), waiting items when the Waiting tab or Home's Home page is shown. Home's
  sidebar dot follows the same state.

*Note:* while a meeting is recorded (0.4), the ring will be red and steady whatever else waits
(UX.md safety rule). Nothing in 0.2 sets it.

### The quick sheet

- R-14. The quick sheet shall open on **Waiting** when the ring is on, otherwise on the tab it was
  last closed on, and on **Today** the first time each day.
- R-15. The sheet shall be 420 pt wide and 520 pt tall *(QS-2)*, dark in both appearances, with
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
- R-23. The ask box shall take what is typed and send it through the command router as if spoken
  after the name (spec 27): a question opens or continues a thread on the Chat tab; a command shows
  its card from the sheet; holding Fn while the box has the cursor puts the dictated words in the
  box instead of pasting them elsewhere (spec 271, R-10).
- R-24. Only the ask box shall take keyboard focus, and only when the user clicks into it or opens
  the sheet with the shortcut (R-6); the app is not activated and keeps its place in the window
  order. Esc in the box, or closing the sheet, gives the keyboard back to the app that had it.
- R-25. While the ask box does not have the cursor, the sheet shall take sheet keys without focus:
  ↑ and ↓ move between rows, ↵ does the selected row's main action (on a task: mark it done, with
  ⌘Z to undo), ⌘↵ its second, ⌘1 to ⌘4 switch tabs, ⌘↑ pops out, Esc closes. Space and letters
  are never sheet keys: they count as typing for the app in front. The first key typed into the app in
  front releases them; the sheet then answers clicks and says "Click to choose".
- R-26. The sheet shall close on Esc, a click on the bubble, a click outside it, holding the
  dictation hotkey while the ask box does not have the cursor (the pill takes its place), popping
  out, or 2 minutes with neither a key nor the pointer over it. It shrinks back into the bubble.
- R-27. **Open in HyperMe ⌘↑** shall open the Home window on the matching place: Today → the Home
  page, Waiting → the Home page, Chat → the thread shown, Dictations → History (Home's targets,
  spec 98 R-6), and close the sheet.
- R-28. The sheet's content shall be read from the local stores when it opens and when a tab is
  shown (task store, calendar mirror, history, chats, connector states); nothing leaves the Mac to
  open it or switch tabs. Only a question or command from the ask box goes to a provider, under
  the rules of specs 27 and 271.

### After a spoken question

- R-29. The answer card shall always show **Open in Chat ⌘O** in place of today's "More in Chat
  ⌘O", whatever the answer's length; ⌘O opens that thread (by its id) in Home → Chat. The thread
  is also the sheet's Chat tab until a newer one exists. This amends spec 271 R-2 and AC-2 (the
  button only past four lines) once this spec is approved; spec 271 itself is not edited (specs
  README).

### Pop-ups from the bubble

- R-30. A card shall rise from the bubble on its own only for: a command just spoken or typed
  (spec 27), an answer just asked for (spec 271), the morning card (spec 92, R-15), the two nudges
  of the day (a meeting in a few minutes, a task due soon; spec 92, R-22), the alert that a job
  failed twice (spec 92, R-36), and the "Needs your OK" alert of a connector, at most once a day per
  account (spec 166, R-8). Every other new thing only rings the bubble (R-12) and waits in the
  sheet and Home, as spec 92 R-22 already asks ("no card or sound").
- R-31. A card that rose on its own and was not answered shall shrink back into the bubble as its
  ring, and its item stays in the sheet (UX.md, "Alerts").

### Budgets

- R-32. Click on the bubble to the sheet's first frame with content under 100 ms at the median on
  the owner's Mac; the spring runs beside the content, never before it. A tab switch under 50 ms.
- R-33. While dragging, the bubble shall stay under the pointer at the display's frame rate (no
  visible lag on a 120 Hz screen).
- R-34. Idle memory with the bubble shown, ringed or not, shall be within 2 MB of today's bead;
  with the sheet open, at most 20 MB more; 30 s after it closes, within 2 MB of before.
- R-35. Idle CPU with the bubble shown, ringed or not, shall stay at 0.0% over 100 s outside the
  three breaths. At rest nothing animates or ticks, and the only native work is the panel's
  pointer tracking.
- R-36. The bubble shall add no process at rest: it is drawn in the pill's existing page (design.md,
  QS-8).

### With the preview switch off

- R-37. While the 0.2 preview switch is off, the bubble shall behave exactly as in 0.1: fixed at
  the bottom centre, a click opens Settings → General, and no hover label, menu, drag, ring or
  shortcut; Settings shows no shortcut row and no "Reset position". (Preview off only.)

## Acceptance criteria

*(fake)* runs in CI without a window or with the page under fixtures; *(page)* runs in the UI
screenshot tests (`app/ui-tests`); *(live)* is checked on the owner's Mac, numbers to
`docs/results/`.

- AC-1 *(fake)*: Preview off: a click opens Settings at General; no hover label, menu, drag, ring
  or shortcut, and Settings has no shortcut row or Reset position; the bubble's place is the bottom
  centre whatever was saved. Preview on: a click opens the sheet and a second click closes it; a
  hover of 399 ms shows no label and one of 400 ms does, with the waiting count when something
  waits. (R-3, R-4, R-37)
- AC-2 *(fake)*: The bubble's panel keeps `can_become_key_window: false` and the non-activating
  style; hover, click, right-click, drag and the shortcut call nothing that activates the app (a
  fake panel records the calls). (R-2, R-5)
- AC-3 *(live)*: In TextEdit with text selected and the cursor mid-word: hover the bubble, drag it,
  open the sheet by click, switch tabs with ⌘1 to ⌘4, move with ↑ ↓, close with Esc, right-click
  and dismiss the menu. TextEdit stays frontmost, the selection is unchanged, typing goes on in
  TextEdit. Then open with the shortcut, type a question, press Esc: the keyboard is back in
  TextEdit at the same place. (R-2, R-24, R-25)
- AC-4 *(fake)*: Placement: for bubble places in each corner, edge and the centre of a 1512 by 913
  and a 1920 by 1080 screen, the snapped place is 12 pt inside the nearest edge, and the pill,
  every card size and the sheet open on the side of R-10 and stay inside the usable area; a
  4 pt press is a click; a saved place for a missing screen falls back to the bottom centre.
  (R-8 to R-11)
- AC-5 *(fake)*: The sheet's model, built from fixture stores, gives each tab its rows in R-18 to
  R-21's order with the right counts, the empty lines of R-22, and the opening tab of R-14.
  (R-14, R-16, R-18 to R-22)
- AC-6 *(fake)*: Waiting items come from each R-17 source in the fixture; each Review resolves to
  its place; the sheet's model offers no command that approves, sends or creates. (R-17, R-19)
- AC-7 *(fake)*: Building the model from 10 000 tasks, 1 000 dictations and 200 threads takes under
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
  the hotkey with the sheet open (cursor not in the box) shows the recording pill; while recording
  or working, hover, click, drag and the shortcut do nothing. (R-7, R-26)
- AC-17 *(fake)*: The shortcut opens the sheet with the cursor in the ask box, closes it when
  open, works with "Show while idle" off, and a shortcut that clashes with the dictation hotkey is
  refused in Settings. (R-6, R-24)
- AC-12 *(fake)*: A new Today item and each R-17 source set the ring; showing the Today tab clears
  Today's part and its "new" marks, the Waiting tab clears the waiting part, Home's Home page clears
  both, and Home's sidebar dot follows; the page receives the three-breath flag only for something
  not seen before. (R-12, R-13)
- AC-13 *(fake)*: An answer card of one line shows "Open in Chat ⌘O", and ⌘O opens Home at that
  thread even when a newer typed thread exists. (R-29)
- AC-14 *(fake)*: Each kind of R-30 shows a card, a connector's "Needs your OK" at most once a day;
  a task arriving and a dictionary suggestion only set the ring; an unanswered morning card or nudge leaves the ring and its
  item in the sheet. (R-30, R-31)
- AC-15 *(page)*: Screenshots of each tab with content and empty, the hover label, the bubble with
  and without its ring, the sheet opening downward from a top-edge bubble, and the answer card;
  the layout check passes and every style uses the tokens. (R-3, R-10, R-15, R-16, R-22, R-29)
- AC-16 *(live)*: On the owner's Mac: 20 clicks for click to first frame; a 30 s drag recorded at
  the display's rate with the bubble's lag behind the pointer measured; idle footprint with the
  bubble, with the ring, with the sheet open and 30 s after it closes; idle CPU over 100 s with the
  ring on. Numbers to `docs/results/`. (R-32 to R-36)

## Non-goals (0.2)

- **Meetings and a calendar tab.** Meetings are 0.4 and Calendar is a Home section in 0.3 (#232);
  the Today tab shows only the next event. A Meetings tab joins the sheet in 0.4 (design.md).
- **Side chats, attachments, memory notes** ("learned: …"), as in the reference: Chat stays short
  threads (spec 271 non-goals), memory is after 1.0.
- **Mark done or "not important" on waiting items.** In 0.2 every waiting item is answered where it
  lives (R-19); dismissing from the sheet can come when there are many kinds.
- **Running work** ("Now"): nothing runs in the background in 0.2.
- **Resizing the sheet** or a sheet as large as the reference's (most of the screen): QS-2.
- **Linux and Windows.** The pill is macOS only; design.md says what carries over.

## Pre-mortem

It is three months later and this failed. Why?

| Why it failed | What prevents it |
| --- | --- |
| Clicking the bubble pulled focus, and a stray ↵ or space went into the sheet | Non-activating panel; only the ask box takes the keyboard, on a click or the shortcut (R-2, R-24), AC-3 |
| The sheet grew into a second Home nobody opens | Four tabs, no settings, Older chats and pop-out lead to Home (R-16, R-20, R-27) |
| The bubble pulsed all day and the owner turned it off | Three breaths then a still ring, only for things that wait for him (R-12, R-30) |
| Every task and proposal popped a card over his work | Cards rise only for what he just asked for, the morning card, two nudges and failures (R-30), AC-14 |
| A dragged bubble ended half off-screen, or its cards opened off the edge | Snap to an edge, cards grow toward the screen, fallback when a screen goes (R-9, R-10), AC-4 |
| The bubble lagged behind the pointer while dragging | A native window drag by the window server, not position updates from the page (design.md), AC-16 |
| The bubble cost memory or CPU at rest | Drawn in the existing page, nothing running at rest (R-34 to R-36), AC-16 |
| The answer he wanted to read again was gone | Open in Chat on every card, the Chat tab (R-20, R-29), AC-13 |
| The sheet approved something without a preview | Review only opens the place where the preview lives (R-19), AC-6 |
| A rewrite in Swift doubled the UI code and stalled 0.2 | Same panel and page; native code only for panel hooks (design.md, QS-8) |

## Questions for the owner

Open. The recommendation is first; each is in plain product words.

| # | Question | Options | Answer |
| --- | --- | --- | --- |
| QS-1 | A box to type to Hyper, at the bottom of the sheet | A: yes, on every tab, as in your picture; it takes the keyboard only when you click into it or use the shortcut. B: no box; hold Fn to ask, type only in Home | Open |
| QS-2 | How big the sheet is | A: medium, about a third of a laptop screen's width and half its height, with tabs (420 by 520 pt). B: small, one page with no tabs, as planned on 26 November. C: large, most of the screen, as in your picture | Open |
| QS-3 | Where the bubble lives | A: you can drag it anywhere; it snaps to the nearest edge and stays; everything grows from it; bottom centre to start. B: fixed at the bottom centre (as decided on 26 November, U-8). C: draggable along the bottom edge only | Open. A changes U-8's "bottom centre" but keeps its "one shape, one place to look" |
| QS-4 | The keyboard shortcut that opens the sheet with the cursor in the box | A: ⌃⌥Space, changeable. B: ⌥Space (often taken by launchers; unverified for any one app). C: none by default | Open |
| QS-5 | What pops up from the bubble without being asked | A: only the morning card, the two nudges (meeting soon, task due) and failures; the rest rings the bubble. B: also a card for each new thing that needs you. C: nothing; everything rings | Open |
| QS-6 | The alert mark on the bubble | A: the violet ring, no number on the bubble; the count shows on the Waiting tab and when you hover. B: a small red number on the bubble, as in your picture | Open |
| QS-7 | Mark tasks done from the sheet | A: yes, with ⌘Z to undo. B: read only; open Today to change anything | Open |
| QS-8 | Build the bubble natively (Swift) | A: no: keep it in the current panel and page, with a native window drag, so it drags as smoothly; build natively only if the live check fails. B: a native bubble that opens the current sheet. C: everything native | Open; reasons in design.md |
| QS-9 | Which tab the sheet opens on | A: Waiting when something waits, otherwise where you left it, Today first each day. B: always Today. C: always Chat | Open |
| QS-10 | The pop-out key | A: ⌘↑ "Open in HyperMe" opens the Home window on the same place. B: a button only | Open |

The picture the coordinator first lacked was received the same day (described above, not stored).

## Decisions

| # | Decision | Source |
| --- | --- | --- |
| D-1 | One shape; the bubble at rest is option B (glass that breathes); a click opens a small quick sheet with a way into Home | Owner, 26 November 2026, U-8, U-10, U-13 |
| D-2 | Recommended, pending QS-8: the bubble and sheet stay in the existing pill panel and page; native code only for panel hooks (window drag, pointer tracking, click outside, the context menu) | This spec; design.md |
| D-3 | Every new surface behind the 0.2 preview switch; preview off is 0.1 exactly | Owner, 29 November 2026 (0.2 plan) |
| D-4 | The reference picture is an idea of how to interact, not a look to copy; HyperMe's own look stays, and nothing in the repository shows or names the reference app | Owner, 2 December 2026, relayed by the 0.2 coordinator; U-8 |
