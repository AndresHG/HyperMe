# Calendar `create_event`: write scope, schema, answer and time zone, 4 December 2026

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro, 16 GB, macOS 26.6.2
- **Network:** home network, not measured; latencies below include it
- **Tool:** `crates/hyperme-providers/examples/google_live_check.rs`, `CALENDAR_WRITE` mode, four
  runs by hand on the owner's personal Google account and his own OAuth client; the owner
  approved both consent pages
- **Spec:** [specs/232-calendar](../../specs/232-calendar/spec.md), slice B1 (informs R-32 and B2)

Names, shapes, scopes and timings only: no event content, address, account name, event id or
zone is recorded. Nothing was revoked; the check's own Keychain entry (`google:livecheck`) was
deleted at the end.

## Scopes

Each sign-in asked the calendar read scopes of the preset
(`calendar.calendarlist.readonly`, `calendar.events.readonly`) plus one write scope. The scopes
granted were read back from Google's `tokeninfo` endpoint.

| Write scope asked | Granted at consent | `create_event` on `/mcp/v1self` |
| --- | --- | --- |
| `https://www.googleapis.com/auth/calendar.events.owned` | Yes | **Refused**: the HTTP call failed with "Insufficient scope" (a transport error in rmcp, not a tool answer with `isError`), 138 ms |
| `https://www.googleapis.com/auth/calendar.events` | Yes | **Accepted**: event created, 1064 ms |

The full `https://www.googleapis.com/auth/calendar` scope was never asked. **For R-32: the
narrowest scope `create_event` accepts is `calendar.events`.** `calendar.events.owned` is
granted by Google's consent page but refused by the Calendar MCP server.

## `create_event` input schema (`tools/list`, the same on `/mcp/v1self` and `/mcp/v1`)

Description: "Creates an event on the given calendar." Annotations: `read_only=false`,
`destructive=false`, `idempotent=false`.

Required: `summary`, `startTime`, `endTime`.

| Property | Type | Notes from Google's schema |
| --- | --- | --- |
| `summary` | string | Title |
| `startTime` | string | ISO 8601 such as `2026-04-30T10:00:00`. "Pass the local time with no UTC offset and no trailing `Z`; only include an offset if the user themselves stated one." If the user named a zone, no offset and the zone in `timeZone` |
| `endTime` | string | Same rules as `startTime` |
| `timeZone` | string | IANA name. Only when the user states a zone; otherwise unset and "the server resolves the user's time zone automatically" |
| `allDay` | boolean | Start and end treated as midnight; `endTime` on the day after the last day |
| `calendarId` | string | Default: primary calendar |
| `description`, `location`, `colorId`, `visibility`, `googleMeetUrl` | string | |
| `addGoogleMeetUrl`, `useDefaultReminders` | boolean | |
| `availability` | enum | `AVAILABILITY_UNSPECIFIED`, `AVAILABILITY_BUSY`, `AVAILABILITY_FREE` |
| `eventType` | enum | `EVENT_TYPE_UNSPECIFIED`, `DEFAULT`, `OUT_OF_OFFICE`, `FOCUS_TIME`, `WORKING_LOCATION`, `BIRTHDAY`, `FROM_GMAIL` |
| `notificationLevel` | enum | `NOTIFICATION_LEVEL_UNSPECIFIED`, `NONE`, `EXTERNAL_ONLY`, `ALL`; default `ALL` |
| `attendees` | [Attendee] | `{email (required), displayName, optionalAttendee, resource, additionalGuests, responseStatus, ...}`; the user is added when there is another attendee |
| `attendeeEmails` | [string] | Deprecated |
| `attachments` | [Attachment] | `{fileUrl (required), title}` |
| `overrideReminders` | [Reminder] | `{method, minutes}` |
| `recurrenceData` | [string] | RRULE, RDATE, EXDATE |
| `guestPermissions` | object | `{guestsCanInviteOthers, guestsCanModify, guestsCanSeeGuests}` |
| `workingLocationProperties` | object | For `WORKING_LOCATION` events |

The output schema is the Event (`id`, `htmlLink`, `start`, `end` as `DateOrDateTime`,
`status`, `organizer`, `creator`, `attendees`, ...), the same as `get_event`.

`/mcp/v1self` lists 8 tools (no `delete_event`); `/mcp/v1` lists 9 (with `delete_event`,
`destructive=true`, input `{calendarId, eventId (required), notificationLevel}`).

## The answer

One test event was created on the primary calendar, 30 minutes on the next day, no guests,
`notificationLevel: NONE`, with `startTime` and `endTime` as local times with no offset and no
`timeZone`.

| Check | `create_event` answer | `get_event` of the same id |
| --- | --- | --- |
| Shape | `{availability, conferenceData, created, creator, end, eventType, htmlLink, id, organizer, start, status, summary, updated, visibility}` | `{conferenceData, created, creator, end, eventType, htmlLink, id, organizer, start, status, summary, updated, useDefaultReminders}` |
| Wrapped in another object | No: the Event itself (structured content) | No |
| `id` | Present, 26 characters | Same |
| `htmlLink` | `https://calendar.google.com/calendar/event?eid=...` | `https://www.google.com/calendar/event?eid=...` (another host for the same event) |
| `start` / `end` shape | `{dateTime, timeZone}` | `{dateTime, timeZone}` |
| `dateTime` form | UTC with `Z` (the matching UTC time for 10:00 local) | Local with offset (`...T10:00:00±HH:MM`) |
| `timeZone` | The account's zone (IANA name) | Same |
| `status`, `eventType` | `confirmed`, `DEFAULT` | Same |
| `organizer`, `creator` | `{email, self}` | Same |

## Time zone

- A local time with no offset and no `timeZone` is taken in the account's own zone: 10:00 sent
  became 10:00 in the account's zone (the matching UTC time in the `create_event` answer), and the event's `timeZone` is set to
  that zone.
- The same instant comes back in two forms: `create_event` gives UTC (`Z`), `get_event` the local
  offset. A reader must parse both as an instant with offset and not compare strings.
- Google's schema asks for an offset only when the user stated one, and for `timeZone` (IANA)
  only when the user named a zone. Not tried here (one event only): an explicit `timeZone`, an
  offset in `startTime`, and `allDay`.

## Clean-up

- The test event was deleted with `delete_event` on `/mcp/v1`. Google asked an approval ("Allow
  HyperMe to use delete_event?"); the first choice was picked in the terminal (the calendar's
  first choice is `ALLOW_ONCE`, as in the 27 November check), and the answer was an empty object
  with no error. The owner then checked his calendar: the event is gone.
- The `google:livecheck` Keychain entry was deleted after each scope's runs. Google's revoke
  endpoint was never called.
- Signing in with `calendar.events` added that scope to the owner's grant for his own OAuth
  client. Existing tokens of his installed HyperMe keep their own scopes.

## For slice B2

- The preset's write scope is `https://www.googleapis.com/auth/calendar.events`; the full
  `calendar` scope goes into `forbidden_scopes`.
- A token without the write scope fails at the HTTP level ("Insufficient scope"), before any
  tool answer: the gate should not rely on an `isError` answer to spot a missing scope.
- `create_event` needs only `summary`, `startTime`, `endTime`; send local times without offset and
  leave `timeZone` unset unless the user named a zone; set `notificationLevel` to `NONE` (no guests).
