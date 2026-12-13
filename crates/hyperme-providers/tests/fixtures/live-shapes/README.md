# Live answer shapes

The key names and JSON types of Google's MCP answers that HyperMe reads, one file per tool,
never a value (T-3 AC-8 and AC-9 of `docs/plans/2026-12-10-test-system.md`). The connector check
(`examples/test_account.rs check`) compares each live answer with its file, and a difference
fails the check. `tests/fake_shapes.rs` holds the fake MCP answers in
`crates/hyperme-standin/src/google.rs` to the same files, on every pull request. A new shape reaches the
tree only by a pull request: `check --record <folder>` writes the live shapes there for one.

Format (`examples/support/shapes.rs`): an object maps keys to shapes, an array holds its items'
shape, a type is `string`, `number`, `boolean`, `null`, `any`, or several joined by `|`; a key
ending in `?` may be missing.

Where the files come from, until the first recorded run replaces them:

| File | Source |
| --- | --- |
| `search_threads.json` | `docs/results/2026-11-27-google-live-check.md` (the output schema: `threads`, `omittedContent`, `resultCountEstimate`, `nextPageToken`; a thread's `id` and `messages`; a message's `subject`, `sender`, `snippet`, `internalDate`, `labelIds`), with the preset's own reads; empty lists are left out, so lists are optional |
| `list_events.json` | the same result and the preset's note (`google.toml`, read 1 December 2026): `events`, `nextPageToken`; an event's `id`, `summary`, `start`, `end`, `conferenceUrl`, `htmlLink`, `status`, `organizer`, `attendees` |
| `create_event.json` | `docs/results/2026-12-04-calendar-create-event.md` (the answer's keys, `start` and `end` as `{dateTime, timeZone}`, `organizer` and `creator` as `{email, self}`) |
| `create_draft.json` | `docs/results/2026-12-03-mail-draft-summary.md` (`id`, `messageId`, `threadId`, `viewUrl`; "the message fields" were not listed, so the first live run will report them) |

Types the sources did not give (`internalDate`, `omittedContent`, `resultCountEstimate`,
`conferenceData`) are written as `any` or as the likely types joined by `|`.
