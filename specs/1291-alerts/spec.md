# Alerts and "Remind me later" (issue 1291)

**Status:** approved by the owner on 23 December 2026, by button ("Sí a las seis"), after the architect and critic
passes (section 12). The six decisions are D-5 to D-10 of section 11. No slice has started; slice 1 is planned in [tasks.md](tasks.md).

This spec says **when** Hyper speaks up, **why**, and **what can be done about it**.
[Spec 1276](../1276-hyper-moves/spec.md) says how an alert looks and moves; section 7 lists the five
places where this one changes it.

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
- **Alert:** Hyper speaking up on its own: spec 1276's bubble, or today's card where there is no bubble. It is only a **view**: it shows the moments that wait, and has no state of its own.
- **Moment:** one thing Hyper has to say: a to-do's *ahead*, *on time* or *reminder*, a meeting's *calendar*
  or *join*.
- **Waits:** the moment's time has come, it still applies (section 5) and it is open. **Answered:** the user pressed something that is about it (R-7).
  **Let go:** it had its 60 seconds on screen, in one go or in several, with someone there who pressed nothing; or it was past before it was ever planned.
- **Nobody there:** the Mac is awake and unlocked, but had no input for the 2 minutes before the alert rose, and none since.
- **Away:** the Mac is asleep, locked or shut down, its display is off, or HyperMe is not running. A closed laptop working on an outside display is not away.

## 3. What happens, moment by moment

Times are examples. "Mark" is the amber mark on Hyper, cleared by looking at Today, as now. There is one idea behind every row: **whenever Hyper can speak, its alert shows everything that
waits**. What cannot be shown now keeps waiting, and nothing replaces anything.

| Moment | What appears | For how long | Keys | If ignored |
| --- | --- | --- | --- | --- |
| To-do due 16:00 | 15:50 "Due in 10 min · 16:00 / Call Ana" | 60 s | ↵ Open Today · ⌘K Later · Esc close | mark; **once more at 16:00**, then only the mark |
| The same, answered at 15:50 | nothing at 16:00, unless Later "At 16:00" was picked | | | |
| To-do set at 15:55 for 16:00 | one alert, at 16:00 | 60 s | the same | mark |
| To-do with a day and no time, or neither | no alert. It is in Today and on the morning card | | | |
| To-do put off (30 min, 3 hours, Thursday) | at that time: "Back now / Call Ana" | 60 s | the same | mark; it stays first among the active ones. It does not repeat |
| Meeting at 10:00, calendar reminder 30 min | 9:30 "In 30 min · 10:00 / Weekly planning" | 60 s | ↵ Open Today · Esc close | mark; the join alert still comes |
| Meeting at 10:00, join | 9:58 "In 2 min · 10:00 / Weekly planning" | 60 s | ↵ Join · Esc close | mark, until the meeting ends |
| Several to-dos wait | one alert: "3 to-dos / Call Ana, Send the budget, and 1 more" | 60 s | ↵ Open Today · ⌘K Later (all of them) · Esc | one mark |
| A meeting and to-dos wait | the meeting, and under it "Also: Call Ana, Send the budget" | 60 s | ↵ Join (the to-dos stay up) · ⌘K Later (the to-dos; the meeting stays up) · Esc (all) | one mark |
| Another moment comes while an alert is up | the same alert, now with both | each has its own 60 s | by what it now shows | one mark |
| Away at the time | on return, all that waits: "While you were away / Call Ana 9:00, Send the budget 9:30" | 60 s | the same | one mark |
| Nobody there | the alert rises and stays | the 60 s start at the first touch | none until that touch; clicks only if it was a key | |
| Dictating, dragging Hyper, the quick panel open, a Draft or another card in the place, or an answer on its way | only the mark; when that is over, one alert with all that waits. A card or a Draft left untouched for 2 minutes gives way (R-6) | 60 s | the same; clicks only after a dictation | one mark |
| An alert is up and the user starts to dictate | it stays, and its time stops until the dictation ends | what was left | clicks only after a dictation | one mark |
| In a call | to-dos: the mark at once, one alert when the call ends, or after an hour. Meetings rise as always | 60 s | the same | one mark |
| Sharing the screen with no call | not detected: the alert shows (section 8) | | | |
| Full screen | it rises (spec 1276, D-11) | | | |
| Hyper hidden | today's card (spec 1276, R-20), same rules | | | |

## 4. Requirements

### What it has to say

- R-1. When an open to-do has a due time, HyperMe shall plan two moments: *ahead*, 10 minutes before, and *on time*.
- R-2. Once *ahead* is answered, *on time* shall not be planned. A reminder answered inside the lead before the due time shall answer *on time* with it, there and then, so a zone change alters neither (#1405).
- R-3. When a due time is set with less than the lead to go, only *on time* shall alert (R-14).
- R-4. A put-off to-do shall have one more moment, its *reminder*. A to-do with neither a due time nor a reminder shall have none.
- R-5. While a to-do is put off, its due moments before the reminder shall not be planned; those after it are. The lead in R-1 to R-3 is the one of the setting (R-62); with "at the
  time" there is no *ahead*, and no reminder silences *on time*.

### How it says it

- R-6. While HyperMe can speak and at least one moment waits, one alert shall be up with **every** moment that waits, each to-do and each meeting named once. When a moment starts or stops
  waiting, the alert shall change in place, and leave when none is left. HyperMe can speak unless:
  - the user is away, or has paused alerts;
  - the user is dictating or dragging Hyper. An alert already up stays, with its time stopped, and nothing joins it until that ends;
  - the user asked Hyper for something and it is working on it, or its answer, preview or question is up;
  - the quick panel is open, a Draft or any other card holds the place (R-12 for the morning card), or R-25's field is open. Two limits win over every hold by a card in this list:
    - a card other than a Draft, a preview or an edited text among them, that has stood 2 minutes untouched shall give its place to the alert and come back after it as it was;
    - a Draft that has stood 2 minutes untouched with its Edit form closed, or that is parked, shall give its place to a meeting's *join* only, and come back after it as spec 577 restores one (R-8a to R-8c). The card of a deep draft that runs
      (spec 507 R-45) is such a Draft, unless its question has the keyboard: the run goes on, and its card comes back as it does after a dictation. To-dos and calendar reminders keep waiting. Text the user typed
      shall never be lost or changed by this.

    Untouched is no key, no click and no pointer on the card. A card or a Draft that comes back holds no keys.
- R-7. A press shall answer only the moments it is about, among those the alert showed when it was pressed:
  - **Esc** or Close: all of them. **Open Today**: all of them.
  - **Join**: every waiting moment of that meeting. The rest stays up for what is left of its time.
  - **Later**: it answers nothing. It puts off the to-dos shown, and so their old moments are no longer planned (R-5). Meetings stay up. With no to-do there is no Later.
- R-8. Among the meetings of the alert whose *join* waits, the one that starts last counts, so with one running and one about to start it is the one about to start. ↵ shall be Join when it has a link. When two of
  them start together, and in any other case, ↵ shall be Open Today, where each meeting has its own Join.
- R-9. Each moment has 60 seconds on screen with someone there, which add up when the alert is cut short and comes back. When they are used, the moment shall be let go and leave its mark; the alert goes with the last of them. An alert cut
  short lets nothing go before that. One exception: opening Today, or To do in the quick panel, while an alert is up, or while only a call holds it,
  lets go what it showed or would show, since the user is looking at it. That is only what was up, or waited behind that call, when the user asked for Today,
  whichever way they did: an alert that rises after the press, while Today is still opening, stays as any other (coordinator, 27 December 2026). Whenever what ↵ would do changes, the keys are held anew, as on a new alert, so
  a press, or a second one, meant for what was there before does not act.
- R-10. The words: a meeting comes first, the one ↵ joins or else the next to start, and the rest under "Also"; to-dos alone read as in section 3. "While you were away" is the title of several to-dos that waited for a return. No alert shall make a sound, take the
  focus, or be a macOS notification.

### What is never lost

- R-11. Every moment shall be written down when it is planned, with whether it was answered or let go, so a restart, a sleep, a crash or an update of HyperMe loses none. On return from being away, R-6 shall hold
  within 10 seconds and before any sync.
- R-12. When the morning card rises, it shall list first the to-dos with a moment that waits, and be their alert: its press answers those moments, and R-9 and R-13 hold for it as for an alert (their 60 seconds, which wait for someone
  to be there, and nothing let go when it is cut short or a meeting takes its place). While the card is due or up, an alert shall hold only meetings: it goes
  before the card, or takes its place, and the card comes (back) after it. A to-do moment that comes while the card is up waits until the card has gone. A card that could not rise lets nothing go, and one that has not risen a minute after it could holds nothing back. One that rises before a reminder's hour says nothing of it, and the reminder alerts at its hour. A call does not hold the card.
- R-13. When an alert rises with nobody there, its 60 seconds shall not start until the first input and it shall hold no keys, so
  the first key of someone who comes back goes to their own app; if that first input is a key, the alert shall stay click-only until it leaves, whatever joins it.
  An alert that is up during a dictation, or rises within 30 seconds after one ended, shall take clicks only until it leaves: the next ↵ is the one that sends what was dictated.
  With someone there, keys work as on any alert (spec 1276, R-23).
- R-14. A moment already past when it is first planned shall be let go without an alert, except a meeting's *join* before the meeting starts. So the first launch with this version, a newly synced event, a late edit, ⌘Z and
  Bring back now never speak for a time already past, and always for what is still ahead.
- R-15. When the Mac wakes, its clock or its zone changes, HyperMe shall plan again. A due time and a reminder
  given as an hour or a day keep their local hour, across zones and summer time; one given as a length ("in 30 minutes") keeps
  its instant. A moment already written keeps its state when its instant moves: past in the new zone, it waits; answered or let go, it does not alert again.
- R-16. When a to-do is done, dropped or put off, or its time changes, or a meeting moves or is cancelled, its open moments shall go with the same write. ⌘Z shall plan them again by R-14: put off at 15:51 and undone at
  15:52, it alerts at 16:00. Changing a setting never opens again what was answered or let go.

### Remind me later

- R-20. "Remind me later" shall be offered on an alert with to-dos (Later), on a to-do's row in Home's Today and on its
  row in the quick panel, with the same choices: **1 In 30 minutes, 2 In 1 hour, 3 In 3 hours, 4 Tomorrow, 5 Monday, 6 Pick
  a day and time**. Each shows the time it means ("15:30", "Thu 24, 9:00"). When the alert has one to-do, and that is its *ahead*, the list starts with **0 At 16:00**, which lets *ahead* go and leaves *on time*; the
  other numbers never change.
- R-21. Pick a day and time shall take typed words ("thursday", "jueves a las 5", "in 2 days") through the same reader as
  the voice commands, or a day from a small calendar. A time already past shall not be accepted, and says so.
- R-22. A day with no hour shall mean 9:00.
- R-23. The due time never moves. A to-do that has a day takes the reminder's day, so its roll-overs start again; one with no day keeps none. When the user gives a to-do a day or a new
  reminder, that clears the reminder it had, ahead or past. A due time the user gives clears it only when it falls before the reminder (a due day with no hour counts to the end of that day): "the budget is due today at 5" brings back one put off to Monday, and
  "due Friday at 5" leaves Monday's reminder as it is. A tracker's change clears nothing. ⌘Z undoes all of it: in a list, like a tick; from an alert, on the Done card that voice commands already show for 10 seconds (owner, 24 December 2026, #1361) ("Put off to 16:50 · ⌘Z"), after which a meeting that was up comes back with the time it had left.
- R-24. On an alert, ⌘K or a click on Later shall open the choices in the alert; a digit or a click picks one, and Esc shall go back. Digits are
  held only while the choices are open, and the 60 seconds stop and nothing joins the alert meanwhile. Any other key, a click elsewhere, or 15 seconds with no choice shall close the choices and let the digits go; that key or click also reaches the app it was meant for.
- R-25. Pick a day and time needs a field, and an alert never takes the focus. So on an alert it shall open the quick panel on that to-do with the field ready ("Put off 3 to-dos" when there are several), or Home's Today where there is
  no quick panel. The alert leaves and its moments wait on (R-6: the panel is open): a day picked puts the to-dos off; the panel closed without one brings the alert back. This opening does not let go under R-9.
- R-26. "Remind me later" shall replace Tomorrow in the row's ⋯ menu. The question about a to-do that rolled over many days keeps
  its own buttons.

### Where a put-off to-do lives

- R-30. In Home's Today and in the quick panel's To do, open to-dos that are not for now (put off, or planned for a later day)
  shall sit below the active ones after a thin line, with no heading, the next to come back first. Home's "Later" heading goes.
- R-31. Such a row shall be quieter than an active one, with when it returns at its end ("15:30", "Thu 9:00"). A click on it offers the choices of R-20 and **Bring back now**, which makes its reminder now.
  Done, Rename and Drop work as on any row.
- R-32. Home shall show three of them and "n more", as today; the quick panel three, and "n more in HyperMe".
- R-33. When a reminder's time comes, or with Bring back now, the to-do shall be in today's list, whatever day it was planned for, whether or not its alert could rise. It shall be first, the latest first, until the day
  turns, and then in its usual place until it is done or put off again.
- R-34. A put-off to-do shall not count in any number of today's to-dos, on the morning card, or as overdue until it is back.

### By voice

- R-40. "Hyper, remind me to call Ana on Thursday" ("recuérdame llamar a Ana el jueves") shall add a to-do put off until then. "At 5"
  with "remind me" is the reminder, not a due time, so Hyper speaks at 5.
- R-41. "Remind me of the budget in half an hour" shall put off that to-do. When more than one fits, HyperMe asks which, as today.
- R-42. "Remind me of it on Thursday" ("recuérdamelo el jueves") shall mean, in this order: the one to-do of the alert that is up; the one to-do of the alert
  that left in the last 5 minutes; the one added or changed by voice in the last 5 minutes. With none, or when that alert had several, HyperMe shall ask which. It shall never guess.
- R-43. For reminders, the date reader shall also read, in both languages, a length in minutes or hours ("in 30 minutes", "en media hora", "dentro de 2
  horas"), "this afternoon" (16:00), "tonight" (20:00) and "next week" (Monday, 9:00), and its answer shall win over the model's. A bare hour from 1 to 6 is in the
  afternoon, as for events ("at 5" is 17:00, and tomorrow's when 17:00 has passed; "jueves a las 5" is Thursday at 17:00). From 7 to 12 with no day it is the next one to come; with a day it is in the
  morning, 12 being noon ("jueves a las 8" is Thursday at 8:00). "De la tarde" and the like win. A due time and an event are read as today.
- R-44. "Later" with no time ("luego", "más tarde"), and a part of the day already past, shall open the choices of R-20, not pick one.

### Meetings

- R-50. HyperMe shall alert for a meeting at each pop-up reminder Google Calendar has for it: the event's own, or the calendar's
  defaults when the event uses them. Email reminders are ignored, and so are those more than 7 days ahead, which is as far as HyperMe reads.
- R-51. HyperMe shall also alert 2 minutes before, with Join, whatever Google says; when a calendar reminder falls 5 minutes or less
  before the start, only the join alert is raised.
- R-52. An event the user declined, focus time, out of office, a working location, a birthday, an all-day event and a cancelled one shall not alert.
- R-53. When Google's answer has no reminders field, only R-51 applies.

### In a call, and silence

- R-60. While another app has used the microphone for 30 seconds or more, to-do moments shall not be shown, only their mark. They wait until the call ends, or until one of them has been held for an hour, when all of them
  are shown. An hour counts from the later of the moment and the start of the call. Meetings are not held.
  Where the Mac cannot say which app uses the microphone, nothing is held.
- R-61. Hyper's menu shall have "Pause alerts for 1 hour", and "Resume alerts" while it runs. The morning card waits too. When it ends, R-6 and R-12 say what shows.
  A restart does not end the pause.
- R-62. Settings shall have one Alerts group with three rows: **To-dos with a time** (10 minutes before; at the time; 5, 15 or 30
  before; off), **Meetings** (as in Google Calendar; only 2 minutes before; off) and **A day with no hour means** (9:00). A reminder the user
  asked for comes even with the first row off.

### Cost

- R-70. With nothing due, alerts shall cost no wake-ups: one timer for the next moment. The only repeated check is one read of the
  time since the last input every 10 seconds, and only while an alert is up and nobody has touched the Mac (R-13).

## 5. Design

### Data

Everything is in `hyperme.sqlite3`; no new data leaves the Mac.

- **Table `alert` (slice 1, the next free migration; 16 today):** one row per moment: `key`, `at`, `until`, `state` (**open**, **answered**, **let go**) and `closed_at`. Nothing else is stored: "waits" is an open row with `at` past and `until` ahead, and
  whether it can be shown is worked out from what is true now. A crash with the alert up leaves its rows open, so it comes back; the seconds already used are kept in memory only, so it comes back with 60. The pause's end is kept beside it.
- **The key.** A to-do's: its id, the kind, and the time as it was given (the local day and hour, or the instant of a length), never an instant worked out from it. A meeting's: account, event id, start instant, kind, and for a
  *calendar* moment its minutes before. So two pop-ups of one event, and two events with one start, are different moments.
- **`until`.** *Ahead*: the due time. *Calendar*: the join moment. *Join*: the meeting's end. *On time* and *reminder*: none; they wait until shown.
- **Reconcile, in one transaction:** the moments wanted now against the rows. One with no row is written as open, or as let go when R-14 says so. An open one no longer wanted is deleted. A row that is answered or let go
  is never touched, except that it goes 30 days after it closed, and that giving a to-do a reminder opens its moment whatever an old row with that key says. An open one past its `until` is no longer wanted. `at` and `until` follow the zone and the settings. Doing it twice changes nothing. Titles are not copied into it.
- **Why undo needs nothing of its own.** Later answers nothing: it writes the reminder, and reconcile in that same transaction deletes the open due moments before it. ⌘Z writes the to-do back and reconciles: *ahead* is
  past, so it is let go; *on time* is ahead, so it is open.
- **What planning and the view read:** every open to-do (`open_now`) and every cached meeting, not today's (`snapshot(today)` and `meetings_on(today)`, used now, would leave out
  put-off to-dos and a meeting at 00:15).
- **On `task` (slice 3, next free migration):** `remind_at` (UTC milliseconds, null when none) and `remind_local` (the local day and hour, null for a
  length). Put off is `remind_at` ahead of now; back is `remind_at` past, which puts it in today's list, and first while it is of today (R-33). It is kept when it comes and is
  worked out again from `remind_local` only while it is still ahead, so flying west does not put a to-do off twice. `TaskUpdate`, `TaskGuard` and the undo step gain both.
- **On `events` (slice 6, next free migration):** `popups` (minutes, null when Google gave no field), `response` and `kind`. `defaultReminders` comes once per answer, beside the events, so the pull
  reads it from each page and fills `popups` of that page's events that use the defaults.
- **Trackers and other apps.** `upsert_mirror_now` overwrites a mirror's title, notes, due and link only, so a GitHub or Linear to-do can be put off and the
  sync leaves it so. Nothing is written back. If the tracker closes the issue, its open moments go (R-16). If the tracker changes the due time, the reminder stays.
- **Today's rule** lives twice, in `belongs_to` and in the store's `WANTED`: both become "not put off, and (the reminder has passed, or today's rule)", so both now take the time as well as the day, in the same change, with a test that compares
  them. Every other caller of `belongs_to` moves with them. `order_later` has every other open one, by its reminder or else its day, so no to-do is ever in neither.
- **Older HyperMe on the newer file:** as with every migration, not supported; nothing new here.

### Who does what

- `hyperme-core/alerts.rs` (new, pure): `wanted(tasks, meetings, rows, settings, zone)`, `reconcile(rows, wanted, now)`, and `view(rows, now, conditions)`, which gives the alert to show or none. It replaces `nudges_for`,
  `nudge_card` and, for these alerts, `held_rises`. Local time to instant is `sync::local_midnight`'s method, made general and used by both.
- The scheduler keeps its one timer, set for the next open row. It stops dropping: a moment whose time has come, late or not, only asks for the view again. So does everything that changes a condition: `Woke`, `Unlocked`, `Launched`, `ClockChanged`,
  `ZoneChanged` (these plan again first), the end of a dictation with nothing asked of Hyper, of a drag, a call or a pause, the quick panel, a Draft or a card letting the place go, an answer, and the end of the 60 seconds. One function decides what is up, from the rows and what is true now, whatever asked. The same timer also serves the end of a held hour, of a pause and of a row's `until`.
- **Alerts before syncs.** Today the loop awaits each job, so a slow sync on waking holds up the alerts. Slice 2 runs the syncs beside the loop, one at a time, and ends one that has not finished in 5 minutes (D-11).
- One writer: planning, putting off, answering and letting go each are one transaction, one after another, so an older plan never lands on a newer one. The runtime reports how an alert left (pressed, ran out, cut short) with **the keys it showed**; only those rows change.
  A moment that joined as the press landed stays open.
- `rise_on_its_own` keeps its order of who may show, for these alerts and for the other cards that rise on their own. It no longer holds a queue of these: refused, or replaced by another kind of card, their rows are still open, and the next free place asks for the view.
- Whether the user is away is spec 1276 slice 1's presence stream (it adds display-off). Nothing new is observed.
- `CallSense`, a trait in core with a macOS side in `hyperme-platform`, over Core Audio's process objects (`kAudioProcessPropertyIsRunningInput`), which say
  *which* process is using a microphone, so HyperMe's own use is left out. They need a newer macOS than 13; our minimum of 14.2 (#1477) has them as far as we know, and slice 8 checks it first.
  If it finds they need a newer one, nothing is held below it. The simpler device-wide flag (`kAudioDevicePropertyDeviceIsRunningSomewhere`) was rejected: it cannot leave HyperMe out, and on a headset with sound and microphone in one device, music may
  look like a call. Listeners, no poll, nothing recorded. The meetings version needs the same sense for its "Transcribe?" question and shall use this one.
- `dates.rs` gains a third reading, for reminders, and an answer that is a length; the readings of due times and events do not change.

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

## 7. What this changes in spec 1276

Written into that spec on 24 December 2026 (its D-12). Where a point names one of its rules, it means the rule as it read before.

1. The bubble of a to-do has Later opening the choices (R-24), and its key line reads "↵ Open · ⌘K Later · esc Close". Spec 1276 labels Esc "Later" but it only closes.
2. The choices are a state of the same bubble window, not a new one.
3. The time line of R-30 shows the time of the moment that has most left. It starts at the first input when nobody was there (R-13), stops while the choices are open and during a dictation, and then goes on with what was left, where its R-32 starts it again in full, and goes back when a moment joins.
4. Its R-21 and AC-15 have a newer alert replace the older, which stays as its mark. Here both are in one alert (R-6): the newest still plays its own move, the meeting is named first, and neither is lost. That alert takes another card's place only as R-6 says; another card may replace it, and its open moments come back (R-9). Between two other cards R-21 stays.
5. An alert holds no keys until someone is there, none when the first input after that is a key, and none during a dictation or within 30 seconds after one (R-13). Its serial and its keys change when what ↵ does changes (R-9).
6. Its R-22 has an alert wait "as today" while the panel or a Draft holds the place. For these alerts R-6 says when they wait.

Until its bubble ships, all of this is on today's card.

## 8. Not in this spec

- Alerts on the phone, by mail or in Slack; waking a sleeping Mac.
- To-dos that repeat ("every Monday"); reminders by place; "if nobody answers".
- Reminders on mail threads and on answers of Hyper. The table allows them; each needs its own decision.
- Reading macOS Focus: Apple asks for a permission and, as far as we know, an entitlement (not verified).
- Starting HyperMe when the Mac starts, planned in `docs/UX.md` ("Launch at login") and not built. Until it is, a reminder due after a restart waits until someone opens HyperMe (R-11).
- Detecting a shared screen. We found no public macOS call that tells an app. Most sharing happens in a call, which R-60 covers for to-dos.
- A limit on how long a Draft holds to-dos and calendar reminders: they wait, with only the mark, for as long as it is there, as today (spec 577, R-8f). Only a meeting's *join* gets past it (R-6).
- Writing reminders back to Google, GitHub or Linear. Calendars other than the main one, which HyperMe does not read.
- Google's own notifications: someone who has them on in the browser will see both.

## 9. Acceptance criteria

Slice 1 first adds `POST /rig/clock/<ms>`: it moves every clock the app reads (the scheduler's, planning's and the runtime's) and sends the wake event, so a test does not wait for real minutes
(`/rig/clock-ahead` moves only the wall clock of the runtime). Slice 2 adds `POST /rig/presence/<event>` and an idle time the test sets. The invented to-dos are the rig's.
A clause that needs a later slice is proved in that slice, by the same test grown: until then AC-6, AC-8 and AC-11 use due times and *join* moments. Reminders come with slice 3 (also AC-9's 9:00), Later on a mixed alert with slice 4, "remind me of it" with slice 5 and calendar reminders with slice 6.

**Slice 1**

- AC-1 (R-1, R-2): a to-do due in 20 minutes alerts 10 before; left alone, it alerts once more at its time and then never; answered with ↵ or Esc at the first, it does not. [check: e2e::todo_alerts_ahead_and_on_time]
- AC-2 (R-3, R-14): a to-do set 5 minutes ahead raises nothing at once and one alert at its time. [check: e2e::todo_set_late_alerts_on_time]
- AC-3 (R-15): a due time beyond a summer-time change, and one after the zone moves, are planned at their local hour; planning twice gives the same rows. [check: alerts::keeps_the_local_hour, alerts::planning_twice_changes_nothing]
- AC-4 (R-14): the first start on a store from the version before raises nothing for times already past; each kind of moment planned late does what R-14 says. [check: task_store::alert_migration_raises_nothing_old, alerts::planned_late]
- AC-5 (R-4, R-16): a to-do with no time never plans a moment; one done, dropped or moved takes its open moments and its alert away; a tick undone at 15:52, and a time changed and set back, are silent for 15:50 and alert at 16:00; a meeting moved or cancelled takes its old moments away, and the moved one alerts at its new time; with the store failing the alert still rises. [check: alerts::no_time_no_alert, alerts::a_meeting_that_moves, e2e::alert_without_the_store, e2e::closed_todo_takes_its_alert, alerts::undo_plans_again]

**Slice 2**

- AC-6 (R-7, R-8, R-11, R-15): with the Mac asleep, locked, HyperMe closed, or killed or locked while the alert was up, what passed is up within 10 s of the return, once, also with a calendar server that does not answer. Three to-dos are one alert, each named once; an ended meeting is not named. With two to-dos, a meeting running and one starting in a minute: ↵ joins the one starting; the other meeting and the to-dos stay up; Later then puts off the to-dos and the running meeting stays; Esc ends it. An hour passed by flying east alerts at once with the user there, on return if not; one answered does not alert again after flying west, but put off again to the same hour it does. [check: e2e::missed_alerts_come_back_as_one, e2e::a_mixed_alert, e2e::a_slow_sync_does_not_hold_alerts, alerts::a_zone_change_neither_loses_nor_repeats]
- AC-7 (R-13): with no input the alert is still up after 3 minutes, five to-dos later it is one alert, and it leaves 60 s after the first input; ↵ and Esc as that first input reach the app in front and answer nothing; with someone at the Mac a minute before, ↵ answers it at the first press. [check: e2e::alert_waits_for_someone, e2e::alert_answers_the_first_key, live::first_key_goes_to_the_app]
- AC-35 (R-13): a meeting's *join* comes during a dictation; the words are pasted, the alert rises, and ↵ reaches the app in front, not the meeting; the same with an alert that was already up, and with one that rises 20 s after the dictation ended; one that rises 40 s after it takes ↵. [check: e2e::keys_after_a_dictation, live::enter_after_a_dictation_goes_to_the_app]
- AC-8 (R-6, R-8, R-9): Ana (due 16:00) and Budget (a reminder) rise together at 15:59:30; at 16:00 the alert still names both, Ana once; Budget is let go at 16:00:30 and Ana at 16:01. Three to-dos 20 s apart are one alert that names the three. Two meetings at one time are both named and ↵ opens Today; one at its join moment beside another's 30-minute reminder has Join for the first; a meeting that joins just before ↵ is not opened by it. [check: e2e::alerts_at_once, alerts::which_join, e2e::a_joining_moment_takes_no_old_press]
- AC-9 (R-12): a return at 9:20 with the morning card due shows the card, the to-dos with a missed reminder or due time first, and no alert for them; at 9:19, with the card up, a meeting at 9:21 takes its place with Join, and the card is back after it; a card at 8:00 says nothing of a 9:00 reminder, which alerts at 9:00; a card that a dictation kept from rising, one cut short, and one that rises with nobody there let nothing go. [check: e2e::morning_card_counts_as_the_alert]
- AC-10 (R-11): on a real Mac that sleeps across the moment, the alert is there after waking. The hosted runners have not been shown to sleep and wake, so this is one run in the coordinator's slot; AC-6 is its machine half. [needs his Mac: M] [record: docs/results/<date>-alert-after-sleep.md]
- AC-11 (R-6, R-9): three to-dos and a meeting come due with the quick panel open, again with a Draft just touched in the place, and again during one dictation: only the mark, then one alert with the four. An alert up for 20 s when Chat is opened in the panel comes back for 40 s; one up when To do is opened does not. Three dictations 30 s apart leave the alert up, and it goes after 60 s without counting them. With a to-do waiting, a spoken question and a ticket preview each keep their card until it leaves, "remind me of it" acts before anything rises, and the alert comes after; an edited text left up for 2 minutes gives way to a meeting and is back after it, unchanged and holding no keys, and one touched a minute ago does not give way. A Draft untouched for 2 minutes, and a parked one, give way to a meeting's *join* and are back after it with every word typed in them, holding no keys; with its Edit form open, or typed in a minute ago, it stays and the meeting waits; a to-do waits in every case. [check: e2e::a_join_passes_a_draft_and_no_word_is_lost, e2e::everything_held_rises_as_one, e2e::alert_time_adds_up, e2e::an_alert_never_covers_an_answer] When a *join* passes a Draft while to-dos wait, the alert names only the meeting.
- AC-34 (R-70): with 200 to-dos and no moment due there is one timer and no input read; the idle budgets hold on the built app. [check: alerts::one_timer_for_the_next, job::idle_reads_nothing] [record: docs/results/<date>-alerts-idle.md]

**Slice 3**

- AC-12 (R-20, R-22, R-23, R-26): from a row in Home, each choice shows and sets the right time; ⌘Z restores the to-do as it was; Tomorrow is gone from ⋯. [check: e2e::put_off_from_home]
- AC-13 (R-21): "thursday" (9:00), "jueves a las 5" (17:00) and a day of the calendar are taken; a past time is refused with its words. [check: e2e::put_off_to_a_chosen_day]
- AC-14 (R-20, R-24): the same from a row of the quick panel, by keys alone. [check: e2e::put_off_from_the_panel]
- AC-15 (R-30 to R-32, R-34): both lists show the line, the order, three rows and the count; the numbers of today leave put-off ones out. [check: e2e::put_off_below_the_line, pages::today with put-off to-dos]
- AC-16 (R-33, R-4): a to-do planned for Friday and put off 1 hour today is in today's list when it comes, and at once with Bring back now, which raises no alert; at its time the to-do is first among the active ones, also after a restart, and alerts once; ignored, it does not alert again. [check: e2e::put_off_comes_back_once]
- AC-17 (R-5, R-16): put off past its due time, it is silent at the due time and shows it as past due on return; put off from its alert at 15:51 and brought back at 15:52, by ⌘Z or Bring back now, it is silent then and alerts at 16:00; a reminder answered at 15:55 silences 16:00; one put off to Monday 9:00 and then given a due time today by voice is in today's list and alerts for it; given a due time on Friday at 17:00 instead, it still speaks on Monday at 9:00, and is in today's list then; a tracker's new due time leaves it put off. [check: e2e::a_due_time_by_voice_brings_it_back, alerts::a_later_due_time_keeps_the_reminder, alerts::put_off_silences_the_due_time, alerts::brought_back_alerts_again]
- AC-18 (section 5): any open to-do is in exactly one of the two lists, in Rust and in the store, at every minute; every put-off one has its moment planned; a GitHub or Linear sync leaves the reminder; the tracker is sent nothing. [check: task_store::every_open_task_is_in_one_list, task_store::a_sync_keeps_the_reminder]
- AC-19 (R-15): "in 1 hour" keeps its instant and "Thursday 9:00" its hour when the zone moves. [check: alerts::a_length_and_an_hour_across_zones]

**Slice 4**

- AC-20 (R-20, R-24, R-25): on an alert, ⌘K and 2 put it off one hour, with and without "0 At 16:00" in the list; Esc from the choices goes back, Esc again closes it and it does not return; a letter closes the choices and reaches the app, and so does the next digit; 15 s close them; before ⌘K a typed digit reaches the app in front. 6 opens the quick panel on that to-do with the cursor in the field: "jueves" puts it off; the panel closed without a day brings the alert back. [check: e2e::later_on_an_alert, e2e::pick_a_day_from_an_alert, live::digits_reach_the_app, live::click_on_a_choice_puts_off, live::click_elsewhere_closes_the_choices]
- AC-21 (R-20): on the alert ahead, "At 16:00" is first, is 0, and alerts at 16:00. [check: e2e::later_at_its_time]
- AC-22 (R-7): Later on an alert of three puts off the three, and ⌘Z on the Done card brings back the three; with a meeting in it, the meeting is back after the card with the time it had left. The card running out leaves the three put off; a dictation started during its 10 seconds neither undoes it nor loses the meeting, which is back after both. [check: e2e::later_done_card, e2e::later_on_several]

**Slice 5**

- AC-23 (R-40, R-41): each sentence, in both languages, sets the reminder and no due time, "at 5" said at 14:00 being 17:00 today; two matches ask which. [check: e2e::remind_me_by_voice]
- AC-24 (R-42): "recuérdamelo el jueves" with the alert up, 4 minutes after it, after a to-do added by voice, and with none of them: the right one, or the question. [check: e2e::remind_me_of_it]
- AC-25 (R-43, R-44): the reader's table of phrases with the exact hour of each, 20 in each language, and today's table of due times and events unchanged; "jueves a las 8" is 8:00 and "jueves a las 8 de la tarde" 20:00; "luego", and "this afternoon" said at 17:00, open the choices. [check: remind::reads_reminders_in_english, remind::reads_reminders_in_spanish, commands_tasks::every_time_in_a_reminder_is_accounted_for, commands_tasks::no_time_in_a_reminder_asks_when, e2e::later_with_no_time_asks]
- AC-26: the real model on those 40 phrases and on the existing set of commands: no command that worked before gets worse, and 38 of 40 right. A paid run, started with its count and cost known. [needs a person: P5] [record: docs/results/<date>-remind-me-phrases.md]

**Slice 6**

- AC-27 (R-50, R-51, R-53): the calendar's defaults, an event's own, none, an email one, one of 5 minutes, two pop-ups on one event, two events at one start, and an answer without the fields give the moments of the table in section 3. [check: alerts::meeting_moments, e2e::calendar_reminder_alerts]
- AC-28 (R-52): declined, focus time, out of office, working location, birthday, all day and cancelled plan nothing; an invitation not answered does. [check: alerts::events_that_do_not_alert]
- AC-29: a real answer of the test account, with a default reminder and an event of its own, has the fields and gives those moments. The live connector check (`examples/test_account.rs check`) asserts it from then on. [record: docs/results/<date>-calendar-reminders.md]

**Slice 7**

- AC-30 (R-62): each setting changes the next moments at once; with to-dos off a reminder still comes. [check: e2e::alert_settings, pages::settings alerts]
- AC-31 (R-61): a pause holds everything, Resume or its end raises one alert, and the pause survives a restart. [check: e2e::pause_alerts]

**Slice 8**

- AC-32 (R-60): with a scripted call, a to-do shows only its mark and rises at the end; at one hour it rises anyway; a call that ends with the Mac locked leaves it for the return; a meeting rises at once; Hyper's own dictation, and music on a headset, are not a call. [check: e2e::a_call_holds_todos, alerts::what_is_a_call]
- AC-33 (R-60): another process that opens the microphone on a real Mac is seen, and seen to stop, with idle CPU unchanged. [check: live::call_is_noticed]

### Slices, in order

| Slice | What | Criteria | Waits for |
| --- | --- | --- | --- |
| 1 | **The two known faults:** an alert at the hour, and one for a to-do set under 10 minutes ahead. The rows, the view and the right local hour come with it. What a dictation, the panel or a Draft holds is still held as today until slice 2 | AC-1 to AC-5 | nothing |
| 2 | Nothing is lost: away, locked, closed, several at once; syncs beside the loop | AC-6 to AC-11, AC-34, AC-35 | 1. Display-off joins when spec 1276 slice 1 is in |
| 3 | Remind me later in Home and the quick panel, and the list below the line | AC-12 to AC-19 | 2, or a reminder due with the lid shut would never speak |
| 4 | Later on the alert itself | AC-20 to AC-22 | 3; on the card if spec 1276 slice 2 is not in |
| 5 | By voice | AC-23 to AC-26 | 3 |
| 6 | Meetings with Google's reminders | AC-27 to AC-29 | 1; its first step reads one real answer of the test account |
| 7 | Settings and the pause | AC-30, AC-31 | 2; the Meetings row with 6 |
| 8 | Quiet in a call | AC-32, AC-33 | 2 |

## 10. Pre-mortem

It is three months later and this failed. Why?

| Why | What prevents it |
| --- | --- |
| It nagged: every to-do spoke twice, then again | the second alert only if the first got no answer (R-2); a reminder comes once (R-4); no time, no alert; one alert for all that waits (R-6), and each moment is let go once shown (R-9) |
| Monday at 9:00 there were nine alerts | one alert for all of them; the morning card counts (R-12) |
| A reminder never came and nobody knew | the written plan (R-11); the row returns to the top by itself (R-33), so a lost bubble is still not a lost to-do |
| Esc was pressed by habit and the reminder was gone | the to-do stays among the active ones, first if it was a reminder; only its alert is over |
| ⌘K or a digit was stolen from the app in front | digits only after ⌘K (R-24). ⌘K itself is held while the alert is up, 60 seconds: to watch in use |
| Someone put things off until the list below was a graveyard | three rows and a count; nothing hidden. How many are put off more than three times is worth a look at local counts later |
| "Remind me of it" moved the wrong to-do | three known referents or a question (R-42), and ⌘Z |
| Someone came back to the desk and their first key answered an alert they had not read | no keys held until someone is there (R-13) |
| A flight, a ⌘Z or a tracker edit left a reminder closed for good | only an answer or 60 seconds on screen closes a moment; the key is the time as given (section 5; AC-5, AC-6, AC-17) |
| Things kept joining and the alert stayed up all morning | each moment has 60 seconds in all, however often it is cut, and Esc ends all of it (R-7, R-9) |
| Two alerts for each meeting, Google's and ours | said in Settings beside the row; Meetings can be "only 2 minutes before" |
| A muted call, or an app that holds the microphone, hid alerts | the mark at once, and one hour at most (R-60) |

## 11. Decisions

D-5 to D-10 come from one question that named the six recommendations; he answered "Sí a las seis". Where a row holds more than the question said, it says where that was shown to him.

**Taken here, his to overrule** (in the spec he approved, but not named in the question he answered): declined events do not alert (R-52); Remind me later replaces Tomorrow (R-26); one list below the line for put off and planned for later (R-30); no sound (R-10); a meeting's *join* takes the place of a Draft that is parked or was left untouched for 2 minutes, and the Draft comes back after it (R-6), which amends spec 577, R-8f. With the Draft's Edit form open, the meeting waits with only the mark. "Thursday" at 9:00 alerts also when the morning card came earlier (D-10).

| D | Decision | Who |
| --- | --- | --- |
| D-1 | Put-off to-dos sit below the active ones with only a small separation and no sections; put off by minutes, hours, days or to a day | Owner, 23 December 2026, in his feedback |
| D-2 | Alerts are Hyper's own, never macOS notifications | `docs/UX.md` and spec 92, unchanged |
| D-3 | Reminder and due time are two things | this draft: a tracker overwrites the due time, and a deadline should not move because someone was busy |
| D-4 | Moments are answered one by one and the alert is only a view of those that wait | this draft, after the third critic. Rejected: an alert answered as a whole, with rules for replacing, merging, holding and returning; each rule lost or repeated something in a case the others made |
| D-5 | A to-do with a time speaks 10 minutes before, and at its time if nobody pressed anything on the first (was Q-1). Not taken: only at its time; always both | Owner, 23 December 2026, by button |
| D-6 | On the alert, Later opens the times and Esc closes it for good (Q-2). Not taken: Esc puts it off 30 minutes | Owner, 23 December 2026, by button |
| D-7 | Meetings speak when Google Calendar's reminders say, and 2 minutes before with Join (Q-3). Not taken: only Google's; as today | Owner, 23 December 2026, by button |
| D-8 | What was missed while away comes as one alert on return; in the morning, the morning card with it first (Q-4). Not taken: only the mark | Owner, 23 December 2026, by button. The clause about the morning card was not in the button's question: it was on his page and in the coordinator's message to him |
| D-9 | During a call to-dos wait until it ends, one hour at most (R-60), and meetings do not (Q-5). Not taken: everything shows | Owner, 23 December 2026, by button. The hour was not in the button's question: it was on his page |
| D-10 | "Thursday" with no hour alerts at 9:00; for someone who arrives after 9:00, that day's morning card is the alert (Q-6). Not taken: only that day's morning card | Owner, 23 December 2026, by button. The clause about arriving later was not in the button's question; it was on his page and in the coordinator's message to him. That 9:00 also alerts when the morning card came earlier is taken here, his to overrule |
| D-11 | A sync that has not ended after 5 minutes counts as failed, and the next one runs | the session that built slice 2, 24 December 2026; not asked of the owner. The calls to a server have no limit of their own, so one that never answers would hold up every later sync. 5 minutes is well over an ordinary first read (about ten pages) and well under the 30 minutes between syncs. An estimate, not a measurement: several very full mailboxes in one sync could pass it |

## 12. Design review

Both gates read the first version, each in a clean context, on 23 December 2026. No review counts as the owner's approval.

| Gate | Answer | What changed |
| --- | --- | --- |
| Critic | FIX FIRST, 11 findings | the alert at the hour comes when the first was ignored (R-2); undo and Bring back now plan again (R-16); zone changes neither lose nor repeat (R-15); meetings about to start are named on return (R-11); no flood of old calendar reminders (R-14); the morning card counts only once the hour has passed (R-12); "at 5" is 17:00 (R-43); alerts nobody was there for merge (R-13); slice 3 waits for slice 2; what keeps a returned to-do first (R-33); what Join opens (R-6) |
| Architect | CHANGE FIRST, 14 findings | the row's key is the time as given; why a row closed; what planning reads; `remind_at` is kept; no keys held with nobody there; alerts before syncs; per-process microphone use; one writer; the pause is stored; a reading of its own for reminders; how the calendar's defaults reach each event; one clock for tests; honest tags on AC-10 and AC-26; migration numbers left open |

Later passes, each by a fresh critic:

| Pass | Answer | What changed |
| --- | --- | --- |
| Second | FIX FIRST, 6 findings | keys work at once for someone at the desk; the choices let the digits go; a hold that ends, or a flight, always raises what waits |
| Third | FIX FIRST, 7 findings | sections 3 to 5 written again around one idea (D-4), which removes the rules for replacing, merging and missing; mixed alerts (R-7, R-8); where "Pick a day" opens (R-25); a to-do planned for later comes back into today (R-33); keys of meeting moments; everything held rises as one (R-6) |
| Fourth | FIX FIRST, 4 findings | an alert never covers what the user asked for (R-6); 60 seconds per moment, added up, and an alert that is up stays during a dictation (R-9); the morning card waits for someone too (R-12); Q-4 and Q-6 say what the mornings are like |
| Fifth | FIX FIRST, 4 findings | no keys after a dictation (R-13); a day or due time given by the user ends the put-off (R-23); where ⌘Z lives after Later (R-23); a card left up holds an alert for 2 minutes at most (R-6) |
| Sixth | FIX FIRST, sentences only: the model holds | a later due time keeps the reminder (R-23); a meeting's *join* passes a Draft left alone (R-6); clicks only for 30 seconds after a dictation (R-13). The same critic read these answers and said MERGE at `380bfff` |
| After approval, on the pull request | FIX FIRST, text only | how one alert and other cards replace each other, and when it waits, now the same here and in spec 1276; what the owner was asked and what he was only shown (section 11); the plan of slice 1 |

The rule numbers in the first table are those of the version it read; R-6 to R-16 have changed since.

**Not taken, and why:** holding ⌘K only near the pointer (critic, optional) stays as a thing to watch, in section 10. Whether hosted runners can sleep was not tried.
