# The quick panel in native Swift, moving with Hyper

**Status:** draft, 17 December 2026. Not approved: no production code until the owner approves it.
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
- **Not built:** the row that grows on hover (#1048) is on branch `feat/1029-task-rows` (PR #1033,
  open), in the web `TaskRow.svelte`.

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
| Tasks | Today's and overdue tasks; tick done, ⌘Z; the GitHub close offer (spec 391, R-18) | Undated tasks and the backlog, dependencies, new task, edit, reorder, mirrors | Home page; with a task selected, that task (Q-8) |
| Mail | Threads waiting for the owner's reply, in Today (the first three); Reply opens Gmail; Draft opens the Draft panel, where its preview is; ⋯ | The full list, draft editing and approval, the thread itself | Home's mail list; with a thread selected, that thread (Q-8) |
| What waits for a yes | The Waiting tab (Q-4 renames it "To review"): what waits, and Review opens its place | The places: the account page in Settings, the Dictionary, the draft's preview | The item's own place |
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
  Hyper turns to the panel and presents it (R-54).
- **Close** *(new numbers inside spec 391's 180 ms family)*: 140 ms ease-in, scaling to 0.96, with
  a fade. It closes on everything R-26 lists **except the start of a drag** (section 5.2).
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
  takes 200 ms: the old panel slides 16 pt away and fades out (0 to 80 ms), then it shows on the
  new side, sliding in 16 pt and fading in (80 to 200 ms). It never crosses over Hyper. It cannot
  hop back for 400 ms. Hyper turns to the new side (R-54). With Reduce motion it is a 100 ms
  cross-fade.
- **Neither side fits:** it keeps its side and shrinks to the room there is, live, never below
  what fits (R-39: "the minimum gives way"). The remembered size does not change.
- **Across screens:** the panel belongs to the screen that holds the middle of Hyper's cell. It
  stays fully inside that screen's usable area, never across the seam, and on crossing it applies
  the rules above against the new screen.
- **Along the edge:** on the axis along the edge it slides to stay 12 pt inside, as R-10 already
  does.
- **Drop** *(new, Q-3)*: nothing moves. The panel keeps the side it has until it closes; the next
  open applies R-10 again.
- **If the child window does not follow on some macOS version** (section 7.4, risk 1): the panel
  is placed again on each move Swift sees, and if no moves are reported during a drag, it is hidden
  at the drag's start and shown again at the drop on its side, without closing. Slice 0 decides
  which path ships.

### 5.3 Resizing

As spec 391 R-38 to R-42, now drawn natively: the grip is always drawn in the corner farthest from
Hyper, and it moves to the new far corner after a hop. The far edge and the side edge at the grip
also resize, if the slice 0 spike shows the resize cursor works while another app is in front.
The edge follows the pointer at the display's frame rate, with no animation. The minimum is
360 by 400 pt. One size is remembered. A double-click on the grip returns to 420 by 520 with a
180 ms spring. Resizing never activates the app.

### 5.4 Focus and keys

As spec 391 R-24 and R-25: the panel is non-activating, and only the ask box may take the keyboard,
on a click into it or on ⌥Space. Panel keys work through the event tap without focus: ↑ and ↓ move
the selection, ↵ does the selected row's main action, ⌘↵ its second, ⌘1 to ⌘4 switch tabs, ⌘↑
opens Home, ⌘Z undoes a tick, and Esc closes. The first key typed into the app in front releases
them (the highlight fades in 120 ms and "Click to choose" shows). Also:

- Nothing is selected when the panel opens, so a stray ↵ does nothing.
- Esc in the ask box first lets the keyboard go back to the app that had it, keeping the text. A
  second Esc closes the panel (as today, `QuickSheet.svelte:383` and `:267`).
- *(new, Q-6)* Tab does nothing in the panel: there is no chain of focus stops. ⌘1 to ⌘4 and ⌘↑
  also work while the ask box has the cursor.
- If the panel stops being key some other way (⌘Tab), the box lets go too.

### 5.5 The ask box

As spec 391 R-23 and its amendments: ↵ sends; text starting with the name goes through the router,
anything else to Chat; holding Fn while the box has the cursor puts the words in the box; ↵ while
listening ends the dictation; Esc cancels it. An answer streams on the Chat tab as the last turn,
with no typing effect (the panel switches to Chat with a 120 ms cross-fade). A command's card
replaces the panel (R-53). A failure is one red line under the box, with Retry as the accent
button (theme rule). *(new, Q-7)* The box grows to three lines for long or pasted text, then
scrolls; ⇧↵ makes a new line.

### 5.6 Rows

One line per row, 28 pt (`--row-height`). A task row has the done circle, a source icon (14 pt, no
tint, the secondary label colour: a grey person for the owner's own tasks, the GitHub mark, the
Linear mark), the title and a short note on the right ("due today", "new"). A mail row has an
envelope icon and "Sender · Subject", and no done circle (#1048).

- **Mail row, pointer:** after 250 ms on the row, it grows by 28 pt in 160 ms (ease-out,
  `--easing`) and shows **Reply**, **Draft** and **⋯** on a second line. The rows below move down;
  the rows above never move. It collapses 120 ms after the pointer leaves, in 120 ms, so crossing to
  the buttons never collapses it. While a row is growing or collapsing, hover changes wait.
- **Mail row, keyboard:** a selected mail row grows at once, with no delay. The selection
  highlight snaps and never slides. The list scrolls to keep a grown row visible, in the same
  160 ms.
- **Mail row keys** *(new, Q-5)*: ↵ is Draft, ⌘↵ is Reply, ⇧↵ opens ⋯. ⋯ holds **Summarise in
  Chat**, **Open in HyperMe** and **Not now** (hides the row until a new reply arrives; ⌘Z undoes).
  Nothing in ⋯ leaves the Mac.
- **Task tick:** the circle fills in 120 ms; the row stays 600 ms, while ⌘Z can undo it, then
  folds into the "n done" line in 180 ms. A GitHub task asks "Close it in GitHub too? ↵ Yes" in the
  note line and never closes without that yes (R-18).
- **Reduce motion:** heights change at once, and the buttons fade in 100 ms.

DESIGN.md says hover is minimal and "nothing that moves". The grown row is the owner's exception
(#1048), and DESIGN.md should say so when #683 moves the theme's rules into it.

### 5.7 Tabs

Four tabs, ⌘1 to ⌘4 or a click: Today, Waiting, Chat, Dictations (R-16). The selected segment
moves in a 180 ms spring, and the content cross-fades in 120 ms with no slide (none with Reduce
motion). Counts show only when there is a number and change without animation.

*(new, Q-4)* Feedback item 4 says the difference between the to-do list and Waiting is unclear. The
proposal: rename Waiting to **To review**, and say what each tab is for. **Today** is what is on
you today, from any source: the next event, today's and overdue tasks, and the first three mail
threads waiting for your reply. **To review** is what HyperMe prepared that waits for your look or
your yes: drafts, connector approvals, tasks rolled over three times, and dictionary suggestions.
Undated tasks and the backlog stay in Home (feedback item 5 said this is fine).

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
  bubble" as a cause to close.
- R-7. While Hyper is dragged, the panel shall keep its side while the side fits, hop to the other
  side on an axis only when it would pass the 12 pt margin and the other side fits, not hop back
  within 400 ms, shrink to the room there is when neither side fits, and stay fully inside the
  usable area of the screen that holds the middle of Hyper's cell (section 5.2).
- R-8. When the drag ends, the panel shall stay where it is, on its side, open. The two-minute idle
  close counts from the drop.

### What the panel shows and does

- R-9. The panel shall show the four tabs of spec 391 R-16 to R-22 (named as Q-4 decides), with
  the rows of section 5.6, from the same reads Home uses (spec 391 R-28: from local stores, with
  nothing leaving the Mac to open the panel or switch tabs).
- R-10. When the pointer rests 250 ms on a mail row, or a mail row is selected with the keyboard,
  the panel shall grow the row and show Reply, Draft and ⋯ under it, and collapse it 120 ms after
  the pointer leaves or the selection moves (section 5.6).
- R-11. Reply shall open the thread in Gmail; Draft shall open the Draft panel, where its preview
  is (spec 577); ⋯ shall offer the items Q-5 decides. None of them sends, saves or creates anything
  outside the Mac.
- R-12. A click on a dictation shall copy it at once, and a double-click shall also open Home's
  History at that dictation (feedback item 20). The copy never waits to see whether a second click
  comes.
- R-13. Every action the panel offers shall go through the same Rust code Home's commands use
  (`tasks_act`, `tasks_close_at_source`, `sheet_review`, `sheet_pop_out`, `home_copy`,
  `home_paste`, `home_retry`, the `sheet_ask*` commands), never a second copy of it.
- R-14. Each animation shall follow section 5's timings, and with Reduce motion shall become the
  fade or still state given there.

### Interface and platforms

- R-15. Rust and Swift shall talk through a plain C interface in the style of Hyper's
  (`CInterface.swift`): plain numbers, UTF-8 bytes with their length, and C function pointers. The
  panel model and intents cross as versioned JSON; no Swift type crosses.
- R-16. On Linux and Windows nothing changes: Hyper's fixed bead opens Home (spec 391 R-49). The
  panel model, intents and geometry live in Rust code that builds on every platform, so a later
  renderer there reuses them (section 7.5).
- R-17. When the native panel ships on the Mac, the web quick sheet (`QuickSheet.svelte` and its
  sheet-only commands, events and styles) shall be removed in the same release, not kept as a
  second panel. The pill, the cards and the Draft panel stay in the pill's web page.

### Budgets

- R-18. Click on Hyper to the panel's first frame with content shall be no slower than today's web
  panel: 32.7 ms at the median, 79.9 ms on the first open (4 December 2026). Target: under 25 ms at
  the median and under 50 ms on the first open. A tab switch shall draw in the next frame.
- R-19. While Hyper is dragged with the panel open, the panel's offset from Hyper shall be the same
  in every frame captured at the display's rate, outside a hop.
- R-20. Idle memory with the panel never opened shall be within 1 MB of today's with Hyper shown.
  With the panel open, the app's footprint shall grow by at most 12 MB; today's web panel's cost
  is measured in slice 0, and the native panel shall cost no more than it. 30 s after it closes,
  memory shall be within 2 MB of before it opened.
- R-21. Idle CPU with the panel open and nothing changing shall stay as with Hyper alone (spec 391
  R-35: 0.062% for the app with Hyper alive), measured over 100 s.
- R-22. Key-down to recording shall stay where it is (spec 391 R-52): the recorder never waits on
  the panel.

## 7. Architecture

### 7.1 Where each part lives

| Part | Where | Why |
| --- | --- | --- |
| The panel's window, drawing, animation, pointer tracking, grip, ask box field | Swift, a new target `QuickPanel` in the existing package `crates/hyperme-platform/swift/HyperMeBubble`, linked into the same static library | One Swift build and one link step already exist (`build.rs`, swift-rs); a second package would double them |
| Child window of Hyper's panel | Swift: `BubbleController` exposes its panel to the panel controller; `addChildWindow(_:ordered:)` | The window server moves a child with its parent ([Apple](https://developer.apple.com/documentation/appkit/nswindow/addchildwindow(_:ordered:))) |
| The panel model, intents, what each intent does | Rust, a new module beside `app/src-tauri/src/sheet_panel.rs`, which keeps its pure rules (click, shortcut, close causes, keys) | All decisions stay in Rust (spec 391 R-47) |
| Reads | The existing reads: `sheet_open`, `sheet_today`, `home_waiting`, `chat_threads`, `chat_turns`, `home_page` (their inner functions, not the Tauri commands) | R-13; Home keeps using them through tauri-specta |
| Geometry, the hop and the shrink | Rust, `hyperme_core::geometry` (pure), with one `extern "C"` function Swift calls synchronously during a drag | One source of placement (R-4); no call goes the other way per frame |
| Panel keys | The existing card-keys tap; Rust maps a key to an intent and sends a "select" or "act" command to Swift | The tap and its rules exist (`card_keys`) |
| Tokens | `scripts/gen-swift-tokens` writes `Tokens.swift` from `tokens.css`; a test checks it is current | One source for the look (R-3) |

### 7.2 The interface

Commands from Rust to Swift (`hm_panel_*`, each on the main thread like `hm_bubble_*`):

- `create(event_callback, geometry_fn)` once; `open(model_json, frame, side)`;
  `update(model_json)`; `close(cause)`; `place(frame, side, hop)`; `select(row_id)`;
  `ask_text(text)`, `ask_status(…)` for the dictation into the box; `keys_released(bool)`.

Events from Swift to Rust (one callback, kind byte plus UTF-8 JSON for those that need it):

- `intent{row_id, action}`, `tab{n}`, `ask_submit{text}`, `ask_focus`, `ask_release`,
  `pointer_over{bool}`, `resized{w, h}`, `grip_reset`, `closed_by_user_gesture`.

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

SwiftUI inside an `NSHostingView`, inside an AppKit `NSPanel` subclass, with AppKit for what
SwiftUI on macOS 13 does poorly: the ask box is an `NSTextField` (it returns true from
`needsPanelToBecomeKey`; [Apple](https://developer.apple.com/documentation/appkit/nspanel/becomeskeyonlyifneeded)),
and the grip and pointer tracking are AppKit views. Lists are `LazyVStack`s of at most ten rows,
not SwiftUI `List`, which builds every row on macOS ([kean.github.io](https://kean.github.io/post/not-list)).
Answers are rendered from Markdown with `AttributedString(markdown:)`. The material is a dark
`NSVisualEffectView`; Liquid Glass is not used, since the app supports macOS 13.

No floating-panel library is used: the ones found are small projects with few users (prior art
notes), and the subclass needed is short. The minimum stays macOS 13 (`Package.swift`).

### 7.4 Risks, and how slice 0 settles them

1. **The child window during the window server's drag.** Apple's page says a child moves with its
   parent, but does not say so for `performDrag(with:)`. Chromium works around a macOS 14 bug where
   child windows did not follow during its own tab drag
   ([Chromium](https://chromium.googlesource.com/chromium/src/+/205191a32c9db91062c5342e901b2da2d67a49e5/components/remote_cocoa/app_shim/window_move_loop.mm)),
   and a forum thread reports a parent with a transparent child moving about twice as slowly on
   macOS 14 ([Apple forums](https://developer.apple.com/forums/thread/731769)). Slice 0's spike
   drags Hyper with a child panel on macOS 26 (the runner and the owner's Mac) and records both
   frames per display frame. The fallback is section 5.2's last item. macOS 13 to 15 are not on any
   runner; the fallback covers them, and they are named "not checked" in the record.
2. **The ask box in a non-activating child panel.** The cursor is reported to vanish after a panel
   is hidden and shown again (search summary,
   [repo](https://www.github.com/PitNikola/NonActivatingPanelIssue)). Covered by a live check
   (AC-9).
3. **Two renderers of one look.** The panel is native and the Draft panel and cards are web, and
   they share `.sheet-frame`'s look. Covered by the generated tokens (R-3) and by comparing the
   native panel's captures with the web frame's approved images in the design pass.
4. **SwiftUI's memory.** No controlled number was found (prior art notes). Slice 0 measures an
   empty hosted panel against R-20 before rows are built; if it misses, the content is AppKit
   (`NSStackView`), behind the same interface.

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
runner (`scripts/rig-live.sh`, `live.yml`, macos-26); what a page or the panel says is an end to
end check; memory against a budget in megabytes is M (spec 671, section 6). The live checks are not
done until one scheduled night is green. Two rig pieces are missing and slice 1 builds them first:

- **Reading the native panel.** The end to end driver reads the web page through WebDriver, which
  cannot see a native window. The rig reads the panel's accessibility tree instead (the words on
  screen and each row's state), from `rig/probe`. Every panel row and button gets an accessibility
  label for it.
- **Frames during a drag.** The live job's gesture helper (`rig/fixture/Gesture.swift`) drags Hyper
  while a sampler records both windows' frames at the display's rate (`CGWindowListCopyWindowInfo`).

Tag names below are the checks' names; each is added, failing, in the slice that needs it.

- AC-1 (R-1, R-5): the panel's flags: non-activating, never main, key only while the ask box has
  the cursor, every space, over full-screen apps, a child of Hyper's panel; nothing is built before
  the first open and nothing runs while closed. [check: QuickPanelTests::panel_flags,
  QuickPanelTests::nothing_built_before_open, QuickPanelTests::nothing_runs_while_hidden]
- AC-2 (R-2, R-13, R-15): with a fake panel, each intent reaches the same Rust action Home uses,
  with its row id; a key from the tap gives the same intent as a click; the event callback returns
  without taking a lock. [check: quick_panel::tests::*]
- AC-3 (R-15): the model's golden files decode in Swift, and every field Rust writes is read; a
  renamed field fails. [check: quick_panel::tests::golden_model,
  QuickPanelTests::decodes_golden_model]
- AC-4 (R-3): `Tokens.swift` matches `tokens.css`. [job: swift tokens current]
- AC-5 (R-4, R-7): geometry on the usable areas of spec 391 AC-4 (1512 by 913 and 1920 by 1050
  pt, two screens): a drag from the bottom right to the left edge keeps the side until the margin,
  hops once, never hops back within 400 ms, never leaves the usable area of the screen under
  Hyper's middle, shrinks when neither side fits and keeps the remembered size; a drop changes
  nothing. [check: geometry::tests::panel_*]
- AC-6 (R-6, R-8, R-19): live: with the panel open, Hyper is dragged across the screen for 10 s;
  the panel is still open after the drop; in every captured frame outside a hop the offset between
  the two windows is the same, and the panel is inside the usable area. [check:
  live::panel_follows_drag]
- AC-7 (R-9, R-12): end to end: on each tab the panel shows the rig's seeded rows and counts
  (Today with a task, a GitHub task and a mail thread; Waiting with a connector's approval; Chat;
  Dictations); a click on a dictation puts its text on the clipboard at once, and a double-click
  opens History at it. [check: e2e::panel_tabs_show_the_seed, e2e::panel_dictation_copies_and_opens]
- AC-8 (R-10, R-11, R-13): end to end: a hovered and a selected mail row show Reply, Draft and ⋯;
  Draft opens the Draft panel for that thread and nothing reaches the stand-in Google connector
  but reads; a ticked task is done in the store and ⌘Z restores it; a GitHub task's close offer
  closes the issue only after ↵. [check: e2e::panel_mail_row_actions,
  e2e::panel_tick_and_undo, e2e::panel_github_close_needs_yes]
- AC-9 (R-1, spec 391 R-24, R-25): live: the fixture app stays in front with its selection through
  open, hover, panel keys, a resize from the grip, a drag of Hyper and Esc; a click in the ask box
  takes the keyboard, typing lands there, Esc gives it back to the fixture; after the panel is
  closed and opened three times, the box still takes the cursor. [check: live::panel_focus_stays,
  live::panel_ask_box_cursor]
- AC-10 (spec 391 R-23): end to end: a typed question streams its answer on the Chat tab; "Hyper,
  add a task …" shows the task card in the panel's place. [check: e2e::panel_ask_reaches_chat,
  e2e::panel_ask_command_card]
- AC-11 (R-14): Swift render tests at the default and smallest sizes: each tab with content and
  empty, a grown mail row, the ask box listening, an error line, the grip in each corner; and with
  Reduce motion. After each change, once its finite animation ends, no animation remains on the
  layers. [check: QuickPanelRenderTests::*, QuickPanelTests::no_animation_at_rest]
- AC-12 (look): live: captures of the open panel and a grown row match their approved images in
  `rig/look/`, and the design pass judged them. [check: live::panel_look]
- AC-13 (R-18): live: 20 clicks on Hyper, click to the panel's first frame with content, against
  R-18; first open timed apart. [check: live::panel_open_ms] [record:
  docs/results/<date>-quick-panel-native.md]
- AC-14 (R-20, R-21): on the owner's Mac, unattended, a test copy that opens no window on his
  screen beyond Hyper and the panel's own: idle memory and CPU with Hyper alone, with the panel open
  100 s, and 30 s after it closes; today's web panel measured the same way in slice 0. [needs his
  Mac: M] [record: docs/results/<date>-quick-panel-native-memory.md]
- AC-15 (R-16): the Linux job builds the panel model, intents and geometry and runs their tests,
  with no Swift. [job: test (ubuntu)]
- AC-16 (R-17): after the last slice, no `sheet` view kind, no `QuickSheet.svelte` and no
  `sheet-key` event remain in the web page, and the pages' look tests for the old sheet are
  removed with it. [check: quick_panel::tests::web_sheet_is_gone]
- AC-17 (taste, P3): the owner judges the motion (open, hop, grown row) in one batch, from the
  live job's recordings, after every check above is green. [needs a person: P3]

## 10. Slices

Each slice is one pull request, follows the build path, and ships nothing to the owner until its
checks are green.

| # | Slice | ACs |
| --- | --- | --- |
| 0 | **Measure and spike, no product code.** Today's web panel on the runner and in the M slot: click to first frame, memory with the panel open and after it closes. A spike build: an empty SwiftUI panel as a child of Hyper's, dragged by the gesture helper, with both frames recorded; a text field in it, hidden and shown three times. Results to `docs/results/`; choose the drag path of 5.2 and SwiftUI or AppKit by 7.4 | baselines for AC-13, AC-14; decides 7.4 risks 1, 2, 4 |
| 1 | **The missing rig pieces.** The accessibility reader for a native panel and the frame sampler for a drag, each with an offline test; `live::panel_follows_drag` and `e2e::panel_tabs_show_the_seed` added, failing | AC-6, AC-7 (red) |
| 2 | **The interface and an empty panel.** `hm_panel_*`, the model v1 with golden files, the geometry function, `Tokens.swift`; the panel opens, closes, and moves with Hyper on a drag, which no longer closes it (item 3) | AC-1 to AC-6 |
| 3 | **Today.** Event line, task rows with icons, tick and ⌘Z, the GitHub offer, the grown mail row (#1048), panel keys | AC-7, AC-8, part of AC-11 |
| 4 | **Waiting (or To review) and Dictations**, with item 20 | AC-7, part of AC-11 |
| 5 | **Chat and the ask box**: focus, dictation into the box, streaming, command cards | AC-9, AC-10 |
| 6 | **Resize, hop and shrink, screens** | AC-5, AC-6 in full, AC-11 |
| 7 | **The switch**: the web sheet removed (R-17), budgets recorded, the look approved, the theme file and DESIGN.md updated | AC-12 to AC-17 |

Slices 3 to 5 can run in parallel once slice 2 has merged; each touches its own tab's files.

## 11. Non-goals

- **Home in Swift.** Home stays the web window (the owner's words).
- **The pill, cards and the Draft panel in Swift.** They stay web. Whether they also follow a drag
  of Hyper (they can, as child windows too) is Q-9, after this ships.
- **The dictation pill's look** (feedback items 1 and 21): their own work.
- **Undated tasks and the backlog in the panel** (feedback item 5).
- **Moving the panel apart from Hyper**, or dragging Hyper by the panel's header (spec 391's
  non-goal stands; the design pass offered it as an option, and it is not recommended).
- **Linux and Windows panels** (section 7.5).
- **Liquid Glass**: the app supports macOS 13.

## 12. What this replaces in spec 391

| Spec 391 | Replaced by |
| --- | --- |
| D-8, "everything else stays in Rust and the current interface", for the sheet | The panel is native Swift (R-1); every decision still in Rust (R-2) |
| D-7 and R-44, the sheet built from Home's pieces; AC-19 | Built natively from the same data and tokens (section 8); AC-19 retired with the web sheet |
| R-26, "the start of a drag of the bubble" closes the sheet; AC-11 and AC-18's "a drag of the bubble with the sheet open closes the sheet" | R-6 to R-8 |
| R-45, "the sheet stays the existing web page in the pill's panel" | R-1, R-17 |
| R-32 to R-34 for the sheet | R-18 to R-21 |
| AC-15's sheet screenshots | AC-11, AC-12 |

## 13. Questions for the owner

Plain product choices. Each has the recommended default; the coordinator asks.

| # | Question | Default |
| --- | --- | --- |
| Q-1 | Your item 3 says the panel stays open and moves with Hyper. Recorded as decided (6 December 2026), not asked again | Decided |
| Q-2 | While you drag Hyper, the panel stays on its side, and jumps to the other side only when it would run off the screen. Or should it always face the middle of the screen as it does when it opens? | Jumps only when forced |
| Q-3 | After you drop Hyper, the panel stays on the side it has. Or should it move to face the middle of the screen? | Stays |
| Q-4 | Waiting is renamed **To review** (drafts, approvals, suggestions waiting for your look), and **Today** shows everything on you today, mail you must answer included. Or keep the names, or one "To do" tab with every open task (which grows into a second Home) | Today and To review |
| Q-5 | On a mail row: ↵ makes a draft, ⌘↵ opens Gmail to reply, and ⋯ holds Summarise in Chat, Open in HyperMe and Not now | As written |
| Q-6 | In the panel, Tab does nothing, and ⌘1 to ⌘4 and ⌘↑ work even while you type in the box | Yes |
| Q-7 | The ask box grows to three lines for long text, with ⇧↵ for a new line | Yes |
| Q-8 | ⌘↑ with a row selected opens that row in HyperMe (that task, that mail), not only the page | Yes |
| Q-9 | Later: cards and the Draft panel also move with Hyper when you drag it | Yes, after the panel ships |
| Q-10 | The panel's rows are no longer the same code as Home's (they are drawn natively), so they may differ slightly; a check compares them. Fine? | Yes |

## 14. Pre-mortem

It is three months later and this failed. Why?

| Why it failed | What prevents it |
| --- | --- |
| The panel lagged behind Hyper or jumped during a drag on his Mac | Child window, measured per frame on the runner before any rows are built (slice 0), AC-6; a fallback path |
| It flickered from side to side as Hyper crossed the middle | Keeps its side while it fits; hops only when forced; 400 ms before it may hop back (R-7), AC-5 |
| The native panel drifted from Home's look | Generated tokens (R-3), the design pass on machine captures (AC-12), the same data structs |
| Two panels lived on: the web sheet kept for safety and both went stale | The web sheet is removed in the release that ships the native one (R-17), AC-16 |
| The panel grew into a second Home | The five tests of section 4.2; ten rows, then "n more in HyperMe" |
| Swift started deciding things and Rust and Swift disagreed | Swift draws and reports only (R-2); geometry from Rust even mid-drag (R-4); golden model files on both sides (AC-3) |
| The ask box stole focus, or lost its cursor after a few opens | R-1, AC-9 |
| It cost more memory than the web panel it replaced | Measured in slice 0 before rows are built (R-20), AC-14 |
| The rig could not see the native panel, so its checks were skipped | Slice 1 builds the reader before any panel code (rule 976) |
| Linux and Windows were left with no path | Model, intents and geometry are platform-free Rust with tests on Linux (R-16), AC-15 |

## 15. Decisions

| # | Decision | Source |
| --- | --- | --- |
| D-1 | The quick panel becomes native Swift and moves with Hyper; Home stays web | Owner, 17 December 2026, #1049 |
| D-2 | The panel stays open and moves with Hyper during a drag | Owner, 6 December 2026, feedback item 3 ("the menu should move along with Hyper") |
| D-3 | Mail rows grow on hover and show Reply, Draft and ⋯ underneath; in the quick panel sources are icons only | Owner, 17 December 2026, #1048 |
| D-4 | A child window of Hyper's panel, not a panel that follows Hyper's moves | This spec: the window server moves both in the same frame; following would always be a frame late. Slice 0 confirms |
| D-5 | The model crosses as versioned JSON with golden files on both sides, not one C function per field | This spec, section 7.2 |
| D-6 | SwiftUI content in an AppKit panel, AppKit for the text field and grip; AppKit throughout if slice 0's memory misses | This spec, section 7.3 |
| D-7 | No floating-panel library | Prior art notes: no widely used one; the subclass is short |

## 16. Design review

Architect and critic passes: pending.
