# Alerts and "Remind me later" (issue 0000)

**Status: draft, not approved.** The owner has not decided section 11's open questions. The folder
takes its issue number when the coordinator opens it.

This spec says **when** Hyper speaks up, **why**, and **what can be done about it**.
[Spec 1276](../1276-hyper-moves/spec.md) says how an alert looks and moves (on its own branch while
this is written); section 7 lists the four places where this one touches it.

## 1. Problem

What alerts today, read from the code on 23 December 2026 (`b804357`):

| What | When | What silences or loses it |
| --- | --- | --- |
| A meeting (`tasks/nudges.rs`) | once, 2 minutes before | the Mac asleep for those 2 minutes; a second meeting at the same time (one id for both, so one is dropped) |
| A to-do with a time | once, 10 minutes before | the same; also a to-do set less than 10 minutes ahead, which never alerts |
| The morning card | first presence after 06:00 on a workday, at the latest 09:30 | nothing |
| A job that failed twice in a day, a connector that needs an OK, a missing permission | as it happens | out of scope here |

Every alert is a card for 60 seconds with ↵ and Esc, then an amber mark on Hyper. There is no
sound and no macOS notification, by design (`docs/UX.md`, "Alerts"). The faults:

1. **Nothing alerts at the hour itself**, and a to-do set under 10 minutes ahead never alerts.
2. **An alert can vanish.** One whose moment passed while the Mac slept is dropped with no mark
   (`scheduler.rs`, the `now < nudge.until` check). One raised to a locked screen spends its 60
   seconds on nobody. Marks live in memory, so a restart loses them.
3. **The hour can be wrong.** `due_at` uses the offset of now, not of the due time, so an alert planned
   across a clock change is an hour off. After a time-zone change nothing is planned again until the next sync
   or edit.
4. **A to-do can only go to tomorrow.** `Act::Move` takes any day in Rust, but the rows offer only
   Tomorrow and Drop, and moving a to-do never makes it alert.
5. **Meetings ignore the calendar's own reminders**, and declined events, focus time and
   out-of-office blocks alert like meetings, because the pull does not keep those fields.
6. "Pause Hyper for 1 hour" is in `docs/UX.md` and in the scheduler, but nothing in the app sends it.

**The costly failure:** an assistant that nags until people turn it off, or a reminder that never
arrives. Every rule below is on one side of that line, and section 10 checks both sides.

## 2. Words used here

- **Due time:** when a to-do must be done. It exists today, and a tracker can set it.
- **Reminder:** when Hyper brings a to-do back. New. It belongs to HyperMe and is never sent to a tracker.
- **Put off:** an open to-do whose reminder is still ahead.
- **Alert:** Hyper speaking up on its own: spec 1276's bubble, or today's card where there is no bubble.
- **Moment:** one planned alert: a to-do's *ahead*, *on time* or *reminder*, a meeting's *calendar*
  or *join*.
- **Answered:** the user pressed any of its buttons or keys, Esc among them. **Seen:** it stood 60 seconds
  with someone at the Mac.
- **Away:** the Mac is asleep, locked or shut, its display is off, HyperMe is not running, or alerts are paused.

## 3. What happens, moment by moment

Times are examples. "Mark" is the amber mark on Hyper, cleared by looking at Today, as now.

| Moment | What appears | For how long | Keys | If ignored |
| --- | --- | --- | --- | --- |
| To-do due 16:00 | 15:50 "Due in 10 min · 16:00 / Call Ana" | 60 s | ↵ Open Today · ⌘K Later · Esc close | mark; **once more at 16:00**, then only the mark |
| The same, answered at 15:50 | nothing at 16:00, unless Later "At 16:00" was picked | | | |
| To-do set at 15:55 for 16:00 | one alert, at 16:00 | 60 s | the same | mark |
| To-do with a day and no time, or neither | no alert. It is in Today and on the morning card | | | |
| To-do put off (30 min, 3 hours, Thursday) | at that time: "Back now / Call Ana" | 60 s | the same | mark; it stays first among the active ones. It does not repeat |
| Meeting at 10:00, calendar reminder 30 min | 9:30 "In 30 min · 10:00 / Weekly planning" | 60 s | ↵ Open Today · Esc close | mark; the join alert still comes |
| Meeting at 10:00, join | 9:58 "In 2 min · 10:00 / Weekly planning" | 60 s | ↵ Join · Esc close | mark, until the meeting ends |
| Several in the same minute | one alert: "3 to-dos / Call Ana, Send the budget, and 1 more" | 60 s | ↵ Open Today · ⌘K Later (all of them) · Esc | one mark |
| Away at the time | on return, **one** alert for everything missed: "While you were away / Call Ana 9:00, Send the budget 9:30" | 60 s from the first touch | the same | one mark |
| Nobody touching the Mac, unlocked | the alert rises and stays: the 60 s start at the first touch | | | |
| Dictating, or dragging Hyper | it waits and rises after, with its minutes worked out again (spec 1276, R-22) | | | |
| In a call | to-dos wait: the mark at once, one alert when the call ends, or after an hour. Meetings rise as always | | | |
| Sharing the screen with no call | not detected: the alert shows (section 8) | | | |
| Full screen | it rises (spec 1276, D-11) | | | |
| Hyper hidden | today's card (spec 1276, R-20), same rules | | | |

## 4. Requirements

### When it speaks

- R-1. When an open to-do has a due time, HyperMe shall alert 10 minutes before it.
- R-2. When that time comes and the alert ahead was not answered, or never came, HyperMe shall alert at
  the due time. Once that alert was answered or seen, HyperMe shall not alert again for that due time.
- R-3. When a due time is set with less than 10 minutes to go, HyperMe shall alert only at the due time.
- R-4. When a reminder's time comes and its to-do is open, HyperMe shall alert once. A to-do with neither a
  due time nor a reminder shall never alert.
- R-5. While a to-do is put off, HyperMe shall raise none of its due alerts; those after its reminder stay.
- R-6. Moments in the same local minute shall be one alert. If a meeting is among them, the meeting has the alert
  and the to-dos follow when it leaves. Two meetings that start together shall both be named.
- R-7. When a newer alert replaces a to-do's before it was answered or seen (spec 1276, R-21), the older one shall rise once more after
  the newer leaves.
- R-8. No alert shall make a sound, take the focus, or be a macOS notification.

### What is never lost

- R-10. Every moment shall be written down when it is planned and closed when it is answered, seen or no
  longer applies, so a restart, a sleep or an update of HyperMe loses none.
- R-11. When the user comes back from being away, HyperMe shall raise one alert, within 10 seconds, with every
  to-do moment that passed meanwhile and still applies, a to-do named once. A meeting still running shall be named with
  "started 5 min ago" and Join; one that ended shall not be named.
- R-12. When the morning card is due on that same return, or rises later that morning before a day-only reminder's
  hour, the card shall list the to-dos that came back, first, and shall count as their alert.
- R-13. While an alert is up and there has been no input since it rose, its 60 seconds shall not start.
- R-14. When a moment is first planned after its time, it shall be closed without an alert, except a meeting that has not
  started, which alerts at once. So neither the first launch with this version nor a late edit raises old alerts.
- R-15. When the Mac wakes, its clock or its zone changes, HyperMe shall plan again. A due time and a reminder
  given as an hour or a day keep their local hour, across zones and summer time; one given as a length ("in 30 minutes") keeps
  its instant.
- R-16. When a to-do is done, dropped, or its time changes, or a meeting moves or is cancelled, its old moments shall be
  closed, and its alert shall leave if it is up.

### Remind me later

- R-20. "Remind me later" shall be offered on a to-do's alert (Later), on its row in Home's Today and on its
  row in the quick panel, with the same choices: **In 30 minutes, In 1 hour, In 3 hours, Tomorrow, Monday, Pick
  a day and time**. Each shows the time it means ("15:30", "Thu 24, 9:00"). On an alert ahead of a
  due time the first choice is "At 16:00".
- R-21. Pick a day and time shall take typed words ("thursday", "jueves a las 5", "in 2 days") through the same reader as
  the voice commands, or a day from a small calendar. A time already past shall not be accepted, and says so.
- R-22. A day with no hour shall mean 9:00.
- R-23. Putting off shall set the to-do's day to the reminder's day, keep its due time as it is, and be undone by ⌘Z like a tick.
- R-24. On an alert, ⌘K or a click on Later shall open the choices, 1 to 6 or a click pick one, and Esc shall go back. Digits are
  held only while the choices are open. The 60 seconds stop meanwhile.
- R-25. Esc, or Close, on a to-do's alert shall close it, count as an answer, and not bring it back.
- R-26. "Remind me later" shall replace Tomorrow in the row's ⋯ menu. The question about a to-do that rolled over many days keeps
  its own buttons.

### Where a put-off to-do lives

- R-30. In Home's Today and in the quick panel's To do, open to-dos that are not for now (put off, or planned for a later day)
  shall sit below the active ones after a thin line, with no heading, the next to come back first. Home's "Later" heading goes.
- R-31. Such a row shall be quieter than an active one, with when it returns at its end ("15:30", "Thu 9:00"). A click on it offers the choices of R-20 and **Bring back now**.
  Done, Rename and Drop work as on any row.
- R-32. Home shall show three of them and "n more", as today; the quick panel three, and "n more in HyperMe".
- R-33. When a reminder's time comes, the to-do shall move to the top of the active ones, whether or not its alert could rise.
- R-34. A put-off to-do shall not count in any number of today's to-dos, on the morning card, or as overdue until it is back.

### By voice

- R-40. "Hyper, remind me to call Ana on Thursday" ("recuérdame llamar a Ana el jueves") shall add a to-do put off until then. "At 5"
  with "remind me" is the reminder, not a due time, so Hyper speaks at 5.
- R-41. "Remind me of the budget in half an hour" shall put off that to-do. When more than one fits, HyperMe asks which, as today.
- R-42. "Remind me of it on Thursday" ("recuérdamelo el jueves") shall mean, in this order: the to-do whose alert is up; the one
  whose alert left or was answered in the last 5 minutes; the one added or changed by voice in the last 5 minutes. With none, or several in one
  alert, HyperMe shall ask which. It shall never guess.
- R-43. The date reader shall also read, in both languages, a length in minutes or hours ("in 30 minutes", "en media hora", "dentro de 2
  horas"), "this afternoon" (16:00), "tonight" (20:00) and "next week" (Monday), and its answer shall win over the model's.
- R-44. "Later" with no time ("luego", "más tarde") shall open the choices of R-20, not pick one.

### Meetings

- R-50. HyperMe shall alert for a meeting at each pop-up reminder Google Calendar has for it: the event's own, or the calendar's
  defaults when the event uses them. Email reminders are ignored.
- R-51. HyperMe shall also alert 2 minutes before, with Join, whatever Google says; when a calendar reminder falls 5 minutes or less
  before the start, only the join alert is raised.
- R-52. An event the user declined, focus time, out of office, a working location, a birthday, an all-day event and a cancelled one shall not alert.
- R-53. When Google's answer has no reminders field, only R-51 applies.

### In a call, and silence

- R-60. While another app has used the microphone for 30 seconds or more, HyperMe shall hold to-do alerts: their mark shows at once,
  and one alert rises when the call ends, or one hour after the first was held, whichever comes first.
- R-61. Hyper's menu shall have "Pause alerts for 1 hour", and "Resume alerts" while it runs. What was due meanwhile follows R-11.
- R-62. Settings shall have one Alerts group with three rows: **To-dos with a time** (10 minutes before; at the time; 5, 15 or 30
  before; off), **Meetings** (as in Google Calendar; only 2 minutes before; off) and **A day with no hour means** (9:00). A reminder the user
  asked for comes even with the first row off.

### Cost

- R-70. With nothing due, alerts shall cost no wake-ups: one timer for the next moment. The only repeated check is one read of the
  time since the last input every 10 seconds, and only while an alert is up and nobody has touched the Mac (R-13).

## 5. Design

### Data

Everything is in `hyperme.sqlite3`; no new data leaves the Mac.

- **Migration 16 (slice 1), table `alert`:** `key` (primary key: the thing, the moment and its instant), `at`, `until`, `state` (planned,
  shown, answered, seen, closed) and `held_since`. `plan` works out the moments wanted from the to-dos and the cached
  meetings and reconciles: a new one ahead is added as planned; a new one already past is added as closed (R-14); a planned one no longer wanted is closed. Planning
  twice changes nothing. Closed rows go after 30 days. Titles are not copied into it.
- **Migration 17 (slice 3), on `task`:** `remind_at` (UTC milliseconds, null when none) and `remind_local` (the local day and hour, null for a
  length). On a zone or clock change `remind_at` is worked out again from `remind_local`. `remind_at` is cleared when it comes, by the same write that marks its moment.
- **Migration 18 (slice 6), on `events`:** `popups` (minutes, null when Google gave no field), `response` and `kind`.
- **Trackers and other apps.** `upsert_mirror_now` overwrites a mirror's title, notes, due and link only, so a GitHub or Linear to-do can be put off and the
  sync leaves it so. Nothing is written back. If the tracker closes the issue, its moments close (R-16). If the tracker changes the due time, the reminder stays.
- **Today's rule** lives twice, in `belongs_to` and in the store's `WANTED`: both gain "and not put off", in the same change, with the existing test that compares
  them. The put-off list has the rest of the open ones, so no to-do is ever in neither.
- **Older HyperMe on the newer file:** as with every migration, not supported; nothing new here.

### Who does what

- `hyperme-core/alerts.rs` (new, pure): `wanted(tasks, meetings, settings, zone)`, `reconcile(stored, wanted, now)` and `group(due, now)`. It replaces `nudges_for`
  and `nudge_card`. Local time to instant is `sync::local_midnight`'s method, made general and used by both.
- The scheduler keeps its one timer. `SetNudges` carries the planned rows. It stops dropping: every nudge whose time has come goes to the runner **in one call**, late or not,
  paused or not. `Woke`, `Unlocked`, `Launched`, `ClockChanged` and `ZoneChanged` also call the runner once to plan again. The runner alone decides to raise, hold or close, so there is
  one place to read.
- The runner writes `shown` only once the runtime says the alert is up, and `answered` or `seen` when it leaves. If the app dies in between, the row reads
  `shown` and the next launch treats it as missed: at worst one repeat, never a loss.
- `rise_on_its_own` keeps its order of who may show; it now answers risen, waiting or refused. A held alert is worked out again from its
  row when it rises, so one that no longer applies does not.
- Whether the user is away is spec 1276 slice 1's presence stream (it adds display-off). Nothing new is observed.
- `CallSense`, a trait in core with a macOS side in `hyperme-platform`: a Core Audio listener on
  `kAudioDevicePropertyDeviceIsRunningSomewhere` of the input devices, leaving out HyperMe's own use. No permission, nothing recorded, no poll. The meetings
  version needs the same sense for its "Transcribe?" question and shall use this one.

### What goes to the model

The same as today: the spoken words, and the names of the to-dos the command may mean. `add_tasks` and `update_task` gain a `remind` field, and `target` may be the word
`it`, which the app resolves on the Mac (R-42). The model's date is checked against `dates.rs`, as due dates are.

### When something fails

| What fails | What the user sees |
| --- | --- |
| Google is unreachable | alerts from the calendar as last read; a meeting moved in the last half hour may alert at its old time |
| The store cannot be read or written | the alert rises from memory; planning tries again at the next event; one line in Diagnostics |
| No Accessibility permission | no keys: the bubble says so and its buttons take clicks (spec 1276) |
| The microphone cannot be observed | alerts rise as outside a call |
| Another app holds the microphone all day | to-dos rise at the latest one hour late (R-60) |

## 6. Prior art and reuse

Weight: middle (`docs/HOW_WE_DECIDE.md`). Pages read on 23 December 2026.

**How others do it**

| App | What it does | What we take |
| --- | --- | --- |
| Slack ([help](https://slack.com/help/articles/208423427-set-a-reminder)) | "Remind me about this" with preset times or Custom; a day with no hour arrives at 9:00; edit the date or snooze an hour, three hours or until the next day | the presets, 9:00, and changing it from the list |
| Slack, seen by a user ([Zapier, 2024](https://zapier.com/blog/slack-reminders/)) | the banner stays about three seconds and is easy to miss | 60 seconds that start when someone is there, and a mark after |
| Things ([support](https://culturedcode.com/things/support/articles/2803585/)) | snooze for 15 minutes, 1 hour, 3 hours or the next day; a reminder does not keep ringing; deadlines have none | reminder and due time kept apart; no repeating |
| Apple Reminders ([guide](https://support.apple.com/guide/reminders/remn4e53b572/mac)) | complete it or choose when it returns; one ignored returns at the next wake or login | what was missed comes back on return |
| Todoist ([help](https://www.todoist.com/help/articles/introduction-to-reminders-9PezfU)) | an automatic reminder before a task with a time; no snooze on web or desktop | the alert ahead |
| Linear ([docs](https://linear.app/docs/inbox)) | snooze hides an item until its time, by preset or typed date (from a search summary, page not opened) | typed dates |
| Google Calendar ([help](https://support.google.com/calendar/answer/37242)) | per-calendar and per-event notifications; on a computer only with Calendar open in the browser; an option to notify only for events answered Yes or Maybe | inherit them; skip declined |
| Superhuman ([help](https://help.superhuman.com/hc/en-us/articles/43822934607251-Remind-Me)) | a key, then a day or time in plain words | the same reader for typed and spoken dates |

**What studies say.** Of 1,191 notifications people snoozed on their phones, 79% came back the same day, 17% the next and 4% later; the most used lengths were 5
minutes, 1 hour and 30 minutes, and calendar reminders were the second most snoozed kind (Weber and others,
[MobileHCI 2018](https://doi.org/10.1145/3229434.3229436), 129 people who snoozed). So short choices come first; "Thursday" is rare but asked for. Alerts held until a pause in the work caused less
frustration than immediate ones (Iqbal and Bailey, CHI 2008, abstract). People find alerts distracting and still want them (Iqbal and Horvitz, CSCW 2010, 20 people, abstract). None of
them studied an assistant like this one; they support the direction, not the exact numbers.

**What Google sends.** The reference of the calendar server's
[`list_events`](https://developers.google.com/workspace/calendar/api/v3/reference/mcp/tools_list/list_events) has `defaultReminders` beside the events and, on each,
`useDefaultReminders`, `overrideReminders` (method and minutes), `eventType` and the attendees' `responseStatus` with `self`. It is the call HyperMe already makes, with the permission it already has.
HyperMe drops those fields today. **Not proven:** we have seen `useDefaultReminders` in a real `get_event` answer
(`docs/results/2026-12-04-calendar-create-event.md`), never the reminders in a real `list_events` one. Slice 6 starts by looking.

**What was compared for the engine**

| Option | For | Against |
| --- | --- | --- |
| Only lift the 10-minute filter and show `Act::Move` in the rows (simplest) | a day's work | still loses what falls in a sleep or a restart; no "in 30 minutes" |
| **The scheduler, plus a written plan (chosen)** | one timer, presence and rules already there and tested | one table and one more module |
| macOS notifications (`UNUserNotificationCenter`) | the system keeps the time, also with HyperMe closed | the owner's rule is that an alert is Hyper, never a notification; Focus can silence them; another permission |
| Apple Reminders through EventKit | syncs to the phone | another permission and a second list to keep equal |

No scheduling crate was looked at: the scheduler exists and the missing part is what to do when late. No date library either: `commands/dates.rs`
already reads both languages and needs four more forms.

**Reused:** the scheduler and its presence events, `own cards` and the waiting mark, `Act::Move`, `TaskGuard` and ⌘Z, the "which one?" question, `dates.rs`, the Later group of #531, the Google pull.

## 7. What this asks of spec 1276

1. The bubble of a to-do has Later opening the choices (R-24), and its key line reads "↵ Open · ⌘K Later · esc Close". Spec 1276 labels Esc "Later" but it only closes.
2. The choices are a state of the same bubble window, not a new one.
3. The time line of R-30 starts at the first input (R-13) and stops while the choices are open.
4. A replaced to-do alert may come back once (R-7). Its R-21 (the newer replaces the older) stays.

Until its bubble ships, all of this is on today's card.

## 8. Not in this spec

- Alerts on the phone, by mail or in Slack; waking a sleeping Mac.
- To-dos that repeat ("every Monday"); reminders by place; "if nobody answers".
- Reminders on mail threads and on answers of Hyper. The table allows them; each needs its own decision.
- Reading macOS Focus: Apple asks for a permission and, as far as we know, an entitlement (not verified).
- Detecting a shared screen. We found no public macOS call that tells an app. Most sharing happens in a call, which R-60 covers for to-dos.
- Writing reminders back to Google, GitHub or Linear. Calendars other than the main one, which HyperMe does not read.
- Google's own notifications: someone who has them on in the browser will see both.

## 9. Acceptance criteria

Slice 1 first adds `POST /rig/clock/<ms>`: it moves the clock the scheduler reads and sends the wake event, so a test does not wait for real minutes
(`/rig/clock-ahead` moves only the wall clock of the runtime). Slice 2 adds `POST /rig/presence/<event>` and an idle time the test sets. The invented to-dos are the rig's.

**Slice 1**

- AC-1 (R-1, R-2): a to-do due in 20 minutes alerts 10 before; left alone, it alerts once more at its time and then never; answered with ↵ or Esc at the first, it does not. [check: e2e::todo_alerts_ahead_and_on_time]
- AC-2 (R-3, R-14): a to-do set 5 minutes ahead raises nothing at once and one alert at its time. [check: e2e::todo_set_late_alerts_on_time]
- AC-3 (R-15): a due time beyond a summer-time change, and one after the zone moves, alert at their local hour; planning twice gives the same rows. [check: alerts::keeps_the_local_hour, alerts::planning_twice_changes_nothing]
- AC-4 (R-14): the first start on a store from the version before raises nothing for times already past. [check: task_store::alert_migration_raises_nothing_old]
- AC-5 (R-4, R-16): a to-do with no time never plans a moment; one done, dropped or moved closes its own, and its alert leaves. [check: alerts::no_time_no_alert, e2e::closed_todo_takes_its_alert]

**Slice 2**

- AC-6 (R-10, R-11): with the Mac asleep, locked, HyperMe closed, or killed while the alert was up, a moment that passes is raised within 10 s of the return, once; three are one alert that names each to-do once; an ended meeting is not named and a running one has Join. [check: e2e::missed_alerts_come_back_as_one]
- AC-7 (R-13): with no input the alert is still up after 3 minutes; it leaves 60 s after the first input. [check: e2e::alert_waits_for_someone]
- AC-8 (R-6, R-7): two meetings at one time are both named; a to-do and a meeting in one minute show the meeting, then the to-do; a to-do replaced after 5 s returns once. [check: e2e::alerts_at_once]
- AC-9 (R-12): a return with the morning card due shows only the card, the returned to-dos first. [check: e2e::morning_card_counts_as_the_alert]
- AC-10 (R-10): on a real Mac put to sleep across the moment, the alert is there after waking. [check: live::alert_after_sleep]
- AC-11 (R-70): with 200 to-dos and no moment due there is one timer and no input read; the idle budgets hold on the built app. [check: alerts::one_timer_for_the_next, job::idle_reads_nothing] [record: docs/results/<date>-alerts-idle.md]

**Slice 3**

- AC-12 (R-20, R-22, R-23, R-26): from a row in Home, each choice shows and sets the right time; ⌘Z restores the to-do as it was; Tomorrow is gone from ⋯. [check: e2e::put_off_from_home]
- AC-13 (R-21): "thursday", "jueves a las 5" and a day of the calendar are taken; a past time is refused with its words. [check: e2e::put_off_to_a_chosen_day]
- AC-14 (R-20, R-24): the same from a row of the quick panel, by keys alone. [check: e2e::put_off_from_the_panel]
- AC-15 (R-30 to R-32, R-34): both lists show the line, the order, three rows and the count; the numbers of today leave put-off ones out. [check: e2e::put_off_below_the_line, pages::today with put-off to-dos]
- AC-16 (R-33, R-4): at its time the to-do is first among the active ones and alerts once; ignored, it does not alert again. [check: e2e::put_off_comes_back_once]
- AC-17 (R-5): put off past its due time, it is silent at the due time and shows it as past due on return. [check: alerts::put_off_silences_the_due_time]
- AC-18 (section 5): any open to-do is in exactly one of the two lists, in Rust and in the store; a GitHub or Linear sync leaves the reminder; the tracker is sent nothing. [check: task_store::every_open_task_is_in_one_list, task_store::a_sync_keeps_the_reminder]
- AC-19 (R-15): "in 1 hour" keeps its instant and "Thursday 9:00" its hour when the zone moves. [check: alerts::a_length_and_an_hour_across_zones]

**Slice 4**

- AC-20 (R-24, R-25): on an alert, ⌘K and 2 put it off one hour; Esc from the choices goes back, Esc again closes it and it does not return; before ⌘K a typed digit reaches the app in front. [check: e2e::later_on_an_alert, live::digits_reach_the_app]
- AC-21 (R-20): on the alert ahead, "At 16:00" is first and alerts at 16:00. [check: e2e::later_at_its_time]
- AC-22 (R-6): Later on an alert of three puts off the three, and ⌘Z brings back the three. [check: e2e::later_on_several]

**Slice 5**

- AC-23 (R-40, R-41): each sentence, in both languages, sets the reminder and no due time; two matches ask which. [check: e2e::remind_me_by_voice]
- AC-24 (R-42): "recuérdamelo el jueves" with the alert up, 4 minutes after it, after a to-do added by voice, and with none of them: the right one, or the question. [check: e2e::remind_me_of_it]
- AC-25 (R-43, R-44): the reader's table of phrases, 20 in each language with today's as a regression; "luego" opens the choices. [check: dates::reads_lengths_and_parts_of_the_day, e2e::later_with_no_time_asks]
- AC-26: the real model on those 40 phrases and on the existing set of commands: no command that worked before gets worse, and 38 of 40 right. [record: docs/results/<date>-remind-me-phrases.md]

**Slice 6**

- AC-27 (R-50, R-51, R-53): the calendar's defaults, an event's own, none, an email one, one of 5 minutes, and an answer without the fields give the moments of the table in section 3. [check: alerts::meeting_moments, e2e::calendar_reminder_alerts]
- AC-28 (R-52): declined, focus time, out of office, working location, birthday, all day and cancelled plan nothing; an invitation not answered does. [check: alerts::events_that_do_not_alert]
- AC-29: a real answer of the test account, with a default reminder and an event of its own, has the fields and gives those moments. [record: docs/results/<date>-calendar-reminders.md]

**Slice 7**

- AC-30 (R-62): each setting changes the next moments at once; with to-dos off a reminder still comes. [check: e2e::alert_settings, pages::settings alerts]
- AC-31 (R-61): a pause holds everything, Resume or its end raises one alert, and the pause survives a restart. [check: e2e::pause_alerts]

**Slice 8**

- AC-32 (R-60): with a scripted call, a to-do shows only its mark and rises at the end; at one hour it rises anyway; a meeting rises at once; Hyper's own dictation is not a call. [check: e2e::a_call_holds_todos]
- AC-33 (R-60): another process that opens the microphone on a real Mac is seen, and seen to stop, with idle CPU unchanged. [check: live::call_is_noticed]

### Slices, in order

| Slice | What | Criteria | Waits for |
| --- | --- | --- | --- |
| 1 | **The two known faults:** an alert at the hour, and one for a to-do set under 10 minutes ahead. The written plan and the right local hour come with it | AC-1 to AC-5 | nothing |
| 2 | Nothing is lost: away, locked, closed, several at once | AC-6 to AC-11 | 1, and spec 1276 slice 1 for display-off |
| 3 | Remind me later in Home and the quick panel, and the list below the line | AC-12 to AC-19 | 1 |
| 4 | Later on the alert itself | AC-20 to AC-22 | 3; on the card if spec 1276 slice 2 is not in |
| 5 | By voice | AC-23 to AC-26 | 3 |
| 6 | Meetings with Google's reminders | AC-27 to AC-29 | 1; its first step reads one real answer of the test account |
| 7 | Settings and the pause | AC-30, AC-31 | 2; the Meetings row with 6 |
| 8 | Quiet in a call | AC-32, AC-33 | 2 |

## 10. Pre-mortem

It is three months later and this failed. Why?

| Why | What prevents it |
| --- | --- |
| It nagged: every to-do spoke twice, then again | the second alert only if the first got no answer (R-2); a reminder comes once (R-4); no time, no alert; one alert for several (R-6, R-11) |
| Monday at 9:00 there were nine alerts | same minute, one alert; the morning card counts (R-12) |
| A reminder never came and nobody knew | the written plan (R-10); the row returns to the top by itself (R-33), so a lost bubble is still not a lost to-do |
| Esc was pressed by habit and the reminder was gone | the to-do stays first in the list; only its alert is over |
| ⌘K or a digit was stolen from the app in front | digits only after ⌘K (R-24). ⌘K itself is held while the alert is up, 60 seconds: to watch in use |
| Someone put things off until the list below was a graveyard | three rows and a count; nothing hidden. How many are put off more than three times is worth a look at local counts later |
| "Remind me of it" moved the wrong to-do | three known referents or a question (R-42), and ⌘Z |
| Two alerts for each meeting, Google's and ours | said in Settings beside the row; Meetings can be "only 2 minutes before" |
| A muted call, or an app that holds the microphone, hid alerts | the mark at once, and one hour at most (R-60) |

## 11. Decisions

**Open, for the owner** (his page has the same six, with drawings):

| # | Question | Proposed | Otherwise |
| --- | --- | --- | --- |
| Q-1 | When does a to-do with a time speak? | 10 minutes before, and at its time if the first got no answer | only at its time; or always both |
| Q-2 | On the alert, what do Later and Esc do? | Later opens the times; Esc closes it for good | Esc puts it off 30 minutes |
| Q-3 | Meetings | Google's reminders, plus 2 minutes before with Join | only Google's; or as today |
| Q-4 | What was missed while away | one alert on return with all of it | only the mark |
| Q-5 | During a call | to-dos wait until it ends, meetings do not | everything shows |
| Q-6 | "Thursday" with no hour | an alert at 9:00 | no alert: on that day's morning card |

**Taken here, his to overrule:** declined events do not alert (R-52); Remind me later replaces Tomorrow (R-26); one list below the line for put off and planned for later (R-30); no sound (R-8).

| D | Decision | Who |
| --- | --- | --- |
| D-1 | Put-off to-dos sit below the active ones with only a small separation and no sections; put off by minutes, hours, days or to a day | Owner, 23 December 2026, in his feedback |
| D-2 | Alerts are Hyper's own, never macOS notifications | `docs/UX.md` and spec 92, unchanged |
| D-3 | Reminder and due time are two things | this draft: a tracker overwrites the due time, and a deadline should not move because someone was busy |

## 12. Design review

Pending.
