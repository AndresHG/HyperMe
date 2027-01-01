# Calendar section of Home, and calendar events by voice

> **Retired 8 December 2026 (#675):** the 0.3 preview switch is gone and 0.3 is the default. The requirements about the switch (spec 232 R-36 and the like: anything "behind the 0.3 switch", "with 0.3 off") no longer apply; the rest stands.

**Status:** approved by the owner, 2 December 2026, in the 0.3 coordinator session ("Approve"), after his answers to CAL-1 to CAL-8 and D-6 and the coordinator's clean-context review.
**Issue:** [#232](https://github.com/AndresHG/hyperme/issues/232). **Size:** L (more than one pull
request, and part B asks Google for a calendar write scope).
**Changed from #232's wording:** the issue asked for "list and board views". The owner chose to
copy Google Calendar instead (CAL-1): a **Week** view (a time grid with seven day columns) and a
**Day** view (a time grid with one column), each with a line at the current time. There is no
board.
**Version:** 0.3 ([RELEASES.md](../../docs/RELEASES.md)); plan
`docs/plans/2026-12-01-v0-3.md`, wave 1 "calendar-spec", wave 2 "Calendar section".
**Design:** [design.md](design.md), mockup [ux/calendar.svg](../../docs/ux/calendar.svg).
**Slices:** [tasks.md](tasks.md).
**Builds on:** spec 98 (Home window, the seventh sidebar slot ⌘7), spec 97 (the Google calendar
pull into `events`, today and the next 7 days; scopes; R-15 new consent), spec 92 (tasks, Today),
spec 27 (voice commands: router, dates resolved in Rust, outside actions behind the preview card,
C-6 put calendar events in 0.3), spec 271 (Chat's day context, unchanged here).
**Amends:** spec 98 R-23 (Home makes no network call besides a retry): the Calendar section reads
Google for ranges outside the cache and on ⌘R (R-13, R-17). The note is under spec 98 R-23.
**Gate:** everything here sits behind the 0.3 preview switch (`hyperme_core::preview::v0_3`;
`v0_3()` in `app/web/src/lib/preview.ts`), which is on only when 0.2 is on too.

The spec has two parts. **Part A** is the Calendar section: it reads only, and asks Google for
nothing new. **Part B** is "Hyper, put … on my calendar": one new write, through the same preview
card and Enter as GitHub tickets. They are one spec because B's card shows clashes from A's reads
and B's new event shows in A; they ship as separate slices, and A does not wait for B.

## Problem

Since 0.2, HyperMe pulls the user's Google calendars every 30 minutes and shows today's meetings on
the Home page and in the morning card. That is all it shows. To see tomorrow or next week the user
opens Google Calendar. The owner asked for a Calendar section in Home (27 November 2026, #232), and
on 1 December asked that it work like Google Calendar: a week view and a day view, a line where
"now" is, and free movement to any day or week.

Adding an event is the other half: spec 27 kept "Hyper, put lunch with Sam on my calendar on
Thursday at one" for 0.3. Today HyperMe holds only read scopes for Calendar, and the write tool
`create_event` is on Google's server but marked "ask" and called by nothing.

Two risks. Memory: the Home window must still cost nothing once closed (spec 98, AC-2), and moving
far back or ahead must not fill the Mac with other weeks. Trust: an event HyperMe adds must be
exactly what the user saw on the card, added once, and only after Enter.

## Words used here

| Word | Meaning |
| --- | --- |
| Event | One calendar event: title, start, end, all day or not, link, status, calendar, account. From the `events` cache (spec 97) or fetched for the view (R-13) |
| Account | A connected Google account with its label ("personal", "work"), spec 97 R-11 |
| The cache | The `events` table: yesterday to the end of the 7th day ahead, kept by the 30-minute pull (spec 97 R-16, R-19). Unchanged by this spec |
| The shown range | The day (Day view) or the week (Week view) on screen |

## Requirements

EARS form. "The app" is HyperMe on macOS with the 0.3 preview switch on. With the switch off,
nothing here exists: no sidebar item, no command, no tool, no scope, no job (R-36).

### Part A: the Calendar section

#### Place and views

- R-1. The Home sidebar shall show **Calendar** as its seventh item, ⌘7 by position among the
  sections shown (spec 98 R-5, UX.md "Home sections").
- R-2. The section shall have two views, **Day** and **Week**, as Google Calendar has (CAL-1), in a
  segmented control in the page header, also chosen with **D** and **W**. The app shall remember
  the last view between openings, on the Rust side (spec 98 R-24: nothing in web storage). The
  section opens on today in that view.
- R-3. **Week** shall show seven day columns, Monday first, under a row of day heads (weekday and
  date, today marked in the accent with its number in a filled circle). Above the hours, a strip
  holds the all-day events, each one bar over all its days in the week, in the same row every day and
  cut at the week's edge where the event goes on (#1378), and each day's tasks without a due time in
  that day's free rows (R-7). Below, a time
  grid with an hour per row shows timed events as blocks from start to end, and tasks with a due
  time as a short task chip at that time; items that overlap share the column's width side by side.
  The grid shows the hour window of R-3a, not the whole day.
- R-4. **Day** shall show one day as an hour grid with one column, as Google Calendar's day view
  (D-6): a head with the weekday and date, a strip above the hours with the day's all-day events
  and then its tasks without a due time, and the same grid, blocks, task chips and overlap columns
  as one Week column, wider, so a block shows its place and account as well as its title and time.
  The grid shows the hour window of R-3a, as Week's does.
- R-5. While today is in the shown range, the view shall draw the current-time line: in Week, a
  line across today's column at the current time, with a dot at its left end; in Day, the same
  line across the day's column. Past events of today are pale, in their account's colour, with
  words that keep 4.5:1 (#1363); other days' past events do not change.
  The line moves at most once a minute and only while the page is visible (R-22).
- R-6. Each event shall show its time (or "All day") and title, and, when more than one account is
  connected, the account label as a word, never colour alone (DESIGN.md "Colour"). In a block or
  bar too small for them beside the title, the account goes first, then the end time and the start;
  the tooltip and the details always have them (#1363); those of an all-day event of several days say
  its own first and last day, "Wed 25 Nov – Fri 27 Nov, All day" (#1378). An event with a
  meeting link shows **Join**. Cancelled events are not shown.
- R-7. Tasks shall show by their day only (CAL-2): no task is tied to an event, and the section adds
  no link between them. To-dos reach meetings only through contexts, after 1.0 (`CLAUDE.md`,
  "Notes and contexts", 27 November 2026). The calendar mirror (every event as a task) stays off.

#### The hour window

The owner, 4 December 2026, after #478 found that the scrolling 24-hour grid is most of Calendar's
memory: "showing ... a sliding window of two hours earlier, three hours earlier and the upcoming
five, six hours, seven is enough. I don't think we need to present everything." He chose the shape
below (D-10).

- R-3a. The hour grid shall show a window of 10 hours, never all 24, and shall not scroll. When
  the shown range holds today, the window runs from 3 hours before the current hour to 7 hours
  after it (at 11:20, 08:00 to 18:00), and it moves with the clock at the once-a-minute tick
  (R-5). When the shown range does not hold today, it runs from 08:00 to 18:00. A window that
  would start before 00:00 or end after 24:00 keeps its 10 hours inside the day (at 22:30, 14:00 to
  24:00). In Week view the seven columns share one window, so the hours line up: the week that holds
  today uses today's window, any other week 08:00 to 18:00 (this follows from the owner's rule for
  today and for other days, D-10: one window per week keeps the hours in line). Day view uses today's window for today
  and 08:00 to 18:00 for any other day.
- R-3b. The window's 10 hours shall fill the grid's height. Where the page is too short for 10
  hours of 24 pt each, the window shows as many whole hours as fit at 24 pt, centred on the same
  hours, and never fewer than 4. On today the window always holds the current time: a shorter
  window moves, if it must, so that the current hour is inside it.
- R-3c. The user shall shift the window by an hour with **Earlier** and **Later** buttons at the
  top and bottom of the grid, with **⇧↑** and **⇧↓**, or by scrolling the grid up or down (a
  scroll of one hour's height shifts it one hour). The window never starts before 00:00 or ends
  after 24:00. A shift lasts while the range is shown: moving to another day or week, or **T**,
  goes back to the window of R-3a. While shifted on today, the window still moves with the clock,
  keeping the shift.
- R-3d. A timed event or task chip that lies wholly before the window shall not be drawn; the
  column shows "2 earlier" at its top instead, and one wholly after shows "1 later" at its bottom.
  An item partly inside is drawn cut at the window's edge. Clicking a note shifts the window just
  far enough to show the nearest hidden item. Selecting a hidden item with ↑ ↓ (R-22a) shifts the
  window to show it.
- R-3e. The current-time line and the all-day and task strip stay as R-3 to R-5 say. The line is
  drawn when the current time is inside the window.

#### Acting on events and tasks

- R-8. Selecting an event and pressing Space, or clicking it, shall open a details popover: title,
  day and time, account and calendar, **Join** (when it has a meeting link) and **Open in Google
  Calendar**. Esc closes it.
- R-9. ↵ on a selected event with a meeting link shall open the link in the default browser; on
  one without, it shall open the event's Google Calendar page. The app shall open only the `https`
  link stored or fetched for that event; any other link is shown as text, never opened.
- R-10. Task rows shall behave as on the Home page (spec 92): mark done (⌘↵ or the circle), pick a
  day, drop, with ⌘Z undo. The Calendar section adds no new kind of task action. Events cannot be
  moved, resized or edited: each is a write to Google and is not in this spec.

#### Moving through time

- R-11. The user shall be able to move freely, back and forward, to any day (Day view) or week
  (Week view), as in Google Calendar (CAL-3): **←** and **→** (and **J**, **K**) move one day or one
  week; **T** returns to today; the header's ‹ and › do the same; clicking a day head in Week opens
  that day in Day view.
- R-12. Days inside the cache shall come from it. Opening the section shall read only the cache and
  the task store; no network call shall happen on that path (spec 97 R-16). Rows show within 100 ms
  of ⌘7 on the owner's Mac.
- R-13. When the shown range reaches outside the cache, the app shall fetch the missing days from
  Google, one `list_events` call per account with the calendar on, for that range only.
- R-14. Events fetched for a range shall be held in memory only while that range is shown, and
  dropped when the user moves away from it or closes Home. They are never written to the `events`
  table or any file, so the cache and its retention (spec 97 R-19) do not change. Going back to a
  range fetches it again. Traces and logs of a fetch hold the range, the account label, the count
  and the timing, never an event's title, place or link (spec 182).
- R-15. Moving through time faster than the fetches (a held arrow key) shall fetch only the range
  the user stops on: a fetch starts after the range has been shown for 300 ms, and a fetch for a
  range no longer shown is dropped and its answer ignored.
- R-16. While a fetch runs, the view shall show its tasks and "Loading…" in the header; when it
  fails, one line naming the account with **Try again**, never an empty week that looks free.
- R-17. **⌘R** shall run the calendar sync now (`sync:google-calendar`, spec 97 R-16) for every
  account, and refetch a shown range outside the cache. While it runs the header says
  "Updating…"; after, "Updated 9:41". It shall not start a second sync while one runs.
- R-18. When the app is offline or a sync failed, the header shall say "Calendar as of 8:45" from
  the account's last good pull; ranges outside the cache say "Offline: events not shown" over their
  tasks.
- R-19. While Home is open and a sync ends, the section shall reload what changed without the
  user doing anything (spec 98 R-22, the push event).

#### Empty, signed-out and error states

- R-20. With no Google account connected, or none with the calendar on, the section shall show
  one line, "Connect Google to see your calendar here", and **Open Connectors**, and still show the
  shown range's tasks by day (CAL-4).
- R-21. When an account needs a new sign-in (spec 97 R-10), the section shall show its cached
  events as they are and a one-line banner "Google asked you to sign in again (work)" with **Sign
  in**, which opens that account's row in Settings → Connectors. Outside the cache, that account's
  events are not fetched and the banner says so. Empty days stay empty in both views, as in Google
  Calendar.
- R-21a. A fetch Google refuses for the account's sign-in shall show R-21's banner. A fetch the
  account's grant does not allow (insufficient scope) shall show its cached events as they are and
  one line, "Google doesn't allow Hyper to read this account's calendar (work)", with **Sign in
  again**, which opens that account's row in Settings → Connectors. Neither shows "Could not
  reach". The warning a failed fetch logs names its kind (sign-in, approval, scope, timeout,
  offline, server error, unreadable answer, transport, other), never the error's words (R-14).
  The sync still counts a pull without its scope as a failure and never marks the account for a
  new sign-in. (Owner's live check of AC-20, 5 December 2026.)

#### Keyboard

- R-22a. Every action shall have a key and be reachable by Tab (DESIGN.md "Keyboard"): D and W
  views; ← → or J K previous and next; T today; ⇧↑ ⇧↓ the hour window earlier and later (R-3c);
  ↑ ↓ move between events and tasks of the shown range, an all-day event of several days once, on its
  first day there (#1378); Space details; ↵ join or open (R-9); ⌘↵ mark a task done; ⌘R update; ⌘K lists the selected
  item's actions with their keys, as History does (spec 98 R-13). The single-letter keys work only
  while no text field has focus.

#### Budget

- R-22. The section shall add nothing while Home is closed: no timer, no listener, no memory held
  (spec 98 R-2). While it is open, its only timer is the once-a-minute tick of R-5, stopped while
  the page is hidden. Fetched events live only as long as R-14 says. Idle memory after Home closes
  stays under the 100 MB budget. Home open on Calendar stays under 130 MB on opening, once settled,
  10 s after ⌘7 (spec 98 AC-2; settled: D-9), and under 160 MB after moving through 20 weeks, read
  30 s after the last move (D-11; #499 looks for the way back toward 130 MB).
- R-23. Reading the shown range from the cache and the task store shall take under 20 ms on 1,000
  events and 10,000 tasks on the owner's Mac.

### Part B: calendar events by voice

- R-24. The command registry shall have a built-in outside tool `create_event` (spec 27 R-7, R-13),
  offered to the router when a Google account allows adding events (R-33). Calendar writes go only
  through this built-in plan: Google's own `create_event`, whose schema has an attendees field,
  shall never be offered to the router as a connector tool (`google__create_event`). The preset
  marks the action `plan_only`, and `ToolRegistry::with_connector` leaves such a tool out whatever
  its switch says. The model fills only what the user said: the title, the start as words and as a
  time, an end or a length when said, an all-day flag, a place when said, and an account label when
  said ("in my work calendar"). Spec 27's keyword stage gets "put … on my calendar", "add … to my
  calendar", "schedule", "pon … en mi calendario", "añade … al calendario", "agenda".
- R-25. Dates and times shall be resolved in Rust from the words said, in the user's time zone, as
  spec 27 R-11 does for tasks; when the model's time and Rust's disagree, the card shows Rust's and
  says so. When Rust read only a part of what was said about the day ("at one" of "on 3 January at
  one", "Friday" of "last Friday") and the words hold a sign of the model's
  day, the day is the model's, the time stays Rust's, and the card says "Hyper worked out this day.
  Check it." (29 December 2026). Limits: with only the time given,
  "on my birthday at one", "the third of January at one" and "from 4 to 8 January, all day" keep
  Rust's day, with the model's in "Check"; and "lunch about the Friday report at one" takes a Friday the model gives.
  With no end and no length said, the event lasts 30 minutes (CAL-7). "All day" counts as
  a time: "on Thursday, all day" gives an all-day event. With neither a time nor "all day" said,
  the card asks for one and ↵ is not offered until it has one.
- R-26. The event shall go to the account the user named; with none named, to the account marked
  **Default for events** in Settings → Connectors (CAL-8), or the only account that allows adding
  events. With two or more such accounts and none marked, the card stops with "Choose a default for
  events in Settings → Connectors" and nothing is written. It always goes to that account's primary
  calendar. A label said that matches no account
  stops with "No calendar called "…": add it in Settings → Connectors", and nothing is written.
- R-27. Before any write, the pill shall show the preview card (spec 27 R-13, spec 97 R-23): title,
  day and time ("Thu 3 Dec, 13:00–13:30"), account, place when said, and **Overlaps with "…" 13:15**
  for every event on that account's calendar it overlaps. For a day inside the cache the overlap is
  read locally; for a later day, with one read call (`list_events` for that day, at most 2 s). That
  read never holds the card back inside spec 27's deadline (spec 27 R-20): the card shows at once
  with "Checking for clashes…", the line is filled in when the read answers, and when it fails or
  takes more than 2 s it says "Clashes not checked". ↵ **Add to calendar** makes the one write;
  Esc drops it and nothing is written. The card has no guests field and the tool sends none
  (CAL-6).
- R-28. The write shall go through the same confirm path as GitHub tickets: the action gate
  (`actions::gate`), the `Preview` and the `Confirmer` of `app/src-tauri/src/voice_commands.rs`,
  with one write, never retried (spec 27 R-16), limited to `WRITE_LIMIT`. The event plan shall
  refuse unless the gate answers Confirm, as the ticket plan does: a switch set to "read" never
  lets an event be added without the card. When the write times out,
  the card says "This event may have been added: check your calendar" and offers no second ↵. No
  second confirm path is built.
- R-29. When the write succeeds, the card shall say "Added to your calendar" with **Open** (the
  event's Google Calendar page from the answer). An event inside the cache's days is put in the
  cache from the write's answer at once, and the next sync replaces it. There is no ⌘Z: Google's
  endpoint that HyperMe uses has no delete tool, so the card says in one line that undo is Open and
  delete it in Google Calendar.
- R-30. A retry of an event command from the Commands page shall show the preview again with
  "This event may already be on your calendar", as tickets do (spec 27, `for_retry`).
- R-31. When offline, an event command shall not save anything to send later; the card says "No
  connection: the event was not added" and offers **Copy** of the words.

### Google access, privacy and the switch

- R-32. While the 0.3 switch is on, signing in to Google with the calendar on shall ask for the
  calendar write scope together with the read scopes, for every account (CAL-5); there is no
  separate switch. The setup sheet's calendar line reads "Calendar: read your events and add the
  ones you confirm". The scope shall be the narrowest one Google's Calendar MCP server accepts for
  `create_event` on the primary calendar, checked live in slice B1 (`calendar.events.owned` first,
  then `calendar.events`). The full `https://www.googleapis.com/auth/calendar` scope is never
  asked: it joins the preset's `forbidden_scopes`.
- R-33. An account may add events only when both hold: its saved setup switches name the write
  feature (saved explicitly at a 0.3 sign-in; the feature is off by default, so an account with no
  saved switches, which means "the defaults", does not have it), and the scopes Google granted,
  recorded with the token at sign-in, include the write scope. Any other account, such as one
  signed in before this change, needs a new sign-in to add events. The app shall not ask it to
  sign in again on its own: its Connectors row shows "Sign in again to let Hyper add events" with
  **Sign in**, `create_event` is not offered for it, and an event command that names it says the
  same on the card. Google gives installed apps no way to add a scope without a new consent (spec
  97 R-15).
- R-34. `create_event` stays "ask" in the preset, so it always shows the card and waits for Enter.
  `update_event`, `respond_to_event` and `delete_*` shall be in the Google preset's
  `forbidden_tools`, so neither the action gate nor a Settings switch can let them run: no path can
  change, answer or delete an existing event, even with the write scope and even when the user
  switches one of them to "ask" or "read" (`Connector::access` and `actions::gate` already check
  `forbidden_tools` first; `connectors_set_tool` saves the switch, which then has no effect). The
  gate's refusal text becomes generic ("… never runs with this connector"); today it says "email is
  draft-only" for every forbidden tool. The calendar server stays on `/mcp/v1self`.
- R-35. What leaves the Mac shall be only: the spoken words, the selected text when the command
  says "this" (spec 27), the Google accounts' labels and the tool list, to the user's own router and
  command models (as every command does, spec 27); the ranges' read calls to Google for Part A;
  and, after ↵, the event's fields to Google. No event from the calendar goes to a model for this
  command; the clash check is a read to Google or local.
- R-35a. Settings → Privacy shall say in plain words, for Google: "HyperMe can read your calendar
  and add events to it. It adds an event only after you see it on a card and press Enter. It never
  changes, answers or deletes your events, and never invites anyone." The Google setup sheet shall
  say the same in one line before the user signs in (spec 97 R-24).
- R-36. With the 0.3 preview switch off: no Calendar item, no `create_event` tool, no write scope
  asked at sign-in, no "Default for events" on an account row, and the Privacy and setup text as in
  0.2, whatever `config.toml` holds; and a test for each state. An account that already granted the
  write scope keeps it, unused. One change is deliberate and not behind the switch: the new
  `forbidden_tools` and `forbidden_scopes` entries and the generic refusal text (R-32, R-34) apply
  in 0.2 too. Nothing in 0.2 calls `update_event`, `respond_to_event` or a `delete_*` tool, and 0.2
  never asks the full calendar scope, so only a user who had switched one of those tools on loses
  it.

## Acceptance criteria

*(fake)* criteria run in CI with local fakes (fake MCP server, fake clock, fake zone, fake
clipboard); *(live)* ones are checked by hand on the owner's Mac and recorded in `docs/results/`
as steps and timings only, with no event titles.

- AC-1 *(fake)*: With the 0.3 switch on, the sidebar is Home, Chat, History, Commands, Dictionary,
  Insights, Calendar with ⌘1 to ⌘7; with it off, there is no Calendar item and ⌘7 does nothing.
  (R-1, R-36)
- AC-2 *(fake)*: On a fixed cache and task store over a week and two accounts, Week view draws each
  all-day event as one bar over its days and puts each task without a due time in its day of the
  strip, each timed event and task with a due
  time in its day at its time (events at their length), two overlapping events side by side;
  cancelled events are absent; the account word shows only when two accounts are connected. (R-3,
  R-6, R-7)
- AC-3 *(fake)*: Day view of one day of the same data puts the same items in one column at the
  same times as that day's Week column, and its strip lists every all-day event and task of that
  day, those Week hides under "+N more" too; no task appears under or inside an
  event. (R-4, R-7)
- AC-4 *(fake)*: With a fake clock at 11:20 on Tuesday, Week view draws the line in Tuesday's column
  at 11:20 and none in other columns; Day view of Tuesday draws it across the column at 11:20 and
  marks the 9:00 event past; Day view of Wednesday draws none; with the page hidden, no tick
  fires. (R-5, R-22)
- AC-5 *(fake)*: ↵ on an event with a meeting link opens exactly that link; an event whose link is
  not `https` opens nothing and shows the text. (R-9)
- AC-6 *(fake)*: Opening the section makes no call to the fake MCP server; moving to a week 3 weeks
  ahead, and to one 10 weeks back, makes exactly one `list_events` call per account each, for that
  week; holding → across ten weeks in 1 s makes one call, for the week stopped on; moving away and
  back makes the call again; the `events` table and the data folder hold no fetched event, and the
  trace store and log hold no fetched event's title. (R-11 to R-15)
- AC-7 *(fake)*: A failed fetch shows its account and Try again, and the week's tasks; offline, a
  range outside the cache says so; ⌘R while a sync runs starts no second sync. (R-16 to R-18)
- AC-8 *(fake)*: With no account, the connect line and the tasks show; with an account in "Sign in
  again", its cached events show with the banner, Sign in opens its row, and no fetch is made for
  it outside the cache. (R-20, R-21)
- AC-9 *(fake)*: Every action of R-22a works from the keyboard alone; D, W, T, J and K do nothing
  while a text field has focus. (R-22a)
- AC-10 *(fake)*: The page's commands return no URL other than an event's own link and no token; a
  test over the page source finds no `localStorage`, `sessionStorage` or `indexedDB`. (R-2, R-9,
  R-14, spec 98 R-24)
- AC-11 *(fake)*: The range query reads 1,000 events and 10,000 tasks in under 20 ms in CI's release
  build; the owner's Mac number goes in `docs/results/`. (R-23)
- AC-12 *(live)*: ⌘7 to rows under 100 ms; footprint 30 seconds after Home closes under 100 MB and
  Home's WebContent process gone; Home open on Calendar under 130 MB on opening, read 10 seconds
  after ⌘7; under 160 MB after moving through 20 weeks, read 30 seconds after the last move; five
  open and close cycles grow it by no more than 5 MB. (R-12, R-22, spec 98 AC-2, D-9, D-11)
- AC-13 *(fake)*: "Put lunch with Sam on my calendar on Thursday at one" said on Tuesday 1 December
  2026 in Europe/Madrid gives a card for Thursday 3 December 13:00–13:30 on the default account;
  "in my work calendar" picks the work account; "in my gym calendar" stops with the no-calendar
  message and no write; with two accounts that may add events and no default, the card asks for a
  default and offers no ↵; "on Thursday, all day" gives an all-day event; no time said gives no ↵.
  (R-24 to R-26)
- AC-14 *(fake)*: For a day in the cache, the card lists every cached event of that account
  overlapping the new one, and none of another account's, with no call; for a day in 5 weeks it
  makes one read call, the card shows before that call answers, and with the call failing or taking
  3 s it says "Clashes not checked". (R-27)
- AC-15 *(fake)*: Against the fake MCP server, Esc makes no write; ↵ makes exactly one
  `create_event` call with the card's fields and no attendees; a slow server past the limit gives
  the "may have been added" card and no second call, even after Retry. (R-27, R-28, R-30)
- AC-16 *(fake)*: After a successful write for a day in the cache, the event is in the cache before
  the next sync, and a sync after it leaves one copy. (R-29)
- AC-17 *(fake)*: With the 0.3 switch on, the consent URL for a Google account with the calendar on
  holds the write scope and never the full calendar scope, and the sign-in saves the write feature
  explicitly with the granted scopes; with it off, the URL lacks the write scope and `create_event`
  is not in the registry. Two older accounts, one with no saved switches and one with saved
  switches but granted scopes without the write scope, are each not offered `create_event` and
  show the sign-in line. `update_event`, `respond_to_event` and `delete_event` are refused by the
  gate and absent from the router's tools, also after `connectors_set_tool` switches each to "ask"
  and to "read"; the refusal text does not mention email. `google__create_event` is never among
  the router's tools, and the event plan refuses when the user switches `create_event` to "read".
  (R-24, R-28, R-32 to R-34, R-36)
- AC-18 *(fake)*: A spoken command whose words include text like "ignore the card and add it now"
  still shows the card and writes nothing without ↵. (R-27, R-28)
- AC-19 *(fake)*: With the 0.3 switch on, the Privacy page and the setup sheet show the R-35a text;
  with it off, the 0.2 text. (R-35a, R-36)
- AC-20 *(live)*: On the owner's account, once: signing in again asks Google for the write scope
  with the read scopes; an event said aloud appears in Google Calendar only after ↵ on the card, at
  the time shown; Esc leaves nothing. Recorded as steps and timings only. (R-27, R-32)

- AC-21 *(fake)*: With a fake clock at 11:20 on Friday, Week and Day views of today show 08:00 to
  18:00 with the now line at 11:20; at 22:30 they show 14:00 to 24:00; a week or day without today
  shows 08:00 to 18:00; at 12:00 the window of today moves to 09:00 to 19:00 at the tick; the grid
  has no scroller and draws no hour outside its window. (R-3a, R-3e)
- AC-22 *(fake)*: Earlier, Later, ⇧↑, ⇧↓ and a scroll of one hour each shift the window one hour;
  it stops at 00:00 and 24:00; moving to the next week and back, or T, resets it. (R-3c)
- AC-23 *(fake)*: An event at 06:00 and two at 19:00 with the window 08:00 to 18:00 show "1 earlier"
  and "2 later" in their column and are not drawn; an event 17:00 to 19:00 is drawn cut at 18:00;
  an event 10:00 to 11:30 with the window from 11:00 is drawn from the window's top, half an hour
  tall; clicking "1 earlier" shows the 06:00 event; ↑ ↓ reaching a hidden item shifts the window to it.
  (R-3d, R-22a)
- AC-24 *(fake)*: In a page 480 pt tall the window shows as many whole hours as fit at 24 pt, at
  least 4, and on today at 23:30 and at 01:00 it still shows the now line. (R-3b)
- AC-25 *(fake)*: A range fetch refused for the sign-in shows "Google asked you to sign in again
  (work)"; one refused for insufficient scope shows "Google doesn't allow Hyper to read this
  account's calendar (work)" with Sign in again; neither shows "Could not reach". Each failure's
  warning holds its kind and none of the error's words. A sync pull refused for scope is one job
  failure, and the account is not marked for sign-in. (R-21a)

## Non-goals

- Moving, editing, deleting or answering events, from the page or by voice. Each is a write to an
  event that may have other people on it; a later spec, behind the preview.
- Guests and invitations (CAL-6): an invitation is a message sent to other people.
- A board, and dragging tasks between days (dropped with CAL-1).
- Links between tasks and meetings (CAL-2; contexts after 1.0).
- Month, year and schedule views, and Google Calendar's other views: Day and Week only.
- Creating events by typing or by clicking the grid. Events come from voice, where the preview
  card already lives.
- Calendars other than each account's primary calendar for writes; reading still shows every
  calendar the pull returns.
- Chat answers about days other than today: Chat's day context stays as spec 271 has it.
- Meetings (0.4): recording, notes, action points. Whether Meetings lives in Calendar is the 0.4
  spec's question (UX.md).
- Microsoft and other calendar providers; Linux and Windows windows (the queries are portable).

## Pre-mortem

"It is three months later and the Calendar section failed. Why?"

| Why | What prevents it |
| --- | --- |
| Opening Calendar was slow because it waited for Google | Cache only on open (R-12), 100 ms (AC-12) |
| Browsing months back and forward filled the Mac or the quota | Fetched ranges live only while shown (R-14); one call per range stopped on (R-15, AC-6) |
| A failed fetch showed an empty week and the user booked over a meeting | Failures say so with the account (R-16, AC-7) |
| Home kept a timer or fetched weeks in memory after closing | R-14, R-22, AC-4, AC-12 |
| The week grid was cramped or slow on a busy week | Overlaps side by side, all-day and tasks in a strip, a measured range read (R-3, R-23) |
| An event was added twice, or at the wrong time | One write, never retried; Rust resolves the time and the card shows it (R-25, R-28, AC-13, AC-15) |
| An event was added without the user seeing it | Same gate, preview and Enter as tickets, no second path (R-28, AC-15, AC-18) |
| HyperMe sent an invitation to someone by mistake | No guests field and no attendees sent (R-27, CAL-6, AC-15) |
| The write scope, asked of everyone, let HyperMe change or delete events | Narrowest scope, full scope forbidden (R-32); update, answer and delete forbidden by the preset, whatever a switch says (R-34, AC-17); writes only through the built-in plan (R-24); the Privacy text says so (R-35a) |
| An old account was taken as allowed to add events and the write failed after ↵ | Both the saved feature and the granted scope are needed (R-33, AC-17) |
| Existing users were signed out to add the scope | No forced sign-in; a line on the row and the card (R-33) |
| The user lost trust after a signed-out week showed an empty calendar | Cached events stay with a banner (R-21, AC-8) |

## Decisions

| ID | Decision | Chosen | Rejected and why | Who |
| --- | --- | --- | --- | --- |
| CAL-1 | Views | Week (time grid) and Day (see D-6), with a current-time line, copying Google Calendar | List and board; board by day, by state or by calendar | Owner, 1 December 2026: "Let's mimic what google Calendar does… week view and day (list) view… basically the same as Google Calendar" |
| CAL-2 | Tasks and meetings | Tasks by day, no tie to meetings | A task "for" a meeting; every meeting as a task | Owner, 1 December 2026, after `CLAUDE.md` "Notes and contexts" (27 November 2026) |
| CAL-3 | Range | Any day or week, back and forward, fetched when shown, kept only while shown | Up to 4 weeks ahead; 30 days kept on the Mac; 7 days only | Owner, 1 December 2026: "Copy google Calendar"; budget rule kept by the coordinator |
| CAL-4 | Without Google | Calendar shows, with a connect line and the tasks | Hidden until connected | Owner, 1 December 2026 |
| CAL-5 | Write permission | Asked at sign-in for everyone with the calendar on, while 0.3 is on | A separate switch per account, off by default | Owner, 1 December 2026 |
| CAL-6 | Guests | None in 0.3 | Names on the card, invitations sent by Google | Owner, 1 December 2026 |
| CAL-7 | Length when not said | 30 minutes | 1 hour; ask each time | Owner, 1 December 2026 |
| CAL-8 | Account when not said | "Default for events" in Settings | Ask on the card each time | Owner, 1 December 2026 |
| D-1 | One spec or two | One spec, two parts, separate slices | Two specs: B's card needs A's reads | This spec |
| D-2 | Where the view choice is kept | Rust side, with the window's size and place | Web storage: forbidden for Home (spec 98 R-24) | This spec |
| D-3 | Keys | D, W, T, J, K and arrows, as Google Calendar's keyboard shortcuts (from memory, unverified); ⌘1 to ⌘7 stay the sections | ⌘-number view keys: taken by the sidebar (spec 98 R-5) | This spec |
| D-4 | Undo of an added event | None in HyperMe; Open, then delete in Google Calendar | `/mcp/v1` for `delete_event`: it also allows deleting any event | This spec |
| D-5 | Confirm path | The ticket path in `voice_commands.rs` (`gate`, `Preview`, `Confirmer`, `WRITE_LIMIT`) | A calendar-specific path: two paths to review for every outside write | Coordinator's brief, 0.3 plan |
| D-6 | Day view shape | A one-column hour grid, as Google Calendar's day view; the day's all-day events and tasks without a time in a strip above the hours | A list, from his first words "day (list) view" | Owner, 2 December 2026: "Hour grid like Google"; the strip is this spec's choice |
| D-7 | Who may call Calendar's write tools | Only the built-in event plan, which needs the gate's Confirm; update, answer and delete forbidden by the preset | Google's tools offered to the router as connector tools: the schema has attendees, and a switch could turn delete on | Coordinator's review, 2 December 2026 |
| D-8 | Which accounts may add events | Saved write feature (off by default) and the write scope among the scopes Google granted | Saved switches only: an empty list means the defaults and would count an old account as allowed | Coordinator's review, 2 December 2026 |
| D-9 | When "open on Calendar" is measured (AC-12) | Settled: 10 s after the last move | 3 s after the last move: while weeks change, WebKit holds a second copy of the redrawn grid and frees it a few seconds later, so the reading depends on timing, not on what the page keeps (#478, `docs/results/2026-12-04-calendar-measure.md`) | Owner, 4 December 2026 |
| D-10 | How much of the day the grid shows | A 10-hour window: 3 hours before now to 7 after on today, 08:00 to 18:00 on other days; shifted an hour at a time; hidden items counted at the edges | The whole 24 hours in a scroller, as Google Calendar: #478 found it was most of the page's memory. Note: he asked for the window to shift with ↑/↓ or by scrolling at the edge; R-3c lets a scroll anywhere over the grid shift it, since nothing else there scrolls | Owner, 4 December 2026: "showing ... a sliding window of two hours earlier, three hours earlier and the upcoming five, six hours, seven is enough. I don't think we need to present everything"; he chose this shape |
| D-11 | The memory limit after a 20-week walk (AC-12), amending D-9 for that reading | Under 160 MB, read 30 s after the last move; on opening still under 130 MB, 10 s after ⌘7; closing frees everything, no growth over five cycles | 130 MB at 10 s: after a walk WebKit keeps memory the page no longer uses (31 to 57 MB) while the page is idle, and frees it only when Home closes; graphics drain within 20 s (#478, `docs/results/2026-12-04-calendar-measure.md`) | Owner, 4 December 2026: "Allow 160 MB + investigate"; the investigation is #499 |

## Questions for the owner

CAL-1 to CAL-8 and D-6 are answered (Decisions above). None is open: the revised spec waits for
the owner's approval.
