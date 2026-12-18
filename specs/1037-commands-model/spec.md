# Commands on their own model: one call for stages 2 and 3, and an automatic default

**Status:** draft, 18 December 2026. Waits for the owner's choice of the split (Q-1) from the
measurement, then the architect and critic passes.
**Issue:** [#1037](https://github.com/AndresHG/hyperme/issues/1037) (the owner's answers of
17 December 2026; feedback item 48, theme B).
**Size:** L. It changes which provider receives a command's words, an interface of
`hyperme-core` (`Stages`) and the Settings page.
**Traces to:** spec [27](../27-voice-commands/spec.md) (C-3, C-8, R-8a, R-9, R-21, R-23); spec
[560](../560-provider-layer/spec.md) (R-20 to R-24, R-51, R-52); spec
[567](../567-choices/spec.md) (choices); the measurement in
[`docs/research/2026-12-18-command-stage-split.md`](../../docs/research/2026-12-18-command-stage-split.md).

## Problem

A voice command that no keyword row decides goes through two models. Stage 2, the classifier,
runs on the cleanup model (spec 27, C-8) and names a row. Stage 3, on the Commands model, fills
that row's tool. So the words of such a command go to two providers. A failing or rate-limited
cleanup provider stops every such command, even when the Commands model is fine (#1036, #1037).
The Commands model is set on the AI models page beside speech and cleanup, though few people
change it.

The owner, 17 December 2026: commands should run on a model of their own, set in an advanced
section because people rarely change it, with a good default "that an algorithm works out". He
asked to measure three splits before choosing: (a) stages 2 and 3 joined in one call, (b) two
calls on the Commands model, (c) stage 2 on OpenAI Decisions and stage 3 on the Commands model.

## Goal

A command's words go to one model, the Commands model. Every command that stage 1 leaves
undecided is understood as accurately as today or better, within the same deadline. The
Commands model is chosen automatically from the providers the person has keys for, by a rule
that reads measured numbers. It can be changed under Advanced.

## Words used here

- **Joined call:** one stage 3 request that is offered the tools of every row the classifier
  would have chosen among, plus `just_dictation`. It replaces stage 2 and stage 3 when stage 1
  decides nothing.
- **Automatic:** the Commands model setting when the person has not picked one. The rule of
  R-12 chooses the model.
- **Command scores:** a model's measured numbers in the catalogue for the bench's stage 2 cases:
  share right, p50 and p90 of stages 2 and 3, and the day they were measured.

## What exists today

- `Stages::understand` (`crates/hyperme-core/src/commands/stages.rs`) runs stage 1
  (`KeywordTable::stage1`), then `classify` on `classifier` (built from the cleanup role,
  `hyperme_providers::any::CommandModels`), then `call` on `fields`, with the cleanup fallback
  for stage 3 only (R-21).
- `KeywordTable::offered(registry)` lists the rows the classifier chooses among. The registry is
  built per command, so a ticket row is offered only when a ticket word was said
  (`ticket::plan_said`), and only connected connectors' tools appear.
- `[models.commands]` overrides the default model for commands (spec 560, R-21). Settings shows it
  as "Voice commands" on the AI models page (`ModelPage.svelte`, role `commands`).
- Settings → Advanced (`Advanced.svelte`) is shown with "Show advanced" in General.
- The catalogue (`default-providers.toml`) gives each model its prices and the day they were
  checked.
- `flowbench --split` (`spikes/flowbench/src/split.rs`) measures the splits through the app's own
  `Stages`.

## Requirements

### The split (as recommended; the owner chooses in Q-1)

- R-1. When stage 1 decides no single row, HyperMe shall send one request to the Commands model
  that offers the tools of every row `KeywordTable::offered` gives for this command, then
  `just_dictation`, with stage 3's prompt (spec 27, R-9). It shall send no classifier request.
- R-2. When stage 1 decides one row, HyperMe shall send the same stage 3 request as today.
- R-3. HyperMe shall send the words of a command to the Commands model's provider only, and to
  the cleanup fallback when R-5 applies. The cleanup model shall receive no command words.
  *Amends spec 27, C-8 and spec 560, R-24.*
- R-4. The answer of a joined call shall be read as stage 3's answer is today: checked against the
  tool's schema, asked again once when invalid (R-10, R-23), with its dates checked (R-11).
  `just_dictation` shows the "didn't understand" card (spec 27, R-23 as amended
  5 December 2026). The card counts the router as sure, as a classifier's row does today.
- R-5. When the Commands model fails, the joined call shall go to the cleanup fallback, as
  stage 3 does today (spec 27, R-21; spec 560, R-23 and R-24a). This includes a rate limit
  (#1036). So a command no longer fails because the cleanup provider is limited.
- R-6. When the only tool offered besides `just_dictation` is `draft_reply`, HyperMe shall skip
  the model as today (spec 381, R-23b).
- R-7. The joined call shall run inside the command deadline (spec 27, R-20) and record one
  `fields` span with the number of tools offered. It shall record no `classifier` span. Traces
  hold numbers and names only (spec 27, R-29).

### The Commands model setting

- R-10. Settings shall show the Commands model under Advanced, as "Voice commands model", and no
  longer on the AI models page. Its menu shall offer "Automatic" first, then every tool-calling
  model of each provider that has a key, as the AI models menus list them (spec 560, R-50).
- R-11. When `config.toml` has no `[models.commands]`, the setting shall be Automatic. Picking a
  model shall write `[models.commands]`. Picking Automatic shall remove the section (spec 560,
  R-51).
- R-12. While the setting is Automatic, HyperMe shall use the model that this rule chooses:
  1. Candidates: catalogue models that have command scores, can call tools, and belong to a
     provider that has a key and is not marked as failing.
  2. Drop a candidate whose p90 of stages 2 and 3, plus the speech time the deadline assumes,
     passes the command deadline.
  3. Keep the candidates with the highest share right. Two shares within one case of the
     measured set count as equal.
  4. Among those, choose the lowest p50, then the lowest price per command.
  5. With no candidate, use `[models.default]`, as today.
- R-13. The command scores shall live in the catalogue, beside the model's prices, with the day
  they were measured and the results file they come from. Code shall name no model (CLAUDE.md:
  model names live in config).
- R-14. Settings shall show which model Automatic chose and why, in one line: "Automatic: Claude
  Haiku 5.5, most accurate of your providers on HyperMe's command test (18 December 2026)".
- R-15. HyperMe shall work out Automatic again when a key is added or removed, or when the
  catalogue changes. It shall never replace a model the person picked.
- R-16. Settings' Test on the row shall test the model Automatic chose, or the picked one (spec
  560, R-54).

### Privacy

- R-20. No new data leaves the Mac. With R-3, a command's words reach one provider instead of two
  (plus the fallback when the Commands model fails, as today).

## Acceptance criteria

- AC-1. A command that stage 1 leaves undecided sends exactly one request, to the Commands model.
  That request offers every row's tools and `just_dictation`, and the classifier model receives
  nothing. (R-1, R-3) [check: stages::a_stage_1_miss_asks_the_commands_model_once_with_every_row]
- AC-2. A stage 1 hit sends the same request as before this change, byte for byte. (R-2)
  [check: stages::a_stage_1_hit_sends_the_request_it_sent_before]
- AC-3. A ticket tool is offered in the joined call only when a ticket word was said, and a
  disconnected connector's tools never are. (R-1) [check:
  stages::the_joined_call_offers_only_the_rows_the_classifier_would]
- AC-4. A joined answer of `just_dictation` shows the "didn't understand" card. An invalid answer
  is asked again once, then refused. (R-4) [check: stages::a_joined_dictation_answer_pastes,
  stages::an_invalid_joined_answer_is_asked_again_once]
- AC-5. With the Commands model answering 429 and a fallback set, a command that stage 1 leaves
  undecided is answered by the fallback, and the cleanup model gets no request. (R-3, R-5)
  [check: stages::a_limited_commands_model_falls_back_for_the_joined_call]
- AC-6. The router, from key release, sends nothing to the cleanup host for a command (a recording
  stand-in counts its requests). (R-3) [check: e2e::a_spoken_command_sends_no_words_to_cleanup]
- AC-7. Automatic picks by R-12 from catalogue numbers: the most accurate reachable model; the
  faster one on a tie; `[models.default]` when none has scores; never a model whose provider has
  no key. (R-12, R-13) [check: config::automatic_commands_model_*]
- AC-8. Settings → Advanced shows "Voice commands model" with "Automatic: <model>, …". Picking a
  model writes `[models.commands]`; picking Automatic removes it; the AI models page no longer
  shows the row. (R-10, R-11, R-14) [check: e2e::the_commands_model_is_set_under_advanced]
- AC-9. Adding a key that brings a more accurate measured model changes Automatic's pick, and
  leaves a picked model alone. (R-15) [check: config::automatic_follows_keys_and_never_overrides_a_pick]
- AC-10. On `flowbench --split`, the shipped split keeps its numbers on the 74 stage 2 cases
  over 3 runs: right no lower than the research note's, p90 of stages 2 and 3 under the
  deadline less 1 s of speech. (R-1, R-7) [record: docs/results/2026-12-18-command-stage-split.md]

## Prior art and reuse

- **This repository.** `Stages` keeps its shape. The joined call reuses `call` (stage 3) over the
  union of `KeywordTable::offered`, which already applies the per-command filters (tickets said,
  connectors ready, `commands.off`). No new parser and no new prompt: stage 3's prompt already
  says "when the words are not a command, call just_dictation". The default rule reads the
  catalogue the way prices are read (`providers.rs`, `price_*_per_million_usd`,
  `prices_checked`), and the resolver of spec 560 (`Task::Commands`) gains Automatic as one
  branch. Settings reuses `ModelPage.svelte`'s menu inside `Advanced.svelte`. The measurement is
  `flowbench --split`, built on `--commands` and `--stage2`.
- **Libraries.** None needed. Routing over a tool list with one tool call is the provider APIs'
  own function calling, which every catalogue provider for commands supports (spec 560).
- **Spec 567 (choices).** Option c would need Decisions, which only OpenAI offers. The
  measurement shows the joined call matches it without a second provider (research note).

## Non-goals

- Groq's gpt-oss-20b as the Commands model under the new split. It is not measured: that batch
  needs more than one free Groq day, and the owner did not approve it (18 December 2026). Until
  it is measured it has no command scores, so Automatic never picks it.
- Option c (Decisions for stage 2) is not built.
- Local models for commands.
- A redesign of the AI models page (spec 560, R-52).

## Pre-mortem

- *The joined call is slower on some model in daily use.* Its prompt is about twice as long.
  The rule reads p90, not only the median, and AC-10 holds the shipped numbers. Luna's joined
  tail in the morning sitting is in the research note.
- *Automatic picks a model the person did not expect, on a provider they pay.* R-12 only
  considers providers they gave a key. R-14 says which model and why.
- *Catalogue numbers go stale when a provider changes a model.* R-13 keeps the date and the
  source with them. A model without scores is never picked.
- *A row's own description, which the classifier read, was what routed a hard case.* The joined
  call sees tool descriptions only. The measurement shows no loss (research note). AC-10 keeps
  the bench as the guard.
- *People who never set `[models.commands]` get a different model after the update.* Q-3.

## Open questions

- Q-1 (owner). Which split: a, b or c? Recommended: a (research note).
- Q-2 (owner, default and veto). With no scored model reachable, Automatic uses
  `[models.default]`, as today. Recommended: yes.
- Q-3 (owner, default and veto). A copy without `[models.commands]` used the default model for
  commands. With this change it becomes Automatic and may switch to a scored model of a provider
  that has a key (for example Haiku when there is an Anthropic key). Recommended: yes, and the
  release notes say so.

## Decisions

- Measured first, as the owner asked: `docs/research/2026-12-18-command-stage-split.md`
  (18 December 2026).
- *The architect and critic findings and their answers go here before approval.*
