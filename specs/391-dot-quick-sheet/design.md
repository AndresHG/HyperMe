# The bubble and the quick sheet: design

Companion to [spec.md](spec.md). Draft, 2 December 2026.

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
  hit-tests the mouse-down against the bubble's cell and the grip and its two edges, which Rust
  knows from the pure `grow_from` geometry. Everything else goes to the web view as today.
- **Resize.** On a grip mouse-down, Rust checks `NSEvent.pressedMouseButtons` and runs a short
  tracking loop (`nextEventMatchingMask` until mouse-up) that sets the panel's frame on each event
  from `resize(frame, grip, pointer, limits)`. The web view only reflows with CSS; no message goes
  to the page per frame. On mouse-up Rust saves the size and tells the page the press ended, since
  the loop consumed the mouse-up the page would otherwise get.
- **Bubble drag.** On a bubble mouse-down Rust keeps the event; a mouse-up within 4 pt is a click
  (sent to the page), and the first mouse-dragged past 4 pt calls `performWindowDragWithEvent`
  with the kept mouse-down, as AppKit documents, so the window server moves the panel (the spike
  checks that a late call with that event still drags).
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

The pill and cards take the bubble's place, as today. The sheet is different: the bubble stays
visible so a click on it can close the sheet (R-4). With one panel and one page, the panel's frame
while the sheet is open is the sheet, the 8 pt gap and the bubble's 22 pt cell on the bubble's
side. The part of that strip beside the bubble is transparent but still the panel's, and Tauri has
no click-through for transparent areas (tauri#6164). So a click there counts as a click outside and
closes the sheet (R-43); it does not reach the app below. The strip is 30 pt deep next to a sheet
that is already open, so this is a small, predictable cost. Making that strip pass clicks through
would need a second panel for the bubble (option B), which is not worth it for 0.2.

### Where the bubble lives (QS-3)

U-8 put one shape at the bottom centre so there is "only one place to look". The owner
chose on 2 December 2026 a bubble he can drag anywhere, as in his reference (QS-3). The two fit if
everything keeps
growing from the bubble wherever it is: the place is the user's, the "one place" rule holds.

| Option | For | Against |
| --- | --- | --- |
| **A. Drag anywhere, snap to the nearest edge, remembered** (chosen by the owner, 2 December 2026) | What the owner wants to feel; snapping keeps it tidy and off content; cards follow it, so there is still one place to look | Placement rules for every card (R-10); per-screen memory |
| B. Fixed bottom centre (U-8 as written) | Built; nothing to learn | Covers what sits there in some apps; not what the owner asked for |
| C. Along the bottom edge only | Simple | Half of what he asked for |

Smoothness is not a reason to go native here: the drag is done by the window server through
AppKit's `performWindowDragWithEvent`, which tao already calls for Tauri windows (tao 0.37.3,
`window.rs:88`), the same call a native app would make. Rust starts it from the real mouse-down
once the press moves more than 4 pt (R-8; "Resizing the sheet" below says how); a shorter press is
a click.

### The alert mark (QS-6)

A number on a 14 pt bubble is hard to read and turns into a counter that nags. U-13's halo says
"something new waits"; the count lives on the Waiting tab and in the hover label (R-3).

### Pop-ups (QS-5)

Spec 92 R-22 already says items arriving during the day make no card or sound; the existing
alerts (job failed, "Needs your OK", at most once a day) and the two nudges stay. Everything else
rings (R-30).

## Native Swift or the current panel and page (QS-8)

The owner's reference bubble is native Swift, draggable and always in front, and he likes how it
feels. The question is whether HyperMe's bubble should be a small native component that opens the
web UI, or stay drawn by the pill's existing page.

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

| | **A. Current panel and page** (chosen by the owner, 2 December 2026) | B. Native bubble, web sheet | C. All native |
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

### Recommendation (built first; Swift left open by the owner, 2 December 2026, QS-8)

**A: keep the bubble in the current panel and page**, with the native pieces done from Rust: the
window-server drag, snapping, pointer tracking, the click-outside monitor, the context menu.
That gives the feel the owner liked in the reference (drag anywhere, always in front, click to
open) without a second UI stack, and keeps the bubble and the pill one shape. Swift adds nothing
that `objc2` from Rust cannot do here. If slice 1's spike finds that a drag or menu from the page
activates the app, or AC-16 shows lag or memory over budget, fall back to **B**, a native bubble,
and keep the sheet in the page.

The owner likes native Swift bubbles he has used and leaves Swift open: once he has used the Rust
bubble, he decides whether B is written in Swift (best AppKit integration, but macOS only, so
Linux and Windows need their own bubble) or in Rust with `objc2-app-kit`. Slice 9's live check
gives him the numbers for that choice.

## Architecture

```
 Rust (app/src-tauri)                                       Page (app/web/src/pill)
 ─────────────────────                                      ───────────────────────
 runtime.rs  view: hidden | idle | pill | card | sheet
   bubble place: saved per screen arrangement; origin for pill, cards, sheet (geometry.rs)
   tracking enter/leave (tauri-nspanel) ─────────────────►  hover label (R-3)
   sendEvent: hit-test mouse-down (bubble cell | grip and its edges | rest → web view)
   bubble press: <4 pt → click; ≥4 pt → performWindowDragWithEvent (real event)
   drag end → snap to nearest edge, save, place
   right-click → popup the tray menu
   open_sheet(tab): the tab's data through Home's existing reads, with a limit ► event "sheet" (R-28)
     panel: size once (saved size, fitted, R-41) on the bubble's side, show ► CSS spring
     grip press (caught natively): tracking loop, setFrame per event; mouse-up → save size,
       "press ended" ────────────────────────────────────►  page clears pointer state
     card-keys tap (extended: ↑ ↓ ⌘1..⌘4 ⌘↑) while the box has no cursor
     ask box clicked → panel becomes key (becomesKeyOnlyIfNeeded), app not activated
     ask text → command router (spec 27) → Chat tab or a card
     global mouse-down monitor (only while open) → close (R-26)
   ring state: today_new | waiting_new  ─────────────────►  "ring" { breathe: bool }
 core (hyperme-core)
   sheet view: which tab opens, counts, empty lines (pure, tested); rows come from Home's reads
   geometry: snap(place, screen), grow_from(bubble, size, screen) -> frame + grip corner,
             resize(frame, grip, pointer, limits)                              pure, tested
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
- **Sheet keys.** `CardKey` (`card_keys/mod.rs:54`) gains ↑, ↓, ⌘1 to ⌘4 and ⌘↑; Space and letters
  stay out, so they always count as typing and release the keys (R-25).
- **Ring.** One small state, `today_new` and `waiting_new`, set by today's Today signal
  (`tasks/mod.rs:329`) and by new emitters for each waiting source (connector state change to
  "Needs your OK", new dictionary suggestions, a task reaching the roll-over limit), and cleared as
  R-13 says. `home::set_attention` (`home.rs:580`) reads from it, so Home's dot and the ring agree.
- **Home targets.** Chat gains a target with a thread id (`chats.rs:905` opens `chat`, which shows
  the newest thread).
- **Preview off.** `pill_clicked` keeps its 0.1 branch (`runtime.rs:1441`); hover, drag, menu and
  shortcut handlers return at once; the saved place and size are ignored; no ring event is sent.

## Idle cost

At rest the panel is 22 by 22 pt (plus room for the hover label only while hovered), the page
shows a still bubble, and the only native work is the panel's tracking rectangle, which the window
server evaluates without waking the app. The click-outside monitor and the card-keys tap exist
only while the sheet is open. The halo's three breaths are a finite CSS animation.

## Failure modes

| Failure | Behaviour |
| --- | --- |
| A store fails to read | That tab shows "Could not load" with Retry; the other tabs work |
| No calendar connected | No next event on Today |
| Keys cannot be held (no Accessibility) | The sheet answers clicks; footer says "Keys need Accessibility · click", as cards do |
| A screen is unplugged while the bubble is on it | The bubble goes to the main screen's bottom centre (R-9) |
| The saved size does not fit the room on the bubble's side | The sheet opens at the largest size that fits; the saved size is kept (R-41) |
| The page reflows slower than the frame (slice 1: up to 30 Hz while inactive) | Live reflow as measured; the owner chose it over a stretch fallback (2 December 2026) |
| The hotkey goes down while the sheet is open and the box has no cursor | The sheet closes and the pill records (R-26) |
| A drag or the menu activates the app (slice 1 finds this) | Fall back to option B in Rust for the bubble; the question goes back to the owner |

## Test plan

- `hyperme-core` or `geometry.rs`: snapping and growth sides (AC-4), the grip corner, anchored
  edges, limits and fitted size (AC-18), the sheet model and its timing (AC-5 to AC-7).
- `app/src-tauri`: view transitions with the preview on and off (AC-1, AC-11), panel flags (AC-2),
  mark done (AC-8), the ask box through the router (AC-9), sheet keys (AC-10), ring (AC-12), answer
  card (AC-13), pop-ups (AC-14), shortcut (AC-17).
- `crates/hyperme-platform`: the extended card-keys tap (AC-10).
- `app/ui-tests`: the sheet's tabs, bubble states and the answer card (AC-15).
- Live on the owner's Mac (AC-3, AC-16), one session, test copies stopped by pid.
