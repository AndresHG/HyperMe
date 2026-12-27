# Spec 1049: the panel's interface, as slice 2 builds it

The contract between Rust and Swift for the native quick panel (section 7.2 of `spec.md`, made
exact). Slices 3 to 6 extend it; a change here changes both sides and the golden files in the same
pull request.

## The switch

The native panel is the quick panel on macOS whenever the native bubble is active, unless the app
starts with `HYPERME_NATIVE_PANEL=0` (`quick_panel::enabled()`, read once). Then, or with no native
bubble, everything is as before slice 2: a click on Hyper and ⌥Space open the web sheet, and a drag
closes it. The end to end and live jobs set nothing, but where they check the web sheet. 0.4
removes the web sheet and the variable (R-17).

## Coordinates and sides

- Every frame that crosses is AppKit's: screen points, origin bottom-left of the primary screen.
  Rust converts at the boundary: `y_top_left = flip − (y + height)`, where `flip` is the primary
  screen's height (`NSScreen.screens[0].frame.maxY`), sent in the geometry context.
- Rust stores the panel's frame and Hyper's cell top-left, so a change of the primary screen's
  height makes them stale. On a screen change (`ScreensChanged`, which places or reaffirms Hyper),
  Rust reads the height again, moves its stored frames by the change (`Panel::rebase`), sends the
  new context and places the panel again (`mac::bubble_moved`).
- A side is one byte, the same as `hm_bubble_set_sheet_open`'s: 0 none, 1 UpLeft, 2 Above,
  3 UpRight, 4 DownLeft, 5 Below, 6 DownRight (`geometry::PanelSide`).

## Commands, Rust to Swift

All on the main thread (`MainActor.assumeIsolated`), like `hm_bubble_*`. Every name is in
`hyperme-platform/build.rs`'s symbol check.

| C function | Arguments | Does |
| --- | --- | --- |
| `hm_panel_create` | `event: HmPanelEvent`, `geometry: HmPanelGeometry` | Registers both callbacks. Builds nothing (R-5). Once: a second call or a null pointer returns false. |
| `hm_panel_geometry_context` | `values: *const f64`, `count: usize` | Swift copies the numbers and passes them back on every geometry call. Layout below. |
| `hm_panel_open` | `model: *const u8`, `len: usize`, `x, y, w, h: f64`, `side: u8`, `parented: bool` | Builds the panel on the first open, shows it at the frame with the model drawn in its first frame, as a child of Hyper's panel when `parented` (R-14c: not when Hyper is hidden). Emits `placed`. |
| `hm_panel_update` | `model: *const u8`, `len: usize` | Draws a new model in the next frame. |
| `hm_panel_place` | `x, y, w, h: f64`, `side: u8`, `hop: bool` | Moves it. Dropped when it arrives during a drag (AC-6a). Emits `placed`. |
| `hm_panel_close` | `cause: u8` | Closes it: removed as a child, its screen observer, key and pointer gone at once, then hidden (ordered out, kept built). `cause` 0: nothing takes its place, so it fades out over 140 ms first (spec 5.1), taking no press meanwhile (one on it is lost), and an open in that time takes over from the fade. `cause` 1: something shows in its place (R-14b, a Draft, R-11), so it is hidden at once; sent again during a fade, it ends it. Nothing runs while hidden (R-5). |
| `hm_panel_focus_box` | `on: bool` | `canBecomeKey` follows it; on: the panel becomes key and the ask field takes the cursor; off: the field lets go and the panel resigns key. |
| `hm_panel_is_key` | none; returns `bool` | Whether the panel is the key window now, or becomes it at the drop because a `hm_panel_focus_box(true)` waits for a drag to end (#1266); false while closed, but not while it fades out still key, when a paste would go to it. A query, answered at once, never queued behind a drag. A dictation's start asks it: the box holds the keyboard only while its panel is key (`sheet_panel::field_stale`, #1107; E2E run 50668125428). |

While Hyper is dragged (`BubbleController.dragging`), every command except `hm_panel_place`
(and the query `hm_panel_is_key`) waits and runs, in order, after the drop; a place that came during the drag is dropped, and
`hm_panel_focus_box(false)` cancels a `hm_panel_focus_box(true)` that still waits (#1266).

## Events, Swift to Rust

`HmPanelEvent = @convention(c) (UInt8, UnsafePointer<UInt8>?, Int) -> Void`: a kind byte and UTF-8
JSON with its length (no bytes for an event with nothing to say), decoded by `quick_panel::decode` (slice 1), which refuses unknown fields. The callback copies the bytes and returns.

| Kind | Name | JSON | Slice 2 sends it |
| --- | --- | --- | --- |
| 1 | `intent` | `{"row_id":"<row id>","action":"<action>"}` | no (slice 3: see "Intents") |
| 2 | `tab` | `{"n":0}` 0 To do, 1 Chat, 2 Dictations | yes, on a tab click |
| 3 | `ask_edited` | `{"caret":0,"n":1,"rev":0,"text":"…"}` (caret: a UTF-16 offset, at most the text's length; `n` counts Swift's edits; `rev`: the `ask.rev` it was typed on) | slice 5: on every edit and caret move, never for text Rust put in the box |
| 4 | `ask_submit` | `{"repeat":false,"rev":0,"text":"…"}` (`repeat`: NSEvent `isARepeat`; `rev`: the `ask.rev` it was pressed on) | slice 5: on every ↵ in the box; ⇧↵ is a new line in Swift and never sent. Rust owns the ↵ phases (`quick_panel::ask_enter`) and empties the box itself after a send. Only a send takes `text`: a ↵ that waits or ends a dictation changes neither Rust's text nor its caret |
| 5 | `ask_focus` | no bytes (length 0) | yes, a click in the ask field (a request: Rust answers with `hm_panel_focus_box`) |
| 6 | `ask_release` | no bytes (length 0) | yes, when the field loses the cursor any other way than Esc (⌘Tab): a release that is not Esc, so the typing guard stays |
| 7 | `pointer_over` | `{"over":true}` | yes, on entering and leaving the panel |
| 8 | `resized` | `{"w":W,"h":H,"done":BOOL}` | slice 6: see "Resize, hop and drop" |
| 9 | `grip_reset` | no bytes (length 0) | slice 6: a double-click on the grip |
| 10 | `placed` | `{"frame":{"x":0,"y":0,"w":0,"h":0},"side":"up_left"}` (side by name: `up_left`, `above`, `up_right`, `down_left`, `below`, `down_right`), and `"hyper":{"x":0,"y":0,"w":0,"h":0}`, Hyper's frame then, when the panel is its child | yes, after every placement Swift applied, and at the drop of a drag of Hyper |
| 11 | unused | was `dismissed` | no longer sent (issue 1213): a click in another app is Hyper's own event, `hm_bubble`'s kind 8 |
| 12 | `ask_escape` | no bytes (length 0) | slice 5: Esc in the field (never also `ask_release`). While the box's dictation listens Rust cancels it first, as the web sheet's Esc does (`QuickSheet.svelte`'s `askKeys`); either way the keyboard then goes back with the text kept and the panel keys are held again, so a second Esc (through the key holder) closes the panel (5.4) |

## The geometry function

Rust exports it and passes its address to `hm_panel_create`; Swift never links it by name.

```
HmPanelGeometry = @convention(c) (
    UnsafePointer<Double>?, Int,            // the context, as last sent
    Double, Double, Double, Double,         // Hyper's frame
    Double, Double, Double, Double,         // the panel's frame now
    UInt8, Double, Double,                  // side, now (ms), last hop (ms; −1 when none)
    UnsafeMutablePointer<Double>?,          // out: x, y, w, h
    UnsafeMutablePointer<UInt8>?            // out: side
) -> UInt8                                  // 0 no change, 1 moved, 2 hopped
```

Pure: no lock, no allocation per call, wrapped in `catch_unwind`; a panic, a short context or a
number that is not finite returns 0 and writes nothing. Slice 2 builds and tests it (AC-5); slice 6
calls it from the drag loop.

The context, all `f64`: `[1 (version), flip, saved_w, saved_h, n, then n × (x, y, w, h)]`, each
screen's usable area as Rust computes it (Dock and menu-bar rules), in AppKit points. `saved_w` and
`saved_h` are the remembered size (slice 6), read on every open; Rust sends the context again when
the grip is let go or reset.

## Resize, hop and drop (slice 6)

Still `"v": 1`; nothing of this has shipped.

- `resized` (kind 8) payload is `{"w":W,"h":H,"done":BOOL}`. Swift sends the pointer's live size
  per frame while the grip is dragged, `done: false`, and once with `done: true` on the mouse-up.
  `done` is always sent. The size is the one that keeps the grip under the pointer with the
  corner beside Hyper fixed; on a panel centred over Hyper (the bottom centre), which grows
  evenly both ways, that is twice the pointer's move across. The grip's corner and that count
  hold from the press to the release. The size may be zero or less (the pointer past the panel's
  other edge): Rust takes the minimum.
- Rust answers each `resized` with `hm_panel_place` (hop false): the frame clamped to the
  minimum (`geometry::SHEET_MIN`, 360 by 400) and the room on the panel's side, 12 pt inside the
  usable area of the screen under Hyper's middle (R-39; the minimum gives way to a smaller
  room), keeping the corner beside Hyper fixed (R-38): beside Hyper the corner next to it;
  straight above or below, the edge on the side the panel leans to, or its middle when it is
  centred over Hyper, sliding the other way at the margin (`geometry::panel_resize`). The side
  never changes. Every size of one drag is laid from the frame the panel had when the grip was
  taken (`Panel.grip`), so wider and back gives the same frame. Rust saves the size the panel
  shows only on `done: true` (setting `quick_panel_size {w,h}`, default
  `geometry::SHEET_DEFAULT`, 420 by 520; a value that is not finite counts as the default), one
  write per resize.
- `grip_reset` (kind 9): Rust saves 420 by 520 and sends `hm_panel_place` at that size, hop
  false (clamped to the room the same way; the remembered size is 420 by 520 even where the
  room shows it smaller). Swift springs to that place over 180 ms; no other place springs.
- A resize counts as a touch: the two quiet minutes start again.
- `placed` (kind 10) during a drag of Hyper with a side other than Rust's (`Panel.side`): a hop.
  Rust takes the side and Hyper's sheet side follows it (`native_bubble::mac::sync_sheet`, the
  #1107 row).
- At the drop Swift makes one last sample at Hyper's real frame and sends `placed`, just before
  Hyper's own `dragEnded`. A slide along the edge depends on the whole way, so Rust never works
  the frame out from the drop. The two events come through two callbacks, in any order: Rust keeps
  `frame` and `hyper` together, and Hyper's events move the panel's frame by Hyper's move from
  that `hyper`, so either order gives the same frame.
- `drag_ended` keeps the side, through the glide after the drop too (Q-3: nothing is chosen again
  until the panel closes), and restarts the idle clock from the drop. One exception: let go inside
  the 400 ms hold (a flick) with less than `SHEET_MIN` on its side, the panel makes the hop the
  drag had already forced once the glide is over, when the other side has room for the remembered
  size or at least `SHEET_MIN`, and is 24 pt better (spec 5.2).
- The remembered size lives in the data folder's `quick-panel.json`,
  `{"quick_panel_size":{"w":W,"h":H}}` (window state, like Hyper's `bubble-place.json`, not in
  `config.toml`). A rig run seeds it there before the app starts.
- The rig's shortened idle close is `HYPERME_RIG_SHEET_IDLE_MS` (`rig::sheet_idle`, read once in a
  rig build under an accepted scenario; `sheet_panel::idle_time`). It covers the native panel too
  (`runtime::watch_sheet_idle`); a build without the rig never reads it.

## The model, version 1

Serde JSON; Swift decodes it with `Codable`, every field read. Golden files:
`crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperMeBubbleTests/panel-model/*.json`, inside
the Swift package: `v1-empty.json` (To do with nothing) and `v1-todo.json` (each kind of row,
the lines, a selection and the offer). `quick_panel::tests::golden_model` and `golden_model_todo`
compare Rust's model with them key by key (with `HYPERME_UPDATE_GOLDEN=1` they rewrite them), and
`QuickPanelTests::testDecodesGoldenModel` decodes them. They live in the package
because the Swift job copies only the package out of the checkout (#708) and runs only when a file
under `crates/hyperme-platform/swift/` changes (`scripts/ci-swift.sh`): a renamed field that changes
a golden file then always runs the Swift test.

Decoding is strict on both sides (unknown fields refused, in the model and in a row). Rust writes
every key, `null` when it has nothing; serde would also accept a missing `Option` key, but no
model without one ever crosses, and Swift requires every key. Slice 3 (To do) added `more`,
`done_line`, `selected`, `offer`, `menu`, `remind`, `pick`, `held`, `retry`, `info` and `date` and defined a row
(with `soon` for the event card and `warn` for its note), still as version 1 (not shipped yet).

```json
{
  "v": 1,
  "tab": 0,
  "date": "Thursday 17 December",
  "tabs": [
    {"id": "tab:todo", "title": "To do", "count": 4},
    {"id": "tab:chat", "title": "Chat", "count": null},
    {"id": "tab:dictations", "title": "Dictations", "count": null}
  ],
  "rows": [
    {"id": "event:next", "kind": "event", "icon": "calendar", "title": "Standup", "sender": null, "note": "09:30", "soon": "in 1 h 30 min", "warn": false, "actions": ["join"], "done": false, "back": null},
    {"id": "waiting:connector:google:personal", "kind": "waiting", "icon": "approval", "title": "Allow HyperMe to create a draft?", "sender": null, "note": null, "soon": null, "warn": false, "actions": ["review"], "done": false, "back": null},
    {"id": "task:12", "kind": "task", "icon": "you", "title": "Call the bank", "sender": null, "note": "overdue", "soon": null, "warn": true, "actions": ["done"], "done": false, "back": null},
    {"id": "task:13", "kind": "task", "icon": "github", "title": "Fix the login page", "sender": null, "note": "due 16:00", "soon": null, "warn": true, "actions": ["done"], "done": true, "back": null},
    {"id": "mail:14", "kind": "mail", "icon": "mail", "title": "Lunch on Thursday?", "sender": "Sam Rivera", "note": "2 h", "soon": null, "warn": false, "actions": ["reply", "draft", "more"], "done": false, "back": null}
  ],
  "more": "2 more in HyperMe",
  "done_line": "3 done",
  "selected": "task:12",
  "offer": {"row_id": "task:13", "question": "Close #350 in GitHub?", "full": "Close AndresHG/HyperMe#350 in GitHub too?", "keys": true},
  "menu": null,
  "held": true,
  "empty": "Nothing to do yet. Ask \"Hyper, add a task …\"",
  "note": null,
  "retry": false,
  "info": null,
  "chat": null,
  "ask": {"placeholder": "Ask Hyper", "text": "", "caret": 0, "phase": "idle", "line": "", "rev": 0, "seen": 0}
}
```

- `date`: today as the header says it, "Thursday 17 December" (frames A and C), from the read's
  day; `""` when the read had none. Swift never formats a date.
- `tabs[0].count`: To do's rows that need doing, the event left out, before the ten-row limit
  (5.7); `null` when there are none ("counts show only when there is a number"). Swift draws it
  inside its tab's segment (#1127); every segment is as wide as its name and a two-digit count,
  so no tab moves when a count comes or goes (5.8).
- A row's `id` carries its kind: `event:next` (the one event line), `waiting:connector:<account>`,
  `waiting:stale_task:<task>`, `waiting:dictionary`, `waiting:proposals` (a repeat gets `#2`, `#3`),
  `task:<task id>`, `mail:<task id>` (the Reply task of the thread). Its accessibility id is
  `row:` + `id`.
- `kind`: `event`, `waiting`, `task`, `mail`. `icon`: `calendar`, `approval`, `draft`, `rolled`,
  `dictionary`, `proposals`, `you`, `github`, `linear`, `mail`, `other`.
- `note`: the row's short text on the right: the event's start (drawn large on the left of the
  event card); on a task `overdue`, else `due HH:MM`, else `new`; on a mail row its thread's age
  (`now`, `12 min`, `2 h` the same day, `yesterday`, else `15 Dec`, with To do's day start as the
  day's boundary; `panel_todo::mail_age`); or `null`. A waiting row has none: Review alone sits on
  its right (frames A and C). A mail age in minutes reads To do again at the next minute.
- `warn`: the note is a warning: true on a task that is overdue or due today (`overdue`,
  `due 16:00`), false on every other row. Swift draws the note in the warning orange when it is
  true and grey otherwise; it never reads the note's words to decide.
- `soon`: the event card's line under its title, as Home's Schedule says it: `in 1 h 30 min`, or
  `now · until 10:00`; `null` on every other row. It is as of the last read; while the panel shows, Rust reads To do
  again at the next minute when a row has `soon`, and at the day's end (local midnight with the
  default day start) for `date`.
- `actions`: the row's buttons in order. Event: `join` (only with a meeting address). Waiting:
  `review`. Task: `done`, `remind` (a put-off one, only `done`). Mail: `reply`, `draft`, `more` (5.6's order; ↵ is Draft).
- `done`: the circle drawn filled; a ticked row stays 600 ms at its place (longer while its offer
  shows), then folds into `done_line`.
- `more`: "n more in HyperMe" past ten rows (waiting, task and mail rows count; the event does
  not); a click sends `{"row_id":"more","action":"open"}`. `done_line`: "n done" or `null`. Both
  show on one quiet line under the rows, "+ n more in HyperMe · n done" (frame C).
- `selected`: the selected row's id; Rust owns it (5.4), hover is Swift's. A selected mail row
  is drawn grown at once.
- `offer`: the GitHub or Linear offer, drawn in the note's place on `row_id`'s own line (no line
  under it): `question`, Rust's short form that fits at 360 pt and still names the issue ("Close
  #350 in GitHub?", "Close ENG-42 in Linear?"; "Close in Linear?" only when the question has no
  number), then Yes and Not now; `full` is the whole question ("Close AndresHG/HyperMe#350 in
  GitHub too?"), the offer's accessibility label and tooltip; `keys` is true only once it has
  shown 400 ms and no key was pressed while the tick ran, so Swift shows ⏎ on Yes only then.
- `menu`: the mail row whose ⋯ Swift shows now (⇧↵), or `null`.
- `back` (a row's, specs/1291-alerts R-31): when a put-off to-do comes back, drawn at the row's end, or
  `null`. Swift draws the thin line above the first such row, and a click on one sends `remind`.
- `remind`: the choices of "Remind me later" Swift shows now, or `null`: `{"row_id": "…", "bring_back": BOOL,
  "choices": [{"key": 1, "label": "In 30 minutes", "at": "11:00"}]}`. Swift adds "Pick a day and time" (6).
- `pick`: the row that "Pick a day and time" asks about, or `null`: the ask box is its field, with a calendar
  button before the microphone. The golden file of the three is `v1-todo-put-off.json`.
- `held`: the panel keys are held (5.4); false once a key typed into the app in front let them
  go (Swift fades the selection and shows "Click to choose"). Rust sends an update when it
  changes.
- `empty`: To do's line is "Nothing to do yet. Ask "Hyper, add a task …"" (5.7); Chat's is "No
  chats yet" and Dictations' "No dictations yet" (spec 391 R-22). On Chat it shows when `chat.turns`
  is `[]` and `chat.thread` is false.
- `note`: the red line, one line cut with "…" and its whole text in the tooltip, or `null`: why the last action failed (a tick, Not
  now, ⌘Z, the offer's close, Join, Draft), or "Couldn't read your to-do list." when the read of
  To do failed.
- `retry`: true only while `note` says To do could not be read; Swift then shows Retry at the
  note's end (`QuickSheet.svelte:504`) and no empty line's words. With no rows the red line and
  Retry sit where the empty line's words go, at the top of the list's place; with rows, under
  them. The list's place keeps its
  height, so the panel's frame, header and bottom bar stay as they are with rows. A failed
  action's note has no Retry. The next read that works takes that note away.
- `info`: a quiet line under the rows, in the secondary label colour (up to two lines), or `null`:
  "The GitHub issue is still closed." after ⌘Z took back a tick whose issue the offer's Yes closed
  (owner, 19 December 2026: the task comes back, nothing is written outside).
- `selected` changing (↑ ↓) scrolls that row into view at once, with no animation (5.8).
  With no row drawn selected (`null`, or the panel keys let go) and on each opening, the list sits
  at its top.
- To do's rows, `more`, `done_line`, `selected`, `offer` and `menu` are only sent while To do is
  the tab shown; its count always is.

## Chat and the ask box (slice 5)

Two keys added in slice 5, still `"v": 1` (nothing shipped). Golden files: `v1-chat.json` (a done
answer with a link range, a failed turn, "Copied", words in the box with their caret),
`v1-chat-empty.json` and `v1-chat-streaming.json` (a question streaming as the last turn while a
dictation into the box is written); `quick_panel::tests::golden_model_chat*`.

- `chat`: `null` on To do and Dictations. On Chat:
  `{"turns": [Turn…], "fresh": false, "thread": true}`.
  - `fresh`: New was pressed; the tab shows no turn until the next question or the close.
  - `thread`: a thread exists. "Older chats in HyperMe" shows when it does; New with it when
    `fresh` is false and no turn is `thinking` or `streaming`.
  - Turn: `{"id": "turn:<id>" | "turn:pending", "question": "…", "answer": "…" | null, "state":
    "thinking" | "streaming" | "done" | "failed", "links": [{"start": 0, "len": 0}], "plain":
    false}`, oldest first. A failed turn's `answer` is its message ("The answer failed" when it
    has none). `links` are the UTF-16 ranges in `answer` of `ChatTurn.svelte`'s rule
    (`/https?:\/\/[^\s<>"')\]]+/g` with no `.`, `,`, `:`, `;`, `?` or `!` at its end, #1161;
    `panel_chat::links`; both tests read `chat-links.json`), only on a `done` turn that is not
    `plain`; `plain` is a mail thread's turn (spec 381 R-27). The hrefs stay in Rust.
  - The turns are the newest thread's (`chat_threads(None, 1)`, `chat_turns`), read before a
    switch to Chat draws. A question asked from the box shows at once as `turn:pending`,
    `thinking`, then `streaming` from `chat://progress` (its own thread only), coalesced to at most
    one model update every 16 ms (AC-10); once answered, the thread read after it replaces it in
    one update. An answer still coming when the panel closes keeps going, and the next opening shows
    it.
  - `note` and `retry` on Chat: "Couldn't read your chats." with Retry, or a failed question's
    reason with Retry (the box gets its words back when it is empty); a failed copy or link has no
    Retry. `info`: "Copied".
- `ask`: `{"placeholder", "text", "caret", "phase", "line", "rev", "seen"}`. `caret` is a UTF-16 offset.
  `rev` counts the changes Rust makes to `text` on its own (dictated words, the box emptied, a
  failed question's words back), never Swift's edits (#1163). `seen` is the `n` of Swift's last
  edit in `text` (#1176).
  `phase` is `idle`, `listening`, `writing` or `working` (`sheet_panel::BoxPhase` of a dictation
  into the box); `line` is the web sheet's line under the box (`sheet_panel::sheet_line`, spec 391
  R-26, Q-1 "Keep it open"), in the secondary label colour as the web sheet draws it: "",
  "Listening…", "Writing…", or a dictation's state with words ("Nothing heard", "Copied …", an
  edit's message). A dictation's failure is not in `line`: it is the red `note` (no Retry) on every
  tab, under a tab's own note, until the next dictation's status, a
  question sent or the next opening.
  Rust puts dictated words at `caret` (a space on each side where needed) and sends the new text
  and caret; it empties the box after a send and when the panel closes. Swift gets
  the models in the order Rust made them, and leaves out one with an older `rev`. Once an edit was
  sent, a model with the `rev` Swift already has changes nothing in the box: its `text` is what Swift sent, or was before
  Rust read what was typed since. A new `rev` is a change of Rust's own and is drawn, with each edit
  after `seen` put on it where it was typed and the whole sent back as an edit on the new `rev`. Rust
  leaves out an edit made on an older `rev`, and a ↵ on one sends nothing (its words were not on
  screen). So a letter typed just after ↵ stays alone in the box, and dictated words and a letter on
  its way both stay (#1176). A change
  waits while an accent or an input method's text is unfinished in the box. An opening's first
  model is drawn as it is. On `focus_box(true)` the
  box takes the cursor at `caret` and reports nothing for that change.

The box's microphone, on every tab (kind 1): `{"row_id": "ask", "action": "dictate"}`. Rust runs
`ask_mic`, the web box's command (spec 391 R-16): the box takes the cursor and a dictation starts
into it, or the one it listens to ends; refused while another runs, with the reason on the red
line. The microphone is in the recording colour while `phase` is `listening`.

Intents on Chat (kind 1):

| Intent | Does |
| --- | --- |
| `{"row_id": "turn:<id>", "action": "copy"}` | Copies the answer of a `done` turn (`home::copy_text`, `home_copy`'s clipboard path) and sets `info` "Copied". Anything else does nothing. |
| `{"row_id": "turn:<id>/link:<n>", "action": "open"}` | `chat_open_link(href, thread)` for the `n`th of `links`; the panel stays open. Nothing on a `plain` turn. |
| `{"row_id": "chat", "action": "new"}` | `fresh`; the next question starts a thread. Nothing without a thread or while a question is on its way. |
| `{"row_id": "chat", "action": "older"}` | `sheet_pop_out(Chat, None)`, then the panel closes. |
| `{"row_id": "ask", "action": "retry"}` | Only while `retry`: asks the failed question again, or reads Chat again after a failed read; Rust decides from its own state. `{"row_id": "note", …}` does the same. |

↵ in the box (`ask_submit`, `quick_panel::ask_enter`): a held ↵ (`repeat`) does nothing; while
the box's dictation listens it ends it and sends nothing; while its words are written, a question
spoken into it runs, a dictation has had no phase yet, a question is on its way, or the box is
empty, nothing; otherwise the text goes through `sheet_ask` (the web box's command), continuing
the thread shown only when asked from Chat, and the panel shows Chat. A command's card takes the
panel's place (spec 391 R-53).

Keys on Chat: ↑ ↓ ↵ ⌘↵ do nothing and are still taken from the app in front; ⌘↑ opens Home's Chat
on the thread shown (none after New).

## Intents (slice 3)

Kind 1, `{"row_id": "…", "action": "…"}`. Each maps to the command Home uses (R-13):

| Action | On | Does |
| --- | --- | --- |
| `done` | task | `tasks_act done`; a mirrored issue's answer becomes `offer`; the row stays at its place even if a read removed it before the answer, and an answer after the panel opened again changes nothing |
| `join` | event | `tasks_open_meeting` with its address |
| `review` | waiting | `sheet_review` at its place |
| `reply` | mail | `tasks_reply` (Gmail), then the panel closes |
| `draft` | mail | once while it runs (a double ↵ or a click drafts once); `tasks_draft`: the Draft card takes the panel's place at its frame; the panel is ordered out when the page reports the Draft drawn (`pill_drawn("draft")`), or after 250 ms if it never does (R-11) |
| `more` | mail | `menu` becomes the row (Swift may also show ⋯ on a click by itself) |
| `summarise` | mail | Summarise in Chat: the summary command for that thread, its card in the panel's place |
| `open` | mail | Open in HyperMe: Home at that task (`sheet_review` at Today), then the panel closes |
| `open` | `more` | `sheet_pop_out` on To do, then the panel closes |
| `open` | `home` | the header's "Open in HyperMe ⌘↑": as ⌘↑, `sheet_pop_out` on To do |
| `retry` | `note` | Retry on the red line, only while `retry` is true: the note is cleared and To do is read again; otherwise nothing |
| `not_now` | mail | hides the thread until a newer message arrives (on disk, `mail_not_now`); ⌘Z shows it |
| `remind` | task, mail | `remind` becomes the row's choices, and the panel keys let go while they show |
| `remind:1` to `remind:5` | task, mail | `tasks_act remind` with that choice; ⌘Z takes it back (`put_back`) |
| `remind:6` | task, mail | `pick` becomes the row, if the box may take the keyboard: ↵ there is `tasks_act remind_words` |
| `day:YYYY-MM-DD` | task, mail | a day of the calendar: `tasks_act remind_day` |
| `bring_back` | a put-off task | `tasks_act bring_back`; ⌘Z takes it back |
| `offer_yes`, `offer_no` | the offer's row | `tasks_close_at_source(task, true/false)` |
| `menu_opened` | mail | a click on ⋯ opened the menu in Swift: `menu` becomes the row, and the panel keys let go while it shows |
| `menu_closed` | the menu's row | `menu` and `remind` become `null`, and the panel keys are held again |

Any intent but the offer's own leaves the offer unanswered (the issue stays open), except
`menu_closed`: closing the ⋯ menu answers nothing, so an offer that showed while the menu was open
stays (`panel_todo::tests::closing_the_menu_keeps_an_offer_that_came_meanwhile`). An unknown row or
action changes nothing.

## Keys (slice 3)

The sheet's key holder takes ↑ ↓ ↵ ⌘↵ ⇧↵ ⌘Z ⌘↑ ⌘1 to ⌘4 and Esc while the native panel shows
(`sheet_panel::PANEL_KEYS`); Rust acts on them (`quick_panel::panel_key`, `panel_todo::Todo::key`)
and sends an update. ↑ ↓: with nothing selected ↓ selects the first row and ↑ the last, then they
stop at the ends; when a row leaves, the selection keeps its place, clamped. ↵: event Join,
waiting Review, task tick, mail Draft; with the offer shown, ↵ answers Yes only when `keys` is
true, and is swallowed otherwise. ⌘↵: mail Reply. ⇧↵: mail ⋯. While the ⋯ menu shows (`menu` set by
⇧↵ or `menu_opened`) the holder lets go of the keys, so the menu gets ↑ ↓ ↵ and Esc (Esc closes the
menu, not the panel); `menu_closed` or an item holds them again. While `menu` is set, a ↑ ↓ ↵ ⌘↵ ⇧↵ the
panel took before the holder let go is swallowed: the selection holds and no row acts. ⇧↵ is taken
only while a mail row is selected (`quick_panel::SHIFT_RETURN`, read by the holder at each key);
otherwise it reaches the app in front as typed and, as any key the panel does not take, lets go of
the keys (the typing rule). ⌘Z: the newest tick or Not now taken back, one at a time (a ⌘Z while
one runs does nothing); an untick refused because the task is no longer done leaves the stack. ⌘1 to ⌘3: tabs. ⌘4: nothing. ⌘↑: Home at the tab's place. Esc closes.

## What Swift draws in slice 2

An `NSPanel` subclass titled "Quick panel": non-activating, never main, `canBecomeKey` only after
`focus_box(true)`, on every space and over full-screen apps, dark in both appearances, at Hyper's
level as its child. Inside: three tab buttons (accessibility ids `tab:todo`, `tab:chat`,
`tab:dictations`, title the tab's name, the shown one selected), To do's count (`count:todo`), the
empty line, and the ask field. Colours, sizes, spacing and radii from the generated `Tokens.swift`
(R-3). Section 5's motions came later (slices 5 and 6, #1243).
