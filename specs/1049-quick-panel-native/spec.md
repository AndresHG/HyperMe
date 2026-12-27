# The quick panel in native Swift, moving with Hyper

**Status:** approved by the owner, 17 December 2026: "Aprobado", with one change to the tabs ("creo
que es mejor tener solo una pestaña, que es el todo"), recorded on PR #1056; amended for that change
(section 5.7) and re-read by the critic (section 16).
**Issue:** [#1049](https://github.com/AndresHG/hyperme/issues/1049). **Size:** L (a new native
surface, a new interface between Swift and Rust, a change to spec 391's D-7 and D-8, and new
pointer behaviour while dragging).
**Version:** the owner's feedback list, theme D (Hyper and the quick panel), shipped in a 0.3.x
wave (`docs/RELEASES.md`). The theme D items it carries: 3 (the panel stays open and moves with
Hyper), 4 (the difference between the to-do list and Waiting is unclear), 20 (Dictations: a click
copies, a double-click opens Home) and 50 (this issue).
**Changes:** [spec 391](../391-dot-quick-sheet/spec.md): D-8 ("only the bubble is Swift") for the
quick panel; D-7 and R-44 (the panel built from Home's own web pieces); R-26 (the start of a drag
closes the sheet); R-45 (the sheet is the pill's web page). Spec 391 is not edited (specs README);
section 12 says what replaces what.
**Traces to:** the owner's words on #1049 (17 December 2026); feedback item 3; the owner's choice
on [#1048](https://github.com/AndresHG/hyperme/issues/1048) (the quick panel shows sources as icons
only; mail rows show Reply, Draft and ⋯ on hover); [UX.md](../../docs/UX.md) "The quick sheet";
[DESIGN.md](../../docs/DESIGN.md); [theme: Hyper, the panel and the look](../../docs/themes/hyper-panel-look.md).
**Mockups** (rendered by a machine from [docs/ux/quick-panel-native.html](../../docs/ux/quick-panel-native.html),
headless):
[frame A](../../docs/ux/quick-panel-native/frame-a.png): the panel open beside Hyper, with a mail
row hovered;
[frame B](../../docs/ux/quick-panel-native/frame-b.png): dragging Hyper with the panel open;
[frame C](../../docs/ux/quick-panel-native/frame-c.png): what stays in the panel and what opens
Home. Hyper is drawn as a placeholder orb in them, not the real avatar.
**Design input:** a design pass in a fresh context wrote the interaction proposal that sections 5
and 6 adopt. Its "new" choices are the owner's questions in section 13.

## 1. Problem

The owner, 17 December 2026: "habría que meter que el quick panel fuera en Swift para que fuera
nativo y se moviera a la vez que el avatar… el panel general… me está bien como está. Pero el quick
panel y el avatar… todo lo que tiene que ver con la pestaña que se mueve y con la interacción
dinámica… en Swift estaría mejor… meter algún diseñador… para montar espec cómo queremos que esté
bien la interacción con ese quick panel… otro agente… lo tiene todo en el quick panel. Yo creo que
nosotros no queremos eso, pero es interesante ver hasta dónde tiene que llegar el quick panel y
hasta dónde llega el panel general."

What exists (master at 74a2f64):

- **Hyper** is a native Swift panel (`crates/hyperme-platform/swift/HyperMeBubble`). It reports
  events to Rust and takes commands through a plain C interface (`CInterface.swift`). Its drag is
  the window server's (`performDrag(with:)`, `Bubble.swift:911`).
- **The quick panel** (spec 391 calls it the quick sheet) is a Svelte page,
  `app/web/src/pill/sheet/QuickSheet.svelte` (675 lines). It is loaded lazily inside the pill's web
  page, in the pill's Tauri `NSPanel` (`main.rs:540`), and it is built from Home's own pieces
  (`lib/pieces/TaskRow`, `ChatTurn`, `DictationText`, `MeetingLine`, `WaitingRow`; R-44). It has
  four tabs: Today, Waiting, Chat and Dictations.
- **Its data** comes through typed Tauri commands (tauri-specta, `bindings.rs`): `sheet_open`,
  `sheet_today`, `home_waiting`, `chat_threads`, `chat_turns`, `home_page`. Its actions go through
  `tasks_act`, `tasks_close_at_source`, `sheet_review`, `sheet_pop_out`, `home_copy`, `home_paste`,
  `home_retry` and the `sheet_ask*` commands. Keys reach it without focus through the card-keys
  event tap (`card_keys/macos.rs:193`), which Rust turns into `sheet-key` events.
- **A drag of Hyper closes it**: `dragStarted` → `Action::CloseSheet(Close::Drag)`
  (`app/src-tauri/src/native_bubble.rs:255`). The panel is a separate window placed once beside
  Hyper (`runtime.rs:4060`), so nothing could make it follow.
- **What it costs, measured:** click on Hyper to the panel's first frame was 32.7 ms at the median,
  and 79.9 ms on the first open, which loads its code
  (`docs/results/2026-12-04-quick-sheet-live-check.md`). With Hyper shown and the panel closed,
  the app used 24.0 MB and its WebKit helpers about 33 MB more, 57.2 MB in all
  (`docs/results/2026-12-05-hyper-gate-96.md`). The pill's page process is 16 to 20 MB at rest.
  **Not measured:** memory with the panel open (spec 391's AC-16 never took it), and drag frame
  rate with the panel open (the panel closes on a drag). Slice 0 measures both before any native
  code (section 9).
- **Built since in the web panel:** the row that grows on hover (#1048), in `TaskRow.svelte`
  (PR #1033, merged 18 December 2026).

## 2. Goal

One rule, the same as spec 391's: **talk with Fn, glance and act with a click, settle in Home.**
This spec adds three things:

1. The quick panel is a native Swift panel, a child of Hyper's window. When Hyper moves, the panel
   moves in the same frame. A drag of Hyper no longer closes it (feedback item 3: "the menu should
   move along with Hyper").
2. Its interaction is written down with numbers: open, close, drag, resize, focus, keys, the ask
   box, rows that grow on hover, and timing (section 5).
3. Its scope against Home is written down as a rule with tests (section 4), so the panel never
   becomes a second Home.

Home stays the web window it is. The pill, the cards and the Draft panel stay web in this spec
(section 11, Q-9). Every decision stays in Rust: Swift draws and reports, as Hyper does.

## 3. Words used here

- **Quick panel (the panel):** the dark panel that opens beside Hyper. Spec 391's "quick sheet".
- **Hyper:** the native bubble (spec 391, D-12).
- **Panel model:** what the panel shows, as one value Rust builds and sends to Swift (section 7.2).
- **Intent:** what the user did in the panel (a row's action, a tab, a typed question), which Swift
  reports to Rust. Swift never acts on an intent itself.
- **Side:** where the panel lies against Hyper: one of the six of spec 391 R-10 (up and left,
  above, up and right, down and left, below, down and right).
- **Hop:** the panel moving to the other side of Hyper during a drag, when its side no longer fits.
- **Grown row:** a mail row that shows Reply, Draft and ⋯ on a second line (#1048).
- **Panel keys:** spec 391's "sheet keys", taken through the event tap without focus.

## 4. Scope: what the panel does and what stays in Home

### 4.1 What comparable tools do

Sources were read on 17 December 2026. "Search summary" marks a claim seen only in search results,
not on a page that was opened. The full notes are outside the repository, in the session's shared
notes (`1049-prior-art.md`).

| Tool | The small surface | The main window | The hand-off |
| --- | --- | --- | --- |
| Raycast Quick AI ([manual](https://manual.raycast.com/ai/quick-ai)) | One question with follow-ups, from the launcher | AI Chat: history, longer context, tools | ⌘J carries the conversation over |
| Claude quick entry ([help](https://support.claude.com/en/articles/12626668-use-quick-entry-with-claude-desktop-on-mac)) | Starts one chat, with a screenshot or dictation | The app | Not stated |
| ChatGPT chat bar ([help](https://help.openai.com/en/articles/9295241-how-to-launch-the-chat-bar)) | ⌥Space starts a chat without switching windows | The app; a chat can pop out to a companion window in front (search summary, [iMore](https://www.imore.com/apps/mac-apps/chatgpt-upgrade-for-mac-now-better-than-ever-for-productivity)) | Pop-out |
| Things Quick Entry ([support](https://culturedcode.com/things/support/articles/2249437/)) | Capture one to-do | Everything else | None |
| Fantastical mini window ([help](https://flexibits.com/fantastical/help/calendar-views)) | Upcoming events, Join, an input line | Year view, sidebar | Detach the mini window |
| Wispr Flow ([Flow Bar](https://docs.wisprflow.ai/articles/1613138227-changes-to-flow-bar-bubbles-polish-fetch-links-and-scratchpad), [Hub](https://docs.wisprflow.ai/articles/5096240724-navigating-the-wispr-flow-app-desktop-ios-and-android)) | Status and dictation | Hub: history, stats, settings | Open the Hub |
| Little Arc ([help](https://resources.arc.net/hc/en-us/articles/19235387524503-Little-Arc-Quick-Lookups-Instant-Triaging)) | One page, triaged quickly | The main browser | "Open In", ⌘O |

Wispr Flow took items out of its small bar in 2026 (Fetch Links, Scratchpad; same source), so
the trend is toward less in the small surface. Apple's guidelines say a popover should hold "a few
related tasks", should not grow too big, and may be detached into a panel
([popovers](https://developer.apple.com/design/human-interface-guidelines/popovers)). They also say
a panel should avoid controls that need typing
([panels](https://developer.apple.com/design/human-interface-guidelines/panels)). The ask box goes
against that line. It is kept because the owner chose it (spec 391, QS-1), and it takes the
keyboard only when clicked.

**The agent that puts everything in its panel.** The owner described such an app on
2 December 2026 (spec 391, "Problem"): a large panel with chat, "needs you", to-dos, meetings and
dictation tabs, and a pop-out. The research found no public product documented that way, and no
user reports of what goes wrong with that shape. So the case against it is unverified from users;
it rests on Apple's guidelines and on what the tools above do. Two candidates that come close
([Littlebird](https://www.producthunt.com/products/littlebird/reviews),
[Cluely](https://www.eesel.ai/blog/cluely-reviews)) draw complaints about cost, lag and
suggestions, not about the panel's layout.

**The pattern, from these sources:** glance, capture and act on one item in the small surface.
Compose, browse history, configure and do work of several steps in the main window. One key carries
the state over (Raycast ⌘J, Arc ⌘O, HyperMe's ⌘↑).

### 4.2 The rule

**Glance and act on one thing in the panel; compose, configure, browse, edit and review in Home.**
Something belongs in the panel only if it passes all five tests. When one test fails, it is Home's,
or the preview place's:

1. Each item fits on one line (a grown mail row's action line is the one exception, #1048).
2. One click or one key finishes it.
3. It can be undone on the spot, or it opens a preview place instead of acting.
4. It needs no second field and no choice among options.
5. The list is short: at most ten rows, then "n more in HyperMe".

The panel never approves, sends or creates anything that leaves the Mac (`CLAUDE.md`; spec 391,
R-19). It has no settings, no sidebar and no list of past threads.

### 4.3 The split, area by area

| Area | In the panel | Only in Home | Where "Open in HyperMe ⌘↑" lands |
| --- | --- | --- | --- |
| Calendar | The next event today: time, "in 12 min", Join | Week and day views; creating, moving or reading events | Home page, the schedule |
| Tasks | Today's and overdue tasks, in To do; tick done, ⌘Z; the GitHub close offer (spec 391, R-18) | Undated tasks and the backlog, dependencies, new task, edit, reorder, mirrors | Home page; with a task selected, that task (Q-8) |
| Mail | Threads waiting for the owner's reply, in To do; Reply opens Gmail; Draft opens the Draft panel, where its preview is; ⋯ | The full list, draft editing and approval, the thread itself | Home's mail list; with a thread selected, that thread (Q-8) |
| What waits for a yes | In To do, first: what waits, and Review opens its place | The places: the account page in Settings, the Dictionary, the draft's preview | The item's own place |
| Chat | The newest thread, the ask box, the streamed answer | The list of threads, older chats, rename, delete | The thread shown |
| Dictations | The last ten; a click copies, ⌘↵ pastes again, Retry; a double-click opens it in History (item 20) | History, audio, corrections, diagnostics | History, at that dictation |
| Dictionary, Insights, Commands, Settings, Help, Report a problem | Nothing | Everything | Not applicable |

## 5. Interaction

Every timing below is a target the Swift render tests and the live checks hold (section 9). A
choice marked *(new)* is not decided by a written rule yet and is a question in section 13; the
rest follows spec 391 as cited.

### 5.1 Open and close

- Opens on a click on Hyper or ⌥Space (spec 391, R-4, R-6), beside Hyper on the side of R-10
  (diagonally toward the screen's middle; straight up at the exact bottom centre, D-20), 8 pt from
  Hyper's cell, never over it, at the remembered size (R-15, R-40). The tab it opens on follows
  R-14.
- **Open:** a 180 ms spring, scaling from 0.94 to 1 from the corner nearest Hyper, with a fade that
  ends at 120 ms. Content is in the first frame: the spring never runs before the content (R-32).
  *(#1243)* The fade starts at 1 %, with Reduce motion too: from 0 the opening was often not drawn.
  Hyper turns to the panel and presents it (R-54).
- **Close** *(new numbers inside spec 391's 180 ms family)*: 140 ms ease-in, scaling to 0.96, with
  a fade. It closes on everything R-26 lists **except the start of a drag** (section 5.2).
  *(#1243)* While it fades it is already closed for the keyboard, the pointer and every command.
  When a card, a Draft or a dictation's pill takes its place it goes at once, with no fade (R-14b),
  and opened again during the fade it opens from how it looks then.
- **The window's shadow** *(#1243, a default, not yet the owner's answer)*: off while the panel opens
  or closes, as macOS keeps it at the panel's full size while the content scales. It goes in the
  close's first frame and comes back, with the panel's rim, in one frame after the opening. That
  was 83 to 84 ms after the last frame without it, in three openings on GitHub's hosted Mac (screen
  recording at 1x, about 17 ms a frame, light backdrop, run 51622268676). Not measured on a real
  Mac yet; the owner sees it at real speed in the hands-on steps of 0.3.5.
- **Reduce motion:** every movement becomes a 100 ms fade.

### 5.2 Dragging Hyper with the panel open (feedback item 3)

- The panel is a child window of Hyper's panel, at a fixed offset, so the window server moves both
  in the same frame: 1:1, no easing, no lag. A drag never counts as a click outside, and the panel
  stays open (owner, 6 December 2026, item 3: "the menu should move along with Hyper"). The
  two-minute idle clock waits during a drag.
- **It keeps its side while the side fits.** The side is not chosen again on every move, so it
  cannot flicker at the screen's middle.
- **It hops only when forced** *(new, Q-2)*: when the panel would pass the 12 pt margin of the
  usable area on its side, and the other side on that axis fits. Each axis hops on its own. A hop
  is one step: the panel is on its new side at once, and its content slides in 16 pt and fades in
  there over 120 ms, from 1 % as the opening does *(#1243)*; with Reduce motion it only fades in, over
  100 ms *(#1243)*. *(One step: default, 24 December 2026 with Reduce motion and 25 December without,
  [#1441](https://github.com/AndresHG/hyperme/issues/1441); owner may veto.)* It never crosses over
  Hyper. It cannot hop back for 400 ms. Hyper turns to the new side (R-54). Before, the old side slid
  away and faded out over 80 ms first. Recorded on GitHub's hosted Mac, a virtual one, the second half
  came late: with Reduce motion it was not drawn in 4 hops of 16 (run 51651939801), and without it the
  hop took 258 ms at the median and not 200, with no panel on the screen for 83 to 183 ms in the
  middle (run 51696597885).
- **It also hops when its side is too small to use** *(owner, 22 December 2026, D-10, #1239)*: on
  an axis where its side has less than the smallest usable size (360 wide, 400 high) and the other
  side has at least that, it hops there, at the remembered size or the room there is.
- **Either hop needs the other side to be 24 pt better** *(#1239)* than the panel's own, so moving
  Hyper a few points back and forth never flips the panel; until then it shrinks by those points.
  The 400 ms hold stays too.
- **One exception to the 400 ms** *(default, 24 December 2026, owner may veto, #1235)*: when its
  side has no room at all, the panel hops back at once, if the other side takes it by the rules
  above. Otherwise Hyper thrown to an edge and straight back left the panel off the margin. A side
  that is only small keeps the 400 ms, and so does any side while another screen is within 192 pt of
  the middle of Hyper: where two screens meet, a wavering hand would make the panel flicker. There
  it can still lie past the margin until the 400 ms end: on the other screen, across the edge, or
  partly off both when thrown along it.
- **Neither side is usable:** it keeps its side and shrinks to the room there is, live, never below
  what fits (R-39: "the minimum gives way"). The remembered size does not change by a hop or a
  shrink. A side that is usable but holds less than the remembered size also shrinks the panel,
  when the other side does not hold that size either.
- **Across screens:** the panel belongs to the screen that holds the middle of Hyper's cell. It
  stays fully inside that screen's usable area, never across the seam, and on crossing it applies
  the rules above against the new screen.
- **Along the edge:** on the axis along the edge it slides to stay 12 pt inside, as R-10 already
  does.
- **Drop** *(new, Q-3)*: nothing moves. The panel keeps the side it has until it closes; the next
  open applies R-10 again. One exception (D-10): let go inside the 400 ms hold on a side too small
  to use, it makes the hop that was due.
- **Where Hyper is during a drag.** AppKit's own `panel.frame` lags the window server during
  `performDrag(with:)` (the 5 December bug recorded at `windowServerDragEnded`, `Bubble.swift`),
  by up to 12 pt on the runner. The press frame plus the pointer's move since then (as
  `windowServerDragEnded`'s fallback already does) decides *when* to hop or shrink. The new frame
  of the child is then set from Hyper's frame as AppKit holds it (`panel.frame`), not from the
  press plus the pointer and not from the window server: the window server keeps a child at its
  offset from that frame, and slice 0 measured R-19's 1 pt holding only this way
  (`docs/results/2026-12-18-quick-panel-slice-0.md`; amended in slice 1). The pointer is sampled
  by the loop that already runs after `performDrag` returns (`Bubble.swift:918`); the geometry
  function (section 7.2) is the only work done per sample.
- **If the child does not follow, or Swift gets no samples during a drag, on some macOS
  version** (section 7.4, risk 1): the panel is hidden at the drag's start and shown again at the
  drop on its side, without closing. Slice 0 decides which path ships on macOS 26, and the record
  names macOS 13 to 15 as not checked.
- **Hyper let go off every screen:** as spec 391 R-9, Hyper lands on the nearest screen, and the
  panel is placed again against it once Hyper's glide ends.
- **Hyper moved without a drag** (Reset position's glide, a screen change, a place from Rust): the
  child moves with it, and Rust places the panel again when the move ends, so it never stays
  outside the usable area.
- **Commands during a drag:** a place from Rust that arrives during a drag is dropped, as Hyper's
  own are (#518); the panel's other commands wait for the drop. The geometry function is the only
  work done per frame.

### 5.3 Resizing

As spec 391 R-38 to R-42, now drawn natively: the grip is always drawn in the corner farthest from
Hyper, and it moves to the new far corner after a hop. The far edge and the side edge at the grip
also resize, if the slice 0 spike shows the resize cursor works while another app is in front.
The edge follows the pointer at the display's frame rate, with no animation. The minimum is
360 by 400 pt. One size is remembered; a side shown shorter than it for lack of room keeps its
remembered length, unless the drag shortens it by 12 pt or more, or to the minimum (#1235). A double-click on the grip
returns to 420 by 520 with a 180 ms spring. Resizing never activates the app.

### 5.4 Focus and keys

As spec 391 R-24 and R-25: the panel is non-activating, and only the ask box may take the keyboard,
on a click into it or on ⌥Space. Panel keys work through the event tap without focus: ↑ and ↓ move
the selection, ↵ does the selected row's main action, ⌘↵ its second, ⌘1 to ⌘3 switch tabs, ⌘↑
opens Home, ⌘Z undoes a tick, and Esc closes. The first key typed into the app in front releases
them (the highlight fades in 120 ms and "Click to choose" shows). Also:

- Nothing is selected when the panel opens. As today, while the panel keys are held, ↵, ↑, ↓ and
  Esc are taken from the app in front whatever is selected: ↵ with nothing selected does nothing
  and does not reach the app (it is not passed through). ↑ or ↓ then selects the first or last row.
  When a row leaves (a tick, a reply arriving), the selection stays at the same place in the list,
  clamped to its last row, as today (`QuickSheet.svelte:184`). The selection is Rust's; hover is
  Swift's and never moves the selection.
- Esc in the ask box first lets the keyboard go back to the app that had it, keeping the text. A
  second Esc closes the panel (as today, `QuickSheet.svelte:383` and `:267`). A dictation into the
  box is cancelled by that first Esc in every phase, "Writing…" included, as in the web box.
- *(Q-6, accepted)* Tab does nothing in the panel: there is no chain of focus stops. ⌘1 to ⌘3 and ⌘↑
  also work while the ask box has the cursor.
- If the panel stops being key some other way (⌘Tab), the box lets go too.
- *(#1493)* **The shortcut is HyperMe's alone:** the app in front does not receive ⌥Space. HyperMe
  hears it as before (spec 391, R-6) and also registers the same chord with macOS, shared with other
  apps, so that macOS holds the key back. Either one opens or closes the panel, once for each press, so
  the shortcut works where only one of them hears it. Where macOS cannot (a chord with Fn, a refusal, another app
  that holds it alone) the panel still opens, and the key may reach the app as before.
- *(#1493; default, 25 December 2026, the owner may change it)* **⌥Space in a password field** opens
  the panel, and nothing is typed into the password. HyperMe reads nothing of that field: opening the
  panel, by any way, takes no text before the cursor and no selection from the app in front.
- *(#1493; default, 25 December 2026, the owner may change it)* **⌥Space means one thing everywhere:**
  in History's details too it opens the panel and no longer plays or pauses. There Space plays and
  pauses while the player has the focus.

### 5.5 The ask box

As spec 391 R-23 and its amendments: ↵ sends; text starting with the name goes through the router,
anything else to Chat; holding Fn while the box has the cursor puts the words in the box; ↵ while
listening ends the dictation; Esc cancels it. An answer streams on the Chat tab as the last turn,
with no typing effect (the panel switches to Chat with a 120 ms cross-fade). A command's card
replaces the panel (R-53). A failure is one red line under the box, with Retry as the accent
button (theme rule). *(new, Q-7)* The box grows to three lines for long or pasted text, then
scrolls; ⇧↵ makes a new line.

Who owns the box: a click in it reports `ask_focus` to Rust, and Rust answers with a focus
command only when `ask_take_cursor`'s checks pass (the panel is the view, `panel_may_take_key()`
allows it, issue 561); the panel's `canBecomeKey` is false until then. So Swift never takes the
keyboard by itself, and `KeyHolder` and `FieldInserter::field_has_keyboard` (`ask_box.rs`) count
the native box as they count the web one. The text field holds the box's text, and Swift reports
every edit to Rust (`ask_edited`), so Rust's copy never drifts from the screen, an edit and a
change of Rust's that cross on the way both kept (#1176); Rust inserts
dictated words at the caret (`ask_text`); with the cursor in the box, a click beside its text puts
the caret at the nearest letter and never selects the text, which the next letter would replace
(#1329); the text stays across an Esc that lets the keyboard go, and Rust clears it when the panel
closes. The ↵ phases of spec 391 R-23 (↵ waits while "Writing…" or a question runs, a held ↵ counts
once, ↵ while listening ends the dictation) are Rust rules (section 7.6).

### 5.6 Rows

One line per row, 28 pt (`--row-height`). A task row has the done circle, a source icon (14 pt, no
tint, the secondary label colour: a grey person for the owner's own tasks, a plain glyph of our
own for GitHub and one for Linear, never the companies' logos (owner, 19 December 2026, #1122:
the logos in the mockups are replaced by our own glyphs)), the title and a short note on the right ("due today", "new"). A mail row has an
envelope icon and "Sender · Subject", and no done circle (#1048).

- **Mail row, pointer:** after 250 ms on the row, it grows by 28 pt in 160 ms (ease-out,
  `--easing`) and shows **Reply**, **Draft** and **⋯** on a second line. The rows below move down;
  the rows above never move. It collapses 120 ms after the pointer leaves, in 120 ms, so crossing to
  the buttons never collapses it. While a row is growing or collapsing, hover changes wait.
- **Mail row, keyboard:** a selected mail row grows at once, with no delay. The selection
  highlight snaps and never slides. The list jumps at once to keep a grown row visible, with no
  scrolling motion (section 5.8; default and veto, #1118).
- **Mail row keys** *(new, Q-5)*: ↵ is Draft, ⌘↵ is Reply, ⇧↵ opens ⋯. The panel takes ⇧↵ only
  while a mail row is selected; otherwise it reaches the app in front untouched (default and
  veto, #1119). While ⋯ is opening, before the keys are let go, the selection does not move. ⋯ holds **Summarise in
  Chat**, **Open in HyperMe** and **Not now** (hides the row until a new reply arrives; ⌘Z undoes).
  Nothing in ⋯ sends, saves or creates anything outside the Mac. Summarise in Chat, like Draft,
  sends the thread's text to the user's own model provider, which the privacy line in `CLAUDE.md`
  allows for a summary or a draft he asks for.
- **Task tick:** the circle fills in 120 ms; the row stays 600 ms, while ⌘Z can undo it, then
  folds into the "n done" line in 180 ms. A GitHub task asks "Close it in GitHub too? ↵ Yes" in the
  note line and never closes without that yes (spec 391 R-18). As today, ↵ answers the offer only
  once it has been on screen 400 ms, and an offer that came while a key was held down (a double ↵)
  is answered only by a click (`OFFER_ARM_MS` and `keyedWhileActing`, `QuickSheet.svelte:75` and
  `:177`; review of PR 446).
- **Reduce motion:** heights change at once, and the buttons fade in 100 ms.

DESIGN.md says hover is minimal and "nothing that moves". The grown row is the owner's exception
(#1048), and DESIGN.md should say so when #683 moves the theme's rules into it.

### 5.7 Tabs

Three tabs, ⌘1 to ⌘3 or a click: **To do**, **Chat**, **Dictations** (owner, 17 December 2026,
on PR #1056: "creo que es mejor tener solo una pestaña, que es el todo, y así tenemos hueco para
poder añadir quizá otra pestaña más adelante"). This replaces spec 391 R-16's four tabs: Today and
Waiting become one tab, which answers feedback item 4. ⌘4 does nothing until a fourth tab exists.
The selected segment moves in a 180 ms spring, and the content cross-fades in 120 ms with no slide
(none with Reduce motion, where the segment fades in at its new place in 100 ms). Counts show only when there is a number and change without animation.
*(#1243, a default, not yet the owner's answer)* When a count appears or goes, or a tab's title
changes, in the same update as a switch, that switch has no motion: the new tab shows at once.

- **To do** is everything that needs doing, in one list with icons for the source, in this order:
  the next event today (time, Join); what waits for the owner's yes (a connector's OK, a draft to
  review, a task rolled over three times, dictionary suggestions), each with Review, which opens its
  place (spec 391 R-19); overdue and timed tasks; today's other tasks; mail threads waiting for his
  reply. At most ten rows, then "n more in HyperMe"; today's done tasks fold into "n done". Undated
  tasks and the backlog stay in Home (feedback item 5 said this is fine). Its count is the rows that
  need doing, the event left out. The name "To do" reads his "el todo" and feedback item 4's word;
  it can change on his word without changing anything else.
- **Chat** as spec 391 R-20. *(owner, 20 December 2026, slice 5)* It opens scrolled to the
  newest turn, with the thread's earlier turns above it. While an answer streams the view follows
  it to the end, unless the owner has scrolled up; then it stays where he put it. A click on a
  finished answer copies the whole answer and shows the quiet "Copied" line, as a dictation does
  ("Quizá pulsando sobre el mensaje?"). A click on a link in an answer opens the link and copies
  nothing. A click on a question, on "Thinking…", on an answer still streaming or on a failed one
  copies nothing. **New** empties the tab until the next question or until the panel closes; the
  next opening shows the newest thread again. A link opens in the browser and the panel stays
  open, as Join does. With the cursor not in the box, ↑, ↓ and ↵ do nothing on Chat and do not
  reach the app in front. An answer still coming when the panel closes keeps going, and the next
  opening shows it, streaming if it still is.
- **Dictations**: the last ten, one short line each, cut with an ellipsis; a click copies, a
  double-click opens it in History (R-12), ⌘↵ pastes again, Retry on a failed one (spec 391 R-21).

Spec 391's rules that named the two tabs now name To do: the panel opens on **To do** when the ring
is on, otherwise on the tab it was last closed on, and on To do the first time each day (spec 391
R-14); showing To do clears both Today's part and the waiting part of the ring and their "new" marks
(spec 391 R-13; "Today's new items" and "waiting items" are the ring's own two kinds there, kept as they are).
When To do has nothing, it says one line: "Nothing to do yet. Ask "Hyper, add a task …"" (this
replaces spec 391 R-22's lines for Today and Waiting; Chat and Dictations keep theirs). The ten-row
limit counts the waiting items, task rows and mail rows; the event line and the "n done" line are
not counted. On a selected dictation, ↵ copies it, as a click does. A Dictionary tab is only an idea for later (section 13, open question), not in this
version.

### 5.8 What never animates

The panel while Hyper is dragged (except a hop) or while it is resized; the selection moving
between rows; counts; text while it is typed or streamed; the grip; the focus ring; scrolling; the
content reflowing as the panel shrinks to fit. While the panel is open and nothing changes,
nothing runs: no animation, no timer but the one-shot idle timer.

## 6. Requirements

EARS form. "The app" is HyperMe on macOS. Spec 391's requirements for the sheet hold for the panel
unless replaced here (section 12).

### The native panel

- R-1. When the panel opens, the app shall show it as a native Swift `NSPanel` in HyperMe's own
  process: non-activating, never main, key only while the ask box has the cursor, on every space and
  over full-screen apps, a child window of Hyper's panel, and dark in both appearances. No web view
  is involved in drawing it.
- R-2. The panel shall decide nothing about what HyperMe does. It draws the panel model Rust sends
  (section 7.2) and reports intents, pointer events and its frame to Rust. What a click does, what a
  key does, what a row shows, the side and the size stay in Rust.
- R-3. The panel's colours, type sizes, spacing, radii and durations shall come from
  `app/web/src/lib/ui/tokens.css`, through a Swift file generated from it. A check fails when the
  generated file is not current.
- R-4. The panel's frame and its side shall be computed by Rust's geometry
  (`hyperme_core::geometry`, R-9 and R-10 of spec 391, and section 5.2 here), including during a
  drag. Swift calls one pure function Rust exports for it; it never computes a side itself.
- R-5. While the panel is closed, the app shall build no part of it: nothing is created before the
  first open, and nothing runs while it is hidden.

### Dragging Hyper

- R-6. When the user drags Hyper while the panel is open, the panel shall stay open and move with
  Hyper in the same display frame. This replaces spec 391 R-26's "the start of a drag of the
  bubble" as a cause to close, for the panel only: while a card or the Draft panel is the view, a
  drag of Hyper still closes it as today (Q-11).
- R-7. While Hyper is dragged, the panel shall keep its side while the side fits, hop to the other
  side on an axis only when it would pass the 12 pt margin and the other side fits, or when its
  side is smaller than 360 by 400 on that axis and the other side is not (D-10), either only when
  the other side is 24 pt better (#1239), not hop back within 400 ms unless its side has no room at all and no other screen is near (#1235: default, 24 December 2026, owner may veto), shrink to the room there is otherwise, and stay fully inside the usable area of
  the screen that holds the middle of Hyper's cell (section 5.2).
- R-8. When the drag ends, the panel shall stay where it is, on its side, open. The two-minute idle
  close counts from the drop.

### What the panel shows and does

- R-9. The panel shall show three tabs, To do, Chat and Dictations (section 5.7), with the rows of
  section 5.6, with To do holding what spec 391 R-17 to R-19 put in Today and Waiting, in the order
  of section 5.7, at most ten rows, from the same reads Home uses (spec 391 R-28: from local stores, with
  nothing leaving the Mac to open the panel or switch tabs).
- R-10. When the pointer rests 250 ms on a mail row, or a mail row is selected with the keyboard,
  the panel shall grow the row and show Reply, Draft and ⋯ under it, and collapse it 120 ms after
  the pointer leaves or the selection moves (section 5.6).
- R-11. Reply shall open the thread in Gmail; ⋯ shall offer the items Q-5 decides. When the user
  picks Draft, the native panel shall close and the web Draft panel (spec 577) shall open in the
  same frame Rust computed for the panel, or beside Hyper when Hyper has just moved and the panel
  not yet (#1251); the native panel is ordered out only once the web view
  reports its first frame drawn (`pill_drawn`), so neither shows for at most one frame. None of these
  sends, saves or creates anything outside the Mac; Draft and Summarise in Chat send the thread's
  text to the user's own model provider only after he picks them.
- R-12. A click on a dictation shall copy it at once, and a double-click shall also open Home's
  History at that dictation (feedback item 20). The copy never waits to see whether a second click
  comes.
- R-13. Every action the panel offers shall go through the same Rust code Home's commands use
  (`tasks_act`, `tasks_close_at_source`, `sheet_review`, `sheet_pop_out`, `home_copy`,
  `home_paste`, `home_retry`, the `sheet_ask*` commands), never a second copy of it.
- R-14. Each animation shall follow section 5's timings, and with Reduce motion shall become the
  fade or still state given there.
- R-14a. The rules that live in today's web page shall move into Rust with a test each, before the
  web sheet is removed (section 7.6): the GitHub offer's 400 ms arm and the click-only answer after
  a held key, the ask box's ↵ phases, Esc while listening, the selection rules, and the note and
  error line.
- R-14b. The native panel shall be the `sheet` value of the pill's one view slot
  (`runtime::set_view`), so that the panel, the cards, the Draft panel and the dictation pill stay
  one at a time as today: a command card from the ask box replaces it (spec 391 R-53), a Draft
  parked by a click on Hyper comes back when it closes (spec 577 R-8), and cards that would rise
  on their own wait while it is open and rise after (spec 391 R-53). *(#1271)* An opening of the
  panel is known by its view's generation: a close ends only an opening older than the view change
  it is for, so closing and opening at the same moment always end with the window, Rust and Hyper
  agreeing.
- R-14c. When the panel opens with ⌥Space while Hyper is hidden ("Show while idle" off), the panel
  shall open on its own, with no parent window, beside the place Hyper would be (Q-12), and Hyper
  shall stay hidden.

### Interface and platforms

- R-15. Rust and Swift shall talk through a plain C interface in the style of Hyper's
  (`CInterface.swift`): plain numbers, UTF-8 bytes with their length, and C function pointers. The
  panel model and intents cross as versioned JSON; no Swift type crosses.
- R-16. On Linux and Windows nothing changes: Hyper's fixed bead opens Home (spec 391 R-49). The
  panel model, intents and geometry live in Rust code that builds on every platform, so a later
  renderer there reuses them (section 7.5).
- R-17. The web quick sheet (`QuickSheet.svelte`, its `sheet-key`, `ask-*` events and its own
  styles) shall be removed one version after the native panel is on for everyone: 0.3.5 turns it on
  and keeps the web sheet's code as the way back, 0.4 removes it
  ([#1379](https://github.com/AndresHG/hyperme/issues/1379)). *(Coordinator, 24 December 2026;
  before, both were in one release.)* Until then it stays as it is, with no new work, and is never
  drawn while the native panel is on. Kept after it: the pill, the cards and the Draft panel in the
  pill's web page, with `.sheet-frame` and `Card::sheet_frame()` (spec 577 draws the Draft at the
  panel's frame); and the Rust entry points the rig drives (`sheet_review`, `sheet_ask`,
  `sheet_pop_out`), which become plain Rust functions behind the rig feature where no page calls
  them.
- R-17a. The native panel shall be the quick panel on macOS whenever the native bubble is active.
  The way back is one switch, read once when the app starts: with `HYPERME_NATIVE_PANEL=0`, and only
  that value, a click on Hyper and ⌥Space open the web sheet and a drag closes it, as before slice 2.
  For the installed app: quit it, then `open --env HYPERME_NATIVE_PANEL=0 -a HyperMe`; it lasts until
  you quit and open the app yourself; a restart by the app itself keeps it. Hyper's place and the
  panel's remembered size are kept either way. Where the native bubble could not be built the web
  sheet opens, so nobody is left with no panel. The switch goes with the web sheet in 0.4 (R-17). *(Coordinator, 24 December 2026; until 0.3.5 the panel was
  on only with the value `1`.)*

### Budgets

Every budget is held against slice 0's baseline of today's web panel, taken on the same machine
with the same tool as the native panel's number. The figures from earlier runs are context, not the
bar: 32.7 ms at the median from 14 timed opens on the owner's Mac on 4 December 2026, with 79.9 ms
the slowest (taken to be the first open, which loads the sheet's code; not recorded as such)
(`docs/results/2026-12-04-quick-sheet-live-check.md`).

- R-18. Click on Hyper to the panel's first frame with content shall be at most one frame (16.7 ms)
  slower than the web panel's at the median, on each machine it is measured on; the first
  open is measured and reported, not judged. *(The coordinator, 25 December 2026, changed after
  seeing results: it said "no slower at the median and on the first open". Live run 51713773706 had
  57.0 ms against 56.2 and 59.3 against 53.0, and first opens of 355 ms against 252 and 114 against
  151, which one open a side cannot tell apart.)* The reads and
  the model are built off the main thread before `hm_panel_open`, and the perf marks
  (`perf_marks.rs`) time the click and the first drawn frame. A tab switch shall draw in the next
  frame.
- R-19. While Hyper is dragged with the panel open, the offset from Hyper's cell to the panel's
  corner nearest it shall stay the same, within 1 pt, in every frame sampled, except during a hop
  and while the panel shrinks, when it is the offset geometry gives for that frame.
- R-20. Idle memory with the panel never opened, with the panel's code linked, shall be within
  1 MB of today's with Hyper shown. With the panel open, the app's footprint shall grow by no more
  than today's web panel grows the app and its WebKit helpers (slice 0), and by at most 12 MB (a
  ceiling this spec chooses, below spec 391 R-34's 20 MB). 30 s after it closes, memory shall be
  within 2 MB of before it opened.
- R-21. Idle CPU with the panel open and nothing changing, over 100 s, shall be within 0.02 points
  of Hyper alone measured the same way in the same run (spec 391's figure for Hyper alive, 0.062%,
  was over 80 s).
- R-22. Key-down to recording shall stay where it is (spec 391 R-52): the recorder never waits on
  the panel.
- R-22a. Streamed answers shall reach the panel at most once per display frame: Rust coalesces
  model updates, and a turn being streamed is sent as its own small update, not the whole model.

## 7. Architecture

### 7.1 Where each part lives

| Part | Where | Why |
| --- | --- | --- |
| The panel's window, drawing, animation, pointer tracking, grip, ask box field | Swift, a new target `QuickPanel` in the existing package `crates/hyperme-platform/swift/HyperMeBubble`, linked into the same static library | One Swift build and one link step already exist (`build.rs`, swift-rs); a second package would double them |
| Child window of Hyper's panel | Swift: `BubbleController` exposes its panel to the panel controller; `addChildWindow(_:ordered:)` | The window server moves a child with its parent ([Apple](https://developer.apple.com/documentation/appkit/nswindow/addchildwindow(_:ordered:))) |
| The panel model, intents, what each intent does | Rust, a new module beside `app/src-tauri/src/sheet_panel.rs`, which keeps its pure rules (click, shortcut, close causes, keys) | All decisions stay in Rust (spec 391 R-47) |
| Reads | The existing reads: `sheet_open`, `sheet_today`, `home_waiting`, `chat_threads`, `chat_turns`, `home_page` (their inner functions, not the Tauri commands) | R-13; Home keeps using them through tauri-specta |
| Geometry, the hop and the shrink | Rust, `hyperme_core::geometry` (pure), with one `extern "C"` function Swift calls synchronously during a drag (contract in 7.2) | One source of placement (R-4); no call goes the other way per frame |
| Panel keys | The existing card-keys tap; Rust maps a key to an intent and sends a "select" or "act" command to Swift | The tap and its rules exist (`card_keys`) |
| Tokens | `scripts/gen-swift-tokens` writes `Tokens.swift` from `tokens.css`; a test checks it is current | One source for the look (R-3) |

### 7.2 The interface

Commands from Rust to Swift (`hm_panel_*`, each on the main thread like `hm_bubble_*`):

- `create(event_callback, geometry_fn)` once; `open(model_json, frame, side, parented)`;
  `update(model_json)` and `update_turn(turn_json)` (coalesced to the frame rate, R-22a);
  `close(cause)`; `place(frame, side, hop)`; `geometry_context(json)`; `select(row_id)`;
  `focus_box(bool)`; `ask_text(text)` (inserted at the caret), `ask_status(…)` for the dictation
  into the box; `keys_released(bool)`.

Events from Swift to Rust (one callback, kind byte plus UTF-8 JSON for those that need it):

- `intent{row_id, action}`, `tab{n}`, `ask_edited{text}`, `ask_submit{text}`, `ask_focus` (a request: Rust answers
  with `focus_box`), `ask_release`, `pointer_over{bool}`, `resized{w, h, done}`, `grip_reset`,
  and `placed{frame, side, hyper}` after every placement Swift applied (a hop included) and at the drop of a
  drag of Hyper. A click in another
  app has no event of the panel's: Hyper's own monitor, on while the panel is open, reports it, and
  the module installs no second one (issue 1213: two global monitors with different event masks hear
  nothing once both were removed and added again after a click on a window of the app's own, as seen
  on macOS 26).

`placed` keeps Rust's view of the panel true: the idle timer's pointer check
(`sheet_panel::inside`), `hm_bubble_set_sheet_open(open, side)` so Hyper turns to a new side
(spec 391 R-54), and the next open.

**The geometry function's contract.** Rust pushes a geometry context on open and on every screen
change: each screen's usable area as Rust computes it (with its Dock and menu-bar rules,
`native_bubble::dock_prefs`, `menu_bar_hides`), the remembered size, the minimum, the margins.
Swift calls `geometry_fn(hyper_cell, now_ms, side, last_hop_ms)` and gets `(frame, side, hopped)`.
All frames cross in AppKit's bottom-left screen points; Rust converts to and from
`hyperme_core::geometry`'s top-left convention at the boundary (`native_bubble.rs:8`). The
function takes no lock, allocates nothing per call, and is wrapped in `catch_unwind` like
`deliver`, since a panic across `extern "C"` aborts; on a panic it returns "no change".

**Run loop.** During Hyper's tracking loop the main run loop is in its event-tracking mode, and
Rust's `run_on_main_thread` work may wait. So every command but the geometry function queues
until the drop. The 400 ms before a hop back are counted from the samples' own time, not by a timer
in the default run-loop mode, which would not fire during tracking; slice 0's spike checks this.

The model is JSON, versioned (`"v": 1`). Rust builds it from the same view structs Home's pages
use (`TodayPage`, `ItemView`, `WaitingView`, `TurnView`) and serialises it with serde. Its schema
is pinned twice: Rust tests write golden files under `crates/…/tests/panel-model/`, and the Swift
tests decode the same files. A field renamed on one side fails the other side's test. JSON is
chosen over a C struct per row because the model is small (ten rows per tab, a few kilobytes),
changes often, and serde already serialises these structs for the web page.

Like Hyper's callback, the event callback copies its bytes and returns without taking a lock or
running an effect; the effect runs after it returns (spec 391 AC-21). The geometry function is pure
and takes no lock.

### 7.3 Drawing

AppKit by default: an `NSPanel` subclass with `NSStackView` rows (at most ten), an `NSTextField`
for the ask box, AppKit views for the grip and the pointer tracking (tracking areas with
`.activeAlways`, so hover works while another app is active), and Core Animation for the motion,
as Hyper is drawn. Hyper links only AppKit, QuartzCore and CoreGraphics today; linking SwiftUI
would load it at launch even when the panel is never opened. SwiftUI in an `NSHostingView` is used
only if slice 0 measures the never-opened cost with SwiftUI linked within R-20's 1 MB. If it is,
lists are `LazyVStack`s, not `List`, which builds every row on macOS
([kean.github.io](https://kean.github.io/post/not-list)). Answers are rendered from Markdown with
`AttributedString(markdown:)`. The panel is flat, on the web Draft panel's own background
(`--color-content-bg`, #1e1e1e in the dark scheme), and its lines, fills and text take that sheet's
tokens too (`.sheet-frame`, `QuickSheet.svelte`), as the mockups draw them: a Draft that
takes the panel's place has the same colours, and there is no `NSVisualEffectView` *(default, 25
December 2026, owner may veto)*. Liquid Glass is not used, since the app supports macOS 14.2 (13 when this was written, #1477). The
panel's `canBecomeKey` follows Rust's `focus_box`
([Apple](https://developer.apple.com/documentation/appkit/nspanel/becomeskeyonlyifneeded)).

No floating-panel library is used: the ones found are small projects with few users (prior art
notes), and the subclass needed is short. The minimum stayed macOS 13 then; it is 14.2 since #1477 (`Package.swift`).

### 7.4 Risks, and how slice 0 settles them

1. **The child window during the window server's drag.** Apple's page says a child moves with its
   parent, but does not say so for `performDrag(with:)`. Chromium works around a macOS 14 bug where
   child windows did not follow during its own tab drag
   ([Chromium](https://chromium.googlesource.com/chromium/src/+/205191a32c9db91062c5342e901b2da2d67a49e5/components/remote_cocoa/app_shim/window_move_loop.mm)),
   and a forum thread reports a parent with a transparent child moving about twice as slowly on
   macOS 14 ([Apple forums](https://developer.apple.com/forums/thread/731769)). Slice 0's spike
   drags Hyper with a child panel on macOS 26 (the runner and the owner's Mac) and records both
   frames per display frame, and also hops and shrinks the child in the middle of a drag, from the
   press-and-pointer frame (5.2). It answers three questions: does the child follow in the same
   frame; does Swift get pointer samples while the window server drags; can the child be re-framed
   while its parent is being moved. The fallback is in 5.2. macOS 13 to 15 are not on any runner;
   the fallback covers them, and the record names them "not checked".
2. **The ask box in a non-activating child panel.** The cursor is reported to vanish after a panel
   is hidden and shown again (search summary,
   [repo](https://www.github.com/PitNikola/NonActivatingPanelIssue)). Covered by a live check
   (AC-9).
3. **Two renderers of one look.** The panel is native and the Draft panel and cards are web, and
   they share `.sheet-frame`'s look. Covered by the generated tokens (R-3) and by comparing the
   native panel's captures with the web frame's approved images in the design pass.
4. **SwiftUI's memory.** No controlled number was found (prior art notes). AppKit is the default
   (7.3); slice 0 measures SwiftUI linked and never opened against R-20 before choosing it.
5. **Ordering against the web cards' panel.** The pill's web panel is at the status level and
   Hyper just below the Dock's level. The child panel takes Hyper's level; the view slot (R-14b)
   means a card and the panel never show at once, so their order does not matter while both are
   visible. Slice 2 checks the order when a card replaces the panel.

### 7.5 Linux and Windows

They keep spec 391 R-49 (the fixed bead opens Home); this spec ships nothing there. What keeps a
path open: the panel model, the intents and the geometry are Rust and build on every platform
(R-16), so a later panel there is a renderer only. Tauri 2 has `parent` and `owner` windows, and on
Linux `transient_for` ([docs.rs](https://docs.rs/tauri/2.2.0/tauri/window/struct.WindowBuilder.html)).
On Windows an owned window stays above its owner but is not said to move with it
([Microsoft](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features)), so the app
would place it on each move. On Wayland an app cannot place a top-level window
([xdg-shell](https://wayland.app/protocols/xdg-shell)), so there the panel would be a popup of the
bubble, or one surface with it. Whether that renderer is web (the model drawn by a small Svelte
page) or native per platform is decided when those platforms are built.

### 7.6 What moves from the web page into Rust

Today some of the sheet's rules live only in `QuickSheet.svelte`. Each moves into Rust with a test
before the web sheet is removed (R-14a), in the slice that builds its tab:

| Rule today | Where today | Moves to | Slice |
| --- | --- | --- | --- |
| ↵ answers the GitHub offer only after 400 ms on screen | `OFFER_ARM_MS`, `:75`, `:252` | `sheet_panel`, a pure offer rule | 3 |
| An offer that came while a key was down is answered only by a click | `keyedWhileActing`, `:78`, `:177`, `:247` | the same rule | 3 |
| Selection: none on open, ↑ ↓ clamp, kept at the same place when rows change | `:54`, `:184`, `:257` | `sheet_panel`, selection | 3 |
| The note line: the GitHub offer, a red error on up to two lines | the page's `note` | the model's `note` field | 3 |
| ↵ in the ask box: waits during "Writing…" or a running question, a held ↵ counts once, ↵ while listening ends the dictation | the page's ask phases | `ask_box.rs` | 5 |
| Esc cancels the box's dictation, listening or writing, before anything closes | `:268` | `ask_box.rs` | 5 |
| Esc in the box lets the keyboard go; a second Esc closes | `:383`, `:267` | `sheet_panel` | 5 |
| Chat: the thread shown, New, "Older chats in HyperMe" | `:541`, `:542` | the model | 5 |
| Dictations: copy, ⌘↵ paste again, Retry | `:220`, `:557` | intents to `home_copy`, `home_paste`, `home_retry` | 4 |
| Join and links in an answer | `:496`, `:526` | intents to `tasks_open_meeting`, `chat_open_link` | 3, 5 |

## 8. Prior art and reuse in this repository

- **Hyper's Swift package and C interface** are reused as a pattern and a build: one package, one
  static library, `build.rs`'s symbol check (which grows the `hm_panel_*` names), the offscreen
  render tests (`OffscreenRender.swift`) and their CI jobs. Nothing in `BubbleController` is generic
  enough to host a second panel (one global controller; `hm_bubble_create` refuses a second call),
  so the panel gets its own controller beside it, not a generalised one.
- **`sheet_panel.rs`'s pure rules** (click, shortcut, close causes, keys, idle) are kept and
  extended; `Close::Drag` goes.
- **The reads and actions** listed in R-13 are reused as they are.
- **The card-keys tap** is reused for panel keys.
- **`hyperme_core::geometry`** gains the hop and the shrink as pure functions.
- **Not reused:** Home's Svelte pieces. A native panel cannot draw them. This replaces spec 391
  D-7's "the sheet is built from Home's own pieces"; the same data structs and the generated tokens
  keep the two alike.

## 9. Acceptance criteria and machine checks

Per rule 976 (`CLAUDE.md`, "A machine check of the running app"): every behaviour here is checked
by a machine. A native window, a drag, focus and real key events are live checks on the hosted
runner (`scripts/rig-live.sh`, `live.yml`, macos-26, a 60 Hz virtual display); what the panel says
and what reaches the stand-ins is an end to end check (`e2e.yml`); memory against a budget in
megabytes and the owner's 120 Hz display are M (spec 671, section 6). The live checks are not done
until one scheduled night is green.

**The missing rig pieces, built first (slice 1).**

- **Reading the native panel.** The end to end driver reads the web page through WebDriver, which
  cannot see a native window. The rig reads the panel's accessibility tree instead (the words on
  screen, each row's state), from `rig/probe`. Every row and button gets an accessibility label.
  Slice 1 confirms that the `e2e.yml` job has the accessibility permission, not only `live.yml`.
- **Driving the panel.** End to end tests drive the panel by injecting intents through the rig
  feature (the same `intent` events Swift sends), so they run where the accessibility press is not
  allowed; the live job presses the real controls and keys. The rig's existing calls to
  `sheet_review`, `sheet_ask` and `sheet_pop_out` (`scripts/rig-e2e-lib.sh`) keep working (R-17).
- **Frames during a drag.** The live job's gesture helper (`rig/fixture/Gesture.swift`) drags Hyper
  while a sampler records both windows' frames from `CGWindowListCopyWindowInfo` at 60 Hz, the
  runner display's rate. Slice 1 measures the sampler's own cost and the record states it.

What slice 1 built, and what slices 2 and 3 build to. The reader is `rig/probe/Reader.swift`
(`tree <pid> --window <title>` prints one JSON line per element); `e2e.yml` builds it and proves,
before the end to end step, that the job's shell is trusted for accessibility and that the reader
reads a known window right (`rig/probe/test-reader.sh`). Injection is two rig calls on the cleanup
stand-in's port: `POST /rig/bubble-click` sends Hyper's click through the bubble's own handler,
and `POST /rig/panel/<kind>` takes one event of 7.2 as its kind byte (interface.md's table:
`intent`, `tab`, `ask_edited`, `ask_submit`, `ask_focus`, `ask_release`, `pointer_over`, `resized`,
`grip_reset`, `placed`, `ask_escape`) and its JSON, decoded by `quick_panel.rs`; until slice 2 it
answers that no panel took it. The sampler is `rig-windows frames`; it reads both windows in one
call to the window server, because AppKit's frame of Hyper lags the window server's by up to 12 pt
during a drag (slice 0). So the panel's window is titled "Quick panel"; each tab has the
accessibility id `tab:todo`, `tab:chat` or `tab:dictations` and its name as title, the shown one
selected; To do's count is `count:todo`; each row is `row:<kind>:<id>`.

**Checks added red.** Each tag is added, failing, in the slice that needs it, and the run stays
honest about it through one list, `rig/awaiting-checks.txt` (approved by the coordinator, 18
December 2026). A check added before the code it checks goes on that list in the same pull
request, as `<live|e2e>::<check> <spec>/<slice>`, naming the slice that will make it pass. While
it is listed, its own `not ok`, reported exactly once, does not turn the run red; its `ok`, a skip,
a missing line or a second line does. The slice that makes it pass takes it off the list in its
own pull request, so no check turns green unseen and none stays red by mistake. Slice 1 adds
`e2e::panel_tabs_show_the_seed` (awaiting slice 3) and `live::panel_follows_drag` (awaiting
slice 6, the hop). Slice 1's `drag_verdict` checks the offset, the hop and the usable area in
every frame; before slice 6 takes the drag check off the list it adds the rest of AC-6 and R-19:
Rust received one `placed` per hop with the new side, and Hyper's `set_sheet_open` side followed
it. The live drag never shrinks the panel, so its place while it shrinks is held by
`geometry::tests`, not by this check (slice 6).

### The panel and its interface

- AC-1 (R-1, R-5): the panel's flags: non-activating, never main, `canBecomeKey` false until Rust's
  `focus_box`, every space, over full-screen apps, a child of Hyper's panel (none when opened with
  Hyper hidden, R-14c); nothing is built before the first open, and with SwiftUI not linked unless
  7.3 chose it; nothing runs while closed. [check: QuickPanelTests::testPanelFlags,
  QuickPanelTests::testNothingBuiltBeforeOpen, QuickPanelTests::testNothingRunsWhileHidden]
- AC-2 (R-2, R-13, R-15): with a fake panel, each intent reaches the same Rust action Home uses,
  with its row id; a key from the tap gives the same intent as a click; the event callback returns
  without taking a lock; `ask_focus` gets `focus_box` only when `ask_take_cursor` allows it, and
  `KeyHolder` and `field_has_keyboard` count the native box. End to end tests inject intents
  without Swift (section 9), so that a real press reports the right row id is checked only by the
  Swift test here and the live job (AC-6, AC-9). [check: quick_panel::tests::*,
  QuickPanelTests::testEachButtonSendsItsIntent]
- AC-3 (R-15): the model's golden files decode in Swift, and every field Rust writes is read; a
  renamed field fails. [check: quick_panel::tests::golden_model,
  QuickPanelTests::testDecodesGoldenModel]
- AC-4 (R-3): `Tokens.swift` matches `tokens.css`. [job: swift tokens current]
- AC-5 (R-4, R-7): geometry, on the usable areas of spec 391 AC-4 (1512 by 913 and 1920 by 1050
  pt, two screens), through the `extern "C"` function with its context: a drag from the bottom
  right to the left edge keeps the side until the margin, hops once, never hops back within 400 ms
  unless its side has no room at all and no other screen is near (#1235: default, 24 December 2026,
  owner may veto), and does not flicker where two screens meet,
  never leaves the usable area of the screen under Hyper's middle, shrinks when neither side fits
  and keeps the remembered size; at any size the grip can give, it hops when its side is under 360
  by 400 and the other side is usable and 24 pt better (D-10), so a panel left on its side is at
  most 24 pt under that; a drop changes nothing, except inside the 400 ms hold on such a side, where
  the hop that was due is made; a panic inside returns "no change"; frames
  cross in bottom-left points and match the top-left geometry. [check: geometry::tests::panel_*,
  quick_panel::tests::geometry_fn_*,
  quick_panel::tests::a_very_wide_or_tall_panel_let_go_on_an_unusable_side_hops,
  live::panel_hops_when_unusable]
- AC-6 (R-6, R-8, R-19): live: with the panel open, Hyper is dragged across the screen for 10 s,
  through a hop; the panel is still open after the drop; in every sampled frame the offset follows
  R-19 within 1 pt and the panel is inside the usable area; Rust received one `placed` per hop with
  the new side, and Hyper's `set_sheet_open` side followed it. [check: live::panel_follows_drag]
- AC-6a (5.2, R-14b): a place from Rust during a drag is dropped; after Reset position's glide and
  after a screen change with the panel open, the panel is placed inside the usable area again.
  [check: quick_panel::tests::place_during_drag_dropped, quick_panel::tests::replaced_after_glide,
  QuickPanelTests::testQueuedUntilDrop]

### What it shows and does

- AC-7 (R-9, R-12, section 5.7, spec 391 R-13, R-14, R-20 to R-22): end to end: there are three
  tabs; To do shows the rig's seeded event, a connector's approval, an overdue task, a GitHub task
  and a mail thread in section 5.7's order, with count 4 (the event left out); with twelve seeded
  rows it shows ten, the event line and "2 more in HyperMe"; showing it clears both parts of the
  ring; an empty To do says "Nothing to do yet. Ask "Hyper, add a task …"", and Chat and
  Dictations say spec 391 R-22's lines; the panel opens on To do while the ring is on and the first time each day, otherwise on
  the last tab; a dictation's line is cut to one line; Chat shows the thread scrolled to its newest turn, New and "Older chats in HyperMe", a click on a
  finished answer copies it and says "Copied", a click on its link opens the link and copies
  nothing, and a click on a question copies nothing; a click on a
  dictation puts its text on the clipboard at once, ⌘↵ pastes it again into the fixture, a failed
  one shows Retry, a double-click opens History at it, and ↵ on a selected one copies it; a mail
  row says its thread's age (frames A and C), and while the panel shows, To do reads again by
  itself on the minute and at the day's turn, when its header says the new day. [check:
  e2e::panel_tabs_show_the_seed, e2e::panel_reads_again_on_the_minute, e2e::panel_date_turns,
  e2e::panel_opens_on_the_right_tab, e2e::panel_dictation_actions, e2e::panel_dictations_empty,
  e2e::panel_dictations_follow_new_ones, e2e::panel_chat_shows_the_thread,
  e2e::panel_chat_click_copies, e2e::panel_chat_retry_reads_again, live::panel_paste_again]
- AC-8 (R-10, R-11, R-13, R-14a): end to end: a hovered and a selected mail row show Reply, Draft
  and ⋯; Reply opens the thread's Gmail address (the rig records the URL opened); Draft closes the
  panel and opens the Draft panel at the panel's frame for that thread, with the panel gone; the
  stand-in model receives the thread's text only after Draft or Summarise in Chat, and the stand-in
  Google connector receives nothing but reads; a ticked task is done in the store and ⌘Z restores
  it; a GitHub task's offer is not answered by a ↵ within 400 ms of it showing, nor by the second ↵
  of a double ↵, and closes the issue only on a later ↵ or a click; Join opens the event's
  meeting address (the rig records the URL); Review on the seeded connector approval opens its
  place and the stand-in connector receives no approval; on a mail row ⇧↵ opens ⋯, Not now hides
  the row and ⌘Z brings it back, a new reply on that thread shows it again, and Open in HyperMe
  opens Home on that thread. [check: e2e::panel_join_and_review, e2e::panel_mail_more_menu,
  e2e::panel_mail_row_actions, e2e::panel_draft_takes_the_frame, e2e::panel_tick_and_undo,
  e2e::panel_github_close_needs_yes, e2e::panel_github_yes_click_closes,
  quick_panel::tests::offer_arm_and_held_key]
- AC-9 (R-1, spec 391 R-24, R-25): live: the fixture app stays in front with its selection through
  open, hover, panel keys, a resize from the grip, a drag of Hyper and Esc; ↵ with nothing selected
  reaches neither the fixture nor a row; the first letter typed into the fixture releases the panel
  keys and reaches the fixture; a click in the ask box takes the keyboard, typing lands there, Esc
  gives it back to the fixture with the text kept, a second Esc closes; after the panel is closed
  and opened three times, the box still takes the cursor; ⌘1 to ⌘3 switch tabs, also while the box
  has the cursor (and the text is kept), Tab and ⌘4 do nothing. [check: live::panel_focus_stays,
  live::panel_keys_release, live::panel_ask_box_cursor, live::panel_dictation_pastes]
- AC-10 (spec 391 R-23, R-26's dictation amendment, R-53): end to end: a typed question streams
  its answer on the Chat tab, at most one update per frame; "Hyper, add a task …" closes the panel
  and shows the task card beside Hyper; a scripted dictation while the box has the cursor puts its
  words in the box at the caret, with "Listening…" then "Writing…" under it, and ↵ during "Writing…"
  sends nothing; Esc while listening, or while writing, cancels it and nothing lands; a link in an answer opens
  through `chat_open_link` (the rig records the URL); a letter typed right after ↵ stays alone in
  the box, and no letter or dictated word is lost when they cross (#1176). [check:
  e2e::panel_letter_after_return, QuickPanelTests::testNoWordIsLostOrDoubledWhateverArrivesLate,
  e2e::panel_ask_reaches_chat, e2e::panel_ask_command_card, e2e::panel_dictation_into_box,
  e2e::panel_microphone_dictates (#1329),
  e2e::panel_box_waits_for_a_dictation, quick_panel::tests::ask_enter_phases,
  quick_panel::tests::a_stream_is_drawn_at_most_once_a_frame, live::panel_key_holds_the_paste]
- AC-10a (spec 391 R-26, R-53, R-27, Q-8): end to end with the rig's clock: two quiet minutes close
  the panel, a pointer over it or a drag delays it, and it counts from the drop; a click outside
  closes it and reaches the fixture; a morning card due while it is open does not show, rings Hyper,
  and rises after it closes; a Draft parked by a click on Hyper comes back when the panel closes;
  ⌘↑ opens Home on the tab's place, and with a task, a mail thread or a dictation selected on that
  row's place, as its Open in HyperMe or its double-click does, and with a waiting item selected
  on that item's own place, as its Review does (Q-8: yes; 4.3's table). [check:
  e2e::panel_idle_close, live::panel_click_outside, live::panel_click_outside_every_way, live::panel_closes_and_opens_again,
  quick_panel::tests::a_late_close_leaves_a_newer_opening_alone, e2e::panel_holds_cards,
  e2e::panel_parked_draft_returns, e2e::panel_pop_out, e2e::panel_pop_out_opens_the_row,
  e2e::panel_pop_out_opens_waiting_and_mail, quick_panel::tests::pop_out_opens_the_selected_row,
  quick_panel::tests::the_pop_out_key_opens_the_selected_row,
  QuickPanelTests::testTheRowDrawnSelectedIsSelectedToAccessibility]
- AC-10b (R-14c): ⌥Space with "Show while idle" off opens the panel with the cursor in the box,
  with no parent window and Hyper still hidden. [check: e2e::panel_shortcut_hyper_hidden]

### Look, budgets, platforms and the switch

- AC-11 (R-14): Swift render tests at the default and smallest sizes: each tab with content and
  empty, a grown mail row, the ask box listening, an error line, the grip in each corner, a hop's
  start, middle and end frames; and with Reduce motion. The panel is flat, in the web
  sheet's colours (7.3, a default the owner may veto), so these images have the colours of the
  screen; the shadow is only in the motion recording. Each change's animation durations match section 5's: open 180 ms spring from scale 0.94,
  close 140 ms, hop 120 ms, tab segment 180 ms spring and content cross-fade 120 ms, mail row grow
  160 ms after 250 ms of hover and collapse 120 ms after 120 ms, tick fill 120 ms then 600 ms then
  fold 180 ms, panel-key highlight fade 120 ms, grip reset 180 ms spring; and
  after a change no animation or transaction remains running. [check: QuickPanelRenderTests::*,
  QuickPanelTests::testTimingsMatch, QuickPanelTests::testOpenAndCloseMotions,
  QuickPanelTests::testHopTimings, QuickPanelTests::testAReducedHopIsOneStep,
  QuickPanelTests::testTabMotions, QuickPanelTests::testOpenAndCloseTakeOverFromEachOther,
  QuickPanelTests::testNoAnimationAtRest,
  QuickPanelTests::testThePanelHasTheWebSheetsColours, live::panel_fades_out]
  What the screen shows of a hop is held by the motion recording: at most 70 ms from its first change
  to the first frame with the panel in its new place (#1441).
- AC-11a (R-11, 5.3; #1251, #1235): a Draft picked while Hyper glides home, before the panel has
  followed, opens beside Hyper; a height remembered but not shown for lack of room stays remembered
  when the grip changes only the width. [check: live::panel_draft_follows_hyper,
  e2e::panel_keeps_the_size_short_of_room, quick_panel::tests::a_draft_opens_beside_hyper_when_the_panel_lags_behind,
  quick_panel::tests::a_side_short_of_room_keeps_its_remembered_length]
- AC-12 (look): live: captures of the open panel and a grown row match their approved images in
  `rig/look/`, and the design pass judged them against the web Draft panel's frame. The words that
  change with the day are left out: the date, the event's time and words, the mail's age. [check:
  live::panel_look]
- AC-13 (R-18): live: clicks on Hyper with the web panel and with the native panel, on the same
  runner, by turns: six starts of the app each, a first open and ten more in each start. Red when the
  native median of the 60 is more than 16.7 ms slower, or an open is missing; the first opens are
  printed, not judged; both medians and the difference with its interval are always printed *(rule
  of 25 December 2026, changed after seeing results, R-18)*. Click to the first frame with content by the perf marks, both taken two
  display refreshes after the content is drawn (the web panel's also counts its page's call to
  Rust, a few ms). [check: live::panel_open_ms] [record: docs/results/<date>-quick-panel-native.md]
- AC-14 (R-18 to R-21, the owner's display): in the coordinator's M slot on the owner's Mac,
  unattended, a test copy from `target/` (`CLAUDE.md`'s test-copy rule: its own data folder, no
  window but Hyper and the panel, stopped by its pid): idle memory and CPU with Hyper alone, with
  the panel never opened, open 100 s, and 30 s after it closes, the panel opened by Rust with no
  posted event. The same for today's web panel in slice 0. No pointer or key event is posted in
  this slot. *(the coordinator, 25 December 2026)* This holds the release of 0.3.5, not the merge of
  the switch (step N-35 of 0.3.5, #1458). For 0.3.5 the slot above is replaced: a script on GitHub's
  Mac (`panel-idle.yml`) measures Hyper alone, the web panel and the native panel from one rig build
  of the candidate's commit; `idle-check.yml` compares it, never opened, with 0.3.4 on normal builds;
  and on his Mac the coordinator only reads the candidate's process, with the panel closed and open.
  A number over its limit is not released before the coordinator has seen it.
  [needs his Mac: M] [record: docs/results/<date>-quick-panel-native-memory.md]
- AC-14a (R-18, R-19 on the owner's 120 Hz display): 20 opens and a 10 s drag recorded at 120 Hz,
  with the offset of R-19 measured, run only in a screen slot the coordinator hands out from the
  screen queue, with the owner told first, since the drag moves his real pointer. [needs his Mac:
  M] [record: docs/results/<date>-quick-panel-native-drag-120hz.md]
- AC-15 (R-16): the Linux job builds the panel model, intents and geometry and runs their tests,
  with no Swift. [job: test (ubuntu)]
- AC-16 (R-17a, R-22): with nothing set, a click on Hyper and ⌥Space open the native panel and the
  pill's page draws no sheet; with `HYPERME_NATIVE_PANEL=0` they open the web sheet and no native
  panel; no other value turns it off. Started on a data folder as 0.3.4 leaves it, Hyper is where it
  was and the panel opens at 420 by 520 (0.3.4 kept no size); Hyper's place and a size saved since
  survive a start on the web sheet and the return. The end to end and live jobs set nothing, but
  where they check the web sheet itself. Key-down to recording in the nightly budget report is no
  worse than before. [check: quick_panel::tests::only_0_brings_the_web_sheet_back,
  e2e::no_web_sheet_with_the_native_panel, e2e::web_sheet_keeps_its_tab_and_waiting,
  e2e::panel_after_an_update_from_0_3_4, e2e::the_old_panel_opens_on_the_installed_app,
  live::budgets]
- AC-16a (R-17; 0.4, #1379): no `QuickSheet.svelte`, `sheet-key` or `ask-*` event remains in the
  web page and no `HYPERME_NATIVE_PANEL` in the code, the rig or the workflows, while `.sheet-frame`
  and the Draft panel's tests still pass. [job: web sheet removed]
- AC-17 (taste, P3): the owner judges the motion (open, hop, grown row) in one batch, from the
  live job's recordings, after every check above is green. [needs a person: P3]

### What takes over spec 391's checks for the sheet

| Spec 391 | Taken over by |
| --- | --- |
| AC-2 (flags, focus), AC-3 (live focus) | AC-1, AC-2, AC-9 |
| AC-4, AC-18 (placement, resize geometry) | AC-5, AC-6, AC-6a; AC-18's "a drag closes the sheet" is replaced by R-6 |
| AC-5, AC-6, AC-7 (tab data, Review, reads) | AC-7, AC-8; AC-7's read timing stays a Rust test of the same reads |
| AC-8 (tick and ⌘Z) | AC-8 |
| AC-9 (ask box), AC-17 (shortcut) | AC-10, AC-10b |
| AC-10 (keys) | AC-2, AC-9 |
| AC-11 (close causes, busy) | AC-10a; the drag cause is gone (R-6) |
| AC-12 (ring cleared by a tab), AC-14 (cards while open) | unchanged Rust tests on the same view slot (R-14b), AC-10a |
| AC-15, AC-19 (page screenshots, Home's pieces) | AC-11, AC-12; AC-19 retired (section 8) |
| AC-16 (live budgets) | AC-13, AC-14, AC-14a |
| AC-21 (callback without a lock) | AC-2 |

## 10. Slices

Each slice is one pull request, follows the build path, and ships nothing to the owner until its
checks are green.

| # | Slice | ACs |
| --- | --- | --- |
| 0 | **Measure and spike, no product code.** Today's web panel on the runner and in the M slot: click to first frame, memory and CPU with the panel open and after it closes, the drag (it closes today, so only open and memory). A spike build: an empty AppKit panel as a child of Hyper's, dragged by the gesture helper, with both frames recorded, a hop and a shrink in mid-drag, the three questions of 7.4 risk 1; a text field in it, hidden and shown three times; SwiftUI linked and never opened, measured. Results to `docs/results/`; choose the drag path of 5.2 and AppKit or SwiftUI by 7.3 | baselines for AC-13, AC-14; decides 7.4 risks 1, 2, 4 |
| 1 | **The missing rig pieces.** The accessibility reader, intent injection, the frame sampler, each with an offline test; AX permission in `e2e.yml`; `live::panel_follows_drag` and `e2e::panel_tabs_show_the_seed` added, failing | AC-6, AC-7 (red) |
| 2 | **The interface and an empty panel.** `hm_panel_*`, the model v1 with golden files, the geometry function and context, `Tokens.swift`, the view slot (R-14b), focus through Rust; the panel opens, closes, and moves with Hyper on a drag, which no longer closes it (item 3) | AC-1 to AC-6a, AC-10b |
| 3 | **To do.** Event line and Join, waiting items with Review, task rows with icons, tick and ⌘Z, the GitHub offer's rules, selection, the grown mail row (#1048), Reply and Draft, panel keys | AC-7, AC-8, part of AC-11 |
| 4 | **Dictations**, with item 20 | AC-7, part of AC-11 |
| 5 | **Chat and the ask box**: the Chat tab (thread, New, "Older chats in HyperMe"), focus, Esc in the box told apart from ⌘Tab (a second Esc closes the panel), dictation into the box, ↵ phases, streaming, command cards, links, the opening tab | AC-7 (Chat, `e2e::panel_opens_on_the_right_tab`), AC-9, AC-10, AC-10a |
| 6 | **Resize, hop and shrink, screens**. Right after it, each in its own pull request: the hop of a panel whose side is too small to use ([#1239](https://github.com/AndresHG/hyperme/issues/1239)), and the open, close, tab segment and tab content motions with the Chat tab's approved image while it is listening ([#1243](https://github.com/AndresHG/hyperme/issues/1243)). Open fault: the hop with Reduce motion is often not drawn, until a recording shows it cured (#1243) | AC-5, AC-6 and AC-11 in full |
| 7 | **The switch**, not before the Chat tab's listening image is approved and merged (#1243): the native panel on for everyone in 0.3.5, the web sheet's code kept as the way back (R-17a), budgets recorded, the look approved, the theme file and DESIGN.md updated (hover growth as the owner's exception, #683) | AC-12 to AC-17 |
| 8 | **The removal**, in 0.4 (#1379): the web sheet and `HYPERME_NATIVE_PANEL` gone (R-17) | AC-16a |

Slice 2's Mac mutants runs left mutants alive in code only the running app reaches (issue 1107).
Each row there names the slice, 3 to 6, whose check catches it; each slice closes its rows in its
own pull request, and every row is closed before slice 7 turns the native panel on for the user.
*(the coordinator, 25 December 2026)* The seven rows of slice 6 do not hold slice 7's merge: they stay
open until their mutants runs, on hosted Macs after 0.3.5. Beside each row, issue 1107 says what the
live checks and a reading show until then.

Until slice 7, the native panel was used only when the app started with `HYPERME_NATIVE_PANEL=1`, so
no slice shipped an unfinished panel to the owner. Slice 7 makes it the default and `0` the way back
(R-17a); slice 8 removes both. Spec 1192 takes its measurement over the web sheet before slice 8.
The exact interface slice 2 builds is `interface.md` beside this file.

Slices 3 to 5 can run in parallel once slice 2 has merged; each touches its own tab's files, and
each tab's rules go in a file of their own beside `sheet_panel.rs` (`panel_todo.rs`, `panel_chat.rs`,
`panel_dictations.rs`), made by the slice that builds the tab, so they do not share a file. Slice 2
has no rules per tab to split. Swift test names carry XCTest's `test` prefix
(`QuickPanelTests::testPanelFlags`).

## 11. Non-goals

- **Home in Swift.** Home stays the web window (the owner's words).
- **The pill, cards and the Draft panel in Swift.** They stay web. Whether they also follow a drag
  of Hyper (they can, as child windows too) is Q-9, after this ships.
- **The dictation pill's look** (feedback items 1 and 21): their own work.
- **Undated tasks and the backlog in the panel** (feedback item 5).
- **Moving the panel apart from Hyper**, or dragging Hyper by the panel's header (spec 391's
  non-goal stands; the design pass offered it as an option, and it is not recommended).
- **Linux and Windows panels** (section 7.5).
- **Liquid Glass**: the app supports macOS 14.2 and later.

## 12. What this replaces in spec 391

| Spec 391 | Replaced by |
| --- | --- |
| D-8, "everything else stays in Rust and the current interface", for the sheet | The panel is native Swift (R-1); every decision still in Rust (R-2) |
| D-7 and R-44, the sheet built from Home's pieces; AC-19 | Built natively from the same data and tokens (section 8); AC-19 retired with the web sheet |
| R-26, "the start of a drag of the bubble" closes the sheet; AC-11 and AC-18's "a drag of the bubble with the sheet open closes the sheet" | R-6 to R-8 |
| R-45, "the sheet stays the existing web page in the pill's panel" | R-1, R-17 |
| R-32 to R-34 for the sheet | R-18 to R-21 |
| R-16's four tabs; R-14 and R-13 where they name Today and Waiting | Three tabs, To do, Chat, Dictations; To do takes both names' places (section 5.7) |
| AC-15's sheet screenshots | AC-11, AC-12 |

## 13. Questions for the owner

Plain product choices. Each has the recommended default; the coordinator asks.

| # | Question | Default |
| --- | --- | --- |
| Q-1 | Your item 3 says the panel stays open and moves with Hyper. Recorded as decided (6 December 2026), not asked again | Decided |
| Q-2 | While you drag Hyper, the panel stays on its side, and jumps to the other side only when it would run off the screen. Or should it always face the middle of the screen as it does when it opens? | Jumps only when forced |
| Q-3 | After you drop Hyper, the panel stays on the side it has. Or should it move to face the middle of the screen? | Stays |
| Q-4 | Waiting is renamed **To review**, and **Today** shows everything on you today. Or keep the names, or one tab | **Answered, changed:** one tab, To do, with everything that needs doing; "To review" dropped; room for a later tab (section 5.7) |
| Q-5 | On a mail row: ↵ makes a draft, ⌘↵ opens Gmail to reply, and ⋯ holds Summarise in Chat, Open in HyperMe and Not now | As written |
| Q-6 | In the panel, Tab does nothing, and ⌘1 to ⌘3 (⌘4 before the tabs merged) and ⌘↑ work even while you type in the box | Yes |
| Q-7 | The ask box grows to three lines for long text, with ⇧↵ for a new line | Yes |
| Q-8 | ⌘↑ with a row selected opens that row in HyperMe (that task, that mail), not only the page | Yes |
| Q-9 | Later: cards and the Draft panel also move with Hyper when you drag it | Yes, after the panel ships |
| Q-10 | The panel's rows are no longer the same code as Home's (they are drawn natively), so they may differ slightly; a check compares them. Fine? | Yes |
| Q-11 | Until Q-9 is built, a card or a mail Draft showing beside Hyper still closes when you drag Hyper, while the quick panel moves with it. Fine for now, or should cards and Drafts wait for Q-9 and the panel ship with them? | Fine for now |
| Q-12 | With "Show Hyper while idle" off, ⌥Space opens the panel where Hyper would sit, and Hyper stays hidden. Or should Hyper appear with it? | Hyper stays hidden |

**The owner's answers, 17 December 2026**, by button in the coordinator's session, recorded on
PR #1056: Q-2 and Q-3 "Se queda en su lado" (the recommended option); Q-5 to Q-12 "Vale todo" (every
recommendation accepted, Q-11 and Q-12 included); Q-4 changed as above.

**The owner's answers, 20 December 2026**, for slice 5's Chat tab, by button in the coordinator's
session: opening at the newest turn, following a streaming answer, New until the next question or
the close, a link opening with the panel left open, ↑ ↓ ↵ doing nothing on Chat, and an answer
that keeps going after the close: "Sí, así vale". Copying: "Quizá pulsando sobre el mensaje?",
built as a click on a finished answer copying it (section 5.7).

**Open, not in this version:** a Dictionary tab in the panel (his words: "si en el quick panel puede
tener sentido el diccionario"). The fourth tab's room is kept for it or for something else; it gets
its own issue if he asks for it.

## 14. Pre-mortem

It is three months later and this failed. Why?

| Why it failed | What prevents it |
| --- | --- |
| The panel lagged behind Hyper or jumped during a drag on his Mac | Child window, measured per frame on the runner before any rows are built (slice 0), AC-6; a fallback path |
| It flickered from side to side as Hyper crossed the middle | Keeps its side while it fits; hops only when forced; 400 ms before it may hop back (R-7), AC-5 |
| The native panel drifted from Home's look | Generated tokens (R-3), the design pass on machine captures (AC-12), the same data structs |
| Two panels lived on: the web sheet kept for safety and both went stale | It is kept for one version only, with no new work on it, and never drawn beside the native one (R-17, R-17a); 0.4 removes it (#1379, AC-16a) |
| The panel grew into a second Home | The five tests of section 4.2; ten rows, then "n more in HyperMe" |
| Swift started deciding things and Rust and Swift disagreed | Swift draws and reports only (R-2); geometry from Rust even mid-drag (R-4); golden model files on both sides (AC-3) |
| The ask box stole focus, or lost its cursor after a few opens | R-1, AC-9 |
| It cost more memory than the web panel it replaced | Measured in slice 0 before rows are built (R-20), AC-14 |
| The rig could not see the native panel, so its checks were skipped | Slice 1 builds the reader before any panel code (rule 976) |
| Linux and Windows were left with no path | Model, intents and geometry are platform-free Rust with tests on Linux (R-16), AC-15 |
| A rule that lived only in the web page was lost, and a double ↵ closed a real GitHub issue | Section 7.6 lists each such rule with its new Rust home and test (R-14a), AC-8 |
| The drag looked right on the runner's 60 Hz display and lagged on his 120 Hz one | AC-14 records a drag at 120 Hz on his Mac in the M slot |
| Hops worked in tests but the window server gave Swift no positions mid-drag | Slice 0 answers that before any panel code; the fallback hides and shows the panel (5.2) |

## 15. Decisions

| # | Decision | Source |
| --- | --- | --- |
| D-1 | The quick panel becomes native Swift and moves with Hyper; Home stays web | Owner, 17 December 2026, #1049 |
| D-2 | The panel stays open and moves with Hyper during a drag | Owner, 6 December 2026, feedback item 3 ("the menu should move along with Hyper") |
| D-3 | Mail rows grow on hover and show Reply, Draft and ⋯ underneath; in the quick panel sources are icons only | Owner, 17 December 2026, #1048 |
| D-4 | A child window of Hyper's panel, not a panel that follows Hyper's moves | This spec: the window server moves both in the same frame; following would always be a frame late. Slice 0 confirms |
| D-5 | The model crosses as versioned JSON with golden files on both sides, not one C function per field | This spec, section 7.2 |
| D-6 | AppKit and Core Animation, as Hyper is drawn; SwiftUI only if slice 0 shows linking it costs under 1 MB at rest | This spec, section 7.3, after the architect's finding 8 |
| D-8 | Focus stays Rust's: the box asks, Rust answers with `focus_box` | This spec, section 5.5, after the architect's finding 4 |
| D-9 | The native panel is the `sheet` value of the pill's one view slot; Draft and cards replace it in the same frame | This spec, R-14b, after the architect's finding 3 |
| D-10 | During a drag the panel hops to Hyper's other side as soon as its own side is too small to use, if the other side has usable room; the remembered size is kept | Owner, 22 December 2026, by button, [#1236](https://github.com/AndresHG/hyperme/issues/1236); built after slice 6 in [#1239](https://github.com/AndresHG/hyperme/issues/1239) |
| D-7 | No floating-panel library | Prior art notes: no widely used one; the subclass is short |

## 16. Design review

Both passes ran in clean contexts on 17 December 2026, on the first draft, following
`.claude/agents/architect.md` and `critic.md` (run as general agents told to read and follow the
gate files). Both answered "change first". Every finding is answered here; the spec above is the
revised text. Each gate then re-read the revision against its own findings: the architect answered
**FITS** (all 13 answered), with three wording gaps (the box text's owner, Swift's hop timers during
tracking, what injected intents do not cover), now fixed in 5.5, 7.2 and AC-2. The critic found all
eight answered and one new must: AC-14's drag would move the owner's pointer in an unattended slot.
It is now AC-14a, run only in a screen slot the coordinator hands out, with the owner told; with
that the critic said it would approve. Its follow-up on the Draft hand-off's frame is taken in
R-11 (the panel leaves once the web view reports its first frame).

### Architect: CHANGE FIRST, six musts, seven shoulds

| # | Finding | Answer |
| --- | --- | --- |
| 1 (must) | During a drag AppKit's frame is stale and Swift sees only pointer samples; who owns the panel's frame? Spike must hop and shrink mid-drag; fallback must cover "no samples"; Rust places during a drag dropped | 5.2: Hyper's frame from press plus pointer, never `panel.frame`; fallback covers no samples; places dropped; 7.4 risk 1 asks three questions; AC-6a |
| 2 (must) | The geometry function is not pure as written: it needs Rust's usable areas, size, side, last hop; coordinate convention; `catch_unwind`; Swift must report `placed` | 7.2: geometry context pushed by Rust, the call's arguments and result, bottom-left at the boundary, `catch_unwind`, `placed` event; AC-5, AC-6 |
| 3 (must) | One view slot now spans two windows; define the hand-offs; drag while a card or Draft shows | R-14b, R-11 (Draft takes the frame); Q-11 for the drag; AC-8, AC-10a |
| 4 (must) | The text field would bypass Rust's focus guard | 5.5 and D-8: `ask_focus` asks, Rust answers `focus_box`; `KeyHolder` and `field_has_keyboard` count it; Rust owns the text; AC-2, AC-9 |
| 5 (must) | Hyper hidden: a child of an ordered-out parent is not shown | R-14c: opened with no parent; Q-12; AC-10b |
| 6 (must) | End to end tests call commands R-17 removes; how does e2e drive the panel; AX permission in `e2e.yml` | R-17 keeps the rig's entry points; section 9: intent injection, AX reader, permission checked in slice 1 |
| 7 | Other moves of Hyper (glide, screen change, place) | 5.2 "Hyper moved without a drag"; AC-6a |
| 8 | SwiftUI loads at launch once linked | D-6: AppKit by default; SwiftUI only if slice 0 measures it within 1 MB; AC-1 |
| 9 | Per-token updates; reads off the main thread; perf marks | R-22a; R-18 |
| 10 | Run loop mode during the tracking loop | 7.2 "Run loop"; AC-6a |
| 11 | Gaps: R-22, Reply's URL, hop timings in Swift, offscreen material, sampling rate | AC-16 (`live::budgets`), AC-8 (URL), AC-11 (timings, flat material, transactions), section 9 (60 Hz sampler, cost recorded) |
| 12 | Selection when a row leaves | 5.4: kept at the same place, clamped, Rust's |
| 13 | AC-14 shows windows on his screen | AC-14 names the M slot and the test-copy rule |

The architect's two questions for the owner are Q-11 and Q-12.

### Critic: FIX FIRST, eight items

| # | Finding | Answer |
| --- | --- | --- |
| 1 | Rules that live only in the web page (the offer's 400 ms arm, `keyedWhileActing`, the ↵ phases, Esc while listening, note and error) are not listed | Section 7.6 and R-14a; AC-8 and AC-10 test them |
| 2 | The hop and shrink may be impossible under `performDrag`; R-19's offset undefined during a hop or shrink; Hyper's middle off every screen | 5.2, 7.4 risk 1 and slice 0; R-19 now defines the offset (corner nearest Hyper, 1 pt) and its exceptions; 5.2 for off-screen |
| 3 | The Draft hand-off is unclear and R-17 could remove what spec 577 needs | R-11 and R-17: the panel closes, Draft opens at its frame; `.sheet-frame` and `Card::sheet_frame()` kept; AC-8, AC-16 |
| 4 | Spec 391's promises kept only by a catch-all | Section 9's take-over table; AC-7, AC-10, AC-10a add the idle close, click outside, cards held, opening tab, ⌘↑, dictation actions, empty states, Chat's New and Older chats, Join and links (AC-8, AC-10), the dictation under the box; R-54 in AC-6 |
| 5 | "Nothing leaves the Mac" is false for Draft and Summarise | 5.6 and R-11 reworded; AC-8 asserts the stand-in model gets the thread only after Draft or Summarise |
| 6 | Is a stray ↵ swallowed or passed through? | 5.4: taken, as today (`KEYS` holds ↵ while the keys are held); AC-9 checks it reaches neither the fixture nor a row |
| 7 | Budgets not honest about what was measured | Section 6's budgets are held against slice 0's baseline on the same machine and tool; 79.9 ms marked as the slowest, taken to be the first; 12 MB marked as chosen; 0.062% marked 80 s and R-21 compares in the same run; AC-14 adds a 120 Hz drag on his Mac |
| 8 | Q-4 is open but the ACs assume it | Answered by the owner (one To do tab); AC-7 now checks that |

Critic follow-ups taken: tracking areas `.activeAlways` (7.3); ordering against the web cards'
panel (7.4 risk 5); the drop glide (5.2); AC-16 is a CI step, not a Rust test; DESIGN.md's hover
exception in slice 7. Not taken: a check of R-14's timings beyond the Swift tests (AC-11 checks the
durations Swift asks for; the felt motion is AC-17).

**Critic re-read after the owner's tab change (17 December 2026): FIX FIRST, answered.** To do's
empty line and the ten-row count are defined in 5.7 and asserted in AC-7; Join, Review, the ⋯ items
(⇧↵, Not now with ⌘Z, Open in HyperMe) are pressed in AC-8 and links in AC-10; AC-11 lists its
durations; ⌘1 to ⌘3, Tab and ⌘4 are in AC-9; ↵ on a dictation copies; slice 5 owns Chat's part of
AC-7 and the opening tab; the ring's two kinds keep spec 391's names.
