# Calendar section and calendar events by voice: design

Draft, 1 December 2026, revised the same day for the owner's answers (Week and Day views copying
Google Calendar, free movement through time, tasks by day only, the write scope at sign-in), for
[spec.md](spec.md). Mockup: [docs/ux/calendar.svg](../../docs/ux/calendar.svg) (Week, Day and the
pill's preview card, light mode; dark mode follows the tokens). Every style comes from
`app/web/src/lib/ui/tokens.css` and the shared components (DESIGN.md); the page adds layout only.

## Where it fits

```
             Home window (Svelte, created on open, destroyed on close; spec 98)
  Sidebar ⌘7 ─► Calendar.svelte ─┬─ CalendarWeek.svelte    (day heads, all-day + task strip, hour grid)
                                 ├─ CalendarDay.svelte     (the day as a list)
                                 └─ EventDetails.svelte    (popover)
                │  typed commands (spec 257 bindings)
                ▼
  app/src-tauri/src/calendar.rs   calendar_range(from, to), calendar_refresh,
                │                 calendar_view_get/set; Home state: the shown range's
                │                 fetched events (one slot, replaced on every move)
                ▼
  hyperme-core::calendar          range model: events + tasks by local day, order, overlap
                │                 columns, now line, week maths (pure, portable)
                ▼
  EventStore (cache)   TaskStore   sync: pull_events (⌘R) and fetch_range (outside the cache)
                                                     │
                                 Google Calendar MCP (/mcp/v1self) list_events, create_event
```

Part B adds, beside the ticket code:

```
  router (spec 27) ─► create_event tool call ─► hyperme-core::commands::event::plan()
        (fields said)        │ dates.rs resolves words; account from label or default;
                             │ clashes from the cache, or one list_events read (2 s)
                             ▼
  voice_commands.rs  Step::Event { plan }  ─► card ─► ↵ ─► providers::actions::run_event
        (same Pending / Confirmer / WRITE_LIMIT as Step::Ticket)        │ gate → call_tool once
                                                                        ▼
                                  answer → into the cache if in its days (R-29) → card "Added"
```

`run_event` is `run_ticket` with an event plan: if the ticket code's plan type can be made generic
over "an outside plan with a preview, a server and arguments" without changing its behaviour, slice
B3 does that instead of copying, and its review checks the ticket tests still pass untouched.

## Data

- **Events:** the `events` cache as it is (spec 97, `task_store.rs` migration 4). No schema change.
- **Fetched ranges:** `calendar_range(from, to)` returns cache rows for the days the cache covers and,
  for the rest, calls `fetch_range` (the preset's `list_events` mapping with the range's start and
  end instead of `{today_start}`/`{today_plus_7}`; the same field mapping, no model). The answer is
  kept in one slot in Home's state, keyed by `(from, to)`, replaced on the next move and cleared when
  Home's window is destroyed. A request carries a sequence number; an answer whose number is not the
  latest is dropped (R-15). The page waits 300 ms on a range before asking for the fetch half.
- **Tasks:** no change; the range model reads tasks by `day` (and `due_time`). No link to events.
- **View choice:** `home.calendar_view = "day" | "week"` beside the window's size and place.
- **Default account for events:** `default_events = true` on one Google `AccountEntry`
  (`connector_settings.rs`), set from the account's row.

## The range model (`hyperme-core::calendar`)

Input: `[from, to)` in local days, events, tasks with `day` in the range, the zone, `now`. Output
per day: all-day events; tasks with no time; timed items (events, tasks with a due time) with their
start and end in minutes from midnight, and for overlapping events a column index and a column
count (greedy: sort by start, then by longer first; place each in the first free column of its
cluster). Events that cross midnight are cut at the day's edge on each day. Cancelled events are
dropped. A daylight-saving day has 23 or 25 hours; positions use the local wall clock. Pure and
portable; AC-2, AC-3 and AC-4 (positions) test it without a window.

## Week view

- Header: title "Calendar" (`--text-large-title`); below it the range ("1 – 7 December 2026") and
  the freshness line ("Updated 9:41" / "Updating…" / "Loading…" / "Calendar as of 8:45"). Right:
  **Today**, ‹ ›, the Day | Week segmented control, the account filter when more than one account.
- Day heads: weekday in `--text-subheadline`, date in `--text-title3`; today's date in a filled
  `--color-accent` circle with `--color-on-accent` text, as Google marks it.
- Strip: per day, all-day events as small bars, then the day's tasks as compact `TaskRow`s (circle
  and title). The strip grows to its tallest day, up to four rows, then "+3 more" opens Day view.
- Grid: a 48 pt hour row from 00:00 to 24:00, hour labels at the left in `--text-caption`,
  `--color-separator` lines. Events are blocks with `--radius-small`, `--color-accent-soft` fill and
  a 3 pt left bar in the accent (a second account gets `--color-blue` soft with its label as a word;
  colour is never the only signal). Title in `--text-callout` semibold, time below when the block is
  tall enough. Past blocks today in `--color-label-tertiary`.
- Now line: 2 pt `--color-red` across today's column, a 8 pt dot at its left end (Google uses red;
  red is the system's, `--color-red`). Only in today's column.
- Scrolling: only the grid scrolls (DESIGN.md: the page never scrolls); it opens at 07:00 or the
  earliest event.

## Day view

- Same header. One day card as History's: all-day events, then events and timed tasks by time
  (time column 88 pt, title, account word, **Join** on hover and when selected), then **To do**.
- Now line: the same red line and dot between the last past and the next row, with the time.
- "Nothing planned" for an empty day.

## Details popover

Drawn inside the window (DESIGN.md: never its own transparent window), `--radius-card`,
`--shadow-popover`: title (`--text-title3`), day and time, account and calendar, **Join** (primary
when there is a meeting link), **Open in Google Calendar**. Esc closes.

## States

| State | Week | Day |
| --- | --- | --- |
| No Google account | One line above the grid: "Connect Google to see your calendar here" + **Open Connectors**; tasks in the strip | Same line; tasks by day |
| Sign in again (one account) | Banner; cached events as they are; outside the cache, "work: sign in to see events" | Same |
| Loading (outside the cache) | Header "Loading…", tasks shown, grid empty but not "free": a faint "Loading…" in each column | Same, in the card |
| Fetch failed | One line "Could not reach Google Calendar (work)" + **Try again** | Same |
| Offline outside the cache | "Offline: events not shown" over the grid | Same |
| Empty day | Empty column, as Google | "Nothing planned" |

## The preview card (part B)

The pill's card as tickets use it (`ticket_card`): title "New event", rows **What**, **When**,
**Calendar** (account label), **Where** when said, the clash line in `--color-orange-text` with a
warning icon ("Overlaps with Team call 13:15") or "Clashes not checked", then a footnote "Undo: open
it in Google Calendar". Buttons: ↵ **Add to calendar**, Esc **Drop**. With no time said, **When**
reads "Say a time" and there is no ↵. For an account without the write scope: "Sign in again to let
Hyper add events to work" and no ↵. After the write: "Added to your calendar" with **Open**. Copy in
Spanish follows the command's language, as other cards do.

## Google side

- Preset change (data, spec 97 R-2): the calendar server's write scope is listed under a feature
  `calendar.events_write` that the setup sheet turns on with the calendar while 0.3 is on (no
  separate switch, CAL-5). The registry adds the 0.3 gate: with the switch off the feature is never
  added, so the consent URL is the 0.2 one. `[tools]` moves `update_event` and `respond_to_event`
  from `ask` to `off`, and lists `delete_event` as `off` in case the endpoint changes; a new
  `[[actions]]` for `create_event` with `needs = "calendar.events_write"`, title "New event", enter
  "Add to calendar", and its fields.
- Which accounts can add events comes from the account's `features` at its last sign-in (it records
  the switches that were on): an older account lacks `calendar.events_write` and gets R-33's line.
- Setup sheet and Privacy (R-35a): the calendar line changes from "Calendar: read your events" to
  "Calendar: read your events and add the ones you confirm", and the Privacy page's Google
  paragraph gains the sentence of R-35a. The Google consent screen will itself list the new access
  (Google's wording, not ours).
- `create_event` arguments are checked against the live server's input schema in slice B1, by hand,
  and recorded in `docs/results/` (names and shapes only). Expected, from the 27 November live check:
  a calendar id, summary, start and end (dateTime with zone, or date), location; attendees exist and
  are never sent.

## Budgets

| Measure | Target | How |
| --- | --- | --- |
| Idle after Home closes | unchanged, under 100 MB, no Calendar timer | window destroyed; Home state with the fetched slot dropped (AC-12) |
| Home open on Calendar after 20 weeks of moving | under 130 MB | one fetched range held at a time; a week of a busy calendar is under 200 events |
| ⌘7 to rows | under 100 ms | two local queries (AC-11), no network |
| CPU while open and idle | near 0% | one timer a minute, paused when hidden (`visibilitychange`) |
| Network | none on open; one call per account per range stopped on outside the cache; ⌘R = one sync | AC-6, AC-7 |
| Quota | well inside spec 97 R-20 | moving costs only on ranges stopped on for 300 ms; counted by the existing request counter |

## Test plan

- Core: the range model, overlap columns, week maths with a fake clock and zones, a week across the
  end of daylight saving (Europe/Madrid, last Sunday of October), an all-day event spanning two days,
  an event crossing midnight.
- App: commands against the fake MCP server: no call on open, one call per range stopped on, stale
  answers dropped, nothing written to SQLite for a fetched range, refresh; the event plan, card, Esc,
  ↵, timeout and retry against the fake server, reusing the ticket tests' harness; the consent URL
  with the switch on and off.
- Pages: screenshot checks for Week, Day, the details popover, the no-account, loading and sign-in
  states, light and dark, with invented events in `mock-tauri.js` ("Team call", "Lunch with Sam",
  "Dentist"); the design-token test covers the new files.

## Failure modes

| Failure | Effect | Handling |
| --- | --- | --- |
| Google slow on a fetched range | "Loading…" | 10 s limit, then the failed line and Try again |
| User moves while a fetch runs | Stale answer arrives | Sequence number: dropped (R-15) |
| Sync runs while the shown range is in the cache | Rows change under the page | Push event reloads the range (R-19) |
| Event added, answer lost (timeout) | Unknown whether it exists | "May have been added", no second write; the next sync or fetch shows it if it was (R-28) |
| Account lacks the write scope | Write refused | The card says so before ↵ (R-33) |
| Zone changes while Home is open | Days shift | Presence's zone-change event reloads the range |
