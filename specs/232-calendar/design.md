# Calendar section and calendar events by voice: design

Draft, 1 December 2026, revised the same day for the owner's answers (Week and Day views copying
Google Calendar, free movement through time, tasks by day only, the write scope at sign-in), and on
2 December for D-6 (the Day view is a one-column hour grid) and the coordinator's review, for
[spec.md](spec.md). Mockup: [docs/ux/calendar.svg](../../docs/ux/calendar.svg) (Week, Day and the
pill's preview card, light mode; dark mode follows the tokens). Every style comes from
`app/web/src/lib/ui/tokens.css` and the shared components (DESIGN.md); the page adds layout only.

## Where it fits

```
             Home window (Svelte, created on open, destroyed on close; spec 98)
  Sidebar ⌘7 ─► Calendar.svelte ─┬─ CalendarWeek.svelte    (day heads, all-day + task strip, hour grid)
                                                                  ├─ CalendarDay.svelte     (strip + one-column hour grid)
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
  - **Granted scopes:** `granted_scopes` on `AccountEntry`, the `scope` field of Google's token
  answer at sign-in (space-separated in the answer, a list here). Written at every sign-in; an
  account signed in before this change has none (R-33). `AccountEntry` is
  `deny_unknown_fields`, so a build older than this change cannot read a config that holds either
  field; that only matters when going back to an older build, and the release notes say so.

## The range model (`hyperme-core::calendar`)

Input: `[from, to)` in local days, events, tasks with `day` in the range, the zone, `now`. Output
per day: all-day events; tasks with no time; timed items (events, and tasks with a due time as a
30-minute item for layout) with their start and end in minutes from midnight, and for overlapping
items a column index and a column count (greedy: sort by start, then by longer first; place each in the first free column of its
cluster). Events that cross midnight are cut at the day's edge on each day. Cancelled events are
dropped. For Week, `bars` gives each all-day event of those days once (#1378): its first day in the
range, how many days, its row (by first day shown, then the longer, then title, account and id; the
first row free on all its days) and whether it goes on before or after the range. A daylight-saving day has 23 or 25 hours; positions use the local wall clock. Pure and
portable; AC-2, AC-3 and AC-4 (positions) test it without a window.

## Week view

- Header, one line (#1363): title "Calendar" (`--text-large-title`), **Today**, ‹ ›, the range ("1 –
  7 December 2026", across two years "28 Dec 2026 – 3 Jan 2027", `--text-title2`) over the freshness line ("Updated 9:41" / "Updating…" /
  "Loading…" / "Calendar as of 8:45", `--text-subheadline`), and at the right the Day | Week
  segmented control. Under 900 pt of window the range and the freshness take a second line. (The
  account filter is #1376.)
- Day heads: weekday in `--text-subheadline`, date in `--text-title1` regular; today's date in a
  filled 36 pt `--color-accent-strong` circle with `--color-on-accent` text, as Google marks it.
- Strip (#1378): each all-day event is one bar over its days in the week, in one row, its title once;
  a cut end is straight and against the week's edge, an own end rounded with a 4 pt gap. The day's tasks
  without a due time are compact `TaskRow`s (circle and title) in the rows the bars leave free. The
  strip grows to its tallest day, up to four rows. A day with a bar past the fourth row, or with more
  tasks than free rows, has "+N more" on the fourth, which opens Day view; a bar that would be there
  is hidden on all its days, never on some, and each of them counts it. So one task can hide a bar all
  week. A hidden item reached with ↓ shows on a fifth row while it is selected (`stripOf`,
  `calendar.ts`).
- Grid: the hour window of R-3a, 10 rows that share the grid's height (at least 24 pt each), hour labels at the left in `--text-caption`,
  `--color-separator` lines. Events are solid blocks with `--radius-small` and white words (#1363):
  `--color-accent-strong` for the first connected account, `--color-blue-strong` for the second, a
  third takes the first's again; with two or more the account's label is on the block as a word,
  as colour is never the only signal. All-day events in the strips look the same. Title in
  `--text-callout` semibold, on as many lines as the block has room for over its time; a block
  under 36 pt has one line, the title and then, only where they fit whole, the start time and the
  account; a taller one has the start, the end and the account under the title by the same rule, and
  the account on a line of its own from 49 pt, with "…" if it is too long. The tooltip has them all. Past blocks today are `--color-accent-selected-solid` with `--color-accent-text` (the
  second account's in blue). A selected event has a ring inside its edge; Join is the block's
  colours in reverse. A task with a due time is a chip at
  its time: the task circle and title, no fill, `--color-separator` outline, 24 pt high.
  An item cut at the window's lower edge with less than one line showing has its colour or outline
  and no words. With the window at 24:00, where no scroll shows more, its words stay, cut at the edge.
- Now line: 2 pt `--color-red` across today's column, a 8 pt dot at its left end (Google uses red;
  red is the system's, `--color-red`). Only in today's column.
- The hour window (R-3a to R-3e, D-10): nothing scrolls. A thin row above the hours holds **↑**
  (Earlier) in the hours' column and, in each day's column, "2 earlier" in `--text-caption`
  `--color-label-secondary` when items lie before the window; a row below holds **↓** (Later) and
  "1 later". The rows keep their height when empty, so the grid does not jump. A scroll over the
  grid of one hour's height shifts the window one hour. The window is computed on the page from
  the clock (it moves at the minute tick); Rust sends the day's items as before.

## Day view

Google Calendar's day view (D-6, the owner: "Hour grid like Google"): one Week column, wide.

- Same header. A day head (weekday in `--text-subheadline`, date in `--text-title1`, today's date
in the accent circle, as in Week).
- Strip above the hours: the day's all-day events as bars, then its tasks without a due time as
`TaskRow`s with their circle (done from the strip, as on Home). Up to six rows, then "+N more"
expands the strip in place; it never pushes the grid off the page.
- Grid: the same 48 pt hours, hour labels and blocks as Week, the full width. With the room, a
block shows its title, time, place and account word on one or two lines, and **Join** at its
right when it has a meeting link. Overlapping items share the width as in Week. Tasks with a due
time are chips at their time.
- Now line: the same red line and dot across the column.
- An empty day is an empty grid, as Google.

## Details popover

Drawn inside the window (DESIGN.md: never its own transparent window), `--radius-card`,
`--shadow-popover`: title (`--text-title3`), day and time, account and calendar, **Join** (primary
when there is a meeting link), **Open in Google Calendar**. Esc closes.

## States

| State | Week | Day |
| --- | --- | --- |
| No Google account | One line above the grid: "Connect Google to see your calendar here" + **Open Connectors**; tasks in the strip | Same line; tasks by day |
| Sign in again (one account) | Banner; cached events as they are; outside the cache, "work: sign in to see events" | Same |
| Loading (outside the cache) | Header "Loading…", tasks shown, grid empty but not "free": a faint "Loading…" in each column | Same, in the one column |
| Fetch failed | One line "Could not reach Google Calendar (work)" + **Try again** | Same |
| Offline outside the cache | "Offline: events not shown" over the grid | Same |
| Empty day | Empty column, as Google | Empty grid, as Google |

## The preview card (part B)

The pill's card as tickets use it (`ticket_card`): title "New event", rows **What**, **When**,
**Calendar** (account label), **Where** when said, the clash line in `--color-orange-text` with a
warning icon ("Overlaps with Team call 13:15"), "Checking for clashes…" while the read of R-27 runs
(the card never waits for it), or "Clashes not checked", then a footnote "Undo: open
it in Google Calendar". Buttons: ↵ **Add to calendar**, Esc **Drop**. With no time said, **When**
reads "Say a time" and there is no ↵. For an account without the write scope: "Sign in again to let
Hyper add events to work" and no ↵. With two accounts that may add events and no default:
"Choose a default for events in Settings → Connectors" and no ↵. After the write: "Added to your calendar" with **Open**. Copy in
Spanish follows the command's language, as other cards do.

## Google side

- Preset change (data, spec 97 R-2): the calendar server's write scope is listed under an optional
  feature `events_write` (`calendar.events_write`), in `off_by_default`, with no label of its own:
  the setup sheet shows no switch for it and adds it, saved explicitly in the account's
  `features`, whenever the calendar is on and 0.3 is on (CAL-5). The registry adds the 0.3 gate:
  with the switch off the feature is never added, so the consent URL is the 0.2 one.
  - `forbidden_tools` gains `update_event`, `respond_to_event` and `delete_*`; `forbidden_scopes`
  gains `https://www.googleapis.com/auth/calendar` (R-32, R-34). `[tools]` drops `update_event` and
  `respond_to_event` from `ask` (a forbidden tool needs no list). `delete_*` stays in `off` too;
  forbidding it also covers Gmail's `delete_draft`, already off. `actions::gate`'s refusal text
  becomes "{tool} never runs with this connector". These apply in 0.2 too (R-36).
  - A new `[[actions]]` for `create_event`: `needs = "calendar.events_write"`, `plan_only = true`,
  title "New event", enter "Add to calendar", and its fields. `plan_only` is a new preset key:
  `ToolRegistry::with_connector` skips any tool named by a `plan_only` action, so only the built-in
  `create_event` of `commands::event` reaches the router (R-24). The event plan calls `gate` and
  refuses unless it answers `Confirm`, as `commands::ticket` does.
  - Which accounts can add events (R-33): `features_on` includes `calendar.events_write` (only when
  saved explicitly, since it is off by default) and `granted_scopes` holds the write scope. An
  account failing either gets R-33's line. Both cases have a test.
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
  end of daylight saving (Europe/Madrid, last Sunday of October), an all-day event over several days and
  its bar at each edge of the week,
  an event crossing midnight.
- App: commands against the fake MCP server: no call on open, one call per range stopped on, stale
  answers dropped, nothing written to SQLite for a fetched range and no event title in the trace
  store or log, refresh; the event plan, card, Esc,
  ↵, timeout and retry against the fake server, reusing the ticket tests' harness; the consent URL
  with the switch on and off; the router's tool list never holding `google__create_event` or a
  forbidden tool, whatever the switches; both older-account cases of AC-17.
- Pages: screenshot checks for Week, Day (strip and one-column grid), the details popover, the no-account, loading and sign-in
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
| Google grants fewer scopes than asked (the user unticks one on the consent screen) | No write scope | `granted_scopes` records what was granted; the account is in R-33's "Sign in again" state |
| User switches `delete_event` to "ask" in Settings | Would allow a delete | Forbidden by the preset: `access` and `gate` refuse first (R-34) |
| Clash read slow | Card late | The card shows at once; the line says "Checking for clashes…", then "Clashes not checked" after 2 s (R-27) |
| Zone changes while Home is open | Days shift | Presence's zone-change event reloads the range |
