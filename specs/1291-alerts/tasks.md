# Slices: alerts and "Remind me later"

Spec: [spec.md](spec.md), whose section 9 lists the eight slices, their criteria and what each waits
for. Slices 1 to 5, 6a, the offline part of 6b, 7 and 8 are planned here; each later one is planned when it is next.

**Slice 1a is built on `feat/1291-rig-clock`, on top of spec 1276's quiet part**
(`feat/1276-hyper-rules`), and merges after it. **1b is built on `feat/1291-alert-at-the-hour`**, on
top of 1a (24 December 2026); its E2E tests have not run on a Mac yet. Read against `master` at 79b41cb;
code is named by function, since lines move.

## Slice 1: an alert at the hour, and one for a to-do set late

**Done means:** AC-1 to AC-5 pass on a machine. The costly failure to tell the reviewers: a to-do
that speaks again after it was answered, or one that never speaks.

**What stays as today until slice 2:** one card per moment (a newer card replaces an older one,
which leaves its mark), and what a dictation, the panel or a Draft does to a card. So in this slice
a moment that was refused, held and then dropped, or cut short is let go with its mark. Left open it would
come up at some later, odd time.

### Two pull requests

| # | What | Why apart |
| --- | --- | --- |
| 1a | The rig's clock, `POST /rig/clock/<ms>`, and a task store that fails, `POST /rig/task-store-fault/<on\|off>` | only in the rig build; the tests of 1b need them |
| 1b | The rows, the planning, the scheduler, the card | one behaviour: no half of it can ship alone |

### Files

**1a**

- `app/src-tauri/src/rig.rs`: the route, beside `/rig/clock-ahead/`, which stays (it moves only the
  runtime's wall clock, and `panel_rereads_after_a_sleep` needs that). It also sends the wake event,
  through the one presence stream that spec 1276 makes the scheduler and Hyper share.
- The second route, in `rig.rs` beside `/rig/todo-read-fault/` (which fails only the quick panel's
  reads): while it is on, every read and write of the task store fails, planning's among them.
- `app/src-tauri/src/tasks/` (`mod.rs`, `commands.rs`, `runner.rs`, `sheet.rs`, `server.rs`): one
  clock for the app in place of the direct `UtcDateTime::now()` and `MacClock` calls, and the same
  clock given to the scheduler. Outside the rig build it is `MacClock`, unchanged.
- `app/src-tauri/src/runtime.rs`: `unix_ms` and `rise_held` read that clock too.
- `app/src-tauri/tests/release_build.rs` and `scripts/release-symbols.sh`: neither route is in a
  release build. The script knows the app's `rig` module by name; whatever the fault needs outside
  that module (in `hyperme-platform`, say) is added to its list, with a case in its test.

**1b**

- `crates/hyperme-core/src/alerts.rs` (new, pure): `wanted`, `reconcile`, and the part of `view` that
  picks the next moment. *Ahead*, *on time* and *join* only.
- `crates/hyperme-core/src/sync.rs`: `local_midnight` becomes local day and time to instant, used by
  both. A time the clock skips or repeats gets a test. The meetings read is every cached one, not
  one day's.
- `crates/hyperme-core/src/scheduler.rs`: the timer is set for the next open row; `due` no longer
  drops a late moment. **The call that plans again on wake:** `Scheduler::event`, on `Woke`,
  `ClockChanged` and `ZoneChanged`, calls a new `Runner::plan_alerts` before `recompute`. Today
  nothing there plans: `recompute` sets only the jobs' times, and `plan_nudges` runs at start,
  after a job and after an edit. `plan_alerts` returns the open moments, and `Command::PlanAlerts`
  replaces `SetNudges`: `plan_nudges` only asks for a plan, so the scheduler alone writes its list.
- `crates/hyperme-platform/src/task_store.rs`: table `alert` in the next free migration (16 today;
  look again before merging), and reconcile in one transaction with the write that caused it: add,
  done, drop, move, undo, and the sync's writes. Closed rows go after 30 days.
- `app/src-tauri/src/tasks/nudges.rs`: `nudges_for` and its `due_at` go; the card's words stay, plus
  those of *on time*. The new `Alerts` plans from the open to-dos and every cached meeting. It keeps in
  memory the last plan **and the to-dos and meetings it was made from**: the rows hold no titles, so
  with the store failing the card takes its words from there. A store that fails from the start has
  nothing to say, and planning tries again at the next event.
- `app/src-tauri/src/tasks/runner.rs`: `plan_alerts`; the `Nudge` job finds its card by the moment's
  key, in the store or, when that fails, in what `Alerts` kept.
- `app/src-tauri/src/pill.rs` and `runtime.rs`: `OwnCard::nudge` takes the key; `own_left` and
  `own_answered` say how the card left (pressed, ran out, cut short) and with which key, so that
  row is closed. The mark's kinds do not change.
- `docs/UX.md` ("Alerts") and `docs/themes/tasks-home.md`.

### Tests first, each seen red

In this order; each cites its `AC-n`.

1. `alerts::no_time_no_alert` (AC-5), then `alerts::planned_late` (AC-2, AC-4).
2. `alerts::keeps_the_local_hour`, `alerts::planning_twice_changes_nothing` (AC-3), and in
   `crates/hyperme-core/tests/scheduler.rs` that a wake, a clock change and a zone change each call
   `plan_alerts` (AC-3).
3. `alerts::undo_plans_again`, `alerts::a_meeting_that_moves` (AC-5).
4. `task_store::alert_migration_raises_nothing_old` (AC-4), on a store of the version before.
5. The E2E tests below. AC-1 and AC-2 fail on today's app, which is the proof of the two faults.

**Tests that change:** `nudges_come_two_minutes_before_meetings_and_ten_before_due_times` in
`tasks/tests.rs` (its subject goes; its cases move to `alerts`), and
`a_nudge_missed_asleep_shows_only_while_still_useful` and the held-while-paused test in
`crates/hyperme-core/tests/scheduler.rs` (a late moment is no longer dropped by the scheduler; the
row's `until` decides).
`a_nudge_card_says_what_and_when`, `the_nudge_job_shows_its_card`, the `OwnCard` tests in `pill.rs`
and the upgrade fixtures (`upgrade_fixtures.rs`) must stay green, with only the key's new form.

### The machine check

In `scripts/rig-e2e-lib.sh`, run by `e2e.yml` on the hosted Mac, with invented to-dos and the clock
of 1a, so no test waits for real minutes. Each reads the words of the card.

| Test | What it does |
| --- | --- |
| `todo_alerts_ahead_and_on_time` (AC-1) | due in 20 min: nothing at 9 min, the card at 10, left alone, the card again at 20, nothing at 40. Again with ↵ at the first, and with Esc: nothing at 20 |
| `todo_set_late_alerts_on_time` (AC-2) | due in 5 min: nothing at once, one card at 5 |
| `closed_todo_takes_its_alert` (AC-5) | done with its card up: the card goes, and nothing comes at the hour |
| `alert_without_the_store` (AC-5) | a to-do is planned, then the store is made to fail (1a) and the clock moved: the card still rises with the to-do's title and time, and Diagnostics has its line |

- `panel_holds_cards` seeds a to-do due ten minutes after its first alert, so it now has a second
  one. Check that it does not come up in a later test of the `cards` start.
- `e2e.yml` runs on the paths it lists: check that these files are among them.

### Gates

- Two independent reviews of 1b (it decides which card holds ↵ and Esc) and one of 1a.
- The design pass, on machine-made images of the *on time* card, whose words are new.
- The verifier against AC-1 to AC-5. No step for the owner is expected.

### Before starting

- Spec 1276's quiet part is on `master` (above). It changes how `tasks::start` gets its presence
  events, so read `tasks/mod.rs`, `runtime.rs` and `presence.rs` again. Its later slices edit
  `runtime.rs` and `pill.rs` too: one writer at a time, and the coordinator says who.
- Out of this slice: the Later choices, the list below the line, Google's reminders, one alert for
  several, and anything missed while locked or away (slices 2 to 6).

## Slice 2: nothing is lost

Three pull requests, each of use without the next. Only 2a is planned in detail.

| # | What | Criteria | Waits for |
| --- | --- | --- | --- |
| 2a | Syncs run beside the scheduler's loop, and one that never ends is ended | the slow-server clause of AC-6 | 1b |
| 2b | The pure rules: `alerts::view`, which moments are one alert, what a press answers, each moment's 60 seconds | the `alerts::` checks of AC-6, AC-8 and AC-34 | 1b |
| 2c | The app shows that view: `runtime.rs`, `pill.rs`, the morning card, away and nobody there, `POST /rig/presence/<event>` | the rest of AC-6 to AC-11, AC-34, AC-35 | 2b, and the native panel's pull requests and spec 1276's quiet part on `master`: they edit the same files |

### 2a, built on `feat/1291-syncs-beside-the-loop` (24 December 2026)

Before it, the loop awaited each sync, and the calls to a server have no limit of their own: a server
that took a call and never answered stopped every alert, the morning card and the roll-over until
HyperMe was opened again.

- `crates/hyperme-core/src/scheduler.rs`: `Runner::sync` gives the reading of the server, which the
  loop waits for beside its commands, events and timer; `Runner::synced` shows what it brought, in
  the loop, so the scheduler stays the one writer of its table. One sync at a time, in the order
  asked. One asked for while it runs itself runs once more after. After `SYNC_LIMIT` (5 minutes) it
  counts as failed, and the next runs. A sleep or a change of the clock in the middle of one stops
  it and is no failure: it runs again at once, or on the unlock if the Mac is locked.
- `app/src-tauri/src/tasks/runner.rs`: the reading is a task of its own, since a Keychain question
  blocks its thread. One stopped while it blocks goes on to its end, and the next waits for it.
- The check: `e2e::a_slow_sync_does_not_hold_alerts`, in the start `slow`, whose calendar answers after
  25 seconds. It has not run on a Mac yet.

### 2c, in two pull requests

**2c-i, built on `feat/1291-missed-alerts` (25 December 2026): one alert that is never lost.** Before it, a
reminder came and showed nothing (its card had no words), and a card refused during a dictation, or up for
its minute under a locked screen, was let go for good.

- `crates/hyperme-core/src/alerts/speaker.rs`: `Speaker::say` decides what is up, what is let go, what is
  marked, whether it takes clicks only, and when to ask again. `words.rs`: what the alert says (R-10).
- `app/src-tauri/src/tasks/mod.rs`, `keep_the_alert`: the one task that asks it, woken by
  `alerts_changed()` (a plan, a moment that comes, the lock and the lid, the panel, a dictation) and by its
  own wait only while an alert is up, or while one waits for a work of Hyper's to end.
  `runtime::say_alert` reads what is on the panel and does what it says.
- An alert is never in the queue of held cards. Its moments stay open in the store until they are answered or
  have had their minute, so a quit or a crash loses none.
- `POST /rig/presence/<event>` (`rig/clock.rs`): the lock, the lid and an empty room, told to the app alone.
- Checks: `crates/hyperme-core/tests/alert_speaker.rs`, `app/src-tauri/src/tasks/tests.rs`, and in the start
  `cards`: `missed_alerts_come_back_as_one`, `a_missed_reminder_comes_back`, `alert_waits_for_someone`,
  `everything_held_rises_as_one`, `alert_time_adds_up`. They have not run on a Mac yet.
- The button that closes an alert answers it as Esc does. It said Later until slice 4, and says Close since.

**2c-ii, built on `feat/1291-alerts-give-way` (25 December 2026): what gives way, and what comes back.**
Nothing of it has been compiled or run on a Mac yet, but for the rules in `hyperme-core`.

- A meeting has one mark, and joining it takes the mark away, whichever of its moments lit it (#1532).
- An edit's text left alone for 2 minutes gives its place to the alert, and a Draft to a *join* (R-6). Each is
  back after it as it was, with no keys. `Speaker::say` says when to ask again, so nothing polls.
- The morning card is the alert of the to-dos on it (R-12, AC-9): the ones that wait come first, they have
  their minute there, a meeting takes its place, and it is back after with what was left of that minute.
- Dragging Hyper counts as busy: the time stops and nothing new rises.
- AC-34's rule, `idle_reads_nothing` in `crates/hyperme-core/tests/scheduler.rs`.
- End to end, in the start `cards`: `a_mixed_alert`, `alerts_at_once`, `a_joining_moment_takes_no_old_press`,
  `alert_answers_the_first_key`, `keys_after_a_dictation`, `an_alert_outlives_a_restart` and
  `morning_card_counts_as_the_alert`; in a new start, `giveway`: `an_alert_never_covers_an_answer` and
  `a_join_passes_a_draft_and_no_word_is_lost`. In the start `slow`: `a_redraw_of_home_keeps_the_alert`, where
  a calendar sync redraws an open Home while an alert is up (AC-6, R-9). Live: `first_key_goes_to_the_app` and
  `enter_after_a_dictation_goes_to_the_app`.
- For them, in `rig/clock.rs`: `POST /rig/untouched/<s>`, so no test waits 2 minutes, and
  `POST /rig/card-return/<keep|send>`, a late ↵ for a card that has changed.

Readings taken where the spec left a choice open:

- What counts as a touch is a key, a click, or the pointer on the card while somebody uses the Mac. The
  2 minutes start again when the user answered the alert over a card or a Draft, and not when that alert
  was cut short or had its minute, nor when a Draft was parked by the quick panel: it gives its place
  again as soon as something waits.
- A card that goes by itself after 30 or 60 seconds (an answer, a preview, a fault) never reaches 2 minutes.
  It keeps its place, and the alert rises when it goes.
- A Draft that is being written or saved, or that failed, never gives way; nor does a second Draft while one
  is parked, or a second edited text while one waits.
- The morning card is the alert only of the to-dos it draws; one it only counts, or has no room for, keeps
  its own alert, and so does one that an update of the card takes off it.
  The answer to "what is on today?" looks the same and is an ordinary card.
- With such to-dos the card stays for their minute with somebody there, not for its usual time. Back after a
  meeting, it holds no keys.
- A morning card that comes while an alert names a meeting waits behind it. It takes the place of an alert of
  to-dos only.
- A morning card is late one minute after it could have risen: nothing in its place, no dictation, no drag,
  no panel, somebody at the Mac. A card left alone for 2 minutes counts as nothing in its place. Then it
  holds nothing back.
- An alert that rises after a drag keeps its keys: a drag is not a dictation.

Known and left, each rare:

- When its to-dos are all answered, or let go, while a meeting has its place, the morning card comes back and
  goes at once.
- When a dictation or a command takes the place while the morning card waits, the card is not shown again;
  its mark stays, and its to-dos alert by themselves.
- The text of an edit that gave way is kept in memory: quitting HyperMe then loses it, as it does on screen.
- A second edited text left open while a first one waits holds the alerts and the morning card back until the
  user closes it; what waits lights Hyper's mark.
- A Draft that finished out of sight more than 2 minutes ago can be covered by a *join* as soon as it first
  shows; it is back after it, whole.

Left for later, from the reviews:

- The wheel over a card, and VoiceOver on it, are not touches.
- A click carries no serial, as a key does (#545), so one meant for the card before acts on the next.
- A morning card that rises over an edit's text takes its place, and the text is not kept.
- An *ahead* moment on the morning card whose time comes: the *on-time* one waits until the card has gone.
- Reply on the morning card's mail answers its to-dos too. To decide: whether R-12's "its press" means that.
- A drag whose end is lost keeps alerts from rising until the next click or drag of Hyper.
- A workday with no unlock (the Mac left open overnight) has no morning card until 09:30, and its first
  reminder after 06:00 can be 60 seconds late.

**Left of slice 2:**

- The Mac: compiling, the tests of `app/src-tauri`, `pages::pill-card-touched`, the end to end and live checks.
- AC-10, on a Mac that really sleeps, and AC-34's idle measurement in `docs/results`.
- Parts of AC-9 and AC-11 have only a rule's test and no end to end one: a morning card a dictation held
  back, or that rose with nobody there, or was cut short; an alert over a Draft that was parked by the
  panel; a ticket's preview; and a drag.
- A live check of the real last input (`presence::last_input`) and of the lost-unlock guard
  (`native_bubble`'s `check_away`). The rig cannot reach them: a rig build reads a pretend hand and returns
  early from the guard. The missing piece is a switch that gives one start the real input and the real state
  of the lock, and, for the guard, a way to drop one unlock.

## Slice 3: Remind me later

Two pull requests, so the rules can be reviewed while the panel's files are busy. Neither ships before
2c: a reminder that came with the lid shut would never speak.

| # | What | Criteria | Waits for |
| --- | --- | --- | --- |
| 3a | Storage and rules: when a to-do comes back, which list it is in, which of its moments are planned, what clears a reminder, and the undo | AC-18, AC-19, the `alerts::` checks of AC-17 | 2b |
| 3b | What the user sees: the choices in Home and the quick panel, the thin line and the list below it, Bring back now, the marks, the lists read again when a reminder comes | AC-12 to AC-16, the E2E test of AC-17 | 2c and 3a |

### 3a, built on `feat/1291-put-off-storage` (24 December 2026)

Nothing in it can put a to-do off yet: no page, key or command calls `Task::put_off`.

- `crates/hyperme-core/src/tasks.rs`: `Reminder`; `Task::put_off` and `Task::bring_back` give the change
  to write, and `Task::before` what undoes it; `TaskUpdate::given_for` is what a day or a due time given
  by the user does to the reminder (R-23). `belongs_to`, `order_today` and `order_later` take the time.
- `crates/hyperme-core/src/alerts.rs`: the *reminder* moment, and what it silences (R-2, R-5).
  `follow_zone` keeps the local hour of one still ahead (R-15).
- `crates/hyperme-platform/src/task_store.rs`: `remind_at` and `remind_local` (migration 17, a number that
  may change: whoever merges second takes the next), `WANTED` with the same rule as `belongs_to`, and the
  reminder written again when a plan finds another zone.
- Two cases the spec did not name: **Keep** on a to-do that rolled over many days gives it a day, so it
  ends the reminder; and a mail or an issue that comes back after it was finished arrives as new, so it is
  not put off any more.
- A reminder answered near the due time answers the *on time* moment with it, there and then
  (`alerts::closes`, #1405), so a flight neither repeats that alert nor silences another.

### 3b, its rules, built on `feat/1291-later-choices` (24 December 2026)

The rest of 3b, below, uses them.

- `crates/hyperme-core/src/commands/remind.rs`: `read` (the words of R-21 and R-43, for the field and for
  slice 5's voice), `choices` (1 to 5 of R-20, each with its time) and `shown` (how a time is written).
- `crates/hyperme-core/src/commands/dates.rs`: a third reading, `Reminder`. Due times and events read as before.
- `read` says why it gave nothing: the words are not a time (`NotRead`), it is past (`Past`: the field says
  so), or there is no time in them (`Open`: the choices ask, R-44).
- Said here because the spec does not: "tomorrow afternoon" is 16:00 and "tomorrow evening" 20:00, as
  "this afternoon" and "tonight" are; "at 12" with no day, after noon, is midnight, the next one to come.
  Hours are written "09:00", as everywhere in the app, not "9:00" as in the spec's examples.
- From its review: twelve or a small hour said with "night" ("tonight at 12", "a la 1 de la noche"), and
  "12 de la mañana", are not guessed: `NotRead`. An hour written "05:30" is that hour, not 17:30.
- "0 At 16:00" is the alert's own (built in slice 4), and the hour of a day with none is 9:00 until slice 7, whose row sets it.

From the review of 3a, for 3b (what is still open of them is in the next section):

- `later_days` in `tasks/today.rs` still groups by day under the Later heading, and has no words for a
  to-do that comes back today.
- First #1345: an undo kept as JSON loses "there was no due time", so it could leave a put-off to-do with a
  due time it never had, and silent.
- Chat's day (`day_context` in `chat.rs`) still lists a put-off to-do under its day (R-34).
- On the morning card, a to-do that is back loses its "due 16:00" or "overdue" (`pill.rs`); Home keeps it.
- After a change of zone, the undo of an older command on a put-off to-do answers "Edited since", since the
  guard compares the instant.
- A reminder answered at 15:55 also silences a due time then changed to 16:03, as R-2 is written. Decide
  whether a due time just given should alert.

### 3b, what the user sees, built on `feat/1291-remind-me-later` (25 December 2026)

- `app/src-tauri/src/tasks/put_off.rs`: what `tasks_act` does with `remind` (a digit), `remind_words`,
  `remind_day`, `bring_back` and `put_back`, and `tasks_remind_choices`. One undo for each change, kept
  while the app runs; it is refused, "Edited since", when the to-do changed after it.
- Home: `TaskRow.svelte` (the choices in ⋯'s place, the field, a row below the line), `Today.svelte` (the
  list below the line), `lib/remind.ts` (⌘Z). Calendar's rows have it too.
- Quick panel: `panel_todo.rs`, `quick_panel.rs` and the Swift package. A to-do's row grows to show
  "Remind me later" and ⇧↵ opens it; the choices are a menu; "Pick a day and time" uses the ask box, whose
  own words come back after, with a small calendar. The model gains `back`, `remind` and `pick`
  ([interface](../1049-quick-panel-native/interface.md)).
- Today's numbers, the morning card and Chat's day leave out what is put off; a to-do that is back keeps
  its due mark on the morning card.
- Chosen here because the spec does not say: a day of the calendar is 9:00 at once; ⌘Z in Home takes back
  only what this menu did, the latest first; "n more" in the panel counts both parts of the list; Not now
  on a mail does not hide its reminder.
- Checks: `tasks/tests.rs`, `panel_todo.rs`, `quick_panel.rs`, `QuickPanelTests.swift`, the pages
  `home-today-remind-me-later` and `today with put-off to-dos`, and in the start `cards`:
  `put_off_from_home`, `put_off_to_a_chosen_day`, `put_off_from_the_panel`, `put_off_below_the_line`,
  `put_off_comes_back_once`, `a_due_time_by_voice_brings_it_back`. The Rust, the Swift and the E2E tests
  have not run yet.
- **Open until a night run is green:** `live::panel_remind_keys`, the menu and the field with real keys. The
  E2E tests press the menu through accessibility. A real click on a day of the small calendar has no check:
  the calendar sits inside a menu, and where its days are on screen is not known until a Mac has shown it.
- Left: the approved images (`today-put-off`, `panel-todo-put-off`), made on a hosted Mac; by voice (slice 5).
- Known and left, rare: after a change of zone ⌘Z may say "Edited since"; a reminder answered at 15:55 also
  silences a due time then changed to 16:03; the undo does not outlive a restart of the app.
- To do later, from its reviews:
  - Holding ↵ on a row below the line in the panel can pick Bring back now by the key's own repeat.
  - Home's ⌘Z, after a later put-off of the same to-do in the panel, undoes the panel's first.
- A sync, the roll-over or a voice command redraws an open Home from scratch, so what is being typed there is lost,
  as before this slice. The alert that is up stays (`today-redrawn`), and so does Hyper's mark for a card nobody
  saw (since #1293).

## Slice 4: Later on the alert itself

Built on `feat/1291-later-on-the-alert` (25 December 2026), AC-20 to AC-22. Nothing of it has been compiled,
formatted by `cargo fmt` or run yet.

- `alerts/view.rs`: `only_ahead`, when "0 At 16:00" is offered, and `Conditions::choosing`: while the choices
  are open the alert's time stops and nothing joins it.
- `tasks/put_off.rs`: `put_off` and `put_back` take several to-dos, all or none, in the one transaction an
  undo already had (`TaskStore::revert`). `alert_choices` adds 0 and 6 to slice 3's five.
- `card_keys`: the digit 0, and a click that is told to the card and still goes where it was going.
- `pill.rs`, `runtime.rs`: the card names its to-dos and a click sends them back, so a Later pressed on one
  alert puts off only what that card showed and the alert still has. The Done card is the voice commands'.
- `quick_panel.rs`, `panel_todo.rs`: the field of slice 3 for one or several to-dos; the panel opens with it.
- Checks: `alerts.rs` and `alert_speaker.rs` in `crates/hyperme-core/tests`, `card_keys`, `pill.rs`,
  `panel_todo.rs`, `quick_panel.rs`, `tasks/tests.rs`, the page `pill-alert-later`; in the start `cards`:
  `later_on_an_alert`, `pick_a_day_from_an_alert`, `later_at_its_time`, `later_on_several`, `later_done_card`,
  by clicks, since that run holds no keys. **Open until a night run is green:** `live::digits_reach_the_app`,
  the real ⌘K, digits, letter and Esc, and with a real mouse `live::click_on_a_choice_puts_off` and
  `live::click_elsewhere_closes_the_choices`. A runner has one screen: two of different scales are checked
  by `the_pointer_and_the_window_compare_in_points` in `sheet_panel.rs` only.
- AC-6's "Later then puts off the to-dos and the running meeting stays" is in `later_on_several` and
  `later_done_card`, not in `a_mixed_alert`: its to-dos would alert again inside the tests after it.

Readings taken where the spec left a choice open:

- ⌘Z brings the to-dos back as they were and does not raise their alert again: their moments have passed
  (AC-17). Only a meeting that was up comes back.
- 0 changes nothing in the to-do, so there is no Done card and no ⌘Z.
- The Done card is #1361's: 10 seconds, and again in full after a dictation. A meeting that waits behind it
  does not make it leave sooner: #1361's AC-5 names the dictation's own message and a parked Draft, and here the
  meeting is back after both (AC-22), so the click on Undo is still there after the dictation.
- After any other key, or a click elsewhere, the alert takes clicks only until it leaves (R-13). After Esc or
  the 15 seconds it holds its keys anew.
- ⌘K with the choices open does nothing. A choice that arrives just after they closed still counts; a second
  one before the card has changed does nothing.
- A to-do finished while its alert was up is left out of a Later on several. If one of them changes during
  the Done card, ⌘Z changes none and says so.
- 6 with no native panel closes the choices, leaves the alert up and opens Home's Today, which lets nothing go.
  With a dictation just begun, or every to-do finished, it does nothing.
- In the panel opened by 6, going to another tab and back to To do is a look at it, and lets the alert go (R-9).
- With several to-dos the Done card names them in one line, as the alert does.
- Every alert's Esc button says Close, also on those with no to-do, and so does the morning card's: it only
  closes, and the card does not come back that day. The day's answer ("Today") is that same card. By default;
  the owner may veto it.
- With the choices open, a dictation leaves them on screen, by clicks only. A choice clicked then puts the
  to-dos off, and its card shows after the dictation, as information, with no Undo.
- ⌘Z after a to-do's first time has passed brings it back as it was, with no alert (R-14).
- A click on a choice in the first half second after the choices open does nothing: it is the second of a
  double click on Later. A key counts at once.
- If the day's count or the read for the undo fails after the to-dos were written, the card still says they
  were put off, and Diagnostics has the failure.

Known and left, each rare:

- An alert that holds no keys does not hear a click elsewhere: its choices close after the 15 seconds.
- ⌘K or a digit held down past the change of card can reach the app in front, and a digit held so leaves the
  Done card on clicks only. Counting its repeats as no typing would let a card take the user's next ↵.
- The times shown beside the choices are those of when they opened; the to-do is put off from the press.
- When the alert takes clicks only, the digits still show on the choices.
- To a screen reader an alert's card is named "Morning card".
- To do: approved images that change with the word Close, and need approving again, made on a hosted Mac:
  `pill-permission-card-*`, `pill-card`, `pill-card-mail`, `pill-card-mail-off` and `pill-day-mail-off`, light
  and dark.

## Slice 5: by voice

Built on `feat/1291-voice-reminders`, on top of slice 4 (AC-23 to AC-26, and the voice part of AC-17, whose
test came with slice 3).

The costly failures to tell the reviewers: a reminder for the wrong time or on the wrong to-do without saying
so; a command that worked before read as a reminder; a to-do that disappears.

**What is already there and is only used:** the reader of R-43 and its table of phrases (`commands/remind.rs`,
`Reading::Reminder`; AC-25's first half), `Task::put_off`, the "which one?" card, the Done card and its undo.

1. The tools: `add_tasks` and `update_task` gain `remind` and `remind_iso` (the words, and the model's value, as
   `due` has), and the `task` of `update_task` may be `it`. The tasks row gains "recuérdamelo" and its forms,
   which "recuérdame" does not match.
2. `task_actions::plan` reads the reminder, and asks what is not clear: which to-do, then when. `apply` writes
   it with `Task::put_off`.
3. `tasks/it.rs`: what "it" is, in R-42's order, from what the app saw: the alert, and what was said.
4. The card says the time: "Put off to 17:00", or "Call Ana · reminder Thu 3 Dec, 09:00" for a new to-do.
5. Voice commands use the app's clock, as the to-dos do, so that a test can move it.
6. AC-26's 40 phrases and what runs them inside Groq's free plan (`flowbench --commands --free-plan`), not run:
   the owner starts it.

Readings taken where the spec left a choice open:

- With "remind me" ("recuérdame", "que no se me olvide", "set a reminder" and the like) a time the model
  puts as the due time or the day is still the reminder (R-40), unless the words before it say it is a deadline
  ("due Friday", "by Friday", "para el viernes"). Without them nothing is a reminder, whatever the model
  says: its `remind` is then read as a day or a due time, as before.
- The words are read by HyperMe. Only words it cannot read take the model's value, as due dates do, and the card
  shows the time. A time already past, or words that were not said, open the choices.
- **Every time in a "remind me" command is accounted for**: it is the reminder, it is the due date, or it is a part
  of the to-do's name. HyperMe works out what it would save, takes those words out of the command, and if
  anything that looks like a time is left, or the time saved is only a part of one, it asks when. This runs
  whatever the model filled. A needless question costs less than a wrong hour.
- With no time from the model, one to-do and one clear time in the words, that time is the reminder. "Remind me to
  prepare Thursday's demo" asks, because Thursday may be either; "remind me tomorrow to prepare Thursday's
  demo" does not.
- A day and an hour in two fields are one time, wherever they were said. "Remind me by Friday" is due on
  Friday, with no reminder. A deadline word counts only right before the date, or with an article or "on"
  between: "para cenar mañana" is no deadline.
- With several to-dos and a time left over, it asks for each. With a time on one of them only, it asks for
  those with neither a reminder nor a due date.
- When a deadline's hour could be two ("para las 5", "para las 8") the model's value decides, or it asks. After "recordatorio",
  "para" is the reminder's.
- A repetition or two times in the words of one reminder ("every Monday", "at 5 or 6") asks.
- "It" is never a to-do of the morning card: that card draws more than those whose time has come, so after it "it" is
  the last one by voice, or a question. A to-do done meanwhile is not "it" either.
- A second click within half a second of a choice card showing does nothing, as on Later.
- "Later" with a to-do that is not on the list yet asks first, and adds it with the answer. Esc adds nothing.
- The card has the choices 1 to 5. "Pick a day and time" is not there: a to-do that is not saved yet has nothing
  for that field to open on, and the user can say the time.
- "Remind me of the budget" with no time asks too; "remind me to call Ana" with no time adds the to-do, as before.
- "It" with more than three to-dos to choose from says so and asks for a name, as any name that fits too many.
- "The one added or changed by voice" is one only when it is the only one in the 5 minutes; with two, it asks.
  One finished by voice is not "it".
- "It" means a to-do only in a reminder. "Move it to Monday" and "done with it" are as before.
- "Remind me of the budget" with no such to-do says that no task matches and adds none, as any other change.
  When the model calls it a new to-do, as Haiku 5.5 does (AC-26), the app looks at the list itself. Only "remind me
  of the X" ("recuérdame lo del X") and one time, with a to-do on the list that is X or one word and X ("Review the
  budget"), is that to-do; two or three that fit are asked; anything else is added, as before
  (`task_actions::known`). A name with more words ("Review the yearly budget") is added too: better one to-do twice
  than the wrong one put off.
- The day's count of moved to-dos does not count those put off by voice, as it does not count a day given by voice.
- Offline nothing changes: the words are saved as a to-do, with "Check the date".

**Known and left:**

- Nothing here has been compiled or run: the unit tests, the E2E tests `remind_me_by_voice`,
  `remind_me_of_it` and `later_with_no_time_asks` (start `cards`) and AC-26's run wait for a Mac.
- With "remind me", a word of time that is not one ("the 3rd draft", "may", "the Monday report") asks when.
- A second time in a to-do's title with no "of" ("de") before it asks, and so does "book a 2 hour meeting".
- "Daily at 9" asks only when the model takes "daily" with the hour; else it is one reminder.
- "A week from Monday", "an hour from now" and "two days from now" ask, and so do "llegar más tarde", "a las 5 y
  que compre leche" and "tomorrow call Ana, and after that send the report".
- "A las 5 y 7" asks only when the model leaves the 7 out; else its value stands.
- "After lunch" and "after the meeting" are not seen as a time: the to-do is added with no reminder and no question.
- The hour of a day given with none is `DayRules::no_hour`, for a day picked, typed or said (slice 7).

## Slice 6: meetings with Google's reminders

Two parts. The first needs no Mac; the second is what a person sees.

| # | What | Criteria | Waits for |
| --- | --- | --- | --- |
| 6a | Reading the reminders, keeping them, the moments and what an alert shows of them | the `alerts::` checks of AC-27 and AC-28 | 3a, which it is built on |
| 6b | One real answer of the test account, the card's words, the machine check | AC-29 and the E2E test of AC-27 | 6a; 2b for one alert with several |

### 6a, built on `feat/1291-calendar-reminders` (24 December 2026)

**What Google documents** (read 24 December 2026). HyperMe reads the calendar with the `list_events`
tool of Google's calendar server, not with the Calendar API, and the two differ:

- The tool, [`list_events`](https://developers.google.com/workspace/calendar/api/v3/reference/mcp/tools_list/list_events):
  `defaultReminders` (`method`, `minutes`) beside `events`; on each event `useDefaultReminders`,
  `overrideReminders` (the same shape), `eventType` (`FOCUS_TIME`, `OUT_OF_OFFICE`, `WORKING_LOCATION`,
  `BIRTHDAY`, ...) and, on an attendee, `self` and `responseStatus`. "If false and overrideReminders is
  empty, the event has no reminders." With no `eventType` asked for, it leaves out working locations and
  birthdays by itself.
- The API, [`Event`](https://developers.google.com/workspace/calendar/api/v3/reference/events) and
  [`events.list`](https://developers.google.com/workspace/calendar/api/v3/reference/events/list):
  `reminders.useDefault`, `reminders.overrides[]`, 5 at most, 0 to 40320 minutes. Not what HyperMe reads.

**Whether the real answer carries them is not proven.** HyperMe sends only `startTime`, `endTime`,
`pageSize` and `pageToken`; it asks for no fields, so nothing it sends leaves the reminders out. Until now it
dropped them. A real `get_event` had `useDefaultReminders`; nobody has looked for them in a real `list_events`.
If they are missing, everything stays as today: the join alert alone (R-53).

**Built**

- `crates/hyperme-core/presets/google.toml` and `sync.rs`: an event's `popups` (minutes, pop-ups only, 7 days at
  most, each once), `response` and `kind`. An event that uses the defaults gets those of its page.
- `alerts.rs`: a moment at each pop-up more than 5 minutes ahead, until the moment to join. Its key is
  `meeting:<start>:calendar:<minutes>:<account>:<id>`. `meetings_ahead` leaves out what R-52 names. One meeting in
  two accounts speaks at the reminders of both.
- `alerts/view.rs`: only a *join* gives ↵ its Join (R-8), a meeting with two reminders waiting is named once, and
  only a *join* passes a Draft (R-6): `May::Joins`.
- `task_store.rs`: `popups`, `response` and `kind` on `events`, in migration 18. **The number is provisional:
  whoever merges second takes the next.** `popups` is null when Google did not say and empty for none.

**Decided by the spec:** a sync answer without the fields replaces what was known, so the open calendar moments
go and the join stays (R-53). A day Google withholds keeps its cached events whole, reminders too.

**Not compiled here:** `hyperme-app`. Only three literals in its tests changed, by reading: `Event` in
`app/src-tauri/src/calendar.rs` and in `tasks/tests.rs`, and `Meeting` in `tasks/tests.rs`.

### 6b, still to do

1. First, one real `list_events` answer of the test account, with a default reminder and an event of its own
   (AC-29): `examples/test_account.rs check` asserts it, and `docs/results/` records it. The committed shape
   (`tests/fixtures/live-shapes/list_events.json`) gains the new keys from that run.
2. Done in 2c-i: a calendar moment shows its meeting, with Open Today and never Join.
3. Written with slice 7: the stand-in's events (`crates/hyperme-standin/src/google.rs`) get reminders, and
   `e2e::calendar_reminder_alerts` is written on them.
4. Written with slice 7: its Meetings row (R-62): `wanted` leaves the calendar moments, or all of a meeting's, out. The
   store keeps every pop-up, those of 5 minutes or less too, so a setting needs no new sync.

Each its own issue, rare and with little harm (the join alert still comes):

- An event just made by voice has no reminders until the next sync, since the answer to `create_event` has
  no defaults.
- A reminder exactly 7 days ahead of an event just after midnight can be read too late, and is let go.

## Slice 7: Settings and the pause

On `feat/1291-alert-settings`, on top of slice 4. AC-30, AC-31, and with item 3 of 6b the end-to-end part of
AC-27.

| # | What | Where |
| --- | --- | --- |
| 7a | The rules of the two rows: how long before a to-do's time, and which of a meeting's moments | `alerts.rs` (`Rules`), read by `wanted` and `closes`; the store holds them, so every write plans by the same ones |
| 7b | `[alerts]` in `config.toml`: `todos`, `meetings`, `no_hour` | `config/sections.rs`, `default-config.toml` |
| 7c | The pause: its rule, its end kept in the store, what waits for it | `alerts.rs` (`paused`), `task_store.rs` (table `alert_pause`), `scheduler.rs`, `tasks/nudges.rs` |
| 7d | The menu's line, and what else rises on its own | `main.rs`, `runtime.rs`, `tasks/mod.rs` |
| 7e | The Alerts group | `settings/Alerts.svelte`, in General |
| 7f | The stand-in's reminders and the three E2E tests, in a commit of their own | `scripts/`, `hyperme-standin` |

Readings taken where the spec leaves a choice open:

- **A value HyperMe cannot read counts as that row's default**, and Settings shows the default. Everywhere else in
  the file a bad value refuses the whole file, which turns daily tasks off and with them every alert. For the
  same reason a misspelt key in `[alerts]` does not refuse the file either. Both are lines in Settings, Setup.
- **R-62's "Meetings" row reads "Meeting alerts"**, since Settings gets a Meetings group of its own, and its first
  choice "As in Google Calendar, and 2 minutes before", which is what it does. The value is still `calendar`.
- **A new lead moves the moment still open**; with the new time already past, it speaks at once. What was answered
  or let go stays so (R-16).
- **Off takes the open moments away.** On again, those still to come are back; one whose time passed
  meanwhile is let go (R-14).
- With the first row off or "At the time", a reminder answered just before the due time silences nothing (R-5).
- **The pause holds** the alerts, the morning card, and the notices of a job that failed or a server that needs an
  OK. A missing permission still shows: without it dictation does not work, and dictation is not paused.
- What the pause holds outlives a dictation or a card in the quick panel's place, which drop what the panel alone
  held. When it ends, a waiting alert shows first and the newest held card after it.
- **The menu's line does what it says**: "Resume alerts" pressed as the pause ends starts no other.
- During the pause the lists and Hyper's mark still follow what came; only the cards wait.
- An alert on screen goes when the pause starts, with its moments still open. A morning card already on screen stays
  until it is closed.
- **The pause ends at its hour whatever happens.** It also ends early if the Mac's clock is set back by more than
  five minutes, since its end would otherwise be further away than an hour.
- A pause that ends with the Mac locked leaves the morning card for the unlock.
- The group is in General, after the everyday rows. The third row offers whole hours from 06:00 to 12:00; another
  hour written in the file is kept and shown.

Written, and neither compiled nor run: no build was allowed on the Mac it was written on.

- The end-to-end checks: `alert_settings` in the start `cards`; `pause_alerts` in one of its own (`pause`), since
  a start has the Mac's clock and one set back ends a pause; `calendar_reminder_alerts` in another (`calendar`),
  whose seed is `rig/google/reminders.toml`. The test gives each event its time with `/rig/google/event`.
- **The stand-in's reminders are the documented shape, not a seen one.** They are in its answer only when a seed
  has them, so `fake_shapes_match_live` holds until AC-29's real answer is committed.
- To do: `settings-alerts` needs its approved images, and the other images of General may change; both from a
  hosted Mac.
- **"A day with no hour means" reaches every day given without one**: the choices Tomorrow and Monday, a day of
  the calendar, and one typed or said ("Thursday", "next week", "in 2 days"), also when only the model could read
  it. Its one source is `DayRules::no_hour`; `Reminder::on` takes an hour, so none is assumed there.
  "Tomorrow morning" stays 9:00: it names a part of the day (R-43), as 16:00 and 20:00 are the others'.
- Left, as rare: with the lead tried at 30 and set back to 10, what was answered or let go at 30 stays so, and
  the alert at 10 does not come; and a morning card when the pause ends with the Mac asleep and it wakes
  unlocked.
- The migration's number, 19, is provisional: whoever merges second takes the next.

## Slice 8: quiet in a call

On `feat/1291-quiet-in-a-call`, on top of slice 7 and of the sensor of [spec 1293](../1293-meetings/spec.md) (R-11),
in which nothing changes. AC-32, AC-33.

| # | What | Where |
| --- | --- | --- |
| 8a | What a call is, and since when, from the sensor's readings | `alerts/call.rs` (`Calls`, `Call`), pure |
| 8b | What a call holds, for how long, and when to look again | `alerts/view.rs` (`may_say`), `alerts/speaker.rs` |
| 8c | The one sensor of the app, and a scripted one in a rig build, in a commit of its own: meetings take it from there | `app/src-tauri/src/call_sense.rs`, `rig/call.rs`, `main.rs` |
| 8d | The alerts listen to it | `tasks/nudges.rs`, `tasks/mod.rs`, `runtime.rs` |
| 8e | `e2e::a_call_holds_todos` | `scripts/` |
| 8f | `live::call_is_noticed` and `live::call_sense_at_rest`, in the last commit | `rig/fixture/CallApp.swift`, `crates/hyperme-platform/examples/call_watch.rs`, `scripts/rig-live*.sh` |

Tests first: `alerts::what_is_a_call` (what counts, 30 seconds of one app, HyperMe itself, music, what cannot be
read) and in `alert_speaker.rs` the hour, the lock, the meeting, and an alert that is up when a call starts.

How it works:

- **One question to the sensor's clock.** A call is one app with the microphone for 30 seconds. No reading comes
  at the 30 seconds, so when an alert with to-dos is up the alert loop's one wait ends there. With none up nothing
  waits: the next moment that comes asks by itself.
- **The hour** of a to-do is the shorter of the time since its moment, on the app's clock, and the time since the
  call started, on the sensor's. So neither clock is turned into the other. Its end is that same one wait.
- **The start of a call outlives a time when nothing could be read**: an app that already had the microphone at the
  first reading after it goes on with the call from before.

- **A meeting HyperMe records is a call at once** (spec 1293, R-11), with no 30 seconds, since the user said yes to
  it. With another app on the microphone too it is one call, from the earlier start. The recorder tells
  `tasks::meeting_recorded` at each change what it records, or nothing, whatever ended it (`meetings/wiring.rs`).

Readings taken where the spec leaves a choice open:

- **An alert of to-dos already up goes when the call reaches its 30 seconds**, keeping what is left of its minute, and
  leaves its mark. R-60 says "shall not be shown", with no exception for one that is up. While its choices of
  Later are open, or during a dictation or a drag of Hyper, it stays until that ends, as R-6 says for those.
- **Once an hour has brought them up, the to-dos stay up** for their minute, also if the one that waited the hour is
  ticked meanwhile. A to-do that comes later in the same call waits its own hour.
- **Opening Today, or To do in the quick panel, while only a call holds to-dos lets them go** (R-9).
- The morning card is not held (R-12), and neither is any other card.
- When HyperMe starts in the middle of a call it knows it 30 seconds later: the sensor cannot say how long the
  app had the microphone, only since when it looks.

**Not to be merged before this is measured: does the sensor delay a dictation?** When the sensor reads, it reads every
process (12 ms for 30, by hand) on its own thread, in the sound service that is opening the microphone. The budget is 50 ms
from key-down to recording.

Read in the code, a dictation should not wake it: the sensor does not listen to HyperMe's own process, and HyperMe
is in macOS's list of sound processes since its launch (`microphone::warm_up`, and the sensor's own first question), so
the list does not change as it starts to record. Not proven: whether macOS says something of another process, or
of the list, at that moment. Another program's sound can also start just then.

- `live::call_sense_delays_no_dictation` runs by hand only (`sense_starts` in `live.yml`): 16 starts of the app on a hosted
  Mac, by turns without and with the Mac's own sensor, with 28 sound programs beside it. Each start has 6
  dictations, the first after a launch counted apart. The measure is the budget report's own, the length of `mic_start`.
- It also watches the running time of the sensor's thread (`scripts/rig-thread-time.py`), so it knows at which starts the
  sensor read. Without the sensor it watches the app's main thread at the same pace, so the load is the same. Every value
  is printed, with how many pass 50 ms on each side, and the app's logs of each start are kept with the evidence.
- The rule, written before the first run: with the sensor, at most 5 ms more at the median, 10 ms at the 90th
  percentile of 40, and 10 ms for the first after a launch at the median (the upper middle value of 8).
- **It is measured at its worst.** Three of the sound programs start and stop sound five times a second each, on both sides
  alike, so the sensor reads again and again while the microphone opens. If it still read at fewer than half of the starts,
  or of the first dictations after a launch, the run is at fault and says "not measured".
- A hosted Mac records from a virtual input, which starts faster than a real microphone. So the difference counts there,
  not the total, and it says nothing about how a real device shares the sound service.
- **If it costs too much:** the alerts subscribe only while an alert of to-dos is near or up. An app that already has the
  microphone at that first reading (`seen: false`) then counts as in a call, with no 30 seconds, since nobody watched
  before. The sensor itself must then stop when its last reader goes, which it does not do today.
