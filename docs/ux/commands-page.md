# Home → Commands: design note (#231)

**Status:** draft, 29 November 2026; its open question (how Steps read) answered by the owner the same day. **Size:** M, so the acceptance criteria live in the issue
([#231](https://github.com/AndresHG/hyperme/issues/231)); this note is the short design behind them.
**Version:** 0.2, behind the "0.2 preview" switch. **Traces to:** spec
[27](../../specs/27-voice-commands/spec.md) R-15a, R-28, R-29 and C-5; spec
[182](../../specs/182-trace-store/spec.md) (trace store); spec [98](../../specs/98-home-window/spec.md)
(Home sections, History's day cards and details sheet). **Mockup:**
[commands-page.svg](commands-page.svg).

Why M and not L: no new part, no new provider, nothing new leaves the Mac. It is one Home section
reading data that spec 27 slice 9 already writes (history fields, R-28) and the trace store already
keeps (R-29), plus the Undo that spec 27 R-15a and C-5 already decided.

## What the page shows

A list in History's shape (day cards, newest first, 50 at a time), one row per command:

| Column | From |
| --- | --- |
| Time | history item `started_ms` |
| What you said | the history item's transcript, name stripped ("remind me to call the dentist tomorrow at 10") |
| What Hyper did | the tool's plain-words label and the main field ("Task · Call the dentist · Fri 10:00", "GitHub issue · hyperme#312") |
| Outcome | a small label: Done, Confirmed, Dropped, Undone, Failed, Took too long |
| Action on the right | **Undo** for a local action done today and not undone; **Open** for an outside action with a link; **Retry** for a failed one |

Questions are not listed here: they live in Chat (#271). Voice edits (spec 151) are listed, as
"Edit · Make this shorter", with no Undo here (the edit was undone with ⌘Z in place or not at all).

Filter at the top: All, Done, Needs a look (failed, took too long, dropped). Search as in History.

## The details sheet

A click or Space opens a sheet, as History rows do (spec 98, R-11):

1. **You said**: the transcript, with Play while the audio is kept.
2. **Hyper understood**: the route, the tool, and its fields as a short form ("Title: Call the
   dentist · When: tomorrow at 10 → Fri 27 Nov, 10:00"). When the words and the model's date
   disagreed (spec 27, R-11), both.
3. **Steps**: what the agent did, in order: keyword or classifier stage, the tool call, the
   preview shown and the key pressed (↵ confirmed, Esc dropped), the result (task id, issue link) or
   the error in plain words. The raw tool name and JSON fields sit behind **Show details** (owner,
   29 November 2026: plain steps by default, raw calls behind Show details).
4. **Timing**: the trace's stage bars (router, classifier, fields, release to card), as History's
   details sheet draws them for dictations.
5. Actions: Undo / Open / Retry, Copy what you said, **Paste as text** (spec 27, R-15), Delete.

## Where the data comes from

- **History** (spec 27, R-28): transcript, audio, route, tool, fields, class, outcome, result
  link. These are text, so they live in `history.sqlite3` with dictations and follow the history's
  retention and size limit.
- **Trace store** (spec 182; spec 27, R-29): timings and outcome, no text. Joined by history id.
- With history off: the page lists commands from the trace store only (time, tool label, outcome,
  timings) with "What you said" hidden and the History-is-off line, as History does (spec 98,
  R-19). Undo still works on today's local actions, because the undo record lives in the task
  store, not in history.

## Undo until the end of the day (spec 27, C-5)

- A local action stores its inverse with the task store change (the same record ⌘Z uses for its
  5 seconds, spec 92 T-3), kept until local midnight.
- Undo on a row applies it if the task has not changed since; if it has ("Edited since. Undo
  anyway?"), it asks once. Undo of a chain (`add_tasks`) removes the whole chain.
- Outside actions have no Undo: the row offers Open, so the user undoes it where it lives. HyperMe
  never deletes outside on its own.

## Budgets

- Opening the page with 1 000 commands: first rows in under 100 ms (one indexed query on
  `started_ms`, paged in fifties). No new idle cost: the page lives in Home, freed when it closes.

## Out of scope

- Re-running a command from the page with changed fields (needs card editing, C-7: after 0.2).
- Commands from other devices, export, charts (Insights, #235, counts commands).
