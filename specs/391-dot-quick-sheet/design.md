# The bubble and the quick sheet: design

Companion to [spec.md](spec.md). 2 December 2026; amended the same day for the owner's choice of a
native Swift bubble on the Mac (D-8, "The native bubble on the Mac" below).

## What exists (master at 5d7b6de)

| Piece | State | Where |
| --- | --- | --- |
| Bead at rest | **Built**, on by default. A still 14 pt glass bead drawn by the pill's page; the panel shrinks to 22 pt around it | `app/src-tauri/src/pill.rs:128` (`rest`), `pill.rs:138` (`BEAD_WIDTH`), `app/web/src/pill/Pill.svelte:128`, `app/web/src/lib/ui/tokens.css:120`, config `crates/hyperme-core/src/config/default-config.toml:27`, read at `app/src-tauri/src/runtime.rs:229` |
| Hiding it | **Built**: Settings → General → "Show while idle" | `app/web/src/settings/General.svelte:75` |
| Where it sits | **Built**, fixed: bottom centre of the primary screen's usable area, 12 pt above the Dock | `app/src-tauri/src/runtime.rs:1077` (`card_origin`, `primary_monitor`), `app/src-tauri/src/geometry.rs:18` |
| Never taking focus | **Built**: a tauri-nspanel `NSPanel`, non-activating, never key or main, status level, all spaces and full-screen auxiliary | `app/src-tauri/src/main.rs:355` to `main.rs:406` (key flags at `main.rs:364`, style mask at `main.rs:388`) |
| Click on the bead | **Stopgap**: opens Settings → General | `app/src-tauri/src/runtime.rs:1426` (`pill_clicked`), the idle branch at `runtime.rs:1441` |
| Quick sheet | **Absent**. `TodayView` names it as a reader, nothing else does | `crates/hyperme-core/src/brief.rs:100`; planned as spec 92 slice 8's "Today row in the quick sheet" (`specs/92-daily-tasks/tasks.md:21`) |
| Hover | **Absent** on the bead (the hands-free buttons have CSS hover only) | `app/web/src/pill/Pill.svelte:164` |
| Right-click | **Absent**: no handler on the page or the panel | `app/web/src/pill/Pill.svelte` (no `contextmenu`) |
| Keyboard shortcut | **Absent** for the bead or Home; spec 98 leaves Home's shortcut for later | `specs/98-home-window/spec.md:184` |
| Dragging | **Absent**. The building blocks exist: tao's window drag calls AppKit's `performWindowDragWithEvent` (tao 0.37.3, `src/platform_impl/macos/window.rs:88`), and tauri-nspanel 2.1.1 offers `set_movable_by_window_background` and a tracking area on the panel | tao and tauri-nspanel sources in `Cargo.lock` |
| Ring on the bead | **Absent**. "Something new in Today" sets Home's sidebar dot only, cleared when Home shows Today; connectors needing an OK and dictionary suggestions set nothing | `app/src-tauri/src/tasks/mod.rs:329` and `tasks/mod.rs:171`, `app/src-tauri/src/home.rs:580` (emits to Home's window only) |
| Cards from the bead | **Built**: morning card, alerts (job failed, "Needs your OK"), nudges, answer and command cards; the panel takes the card's size once, then the page draws it | `app/src-tauri/src/runtime.rs:867` (`show_card`), the single resize at `runtime.rs:919`, `app/src-tauri/src/tasks/server.rs:311` (`needs_ok_alert`) |
| Card keys without focus | **Built**: a key tap only while a card holds keys; it knows ↵, ⌘↵, Esc, ⌘K, ⌘O, ⌘R, ⌘Z and digits, not arrows | `crates/hyperme-platform/src/card_keys/mod.rs:54`, `app/src-tauri/src/pill.rs:661` |
| Answer → Chat | **Partial**: "More in Chat ⌘O" only past four lines; ⌘O works while keys are held; it opens Chat at its newest thread, not by id | `app/web/src/pill/Card.svelte:34`, `app/src-tauri/src/pill.rs:609`, `app/src-tauri/src/chats.rs:905`, `app/web/src/home/Chat.svelte:158` |
| Morning card → Today | **Built**: "Open Today" opens Home at `today`, which resolves to the Home page (no blocks are registered) | `app/src-tauri/src/runtime.rs:1106`, `app/src-tauri/src/home.rs:69` |
| Today | **Built** on Home's Home page, with the preview on | `app/web/src/home/TodayPage.svelte`, `app/web/src/home/Home.svelte:133` |
| Proposals | **Counted but never made**: the morning card's count is always 0 | `app/src-tauri/src/tasks/runner.rs:158` |
| Menu-bar menu | **Built**: status, Paste and Copy last dictation, Open HyperMe, Retry, Settings, Dictionary, updates, Quit | `app/src-tauri/src/main.rs:257` to `main.rs:300` |

Since the spec was approved (2 December 2026):

| Piece | State | Where |
| --- | --- | --- |
| Geometry (slice 2a) | **Merged**, PR 397: snapping, growth from the bubble, grip corner, limits, fitted size, resize; pure and tested | `crates/hyperme-core/src/geometry.rs` |
| Bubble spike, hover label and right-click menu (slice 1 of the first plan) | **Open**, PR 405: hooks on the pill's panel (tracking area, a local event monitor for presses, window drag, menu without activation, the grip's resize loop, the panel made non-resizable), a tested decision module, and the spike's numbers | `crates/hyperme-platform/src/bubble.rs`, `app/src-tauri/src/bubble.rs`, `docs/results/2026-12-02-bubble-spike.md` (on PR 405's branch) |
| Swift in the repository | **None yet**. `swift-rs` 1.0.9 is already in `Cargo.lock`, pulled by Tauri for iOS targets only | `Cargo.lock` |

So today the owner reaches Today through the once-a-day morning card or by opening Home from the
menu bar, and reaches an answer only while its card is up.

## The interaction model

The owner asked how chats, tasks, commands and later email are reached. One rule for every
version: **talk with Fn, glance and pick up with a click, settle in Home.**

| Layer | How you get there | What it is for | Takes focus |
| --- | --- | --- | --- |
| Pill and cards | Hold Fn (dictate, ask, command) | One thing now: text, an answer, a preview to confirm | Never |
| Quick sheet | Click the bubble, or the shortcut | Glance at today, answer what waits, read and continue the last chat, find a dictation, type to Hyper | Only the ask box, when clicked or opened by the shortcut |
| Home | ⌘↑ from the sheet, the menu bar, Review, Open in Chat | Lasting work: every thread, the whole History, Commands, Dictionary, Insights, Calendar (0.3), Meetings (0.4) | Yes, a window |

Where each kind of thing appears:

| Thing | Pops up as a card | Rings the bubble | In the sheet | In Home |
| --- | --- | --- | --- | --- |
| A command just spoken or typed | Preview or done card | — | — | Commands |
| A question just asked | Answer card, Open in Chat | — | Chat tab | Chat |
| Morning (first presence) | Morning card | If unanswered | Today tab | Home page |
| Meeting in a few minutes, task due | Nudge | If unanswered | Today tab | Home page |
| A job failed twice | Alert with Fix | If unanswered | — | Settings |
| A connector needs an OK | Alert, at most once a day (spec 166 R-8) | Yes | Waiting tab | Settings |
| A task captured or unblocked, an item from a sync | — | Yes | Today tab ("new") | Home page |
| Rolled-over tasks, dictionary suggestions | — | Yes | Waiting tab | Home page, Dictionary |
| A dictation | Pill only | — | Dictations tab | History |
| 0.3: a mail draft ready | — | Yes | Waiting (Review opens the draft's preview) | Home page, Calendar |
| 0.4: meeting soon or recording | Nudge | Red steady ring while recording | A Meetings tab joins | Meetings |

### How later versions fit

The sheet is four tabs, each fed by local sources. Later versions add sources and at most one
tab, not a new layout:

- **0.3 (email):** a draft reply is a waiting item; Review opens its preview card (the 0.3 plan
  reuses the ticket confirm path for drafts). The Today tab's next event links into Calendar
  (#232). Typing "reply to Ana that Thursday works" in the ask box is a command like any other.
- **0.4 (meetings):** a fifth tab, **Meetings**, with today's meetings and Record, if the owner
  wants it in the sheet; the red ring while recording.
- **After 1.0 (memory):** "Hyper, remember …" proposals are waiting items.

## The owner's reference, and what this design takes

The owner's picture (described in spec.md, not stored) shows a draggable native bubble that opens
a large tabbed panel with a message box on every tab and a pop-out to a full window. Taken: tabs
for the 0.2 surfaces with counts, one ask box on every tab, the pop-out, Chat continued in place,
waiting items with a summary and one action, a draggable bubble (QS-3). Not taken: the size (most
of the screen; Home is the big window here), a pointer joining panel and bubble (U-8 rules out a
tail), red count badges on the bubble (U-13's ring instead, QS-6), side chats and memory notes
(non-goals), and the look: HyperMe keeps its glass bead, dark sheet and tokens.

## Options weighed

### What the bubble opens and how big (QS-2)

| Option | For | Against |
| --- | --- | --- |
| **A. Medium tabbed sheet, 420 by 520 pt** (chosen by the owner, 2 December 2026, as the starting size, resizable) | Big enough to answer, read a thread and type; small enough to sit over work without hiding it; keeps Home as the place for lasting work (U-10) | More to build than one page |
| B. Small one-page sheet (UX.md's plan) | Least to build | No room to read or continue a chat, which is what the owner asked for |
| C. Large panel, most of the screen (the reference) | Everything in one place | It is Home again, over the work; two big surfaces to keep in step |
| D. Home straight away | Nothing new | A full window and a focus change for a glance |

### Resizing the sheet (QS-2)

The owner chose the medium sheet as the starting size and asked that it be resizable "to whatever
you prefer every time", with a corner grip as in his reference. The rule that keeps this simple
next to a bubble that can sit on any edge: **the sheet stays attached to the bubble, and only the
sides away from it move.** The grip goes in a far corner, away from the bubble's edge (R-38): top
for a bubble on the bottom edge, bottom for the top edge, and so on; of the two far corners, the
one toward the larger part of the screen. The edge facing the bubble stays put during a drag. One size is remembered; each open fits it into the room on the bubble's side
(R-39, R-41) without overwriting it, so a smaller screen or a cramped edge never shrinks the size
for good.

| Option | For | Against |
| --- | --- | --- |
| **Grip in the far corner, plus the two edges at it** (chosen) | Never covers or leaves the bubble; matches the reference's corner; works on every edge | The grip changes corner when the bubble moves |
| Every edge and corner resizes | Familiar from ordinary windows | Edges near the bubble would pull the sheet off it or over it |
| Fixed size choices (small, medium, large) | Simplest | Not what the owner asked for |

Along the bubble's edge the sheet resizes evenly on both sides, so it stays centred on the bubble
and reopens where it was left; only when one side meets the screen's margin does the other side
take the rest (R-38). Across, only the far edge moves.

How it is built (slice 1 spike, then the resize slice):

- **Presses are caught natively, on the real mouse-down.** The page does not start a resize or a
  drag by message: by the time an IPC message arrives the mouse-down has gone and a quick press may
  already be released (tao says the same of async drags, `window_delegate.rs:872`). The panel
  class overrides `sendEvent:` (or a local `NSEvent` monitor runs while the panel shows) and
  hit-tests the mouse-down against the grip and its two edges (and, before D-8, the bubble's
  cell), which Rust knows from the pure `grow_from` geometry. Everything else goes to the web view as today.
- **Resize.** On a grip mouse-down, Rust checks `NSEvent.pressedMouseButtons` and runs a short
  tracking loop (`nextEventMatchingMask` until mouse-up) that sets the panel's frame on each event
  from `resize(frame, grip, pointer, limits)`. The web view only reflows with CSS; no message goes
  to the page per frame. On mouse-up Rust saves the size and tells the page the press ended, since
  the loop consumed the mouse-up the page would otherwise get.
- **Bubble drag.** With the native bubble the drag is Swift's (see "The native bubble on the
  Mac"); the hit-test in the pill's panel only covers the grip and its edges.
- **Focus.** A non-activating panel gets these events without being key, so the app in front
  keeps focus; the loop never calls anything that makes the panel key (R-42).
- **Cursor.** Cursor rects apply only in the key window. A tracking area with
  `NSTrackingActiveAlways` and `cursorUpdate` may set the resize cursor while another app is in
  front; that is not certain, so the spike checks it. If macOS does not allow it, only the visible
  grip resizes (no edge resize) and the cursor stays an arrow (R-42).
- The panel's own `resizable` style is not used: a borderless panel has no edges for the window
  server to grab, and tao has no drag-resize on macOS (`window_delegate.rs:869`).
- The spike checks that the loop keeps up at 120 Hz while WebKit reflows. **Result (slice 1
  spike, 2 December 2026):** the frame follows each pointer event (median 3.3 ms), and the page
  reflows live at up to 30 Hz while HyperMe is inactive (median 14 ms behind the frame). The owner
  chose "Live redraw, as tested": slice 3b keeps the live reflow, with no stretch fallback
  ([numbers](../../docs/results/2026-12-02-bubble-spike.md)).

### The panel while the sheet is open

With the 0.1 bead the pill and cards take the bubble's place, as today; beside the native bubble they open next to it (R-48). The sheet is different: the bubble stays
visible so a click on it can close the sheet (R-4). With the native bubble (D-8) the bubble has its
own panel, so the pill's panel while the sheet is open is the sheet alone, 8 pt beyond the bubble.
The transparent strip beside the bubble that one shared panel needed (tauri#6164 has no
click-through) is gone: a click on the bubble reaches Swift and closes the sheet, and a click
elsewhere outside reaches what is below and closes the sheet through the click-outside monitor
(R-43).

### Where the bubble lives (QS-3)

U-8 put one shape at the bottom centre so there is "only one place to look". The owner
chose on 2 December 2026 a bubble he can drag anywhere, as in his reference (QS-3). The two fit if
everything keeps
growing from the bubble wherever it is: the place is the user's, the "one place" rule holds.

| Option | For | Against |
| --- | --- | --- |
| **A. Drag anywhere, snap to the nearest edge, remembered** (chosen by the owner, 2 December 2026; since #590, 6 December 2026, it stays where it is dropped instead of snapping) | What the owner wants to feel; snapping keeps it tidy and off content; cards follow it, so there is still one place to look | Placement rules for every card (R-10); per-screen memory |
| B. Fixed bottom centre (U-8 as written) | Built; nothing to learn | Covers what sits there in some apps; not what the owner asked for |
| C. Along the bottom edge only | Simple | Half of what he asked for |

With the native bubble (D-8), the drag starts in Swift from its own mouse-down once the press
moves more than 4 pt (R-8), and the window server carries it (amended 3 December 2026); a shorter
press is a click. On drag end Swift reports the frame, Rust keeps it inside the usable area with
`hyperme_core::geometry::drop_at` (#590; it snapped to an edge before)
and sends the place back with the 180 ms glide (slice 6; until then a drag end outside the usable
area is put back inside it).

### The alert mark (QS-6)

A number on a 14 pt bubble is hard to read and turns into a counter that nags. U-13's halo says
"something new waits"; the count lives on the Waiting tab and in the hover label (R-3).

### Pop-ups (QS-5)

Spec 92 R-22 already says items arriving during the day make no card or sound; the existing
alerts (job failed, "Needs your OK", at most once a day) and the two nudges stay. Everything else
rings (R-30).

## Native Swift or the current panel and page (QS-8, decided: B)

The owner's reference bubble is native Swift, draggable and always in front, and he likes how it
feels. The question was whether HyperMe's bubble should be a small native component that opens the
web UI, or stay drawn by the pill's existing page. **The owner chose B, a native Swift bubble, on
2 December 2026 (D-8).** The weighing below is kept as the record; "The native bubble on the Mac"
says how B is built.

### What the bubble needs

(1) never take focus, (2) cost nothing at rest, (3) drag smoothly and snap, (4) grow into the pill,
cards and sheet smoothly, (5) run later on Linux and Windows. Focus and "always in front" are not
language questions: they come from the panel's style (`nonactivatingPanel`), level and collection
behaviour, which HyperMe already sets through tauri-nspanel (`main.rs:364`, `main.rs:378`,
`main.rs:388`). A Swift panel would use the same flags.

### Evidence

From docs read on 2 December 2026 and this repository's measurements:

- **Focus.** A non-activating panel "does not activate the owning app"
  ([Apple](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel));
  with `becomesKeyOnlyIfNeeded` it becomes key only when the clicked view asks for it
  ([Apple](https://developer.apple.com/documentation/appkit/nspanel/becomeskeyonlyifneeded)), which
  is how the ask box can take typing (Spotlight-style) without activating the app. Tauri's own
  `focusable: false` does not stop activation on macOS
  ([tauri#14102](https://github.com/tauri-apps/tauri/issues/14102), open); the panel flag is what
  matters.
- **Memory.** The pill's page process costs 11 to 13 MB and the whole app 54 to 60 MB at rest
  ([shell](../../docs/results/2026-11-26-shell-idle-memory.md),
  [baseline](../../docs/results/2026-11-26-idle-usage-baseline.md)); showing the pill brings it to
  65.5 MB ([first frame](../../docs/results/2026-11-28-pill-first-frame.md)). That process already
  draws the bead and every card, so a web-drawn bubble and sheet add no process. Home's numbers
  say a page's cost is mostly graphics surfaces that grow with the area drawn and the rows loaded
  (23 MB for an empty Home page, 90 MB for 1,128 rows,
  [Home](../../docs/results/2026-11-26-home-window-memory.md)); a 420 by 520 sheet of a few dozen
  rows should stay within R-34's 20 MB. A focused text field held about 21 MB of graphics in Home,
  so the ask box is not focused when the sheet opens by click. Not measured yet: AC-16.
- **Idle CPU.** 0.0% with the pill's page loaded
  ([baseline](../../docs/results/2026-11-26-idle-usage-baseline.md)). No Apple or WebKit page found
  says timers or `requestAnimationFrame` are throttled in an occluded web view (unverified), so
  nothing animates or ticks at rest (R-35), checked by AC-16.
- **Growth.** No Tauri issue was found about per-frame `set_size` jank on a transparent macOS
  window, but there are open ones about late web view resizes and white gaps
  ([tauri#13898](https://github.com/tauri-apps/tauri/issues/13898),
  [tauri#14288](https://github.com/tauri-apps/tauri/issues/14288)). HyperMe's cards already avoid
  it: the panel takes its final size once, then CSS animates inside (`runtime.rs:919`). The sheet
  does the same.
- **Click-through.** Tauri can only make a whole window ignore the mouse, with no forwarding
  ([tauri#6164](https://github.com/tauri-apps/tauri/issues/6164), open since 2023). Avoided by
  keeping the panel the bubble's size at rest and the sheet's size only while open.
- **Drag.** tao's window drag is AppKit's own `performWindowDragWithEvent` (tao 0.37.3,
  `src/platform_impl/macos/window.rs:88`); tauri-nspanel 2.1.1 also exposes
  `set_movable_by_window_background`. Whether a drag started from the page of a non-activating
  panel activates the app is unverified; slice 1 checks it first.
- **Hover and right-click.** tauri-nspanel gives the panel a native tracking area with enter and
  exit ([tauri-nspanel](https://github.com/ahkohd/tauri-nspanel), MIT or Apache-2.0, already a
  dependency at `app/src-tauri/Cargo.toml:46`). Whether CSS `:hover` fires in a panel of an inactive
  app is unverified, so hover comes from the native event. Showing a menu from the panel without
  activating the app is unverified; slice 1 checks it.
- **Linux and Windows.** On Windows, tao sets `WS_EX_NOACTIVATE` for a non-focusable window
  ([tao source](https://raw.githubusercontent.com/tauri-apps/tao/dev/src/platform_impl/windows/window_state.rs));
  WebView2 transparency is all-or-nothing and needs the background set at creation
  ([Microsoft](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2controller.defaultbackgroundcolor)).
  On Wayland, Tauri cannot place or raise a window
  ([tauri#14913](https://github.com/tauri-apps/tauri/issues/14913)); a layer-shell plugin is the
  only route and GNOME does not support layer-shell
  ([gtk4-layer-shell](https://github.com/wmww/gtk4-layer-shell)). A web-drawn bubble and sheet
  carry to Windows and X11 with the same Svelte code and a native drag call per platform; a Swift
  bubble is macOS only and would be rewritten for each.

### The three ways

| | A. Current panel and page (built first, then replaced) | **B. Native bubble, web sheet** (chosen by the owner, 2 December 2026) | C. All native |
| --- | --- | --- | --- |
| How | The bubble stays in the pill's page; Rust adds the window drag, snap, tracking and menu through tauri-nspanel and `objc2-app-kit` (already a dependency of `hyperme-platform`) | A small `NSPanel` with an `NSView` or `CALayer` bead, written in Rust with `objc2-app-kit` (no Swift needed) or in Swift; it opens the existing page's panel for the pill, cards and sheet | Bubble, pill, cards and sheet in AppKit or SwiftUI |
| Drag smoothness | Window-server drag, same as native | Native | Native |
| Idle memory | +0: same page process | +1 to 3 MB for the native panel (estimate, unverified); the page stays for cards | Could save the page's 11 to 13 MB only if every card goes native too |
| Idle CPU | 0% if nothing animates at rest | 0% | 0% |
| Never stealing focus | Panel flags, built | Same flags | Same flags |
| Bubble to pill, card, sheet | One renderer: the morph is one CSS spring, as today | Crosses two windows and two renderers: the bead must hand off to the page's pill at the same spot in the same frame, the hardest part to get seamless | One renderer |
| Swift toolchain | None | None with `objc2`; a Swift build step and bridge with Swift | Swift build step, bridge, a second UI stack for every card and the ask box |
| Linux, Windows | Same UI; drag and placement per platform | A native bubble per platform | Everything per platform |
| Work for 0.2 | Small to medium | Medium | Large; stalls 0.2 |
| Main risk | Drag, hover and menu from an inactive panel (slice 1 spike) | The hand-off flicker | The rewrite |

### Outcome

The first recommendation was A, with B as the fallback. The owner chose B in Swift: "Whenever it's
built on Swift, it's super nice", most users and he himself will be on macOS for a while, and the
bubble is "just a visual component", with everything else staying in Rust and Tauri (D-8). B's main
risk, the hand-off flicker between two windows, went away with his answer to QS-12: the bubble
stays and the pill opens beside it (R-48), so nothing hands over; its cost on Linux
and Windows is answered by R-49 (they keep today's fixed bead).

## The native bubble on the Mac (D-8)

### What is Swift and what is not

| In Swift (the bubble only) | In Rust and the web page (unchanged) |
| --- | --- |
| The bubble's `NSPanel`: non-activating, never key or main, just below the Dock's level (status level covered a revealed auto-hide Dock and the menu bar, review of PR 413), on every space and over full-screen apps, not resizable (PR 405 found macOS tiles a resizable panel when dragged to an edge) | Every decision: what a click does, the 400 ms hover timer, the label's words, the ring's state, when to hide for the pill (PR 405's decision module, `app/src-tauri/src/bubble.rs`) |
| Drawing the bubble and its effects with Core Animation layers (hover, the halo's breaths, appearing, listening and working) | Geometry: snapping, the saved place per screen arrangement, growth of pill, cards and sheet (`hyperme_core::geometry`, PR 397) |
| The drag: from its own mouse-down a tracking loop until the press moves past 4 pt (under it, a click); then the window server drags the panel (`performDrag(with:)` with the mouse-down) and Swift waits for the button (`nextEvent` until mouse-up, `pressedMouseButtons`), giving one definite drag start and drag end. Amended 3 December 2026: the first loop moved the panel itself (`setFrameOrigin` per event), a frame or two behind the cursor, which the owner felt as slow; its numbers stopped at the call and missed the trip to the screen. The window server moves the panel with the cursor | The pill, cards and the sheet: the existing web page in the pill's panel, the sheet built from Home's pieces (D-7), its grip and resize loop (PR 405's pieces) |
| The hover label, drawn beside the bubble on the side away from its edge, with the text Rust sends | The right-click menu: Rust shows the tray's own menu at the point the bubble reports (PR 405's menu code, re-anchored) |
| Reporting screens changing (`NSApplication.didChangeScreenParametersNotification`) | Dictation, the hotkey and recording: untouched; the pill's frame now comes from the beside rule (QS-12 below) |

Core Animation over SwiftUI: a few layers draw the looks in the mockups, their animations are
committed to the system's render server rather than run by the app's own timers (Apple's Core
Animation guide; not re-checked here), and nothing loads that the app does not already use. SwiftUI is allowed if the
look needs it and slice 1's numbers stay within R-34; its own memory cost was not measured here.

### How it is built and linked

The Swift code is a Swift package, `HyperMeBubble`, of type `.static`, under
`crates/hyperme-platform/swift/HyperMeBubble/`. `hyperme-platform` gains a `build.rs` that, only when
the target is macOS (it reads `CARGO_CFG_TARGET_OS`, since `#[cfg]` in a build script names the
host), builds and links it with `swift-rs`'s `SwiftLinker` (the `build` feature, as a
build-dependency; slice 1 checks that it compiles on a Linux host or puts it under a
macOS-host table). The functions are plain C: `@_cdecl` on the Swift side and
`extern "C"` declarations on the Rust side, with numbers, a UTF-8 pointer and length for the label,
and one callback function pointer for events. No Swift types cross the boundary, so `swift-rs`'s
runtime types are not needed.

| Way | For | Against |
| --- | --- | --- |
| **`swift-rs` `SwiftLinker` in `build.rs`** (recommended) | Builds the package with `swift build` and links the Swift runtime and compatibility libraries, which is the fiddly part; MIT OR Apache-2.0; version 1.0.9 (10 October 2026) is already in `Cargo.lock` through Tauri, so the lock file gains no new crate | One more build step on macOS; needs Swift on the build Mac (Xcode or the Command Line Tools) and, with Xcode 27, rustup's `llvm-tools` (below) |
| Plain `build.rs` calling `swift build`, linking by hand | No crate | Re-does `swift-rs`'s search paths for the runtime, the compatibility libraries and `clang_rt`, which change between Xcode versions |
| `swift-bridge` 0.1.59 (MIT or Apache-2.0) | Generated bindings both ways, Swift types across the boundary | Much more machinery than a dozen C functions need; a new crate |
| A separate helper app in Swift, talking over a socket or XPC | Swift fully apart | A second process (R-36), its own lifecycle and signing, latency on every event |
| No Swift: the same bubble in Rust with `objc2-app-kit` | No new toolchain; `objc2-app-kit` is already a dependency | Not what the owner chose; kept as the fallback if the Swift build path fails |

Sources: [swift-rs](https://github.com/Brendonovich/swift-rs) README and `src-rs/build.rs` of
1.0.9 (licence in its `Cargo.toml`), crates.io for versions and dates, checked 2 December 2026.
The Swift runtime ships with macOS from 10.14.4 (Apple's Swift ABI stability notes; not re-checked
here), so nothing is bundled; the package's minimum macOS matches the app's, as `SwiftLinker::new`
asks, and slice 1 sets the app's minimum explicitly if it is below that.

**Xcode 27 and `@_cdecl`.** `swift-rs` 1.0.9's `build.rs` says Xcode 27's SwiftPM keeps `@_cdecl`
exports of static products internal, so consumers fail to link with undefined symbols; it
re-exports them with `llvm-objcopy` from rustup's `llvm-tools`, and without it prints only a
warning. The owner's Mac has Xcode 27.1 and no `llvm-tools`; CI installs only `rustfmt` and
`clippy`. So: `rustup component add llvm-tools` is a macOS build requirement (slice 1 adds it to CONTRIBUTING.md), CI
adds `llvm-tools` to its toolchain components, `build.rs` fails the build (not a warning) when `nm`
does not show the `hm_bubble_*` symbols as global, and slice 1 starts by proving a clean link on
Xcode 27.1.

**No Apple Developer account.** The library is linked into HyperMe's own binary, so there is no
second bundle, helper or entitlement; the app is signed as today with the local identity
(`docs/RELEASING.md`). **CI.** The macOS job's `cargo build` builds the package, and a step runs
`swift test` for AC-20 (`if: runner.os == 'macOS' && matrix.crate == '.'`); the Linux job never
builds Swift. The repository is public, so the CI plan step runs the macOS job on every pull
request (`.github/workflows/ci.yml`). On macOS every binary that links `hyperme-platform` (tests,
command-line tools) also links the small Swift archive and AppKit; that is accepted.

### The interface

Commands in (Rust to Swift, always on the main thread):

| Function | Does |
| --- | --- |
| `hm_bubble_create(callback)` | Creates the panel and layers, registers the event callback; hidden |
| `hm_bubble_show(bool)` | Shows or hides it (preview switch, "Show while idle") |
| `hm_bubble_place(x, y, glide_ms)` | Moves the bubble's cell to a frame origin, with the 180 ms glide or at once |
| `hm_bubble_set_label(ptr, len)` | Shows the hover label with that text; a null pointer hides it |
| `hm_bubble_set_ring(on, breathe)` | The mark on (on Hyper the amber mark, D-16), with or without its moment when something arrives |
| `hm_bubble_set_waiting(u8)` | What waits, the single most urgent unseen kind: 0 none, 1 task, 2 meeting, 3 connector, 4 other (R-12, slice 5); sent only on a change, before the ring |
| `hm_bubble_set_sheet_open(bool)` | The bubble's look while the sheet is open |
| `hm_bubble_set_activity(u8, x, y, width, height)` | Idle, listening or working (R-51); while it records, the black pill's rectangle from the cell's bottom-left corner, no width for none (spec 1364) |

Events out (Swift to Rust, through the callback): `entered`, `left`, `click`, `right_click(x, y)`,
`drag_started`, `drag_ended(x, y, w, h, screen)`, `screens_changed`. Coordinates are in AppKit
screen points; Rust converts them where `geometry` needs top-left ones.

Rust's wrappers for these functions take a `MainThreadMarker`, so a call from another thread does
not compile. `set_label` copies the bytes before it returns. The hover effect starts on a non-null
`set_label`, never on `entered` alone, so it shares Rust's 400 ms timer. Commands that arrive
during Swift's drag loop (Tauri's main-thread work can run inside it) are kept and applied when the
drag ends.

The callback only puts the event on the runtime's queue and returns; it catches any panic, so none
crosses into Swift. PR 405 found that, on the
main thread, Tauri's `run_on_main_thread` runs its closure at once, so a menu or any nested loop
started from inside an event handler re-entered the bubble while its lock was held. The same rule
holds here: no lock is held and no effect runs inside the callback (AC-21).

Details slice 1 settles and records in its pull request:

- `hm_bubble_create` runs in Tauri's `setup`, on the main thread, after `NSApp` exists.
- The Swift package's tools version and language mode (Swift 6): `@_cdecl` entry points call AppKit
  through `MainActor.assumeIsolated`.
- The bubble's view uses a tracking area with `.activeAlways` and `.mouseEnteredAndExited` and
  accepts the first mouse, as PR 405 found the pill's panel needs while another app is in front.
  The tracking area covers the bubble only, so the label growing the panel does not make entry and
  exit flap; the label grows away from the pointer.
- A screen is named by its display id (`NSScreenNumber`), matched to Tauri's monitor; AppKit's
  bottom-left coordinates are flipped to the geometry's top-left with the primary screen's height.
- The pill's panel and the bubble's panel never overlap (R-48); both sit at the same window level.

### Dictation states (QS-12, decided: the bubble stays)

| Option | For | Against |
| --- | --- | --- |
| A. Hand over to today's pill (recommended at first) | One shape on screen | Two windows must hand over without a gap |
| **B. The bubble stays, the pill opens beside it** (chosen by the owner, 2 December 2026) | The bubble the owner likes never leaves; no hand-off to get right; the pill, its words and cards stay as built | Two shapes on screen while dictating, so they must sit well together (R-48) |
| C. The pill in Swift too | One native renderer | Rewrites the pill and its cards; a second pill for Linux and Windows; stalls 0.2 |

The owner's words: "the floating bubble should stay and we add the pill or something similar with
a good look por positioning in the side". How it works
([mockup](../../docs/ux/native-bubble-and-pill.svg)):

- **Where the pill and cards go.** A new growth in `hyperme_core::geometry`, `Growth::Alongside`,
  next to the merged `InPlace` and `Beside`, built from the same pieces (`MARGIN`, `GAP`, `slide`,
  the shrink-to-room rule). On the left and right edges it is the same as `Beside`: away from the
  edge, centred on the bubble, slid to stay inside. On the bottom and top edges it goes to the side
  of the bubble with more room along the edge (right on a tie), 8 pt from the cell, centred across
  on the bubble and slid to stay 12 pt inside, so on the bottom edge the bottoms line up and a card
  grows upward (on the top edge the tops line up). A bubble in a corner faces the bottom or top
  edge (the R-9 tie; since #590 it is clamped into the corner, not snapped); either way its pill goes toward the screen: away from a side edge, or toward the
  larger side along the bottom or top edge. `Growth::InPlace` stays for the 0.1 bead; the sheet keeps `Beside`.
- **The pill's page** slides the pill out from the bubble's side rather than growing it from the
  bubble's place, and back in at the end. The pill's panel takes the pill's or card's frame from
  `grow_from(place, area, size, Growth::Alongside)`, once, as today's cards do (`runtime.rs:919`).
- **The bubble listens.** On the Recording status Rust sends `activity(listening)`: with look B the
  two trails come out, the violet dot glows and a thin violet line runs round the capsule. On
  Transcribing, `activity(working)`: the dot breathes slowly until the dictation ends. On Done,
  Idle, a cancel or an error, `activity(idle)`. These are three states, not a voice level sent
  many times a second; the pill shows the voice.
  *Amended 4 December 2026 (spec D-12, D-14, R-51):* with Hyper, listening is the recording pill
  with a red dot and bars following a voice level, and working is the violet dot circling Hyper's
  head; done and error are drawn too.
- **Key-down to recording stays under 50 ms (R-52).** The recorder starts on the hotkey; the engine
  then sends the Recording status, and `show_statuses` (`runtime.rs:708`) shows the pill and, with
  this change, tells the bubble. Neither is on the recorder's path, and the pill's frame is computed
  from the place Rust already holds, so nothing waits on Swift. AC-22 checks the order with fakes;
  AC-23 measures key-down to recording and to the pill's first frame on the owner's Mac.
- **The pill's panel at rest.** With the native bubble the pill's page draws no bead at rest, so its
  panel is ordered out at rest. Today it stays ordered in with the bead while "Show while idle" is
  on (`runtime.rs:1351`), so whether the pill's first frame stays as fast from an ordered-out panel
  (WebKit may throttle it) is not known; AC-23 measures it with `scripts/measure-pill.sh`.
- **No first-frame hand-off.** `pill_drawn` stays a timing mark only; nothing waits for it.

### Linux and Windows

`hyperme-platform` gets a small `Bubble` trait (show, place, label, ring, sheet open, activity,
plus an event channel) with two implementations: the native one behind
`cfg(target_os = "macos")`, and the web bead (today's bead in the pill's page) for other systems
and for the Mac with the preview off. On Linux and Windows the web bead is fixed at the bottom
centre and a click opens Home whatever the preview switch (R-49); on the Mac with the preview off
it keeps the 0.1 click, Settings → General (R-37). The pill is macOS only in 0.2, so for now this is the seam and
a compile check in the Linux CI job.

### The look (QS-11)

**Decided by the owner, 2 December 2026: B, "the logo pill".** Three looks are drawn in [native-bubble-looks.svg](../../docs/ux/native-bubble-looks.svg), at rest,
on hover, when something waits and when Fn is held (a fourth, D, is today's bead made bigger with
no logo, not drawn), using the brand rules in `docs/brand/README.md`
(white pill, violet dot `#8F74FF` on the dark tile `#26262B` to `#111113`, Hyper violet `#7C5CFF`)
and `docs/DESIGN.md`'s rule that nothing moves at rest. B, the speed pill, is the logo itself on
its dark tile at 36 by 22 pt. It turns the thing on screen all day into the brand, and it shares
the recording pill's shape, so the two sit together as one family when the pill opens beside it. Its hover effect is the logo's own: the pill moves forward and
its two trails appear. The halo of U-13 stays, as a ring around the capsule, with the violet dot
glowing on each breath. Listening and working are R-51. This changes U-13's 14 pt bead on the Mac
only. The answer sets
`geometry::CELL` in slice 9: a width and a height (36 by 22 pt plus room for the ring and for the
listening trails, which reach past the capsule; 22 pt square today), and the figures in R-39,
AC-18 and AC-4's beside frames are recomputed from it. Look B is wider than tall and stays horizontal on side edges.

### What happens to PR 405

| Piece of PR 405 | Fate |
| --- | --- |
| The decision module (`app/src-tauri/src/bubble.rs`): hover timer, label text, menu on right-click, effects run after the lock is released | **Kept**, fed by the native bubble's events instead of the panel hooks |
| The menu shown without activating the app | **Kept**, anchored at the point the native bubble reports |
| `show_hint` checking and changing the view under one lock (`runtime.rs`) | **Kept** |
| The local event monitor and resize loop for the grip; the pill's panel made non-resizable | **Kept** for the sheet's grip (slice 3b) |
| The spike's numbers and harness (debug builds only) | **Kept**: the focus and resize evidence still holds for the pill's panel; the harness gets a mode for the native bubble in slice 1 |
| The tracking area on the pill's panel for the bead's hover, the bead's press hit-test and window drag from the pill's panel | **Dropped** when PR 405 is cut: the bead is no longer in that panel with the preview on |
| The hover capsule drawn by the pill's page (`Pill.svelte`) | **Moved** to the native bubble's label; dropped from PR 405 when it is cut |

**Recommendation: cut PR 405 to what the sheet still needs, then merge it** (it is on hold at
5b5c697). Keep the decision module, the menu without activation, `show_hint`'s single lock, the
grip's local event monitor and resize loop, the non-resizable pill panel, the spike's numbers and
its debug-only harness. Take out the bead's tracking area, press hit-test and window drag, and the
page's hover capsule, which the native bubble replaces. Not merging it whole avoids landing code that
slice 1b would delete at once. Not closing it keeps the sheet's resize work and the evidence. The
bead-only code stays on PR 405's branch history as a reference if the Rust fallback for the bubble
is ever needed; it is not kept in `master` as a live fallback.

### Carried over from the slice 1 spike (PR 405, 2 December 2026)

These still hold and bind the native bubble and the sheet
([numbers](../../docs/results/2026-12-02-bubble-spike.md), on PR 405's branch until it merges):

- **No activation.** 388 focus checks over hovers, clicks, drags, menus and resizes with another app
  in front: HyperMe never became active and the panel never became key. Slice 1 repeats the same
  checks on the native panel (AC-23).
- **Drag from the kept mouse-down.** 7 of 7 window drags started from the kept mouse-down, 16 to
  50 ms after it; no quick press was missed. The native drag starts from the bubble's own
  mouse-down the same way.
- **Tiling.** macOS tiled the panel once in 7 drags while it was resizable, so every panel that can
  be dragged to an edge is made non-resizable: the native bubble's panel (R-45) and the pill's panel
  with the preview on.
- **Reflow at 30 Hz.** While HyperMe is inactive the page draws at 30 frames a second, so the sheet
  reflows at up to 30 Hz during a resize while its frame follows the pointer (median 3.3 ms). The
  owner chose live redraw (slice 3b).
- **No resize cursor** while another app is in front, so only the visible grip resizes (R-42).
- **No lock held during a menu or any nested loop.** On the main thread `run_on_main_thread` runs
  at once; a menu loop run while the bubble's lock was held could deadlock. Effects run after the
  lock is released and menus are queued from another thread (PR 405's re-entry test). The Swift
  callback follows the same rule (AC-21).

## Architecture

```
 Swift (crates/hyperme-platform/swift/HyperMeBubble, macOS, preview on)
 ─────────────────────────────────────────────────────────────────────
 NSPanel (non-activating, never key, all spaces, not resizable) + Core Animation layers
   events ─► entered | left | click | right_click(x,y) | drag_started | drag_ended(frame,screen)
             | screens_changed            (callback: queue and return, no lock, no effect)
   commands ◄ show | place(x,y,glide) | label(text|none) | ring(on,breathe) | sheet_open
             | activity(idle | listening | working)

 Rust (app/src-tauri)                                       Page (app/web/src/pill)
 ─────────────────────                                      ───────────────────────
 runtime.rs  view: hidden | idle | pill | card | sheet
   Bubble trait: native (macOS, preview on) | web bead (preview off, Linux, Windows)
   bubble decisions (PR 405's module): hover 400 ms → label; click → sheet; right-click → menu
   drag_ended → geometry::drop_at → save per screen arrangement → place(glide 180 ms)
   status Recording (after the recorder started) ─► pill beside the bubble (Growth::Alongside)
     and activity(listening); Transcribing ─► working; Done | Idle | error ─► idle
   open_sheet(tab): the tab's data through Home's existing reads, with a limit ► event "sheet" (R-28)
     pill panel: size once (saved size, fitted, R-41) beside the bubble, show ► CSS spring
     grip press (local event monitor on the pill panel): tracking loop, setFrame per event;
       mouse-up → save size, "press ended" ──────────────►  page clears pointer state
     card-keys tap (extended: ↑ ↓ ⌘1..⌘4 ⌘↑) while the box has no cursor
     ask box clicked → pill panel becomes key (becomesKeyOnlyIfNeeded), app not activated
     ask text → command router (spec 27) → Chat tab or a card
     global mouse-down monitor (only while open) → close (R-26)
   ring state: today_new | waiting_new ─► ring(on, breathe) to the bubble; Home's dot
 core (hyperme-core)
   sheet view: which tab opens, counts, empty lines (pure, tested); rows come from Home's reads
   geometry (PR 397): drop_at, grow_from -> frame + grip corner, resize, limits, fitted   pure, tested
             + Growth::Alongside for the pill and cards beside the native bubble (slice 6b)
```

- **Pure first.** The opening tab, counts, snapping and "grow from the bubble" are pure functions in
  `hyperme-core` (or `geometry.rs`), so AC-4, AC-5 to AC-7 and AC-18 run without a window.
- **Shared pieces (D-7, owner, 2 December 2026).** The sheet is not a second interface. Home's task
  row, next-event line, chat thread and history row move from `app/web/src/home/` into shared
  pieces under `app/web/src/lib/` that both Home and the bubble's page import; the sheet lays them
  out compactly when small and as Home does when large. Its data comes through the reads Home's
  pages already call (Today's blocks, the chat thread, History's page), with a limit, plus one small
  read for waiting items that Home's Home page also uses. Each piece arrives in the bubble's page
  only with the code it needs, so the page's idle cost holds (R-34): the sheet's code loads when it
  first opens, not at rest.
- **The ask box and key status.** Today's pill panel class says `can_become_key_window: false`
  (`main.rs:364`), set once by tauri-nspanel's macro. The ask box needs a panel that may become
  key only when the box is clicked. Two ways, decided by the ask box slice's spike (slice 4): (a) let the pill panel
  become key only if needed, if a WKWebView's text field is the only view that asks for it; (b) a
  second panel class for the sheet, sharing the page through a second web view created on open and
  dropped on close (costs memory while open only). (a) is preferred; (b) is the fallback.
  **Slice 4 took (a)** (#457, 4 December 2026): tauri-nspanel's `panel!` evaluates its
  `can_become_key_window` value on every call, so the pill panel's class reads one flag that is
  true only while the ask box has the cursor (`runtime::panel_may_become_key`). A click in the box
  calls `makeKeyWindow` (the panel is non-activating, so HyperMe is not activated); Esc, a
  command's card or the sheet closing clears the flag, and the panel is ordered out and straight
  back in, unable to become key, so the window server hands key status back to the app in front.
  Not yet measured live (AC-3). *Issue 606:* ordering the panel out flashed the open sheet, so
  while anything shows an invisible non-activating panel takes key status and is ordered out
  instead; the pill's panel is ordered out only when it is empty, and not at all when it is not
  key.
- **Sheet keys.** `CardKey` (`card_keys/mod.rs:54`) gains ↑, ↓, ⌘1 to ⌘4 and ⌘↑; Space and letters
  stay out, so they always count as typing and release the keys (R-25).
- **Ring.** Built in slice 5 as `hyperme_core::waiting_mark::Mark` (pure: what is unseen, the
  most urgent kind, change-only sends) and `waiting_mark.rs` in the app (reads the sheet's own
  sources, sends `set_waiting(kind)` then `ring(on, breathe)` on the main thread). As planned it
  was one small state, `today_new` and `waiting_new`, sent to the native bubble as
  `ring(on, breathe)` and to Home's dot, set by today's Today signal
  (`tasks/mod.rs:329`) and by new emitters for each waiting source (connector state change to
  "Needs your OK", new dictionary suggestions, a task reaching the roll-over limit), and cleared as
  R-13 says. Home's dot is sent from the same change-only sends (`waiting_mark::send` calls
  `home::show_dot` when the ring turns on or off; issue 536), so Home's dot and the ring agree.
- **Home targets.** Chat gains a target with a thread id (`chats.rs:905` opens `chat`, which shows
  the newest thread).
- **Preview off.** The native bubble is never created; the pill's page draws the 0.1 bead;
  `pill_clicked` keeps its 0.1 branch (`runtime.rs:1441`); hover, drag, menu and shortcut handlers
  return at once; the saved place and size are ignored; no ring event is sent.

## Idle cost

With the native bubble, at rest: the bubble's panel is its cell (plus room for the hover label
only while hovered), its layers are still, and the only native work is its tracking area, which the
window server evaluates without waking the app. The pill's panel is ordered out with its web view
loaded, as it is today between dictations. The click-outside monitor and the card-keys tap exist
only while the sheet is open. The halo's three breaths are a finite Core Animation animation, run
by the window server. With the preview off, the 0.1 bead as before.

## Failure modes

| Failure | Behaviour |
| --- | --- |
| A store fails to read | That tab shows "Could not load" with Retry; the other tabs work |
| No calendar connected | No next event on Today |
| Keys cannot be held (no Accessibility) | The sheet answers clicks; footer says "Keys need Accessibility · click", as cards do |
| A screen is unplugged while the bubble is on it | The bubble goes to the main screen's bottom centre (R-9) |
| The saved size does not fit the room on the bubble's side | The sheet opens at the largest size that fits; the saved size is kept (R-41) |
| The page reflows slower than the frame (slice 1: up to 30 Hz while inactive) | Live reflow as measured; the owner chose it over a stretch fallback (2 December 2026) |
| The hotkey goes down while the sheet is open and the box has no cursor | The sheet stays, its keys let go, Hyper records (without Hyper, the sheet says "Listening…"), and the words are pasted into the app in front (R-26 as amended, issue 561) |
| The native bubble's panel activates the app or becomes key | A slice 1 blocker: its flags are wrong; AC-2 and AC-23 catch it before merge |
| The Swift package fails to build on a contributor's Mac (no Swift toolchain) | `build.rs` fails with a message naming Xcode or the Command Line Tools; Linux builds never need Swift |
| Xcode 27 keeps the `@_cdecl` symbols internal and `llvm-tools` is missing | `build.rs` fails with a message naming `rustup component add llvm-tools`, instead of `swift-rs`'s warning and a link error later |
| The Swift build path proves unworkable in slice 1 | The same bubble and interface in Rust with `objc2-app-kit`; the question goes back to the owner |
| The native bubble misses R-34 or R-35 | It does not merge; the numbers go to the owner (R-50) |
| There is not enough room beside the bubble for a card (a small screen, the bubble near a side) | The card shrinks to the room on that side, as the sheet does; it never covers the bubble |

## Test plan

- `hyperme-core` or `geometry.rs`: placement (`drop_at`, #590) and growth sides (AC-4), the grip corner, anchored
  edges, limits and fitted size (AC-18), the sheet model and its timing (AC-5 to AC-7).
- `app/src-tauri`: view transitions with the preview on and off (AC-1, AC-11), panel flags (AC-2),
  mark done (AC-8), the ask box through the router (AC-9), sheet keys (AC-10), ring (AC-12), answer
  card (AC-13), pop-ups (AC-14), shortcut (AC-17).
- `crates/hyperme-platform`: the extended card-keys tap (AC-10); the Swift package's own tests,
  run by `swift test` in the macOS job (AC-20); the `Bubble` trait's web bead (AC-22).
- `app/ui-tests`: the sheet's tabs, bubble states and the answer card (AC-15).
- `app/src-tauri`, with a fake bubble: events to actions and commands, the callback's no-lock rule
  (AC-21), the pill beside the bubble, the activity states and the key-down order (AC-22).
- Live on the owner's Mac (AC-3, AC-16, AC-23), test copies stopped by pid; AC-23 before the native
  bubble merges.
