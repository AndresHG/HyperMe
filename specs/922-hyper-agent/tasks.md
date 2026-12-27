# Spec 922: slices 1 and 2

Only slice 1 is broken down here, with what slice 2 holds at the end; the rest are the table in [the spec](spec.md), section 7. Started on 24 December 2026 (the spec's status line), beside
slices C and S, off for everyone. It needs no paid run, no key and no other slice.

## What it does

"Hyper, ¿cuándo quedé con Lucía Prado por última vez?", spoken or typed. Hyper shows "Looking at your calendar", finds the event, and the card
gives the date with a link to it. The answer is kept in Chat, and a follow-up works.

It is the smallest task that crosses every part: the door, the loop, a read of his things, the card and the thread. It changes nothing outside, so the
costly failure here is narrower: **a command that works today is taken by the agent, or calendar text reaches somebody other than the model set for it.**

## Reused, and what is new

Checked on `master` at 2f28a8c.

| Need | What exists | What is done |
| --- | --- | --- |
| The loop | `Answers::run` in `crates/hyperme-core/src/chat.rs`: rounds, deadline, idle limit, calls checked against their schema | Moved to `agent::run` with parameters; Chat calls it |
| The model | `AnswerModel`, and its client over the provider layer | Used as it is, with a task of its own, `[models.agent]` |
| The door | `Stages` in `commands/stages.rs`: a keyword hit, a joined call, a rescue | One more tool, `work_it_out`, and one more outcome |
| A spoken question | `dictation.rs` and `commands/questions.rs` send it straight to Chat, before the router | With the door open, the router first (R-2a) |
| From the router to a card | `voice_commands.rs`: `answer` and `today` leave as `Handed::Question` | A second way out beside it |
| Keeping and streaming a turn | `run_turn` in `app/src-tauri/src/chats.rs`, which mail turns already share | One more kind of turn |
| Reading the calendar | The preset's `list_events`, whose `fullText` and `pageToken` were seen live (`docs/results/2026-11-27-google-live-check.md`), and the paging inside `sync.rs` | One read tool for the model over it: words and dates in, every page read, ending now for "last time". What `fullText` searches is checked in Google's reference first. Not `search_events`: the stand-in has no recorded shape for it |
| Text from outside | `sync::Fence` | Used as it is |
| A model marked as fit | `CommandScore` in `config/providers.rs` | The same shape for the agent; the rig's config marks its stand-in |

No new crate. New: the module `agent` in `hyperme-core`, the tool, the switch, the "set a model" card, three columns of `chat_threads` (mark, label, sources) and two of `chat_turns` (the ids of the items an answer used, so its
links survive a restart, and HyperMe's own note under it, which no model gets).

## Three pull requests

Each has its tests first, leaves the app working, and gets a clean-context review and a verifier.

### 1a. One loop for Chat and the agent (M)

- R-8. A pure move. Parameters: rounds, deadlines, what a call that was not offered does, and whether text shows before its round is final. Chat keeps today's values.
- Tests: AC-1. Every test in `chat_answers.rs` and `mail_summary.rs` passes without an edit.
- The user sees nothing. Mail summaries run on this loop too, so the review looks at both.

### 1b. The agent's limits and its reads (M, core only)

- R-9 to R-13, R-17, R-20, R-31, R-47: 6 rounds, 15 s and 20 s, the cost stop, reads of one reply together, a third equal call, only real reads. A change the
  model asks for comes back as a value (R-34).
- `agent::access` with one source. The web and unlabelled tools are slice 2: until then neither is ever offered, and a test says so.
- Tests: AC-2 to AC-5, in paused time, with a scripted model.

### 1c. The door, the calendar and the card (L, user-visible)

- R-1 to R-7 (R-2a too), R-14, R-16, R-18, R-21 to R-23, R-25, R-30, R-45, R-48.
- `work_it_out` is offered after a keyword hit and in the joined call, and its description names only questions about his calendar on other days (R-3). A
  ticket, a to-do or a draft goes to its command as today, and a reply with several calls keeps today's retry (R-5). It is never offered on the rescue, the
  fallback's retry or the split path.
- With the switch off, or no fit model, the tools offered are exactly today's. With the switch on and no fit model, only the card that says "Didn't understand" today
  changes: it also names the setting (R-7).
- The mark, the label and the source are stored before the first read. A follow-up runs on the agent's model; there is no Switch model.
- If a request also needs what it cannot reach yet (mail, tickets, the web, a change), it says so in one sentence and offers nothing.
- Until slice 7 only reads are offered, so the model cannot ask for a change; its instructions tell it to say what it cannot do yet. A request a limit stopped says so, and
  names what was read and what failed (R-9).
- An account that fails is named in the answer. A second "Hyper, …" replaces the card; the first answer is in Chat.
- Rig pieces: several scripted replies in a row for one request; `fullText` honoured by the Google stand-in's `list_events`.
- Tests: AC-9, 11 to 16, 18, 22, and a unit test that a thread from before counts as private (AC-17 itself is slice 6). `live-connectors`: a `list_events` with `fullText` added to `examples/test_account.rs check`.
- It changes where a spoken question goes, on the dictation path, so it gets **two** independent reviews, and the design pass on machine images of the card and the switch.

**Cut in three** (24 December 2026), because the whole passes 1,500 lines apart from tests:

- 1c-1: the door, the calendar read, the three columns and the two of the turns, and the app wiring: spoken, typed in the box, a follow-up, Regenerate. Steps show as lines
  of the answer card. The switch is in the config file only.
- 1c-2: the card (the steps, what was used with its links, "Didn't understand" with the setting's name) and the switch in Settings. Tests by name:
  `pages::agent_answer_is_plain` (AC-15; a step line and an answer with a URL, in a new thread too), `tauri_conf::csp_is_closed` (AC-15), and
  `agent_follow_up_refused_when_off` and `agent_switch_model_refused`, through the app's own commands.
  The question before Disconnect (`ConnectorPage.svelte`) also says that chats where Hyper read this account go too.
- 1c-3: the two rig pieces, the E2E tests, the page's image, the live check, and the `fullText` and `orderBy` lines of `test_account.rs`. Tests by name:
  `e2e::agent_whole_day_question_asks_no_model` (door open), `agent_slow_account_is_named` (8 s for each account, paused time) and
  `e2e::agent_first_answer_kept_when_replaced`. The rig gets its fit model from its own config, written by the script (`agent_config`). Nothing shipped sets the mark; a person can write it by hand in their own `config.toml`, in any build.
  The calendar's part of AC-19 is `e2e::agent_partial_list`; slice 6 adds the mail's to it. **No model gets the fit mark before 1c-3 is
  green**, so the switch alone opens nothing until a machine has run it.

## Not in slice 1

Mail, to-dos, tickets, changes, handing over, the web, and the check on words between services (with one source there is nothing to check). Rare cases:
[#1358](https://github.com/AndresHG/hyperme/issues/1358).

## After it

He cannot use it on his own Mac until a model has passed. With slice 1, slice C and a small bench, stages A and B of the paid run can start, if he has said yes to who
is paid. Memory at rest does not change; what a command costs in time is measured in stage A. That Hyper says in one sentence what it cannot
do yet (mail, tickets, a change) is only text of its prompt, so stage A measures it: at least one of its requests also needs something Hyper cannot reach, and it passes
only if the answer says so and offers nothing.

## Slice 2

Core only: no screen, and nothing in the app calls it.

- **The label** (R-24 to R-26; AC-6, `agent_access`). `Label` gains `web` and `both`; an older build reads either as private. `agent::access` holds it during the request.
  `ToolRunner` gains two methods that do nothing for Chat: one takes a tool out of the next requests, the other hears the reads of one reply before any runs.
  Left for the slices that open them: storing `web` and `both` with the thread and the limits of `web_search` (11), and the setting that says "only looks" (8b, AC-5a).
- **The hand-over decision** (R-36 to R-39, R-44; AC-8, `agent_handoff`). `agent::handoff` is pure. Slice 9 gives it its signals, says what counts as "a form" or
  "many items", and reads his rules and the projects from the config: this slice has only the shape of a rule's line, and takes the projects' names as a list.
