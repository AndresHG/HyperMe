# Home → Commands: design note (#231)

**Status:** approved by the owner, 29 November 2026 ("Approve all three"); its open question (how Steps read) answered by the owner the same day. **Size:** M: the acceptance criteria are at the end of this note and copied to the issue
([#231](https://github.com/AndresHG/hyperme/issues/231)).
**Version:** 0.2, behind the "0.2 preview" switch (removed on 4 December 2026: always on). **Traces to:** spec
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
| Outcome | a small label, one of the six outcomes of spec 27 R-28: Done, Confirmed, Dropped, Undone, Failed, Took too long (Insights uses the same list and labels) |
| Action on the right | **Undo** for a local action done today and not undone; **Open** for an outside action with a link; **Retry** for a failed one |

Questions are not listed here: they live in Chat (#271). Voice edits (spec 151) are listed, as
"Edit · Make this shorter", with no Undo here (the edit was undone with ⌘Z in place or not at all).

Filter at the top, by group: **All**; **Done** (done, confirmed); **Needs a look** (failed, took
too long, dropped). Undone rows show under All only. Search as in History. Insights opens this
page with All selected (spec 235, R-8).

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

## Acceptance criteria

*(fake)* runs in CI with fixtures and a paused clock. Each cites what it proves.

- AC-1 *(fake)*: A fixture of commands over three days lists them in day cards, newest first, 50 at
  a time, with time, what was said (name stripped), what Hyper did and the outcome label; a question
  in the fixture is not listed, and a voice edit is listed as "Edit · …" with no Undo. (What the
  page shows; spec 27, R-28)
- AC-2 *(fake)*: One command of each of the six outcomes shows its label; Done lists done and
  confirmed, Needs a look lists failed, took too long and dropped, and All lists all six. (Filters)
- AC-3 *(fake)*: Undo on a local action done today reverses it in the task store and the row turns
  Undone; at 23:59 the Undo is there, and after local midnight it is gone. (Undo until the end of
  the day; spec 27, R-15a, C-5)
- AC-4 *(fake)*: Undo of an `add_tasks` chain of three removes all three tasks in one step. (Chain
  undo)
- AC-5 *(fake)*: When the task was edited after the command, Undo asks "Edited since. Undo
  anyway?" once; Cancel changes nothing, and Undo anyway applies it. (Edited since)
- AC-6 *(fake)*: An outside action shows Open with its link and no Undo; a failed one shows Retry,
  which runs the command again only after a new ↵ (spec 27, R-16: no automatic retry). (Actions)
- AC-7 *(fake)*: The details sheet shows You said, Hyper understood (both dates when the words and
  the model disagree), Steps in plain words with no tool name or JSON until Show details, and the
  stage bars. (The details sheet; spec 27, R-11)
- AC-8 *(fake)*: With history off, rows come from traces only, "What you said" is hidden with the
  History-is-off line, and Undo still works on today's local actions. (Where the data comes from)
- AC-9 *(fake)*: With 1 000 commands in the fixture, the first rows arrive in under 100 ms on CI's
  machine as a guard. (Budgets; the 0.2 preview switch that hid the section was removed, #497)
