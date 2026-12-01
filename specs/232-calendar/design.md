# Calendar section and calendar events by voice: design

Draft, 1 December 2026, for [spec.md](spec.md). Mockup: [docs/ux/calendar.svg](../../docs/ux/calendar.svg)
(List, Board and the pill's preview card, light mode; dark mode follows the tokens). Every style
comes from `app/web/src/lib/ui/tokens.css` and the shared components (DESIGN.md); the page adds
layout only.

## Where it fits

```
             Home window (Svelte, created on open, destroyed on close; spec 98)
  Sidebar ⌘7 ─► Calendar.svelte ─┬─ CalendarList.svelte    (day cards, rows)
                                 ├─ CalendarBoard.svelte   (day columns, cards)
                                 └─ EventDetails.svelte    (popover)
                │  typed commands (spec 257 bindings)
                ▼
  app/src-tauri/src/calendar.rs   calendar_range, calendar_fetch_week, calendar_refresh,
                │                 calendar_view_get/set, task_link_event
                ▼
  hyperme-core::calendar          range model: merge events + tasks by local day, order,
                │                 linked tasks, now line, week maths (pure, portable)
                ▼
  EventStore (events cache)   TaskStore (tasks, + event link)   sync::pull_events (⌘R)
                                                     │
                                 Google Calendar MCP (/mcp/v1self) list_events, create_event
```

Part B adds, beside the ticket code:

```
  router (spec 27) ─► create_event tool call ─► hyperme-core::commands::event::plan()
        (fields said)        │ dates.rs resolves words; account from label or default;
                             │ clashes from EventStore; Preview built by actions::preview
                             ▼
  voice_commands.rs  Step::Event { plan }  ─► card ─► ↵ ─► providers::actions::run_event
        (same Pending / Confirmer / WRITE_LIMIT as Step::Ticket)        │ gate → call_tool once
                                                                        ▼
                                           answer → Event put in cache (R-31) → card "Added"
```

`run_event` is `run_ticket` with an event plan: if the ticket code's plan type can be made generic
over "an outside plan with a preview, a server and arguments" without changing its behaviour, slice
B3 does that instead of copying, and its review checks the ticket tests still pass untouched.

## Data

- **Events:** the `events` cache as it is (spec 97, `task_store.rs` migration 4). No new column for
  part A. Weeks fetched on demand are `Vec<Event>` in the app's Home state, keyed by
  `(account, week start)`, cleared when Home's window is destroyed.
- **Linked tasks:** one new nullable pair on `task`: `event_account TEXT, event_id TEXT`, a
  migration, an index on `(event_account, event_id)`. A calendar mirror already carries its event in
  `source_ref`; the range model treats either as the link. After each calendar pull, links whose
  event is cancelled or gone are cleared in the same transaction as the pull's `replace` (R-12).
  The people-hooks session (#353) also edits `task_store.rs`; whichever lands second rebases.
- **View choice:** `home.calendar_view = "list" | "board"` beside the window's size and place.

## The range model (`hyperme-core::calendar`)

Input: `[from, to)` in local days, events (cache plus fetched weeks), tasks with `day` in the range
or linked to an event in it, the zone, `now`. Output per day: all-day events, then a merged
time-ordered list of timed events and timed tasks, each event carrying its linked tasks, then
untimed unlinked tasks. Cancelled events dropped. A task linked to an event on another day shows
with the event (the link wins over its own day) and says its own day. Pure and portable; the
whole of AC-2, AC-3, AC-4 (position), AC-7 and AC-9 test it without a window.

## List view

- Header: title "Calendar" (`--text-large-title`), below it the range ("1 – 7 December") and the
  freshness line ("Updated 9:41" / "Updating…" / "Calendar as of 8:45"). Right: ‹ Today › week
  buttons, the List | Board segmented control, the account filter when more than one account.
- Day groups as History's: a `--text-subheadline` label (TODAY, TOMORROW, THURSDAY 3 DECEMBER), a
  `Card` with `--radius-card`, rows `--row-height` 28 or two lines when a linked task sits under.
- Event row: time column 88 pt (`13:00–13:30`, or "All day"), title, account word when two accounts
  (`--color-label-secondary`, never colour alone), **Join** borderless button on hover and when
  selected. Past events today in `--color-label-tertiary`.
- Linked task: indented 24 pt under its event, the task circle and title as `TaskRow`.
- To do: `TaskRow`s under a small "To do" label at the end of the day's card.
- Now line: a 1 pt `--color-accent` rule with the time at its left, between rows.

## Board view

- Seven columns of 200 pt minimum, `--space-3` apart, in a sideways-scrolling area (the page itself
  never scrolls, DESIGN.md). Column head: day label and "3 meetings".
- Event card: `ui-card` `--radius-card`, time on the first line in `--text-callout`, title in
  `--text-headline`, account word, linked tasks as compact task rows inside the card.
- Task card: the task circle and title, no border, `--color-fill` background, draggable. While
  dragging, the target column gets `--color-accent-soft`; drop moves the day (R-10). Keyboard
  equivalent ⌥← ⌥→. Drag uses pointer events, no drag library.
- Now line across the today column.

## Details popover

Native-looking popover drawn inside the window (DESIGN.md: never its own transparent window),
`--radius-card`, `--shadow-popover`: title (`--text-title3`), day and time, account and calendar,
buttons **Join** (primary when there is a meeting link), **Open in Google Calendar**, then linked
tasks and a field **Add a task for this** (↵ adds). Esc closes.

## States

| State | List | Board |
| --- | --- | --- |
| No Google account | One card: "Connect Google to see your calendar here" + **Open Connectors**; tasks by day below | Same line above the columns; columns hold tasks |
| Sign in again (one account) | Banner above the range, cached events as they are | Same |
| Updating | Header "Updating…"; rows stay | Same |
| Offline / failed sync | Header "Calendar as of 8:45" | Same |
| Week loading | Day cards with "Loading…" | Columns with "Loading…" |
| Week failed | One line "Could not reach Google Calendar (work)" + **Try again** | Same |
| Empty day | "Nothing planned" in the day's card | Empty column with "Nothing planned" |
| Empty range | One line "Nothing planned this week" | Same, once |

## The preview card (part B)

The pill's card as tickets use it (`ticket_card`): title line "New event", rows **What**, **When**,
**Calendar** (account label), **Where** when said, then the clash line in `--color-orange-text` with
a warning icon ("Overlaps with Team sync 13:15"), then a footnote "Undo: open it in Google Calendar".
Buttons: ↵ **Add to calendar**, Esc **Drop**. With no time said, **When** reads "Say a time" and
there is no ↵. After the write: "Added to your calendar" with **Open**. Copy in Spanish follows the
command's language, as other cards do.

## Google side

- Preset change (data only, spec 97 R-2): the calendar server gets
  `optional_scopes = { events_write = [<scope from slice B1>] }`, `optional_labels =
  { events_write = "Calendar: add events for you" }`; `[tools]` moves `update_event` and
  `respond_to_event` from `ask` to `off` (`delete_event` is absent from `/mcp/v1self`, but `off`
  also lists it in case the endpoint changes); a new `[[actions]]` for `create_event` with
  `needs = "calendar.events_write"`, title "New event", enter "Add to calendar", and its fields.
- The switch shows in Settings → Connectors → Google only while the 0.3 switch is on (R-38). The
  consent builder already adds optional scopes per account and refuses forbidden ones.
- `create_event` arguments are checked against the live server's input schema in slice B1, by
  hand, and recorded in `docs/results/` (names and shapes only). Expected, from the 27 November
  live check: a calendar id, summary, start and end (dateTime with zone, or date), location;
  attendees exist and are never sent.

## Budgets

| Measure | Target | How |
| --- | --- | --- |
| Idle after Home closes | unchanged, under 100 MB, no Calendar timer | window destroyed; Home state dropped (AC-14) |
| Home open on Calendar, four weeks paged | under 130 MB | at most ~300 events and ~300 tasks rendered; no virtual list needed at that size |
| ⌘7 to rows | under 100 ms | two local queries (AC-13), no network |
| CPU while open and idle | near 0% | one timer a minute, paused when hidden (`visibilitychange`) |
| Network | none on open; 1 call per account per fetched week; ⌘R = one sync | AC-8, AC-10 |

## Test plan

- Core: the range model and week maths with a fake clock and zones, including a week across the
  end of daylight saving (Europe/Madrid, last Sunday of October) and an all-day event spanning two
  days.
- Platform: the link migration, the unlink after a pull, the range queries at 1,000 events and
  10,000 tasks.
- App: commands against the fake MCP server (fetch week, refresh, no call on open); the event plan,
  card, Esc, ↵, timeout and retry against the fake server, reusing the ticket tests' harness.
- Pages: screenshot checks for List, Board, the details popover, the no-account and sign-in states,
  light and dark, with invented events in `mock-tauri.js` ("Team sync", "Lunch with Sam",
  "Dentist"); the design-token test covers the new files.

## Failure modes

| Failure | Effect | Handling |
| --- | --- | --- |
| Google slow on a fetched week | Week shows Loading… | 10 s limit, then the failed line and Try again |
| Sync runs while a week is on screen | Cache rows change under the page | Push event reloads the range (R-18) |
| Task dropped on a column while a sync reloads | Lost drop | The drop is a local write applied before the reload reads |
| Event added, answer lost (timeout) | Unknown whether it exists | "May have been added", no second write; next sync shows it if it was (R-30) |
| Write scope missing after the user turned the switch off in Google | Write refused | Gate refuses before the card's ↵ is offered; the card names the switch |
| Zone changes while Home is open | Days shift | Presence's zone-change event reloads the range |
