# Calendar: an event said aloud, on the owner's account (spec 232 AC-20)

- **Date:** 5 December 2026
- **Machine:** the owner's Mac (Apple Silicon, macOS 26)
- **Build:** the installed HyperMe.app from master at 18979b0, with the 0.3 preview on
- **Steps:** [`specs/232-calendar/live-check-ac20.md`](../../specs/232-calendar/live-check-ac20.md)

Pass or fail only. No event title, account, event id or time zone is recorded, and no timings
were taken.

The owner ran the check on the installed app, not on a test copy. After turning on the 0.3
preview, he signed in again so that Google could ask for the `calendar.events` scope.

## Result: pass

| Step | Check | Result |
| --- | --- | --- |
| 3 | Consent asks to read the calendar and to view and edit its events (`calendar.events`) together, and never for the full calendar scope | Pass |
| 4 | The card shows the event; Esc leaves nothing in Google Calendar | Pass |
| 5 | ↵ adds exactly one event, and the done card shows Open | Pass |
| 6 | Open shows the event in Google Calendar at the time the card showed | Pass |
| 7 | Home → Calendar shows the event at once | Pass |
| 8 | The test event is deleted by hand in Google Calendar | Done |

## Not covered

- **`timeZone` when the Mac's zone differs from the account's zone** (the optional step):
  unverified.
- **Retry with the network off** (R-30, the optional step): not run.

## Seen during the check, not part of AC-20

These are being investigated separately:

- Home → Calendar showed a warning line saying Google Calendar could not be reached, for one
  account.
- Events deleted in Google Calendar still showed in Home → Calendar.
