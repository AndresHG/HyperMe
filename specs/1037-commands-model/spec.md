# Commands on their own model: a measured split per model, and an automatic default

**Status:** draft, 18 December 2026. The architect and critic passes were run on the first draft
(both: changes first). Their findings are answered here and listed in Decisions. The
measurement is in, without Groq. The owner answered Q-2, Q-3 and Q-4. Q-1 waits for a wider
study of models and splits that he asked for on 18 December 2026.
**Issue:** [#1037](https://github.com/AndresHG/hyperme/issues/1037) (the owner's answers of
17 December 2026; feedback item 48, theme B).
**Size:** L. It changes which provider receives a command's words, an interface of
`hyperme-core` (`Stages`), the catalogue and the Settings page.
**Traces to:**
- spec [27](../27-voice-commands/spec.md): C-8, R-8a, R-9, R-20, R-21, R-23;
- spec [381](../381-mail-triage/spec.md): R-23b;
- spec [560](../560-provider-layer/spec.md): R-20 to R-24, R-51, R-52, R-54;
- the measurement in
  [`docs/research/2026-12-18-command-stage-split.md`](../../docs/research/2026-12-18-command-stage-split.md).

## Problem

When no keyword row decides a voice command, it goes through two models:

- **Stage 2, the classifier,** runs on the cleanup model (spec 27, C-8) and names a row.
- **Stage 3** runs on the Commands model and fills that row's tool.

So the words of such a command go to two providers. When the cleanup provider fails or is rate
limited, every such command stops, even when the Commands model is fine (#1036, #1037). The
Commands model is set on the AI models page, beside speech and cleanup, though few people
change it.

The owner, 17 December 2026: commands should run on a model of their own, set in an advanced
section because people rarely change it, with a good default "that an algorithm works out". He
asked to measure three splits before choosing:

- **a:** stages 2 and 3 joined in one call;
- **b:** two calls, both on the Commands model;
- **c:** stage 2 on OpenAI Decisions, stage 3 on the Commands model.

## Goal

- When the Commands model has been measured with a split, a command's words go to that model
  alone. Every command that stage 1 leaves undecided is understood at least as accurately as
  with today's split, measured on the same cases in the same sitting, and within the deadline.
- When the Commands model has not been measured, commands work as they do today.
- The Commands model is chosen automatically from the providers the person has keys for, by a
  rule that reads measured numbers. It can be changed under Advanced.

## Words used here

- **Joined call:** one stage 3 request that is offered the tools of every row the classifier
  would have chosen among, plus `just_dictation`. It replaces the classifier and stage 3 when
  stage 1 decides nothing.
- **Today's split:** the classifier on the cleanup model, then stage 3 on the Commands model
  (spec 27, C-8).
- **Command scores:** a model's measured numbers for commands, kept in the catalogue (R-13).
  They are tied to one reasoning level and one split.
- **Automatic:** the Commands model setting when the person has not picked one. The rule of
  R-12 chooses the model.
- **Speech allowance:** the time the deadline keeps for speech to text when scores are read:
  **250 ms**. That is Speechmatics' release-to-text p90 of 226 ms on 137 clips
  (`docs/results/2026-12-17-speech-and-cleanup-providers.md`, "Estimated time"), rounded up. The
  bench's reports use 200 ms, close to that p50.

## What exists today

- `Stages::understand` (`crates/hyperme-core/src/commands/stages.rs:234-280`) works like this:
  - It runs stage 1 (`KeywordTable::stage1`).
  - On a miss, it runs `classify` on `classifier`, the cleanup model
    (`hyperme_providers::any::CommandModels`).
  - Then `noted(&tools, sure)` runs, which can start the early ticket search (#476,
    `voice_commands.rs:1895`).
  - Then it skips a lone `draft_reply` (spec 381, R-23b; `without_fields`).
  - Then it runs `call` on `fields`. `call` already has the fallback (R-21), the one retry, the
    schema check and the date check (`stages.rs:284-343`).
- The classifier is sent the words only (`data(command, None)`, `stages.rs:374`). Stage 3 is
  sent the words and the selection (`stages.rs:295`).
- `KeywordTable::offered(registry)` lists the rows the classifier chooses among:
  - The registry is built per command, without `commands.off` (`voice_commands.rs:1355`).
  - When no tracker is ready, a ticket row needs a ticket word to have been said. When a
    tracker is ready, `create_ticket` is always offered (`ticket.rs:584-595`).
  - `opens` only affects stage 1.
- `[models.commands]` overrides the default model for commands (spec 560, R-21).
  `Config::task` resolves it from config alone (`models.rs:23-58`). Key presence comes from the
  keychain. `any::command_models` builds the models once per provider change (`any.rs:227`).
- Settings shows the Commands model as "Voice commands" on the AI models page (role `commands`).
  Settings → Advanced (`Advanced.svelte`) shows with "Show advanced" in General.
- `StageModel::warm` exists (`commands.rs:110-114`) but nothing calls it. The classifier rides on
  cleanup's connection, which is warm from key-down.
- `flowbench --split` (`spikes/flowbench/src/split.rs`) measures the splits through `Stages`.
  It builds the joined call with a stand-in classifier and one extra row.

## Requirements

### Which split runs

- R-1. When stage 1 decides no single row, and the Commands model's scores in use name the
  joined split, HyperMe shall send one request to the Commands model. That request shall offer
  the deduplicated tools of every row `KeywordTable::offered` gives for this command, then
  `just_dictation`, with stage 3's prompt (spec 27, R-9). HyperMe shall send no classifier
  request.
- R-1a. When the Commands model has no scores, HyperMe shall run today's split (spec 27, C-8):
  the classifier on the cleanup model, then stage 3. *This keeps the default Groq-only setup as
  it is today until that model is measured (Q-2).*
- R-2. When stage 1 decides one row, HyperMe shall send the same stage 3 request as today.
- R-3. When R-1 applies, HyperMe shall send the command's words, and the selection when there is
  one, to the Commands model's provider only. If R-5 applies, it shall also send them to the
  cleanup fallback. The cleanup model shall receive no classifier request. *Amends spec 27 C-8
  and spec 560 R-24 for measured models only.*
- R-4. The answer of a joined call shall be read as stage 3's answer is today:
  - checked against the tool's schema, and asked again once when invalid (R-10, R-23);
  - with its dates checked (R-11).

  A `just_dictation` answer shows the "didn't understand" card (`Understood::Paste`; spec 27,
  R-23 as amended on 5 December 2026). The router counts as sure, as it does today after a
  classifier's row.
- R-5. When the Commands model fails, including on a rate limit (#1036), the joined call shall go
  to the cleanup fallback, as stage 3 does today (spec 27, R-21; spec 560, R-23 and R-24a).
- R-6. In a mail thread, when the joined call's only tools besides `just_dictation` would be
  `draft_reply`, HyperMe shall skip the model as today (spec 381, R-23b). When other rows are
  offered too, the joined call is sent, and `draft_reply` is one of its tools. *This amends
  spec 381 R-23b for stage 1 misses. The owner agreed (Q-4).*
- R-7. The early ticket search (#476) shall start before the joined call is sent, when
  `create_ticket` is among its tools and a ticket word was said (`noted` over the union).
- R-8. The joined call shall record one `fields` span with `tools_offered` and no `classifier`
  span. Its "too long" label shall read "fields (stage 1 miss, joined)". Traces hold numbers and
  names only (spec 27, R-29).
- R-9. When the Commands model's host differs from cleanup's, HyperMe shall open its connection
  at key-down, as it does for cleanup (`StageModel::warm`).

### The Commands model setting

- R-10. Settings shall show the Commands model under Advanced, as "Voice commands model", and no
  longer on the AI models page. Its menu shall offer "Automatic" first, then every tool-calling
  model of each provider that has a key, listed as the AI models menus list them (spec 560,
  R-50).
- R-11. When `config.toml` has no `[models.commands]`, the setting shall be Automatic. Picking a
  model shall write `[models.commands]`. Picking Automatic shall remove that section (spec 560,
  R-51).
- R-12. While the setting is Automatic, HyperMe shall use the model this rule chooses:
  1. Candidates are catalogue models that have scores and belong to a provider with a key.
  2. Drop a candidate whose p90 of stages 2 and 3, plus the speech allowance, passes the command
     deadline (spec 27, R-20).
  3. Keep the candidates with the highest count right. Two counts within one answer of each
     other, on the same number of answers, are equal.
  4. Among those, choose the lowest cost per command. Then choose the lowest p50.
  5. With no candidate, use `[models.default]` with today's split (R-1a), as today.

  The chosen model runs at the reasoning level its scores were measured at.
- R-12a. One pure function in `hyperme-core` shall implement R-12:
  `automatic_commands(config, has_key)`. `any::command_models`, the Settings view and Settings'
  Test shall all call it, so they agree.
- R-13. A model's command scores shall be a nested table under its catalogue entry
  (`default-providers.toml`, `ModelEntry`), read with `serde(default)` so that entries without
  scores stay valid. A score holds:
  - the split and the reasoning level measured;
  - the number of answers and the count right;
  - p50 and p90 of stages 2 and 3;
  - the cost per command in USD;
  - the date it was measured and the results file it comes from.

  Code shall name no model (CLAUDE.md: model names live in config).
- R-14. Settings shall show which model Automatic chose and why, in one line. For example:
  "Automatic: Claude Haiku 5.5, the most accurate of your providers on HyperMe's command test
  (December 2026)". With no candidate, it reads "Automatic: <default model>, not yet measured
  for commands".
- R-15. HyperMe shall work out Automatic again when a key is added or removed, or when the
  catalogue changes. That rebuilds `command_models`. HyperMe shall never replace a model the
  person picked.
- R-16. Settings' Test on this row shall test the model Automatic chose, or the model the person
  picked (spec 560, R-54).

### Privacy

- R-20. This change sends nothing to a provider the person has not given a key to.
  - With a measured Commands model, a command's words reach one provider instead of two, plus
    the fallback when the Commands model fails, as today.
  - When Automatic picks a model on a provider that before received only other kinds of
    requests (for example Anthropic, used for chat), that provider now also receives commands.
    The owner agreed, as long as Settings shows it (Q-3, R-14).
  - A stage 1 miss sends the selection to the Commands model before HyperMe knows the words
    are a command. Today the classifier sees the words only. This stays inside the privacy
    boundary (`handler.rs:33-35`). The owner agreed (Q-4).

## Acceptance criteria

- AC-1. With a scored Commands model, a stage 1 miss sends exactly one request, to the Commands
  host. That request offers every offered row's tools once, and `just_dictation`. The cleanup host
  receives nothing. (R-1, R-3) [check:
  stages::a_stage_1_miss_on_a_measured_model_asks_it_once_with_every_row]
- AC-2. With an unscored Commands model, a stage 1 miss asks the classifier on cleanup and then
  stage 3, exactly as before this change. (R-1a) [check:
  stages::an_unmeasured_commands_model_keeps_the_classifier]
- AC-3. A stage 1 hit sends the same request as before this change, byte for byte. (R-2) [check:
  stages::a_stage_1_hit_sends_the_request_it_sent_before]
- AC-4. The joined call never offers a turned-off command. With no tracker ready, it offers
  `create_ticket` only when a ticket word was said. (R-1) [check:
  stages::the_joined_call_offers_only_the_rows_the_classifier_would]
- AC-5. A joined answer of `just_dictation` shows the "didn't understand" card. An invalid
  answer is asked again once, then refused. (R-4) [check:
  stages::a_joined_dictation_answer_shows_the_card,
  stages::an_invalid_joined_answer_is_asked_again_once]
- AC-6. With the Commands model answering 429 and a fallback set, a stage 1 miss is answered by
  the fallback, and no classifier request is sent. (R-5) [check:
  stages::a_limited_commands_model_falls_back_for_the_joined_call]
- AC-7. In a mail thread with only `draft_reply` offered, no model is asked. With other rows
  offered too, the joined call includes `draft_reply`. (R-6) [check:
  stages::a_lone_draft_reply_still_skips_the_model,
  stages::a_joined_call_in_a_thread_offers_draft_reply]
- AC-8. A ticket word on a stage 1 miss starts the early search before the joined call returns.
  (R-7) [check: voice_commands::the_joined_call_still_warms_the_ticket_search]
- AC-9. A joined call records a `fields` span with `tools_offered` and no `classifier` span.
  (R-8) [check: stages::a_joined_call_records_one_fields_span]
- AC-10. A spoken command, on a stand-in Commands host that is not cleanup's, sends its words and
  selection to the Commands host once, and nothing to the cleanup host. (R-3, R-20) [check:
  e2e::a_spoken_command_reaches_only_the_commands_host]
- AC-11. Automatic picks by R-12, from catalogue numbers: the most accurate reachable model; on
  a tie, the cheaper one; never one whose p90 plus the speech allowance passes the deadline;
  never one whose provider has no key; and `[models.default]` with today's split when none has
  scores. (R-12, R-12a, R-13) [check: config::automatic_picks_the_most_accurate_reachable,
  config::automatic_breaks_a_tie_on_cost, config::automatic_drops_a_model_over_the_deadline,
  config::automatic_skips_providers_without_a_key, config::automatic_falls_back_unmeasured]
- AC-12. Adding a key that brings a more accurate scored model changes Automatic's pick. It
  leaves a picked model alone. (R-15) [check:
  config::automatic_follows_keys_and_never_overrides_a_pick]
- AC-13. Settings → Advanced shows "Voice commands model" with "Automatic: <model>, …". Picking
  a model writes `[models.commands]`; picking Automatic removes it. The AI models page no longer
  shows the row. Test tests the model shown. (R-10, R-11, R-14, R-16) [check:
  e2e::the_commands_model_is_set_under_advanced]
- AC-14. Before release, `flowbench --split` is run on the real `Stages` path, with each scored
  model's settings. Each score in the catalogue matches that run: count right within one answer,
  and p90 within 15 %. This is a recorded run with paid calls, never a CI step. (R-1, R-13)
  [record: docs/results/command-split-real-path.md]

## Prior art and reuse

- **This repository.**
  - `Stages` keeps its shape. The joined call is `call` over the deduplicated union of
    `KeywordTable::offered`, which already applies `commands.off` and the ticket filter.
  - No new parser and no new prompt. Stage 3's prompt already tells the model to call
    `just_dictation` when the words are not a command.
  - Today's split stays as the path for unscored models, so its code is not deleted.
  - Scores are read the way prices are read (`providers.rs`, `price_*_per_million_usd`).
  - Settings reuses the menu of `ModelPage.svelte` inside `Advanced.svelte`.
  - `StageModel::warm` exists for R-9.
  - The measurement is `flowbench --split`.
- **Libraries.** None needed. Routing over a tool list in one call is the providers' own
  function calling.
- **Option c (Decisions).** It would need an OpenAI key from every user. It was as accurate as the joined call with Haiku
  and less accurate with Luna. It was slower at the median with both, and its fields were scored
  lower (research note).

## Non-goals

- A full measurement of Groq gpt-oss-20b. The owner chose no paid Groq for now (18 December
  2026), and the free plan allows 100 requests a day, shared with his own cleanup. A small sample
  in a and b runs on quota the overnight refill restores. Until its numbers mean something, 20b
  has no scores, so it keeps today's split (R-1a).
- Option c, unless the owner chooses it in Q-1.
- Local models for commands.
- A redesign of the AI models page (spec 560, R-52).
- Scores per connector setup. The bench offers the owner's setup: GitHub and a Google calendar,
  9 tools at p50.

## Pre-mortem

- **The joined call is slower in daily use.** Its input is about twice as long, and it grows
  with connectors. Answers: R-12 reads p90 with the speech allowance; AC-14 re-measures before
  release; R-9 warms the host. The largest tool union in daily use is recorded on the `fields`
  span (R-8), so it can be checked.
- **Automatic picks a model on a provider the person did not expect, at a higher price.** R-12
  only considers providers they gave a key to, and R-14 says which model and why. The owner
  accepted this (Q-3).
- **Scores go stale when a provider changes a model.** Each score carries its date and source,
  and AC-14 re-measures before each release that touches commands. A score with no expiry is a
  known gap: #<to open>.
- **The fallback receives a joined prompt it was never measured on.** On a 429, R-5 sends the
  joined call to the cleanup model. That is gpt-oss-20b by default, which is unmeasured joined.
  Answer: AC-14 includes a run with the fallback forced, for the default fallback.
- **The default Groq setup gets an unmeasured joined call.** Answered by R-1a: unscored models
  keep today's split.
- **A user with many connectors offers a long tool list.** This is a non-goal for scores. R-8
  records the size of the list.

## Open questions

- **Q-1 (owner, blocking): which split for measured models, a, b or c?** Not decided. On
  18 December 2026 the owner asked for a wider study first: joined against separate, more models
  for the decision and for the fields (OpenRouter and open models among them), and a ground truth
  whose bias toward one family can be seen. The owner moved the model study to later (#1074) and first asked for a bigger case set. Its
  result is in the research note, "Results on the bigger set". It covers 441 cases outside a
  mail thread and 60 inside one, three runs each:
  - **Outside a thread, joined is at least as good as separate, and faster.** Haiku is right
    on 93.8 % joined against 93.6 % separate; Luna on 92.7 % against 91.1 %. The fields are
    tied.
  - **In a mail thread, joined as built loses reply drafts.** With Haiku it gets 63 of 90 right
    joined, against 87 of 90 separate. Given the draft_reply row's own words as one line (the
    bench's `--joined-context`), Haiku joined is right on 178 of 180, against 177 separate, with
    all 90 drafts right.
  - **Luna joined with that line** is right on 160 of 180, against 157 separate, but it reads
    12 of 48 dictations as a reply draft.
  - **If joined is chosen,** its call carries the words of rows that add context.
  The second sitting below came first, on fewer cases. Recommended so far: a. In the second
  sitting, run alone, joined was right on 222 of 222 with both Haiku and Luna, against 217 and
  212 for b and 222 and 217 for c. It had the best fields by the blind judge, and the fastest
  median: 1247 ms with Haiku and 1173 ms with Luna. It was over the deadline on 0 and 2 of 222.
  It needs no second provider. It costs about 1.6 times c: USD 0.38 against 0.24 per 1,000 with
  Haiku, and 0.15 against 0.10 with Luna. The research note has every option's full table.
- **Q-2 (answered by the owner, 18 December 2026): no paid Groq for now.** With no
  measured model reachable, which includes the default Groq-only setup, commands keep today's
  split (R-1a). The free-quota sample may give 20b scores later.
- **Q-3 (answered by the owner, 18 December 2026): yes.** Automatic may move commands to a
  measured model on another provider the person has a key for, shown in Settings (R-14). The
  release notes say so.
- **Q-4 (answered by the owner, 18 December 2026): yes to both.** On a stage 1 miss the
  selection goes to the Commands provider (R-20), and a joined call in a mail thread offers
  `draft_reply` beside other rows (R-6).

## Decisions

- Measured first, as the owner asked: `docs/research/2026-12-18-command-stage-split.md`
  (18 December 2026). Two sittings. In the second, six setups ran in one process. The
  Opus judge scored the fields.
- The owner, 18 December 2026, through the coordinator: no paid Groq. Decide with Haiku and Luna.
  Measure 20b only on quota the overnight refill restores. Keep today's split for Groq.
- **Architect pass (clean context, 18 December 2026): changes first.** Answered:
  1. The default path was unmeasured: R-1a, Q-2.
  2. The selection is now sent on a miss: R-20, Q-4, AC-10.
  3. The early ticket search: R-7, AC-8.
  4. A cold Commands host: R-9.
  5. Automatic cannot live in `Config::task`: R-12a. "Not marked as failing" was dropped.
  6. Missing score fields: R-13. The speech allowance is named.
  7. Requirements with no AC: R-6, AC-7, AC-9 and AC-13. The tests this change turns over are
     listed in the tasks.
  8. AC-10 named its host, and AC-14 is a record.
  9. Long tool lists: pre-mortem.
  10. The bench's stand-in path: AC-14 re-measures on the real path.
  11. AC-5's test name was corrected.
- **Critic pass (clean context, 18 December 2026): fix first.** Answered:
  1. The default was unmeasured: R-1a.
  2. The research note was missing: it is committed.
  3. No baseline: the evening sitting interleaves today's split with every option. Q-1 goes to
     the owner only after that sitting.
  4. Cost and tail: Q-1 and the research note show them per option.
  5. Confounds: the evening run is one process from a clean commit, and Luna's latency is shown
     by run.
  6. The rule: a named speech allowance, ties counted in answers, cost before p50, no "failing"
     state, scores tied to split and level, and staleness as a known gap.
  7. Q-3 was asked of the owner; he answered yes.
  8. If the owner picks b or c, the requirements of "Which split runs" are rewritten before
     approval.
  9. The ACs are named, and AC-4's ticket condition is stated.
  10. Pre-mortem: the fallback, long tool lists and the default.
