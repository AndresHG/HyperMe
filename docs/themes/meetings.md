# Meetings

## What it is

Transcribing a call on the user's Mac after a yes, and what comes out of it: text, a summary, decisions, open items and
the to-dos that wait to be accepted. It is the main part of 0.4. It also holds the piece that knows a call is on, which alerts share.

Not here: dictation's microphone and speech ([dictation-speech.md](dictation-speech.md)), the to-do list itself
([tasks-home.md](tasks-home.md)), the calendar and the trackers ([mail-calendar-connectors.md](mail-calendar-connectors.md)),
and a summary made by the user's own agent ([deep-runs-agents.md](deep-runs-agents.md)). Learning from meetings belongs to the knowledge base (0.6).

## Decisions

- "Transcribe?" every time; never a recording without a yes (owner, 27 November 2026).
- On the Mac first: Apple's recognizer; cleanup in the cloud (Groq by default), on this Mac, or off (owner, 26 November 2026).
- The twelve answers of 24 December 2026: sound kept 30 days, calls first, a small red sign, stops by itself at hang-up,
  the user's own to-dos wait apart, a section of its own, and the rest, in
  [spec 1293](../../specs/1293-meetings/spec.md), section 13. He approved the spec the same day.
- Four more the same day: the card waits 5 seconds of call sound; the text may go to his own services; HyperMe goes on and asks
  when it cannot see the end; an accepted to-do carries no link to its meeting until contexts exist (0.6).

## Rules

- **The costly failure is recording without a yes, or going on after the call.** Anything that opens or closes a stream gets two
  independent reviews, and its proof comes from outside the app, not from our own state.
- Tests use invented speech. Real meetings follow section 11 of the spec: only on the owner's Mac, no provider but Anthropic, totals only in public.
- The sound never leaves the Mac, in any setting.

## Open questions

- Everything slice 0 measures
  ([tasks](../../specs/1293-meetings/tasks.md)).
- Who writes the notes: a full choice, planned in the spec's section 7. Not run; it needs his yes.

## Budgets

Section 8 of the spec: nothing added at rest, a measured hour of a call, and key-down unchanged with a meeting open. The hour's numbers are provisional until slice 0.

## Links

- [Spec 1293](../../specs/1293-meetings/spec.md), issue [#1293](https://github.com/AndresHG/hyperme/issues/1293).
- [Research](../research/2026-12-23-meetings-0-4.md) and [test T-1](../results/2026-12-23-two-recognizers.md).
- `crates/hyperme-core/src/call_sense.rs`: which apps use the microphone and which play sound, and since when. One sensor for meetings and for
  alerts (spec 1291), each with its own rule on top. The plain part only; the macOS side is slice 1a-2.
- `crates/hyperme-core/src/meeting.rs`: when a recording may start and every way it ends. The only place that makes a `Consent`. It is given
  events and the time and says what to do; it opens nothing. Slice 1c-2 puts streams and cards on it.
