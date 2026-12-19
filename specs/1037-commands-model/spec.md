# Commands on their own model: a measured split per model, and an automatic default

**Status:** draft, 18 December 2026. The architect and critic passes were run on the first draft
(both: changes first). Their findings are answered here and listed in Decisions. The
measurement is in, without Groq. The owner answered Q-1 to Q-5. Q-1, on 18 December 2026, is one
joined call on Haiku for now, revisited with OpenRouter later (#1074). Q-5, the same day, is
#1083. The coordinator relays the owner's approval by button, "Aprobada, constrúyela" (coordinator
session, 18 December 2026). It is marked approved here once he confirms it on the first build
pull request.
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
  with the split it replaces, within the deadline. That split is the classifier and stage 3 on
  the same model (option b), measured on the same cases. Outside a thread the two ran in one
  process. In a thread, the thread-line run came half an hour after b; AC-14 pairs them.
  Today's classifier on Groq gpt-oss-20b is not measured: the owner chose no paid Groq (Q-2).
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

- `Stages::understand` (`crates/hyperme-core/src/commands/stages.rs:169-280`) works like this:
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
    tracker is ready, `create_ticket` is always offered (`crates/hyperme-core/src/commands/ticket.rs`, through `KeywordTable::offered`).
  - `opens` only affects stage 1.
- `[models.commands]` overrides the default model for commands (spec 560, R-21).
  `Config::task` resolves it from config alone (`models.rs:23-58`). Key presence comes from the
  keychain. `any::command_models` builds the models once per provider change (`any.rs`, `command_models`).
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
  request. A score applies only at the reasoning level it was measured at. A model at any other
  level counts as unscored (R-1a).
  - The score read is that of the model that answers stage 3, not the configured one. A
    stand-in is always unscored, even when it is itself a scored model. A stand-in is the
    cleanup fallback that `command_models` puts in place of a Commands model it could not build
    (`fields_by_fallback`, issue 868). Its commands run today's split.
  - A joined call does not use `call`'s retry on `fallback` (`stages.rs:298-305`). R-5's path
    replaces it.
- R-1b. When a mail thread is open in Chat, and the joined call offers `draft_reply`, its prompt
  shall also carry one line with the draft_reply row's own description from the config: "This
  chat is about one email thread. draft_reply: <the row's description>." It goes after stage 3's
  prompt and before the personal dictionary line. Code shall not repeat the description's words.
  *The measured prompt had an empty dictionary.* *Without the line, a joined Haiku call missed 27 of 90 reply asks
  (23 pasted as dictation, 4 made into tasks); with it, none (research note, "Results on the bigger set").*
- R-1a. When the Commands model has no score for the joined split at the reasoning level in use,
  HyperMe shall run today's split (spec 27, C-8):
  the classifier on the cleanup model, then stage 3. *This keeps the default Groq-only setup as
  it is today until that model is measured (Q-2).*
- R-2. When stage 1 decides one row, HyperMe shall send the same stage 3 request as today.
- R-3. When R-1 applies, HyperMe shall send the command's words, and the selection when there is
  one, to the Commands model's provider only. The cleanup model shall receive no classifier
  request. If R-5 applies, the words then also go where they go today: to the cleanup model
  and, when one is set, to the cleanup fallback. With no fallback set, the selection then goes
  to the cleanup model for stage 3. This stays inside the privacy boundary: voice edits already
  send a selection to cleanup (spec 151). *Amends spec 27 C-8
  and spec 560 R-24 for measured models only.*
- R-4. The answer of a joined call shall be read as stage 3's answer is today:
  - checked against the tool's schema, and asked again once when invalid (R-10, R-23);
  - with its dates checked (R-11).

  A `just_dictation` answer shows the "didn't understand" card (`Understood::Paste`; spec 27,
  R-23 as amended on 5 December 2026). The router counts as sure, as it does today after a
  classifier's row.
- R-5. When the joined call fails, including on a rate limit (#1036), HyperMe shall run today's
  split for that command:
  1. the classifier on the cleanup model (`[cleanup]`), as today;
  2. then stage 3 on the cleanup fallback (`[cleanup.fallback]`) when one is set, and otherwise
     on the cleanup model, when it can call tools. When neither can, the command fails as it
     does today (R-21).

  The whole command keeps the deadline (spec 27, R-20). A failure that comes late shows
  "too long", as today.

  When stage 3 fails there too, the command fails as it does today: there is no second
  fallback.

  A joined call whose invalid answer is asked again (R-4) and then fails has failed too: the
  rescue runs once, so the most requests a command sends is five (two joined, the classifier,
  and a rescue asked again once). *Stated after the reviews of PR 1097.*

  How the answer is shown:
  - It is marked read by the fallback or by the cleanup model (`ReadBy`, R-25).
  - The card's step reads "Read by the fallback model" when the fallback answered, and "Read by
    the cleanup model" when the cleanup model did (`read_by`, `voice_commands.rs`).
  - No alert counts commands today: `FallbackStreak` (`fallback.rs`) counts speech and cleanup
    only. This change adds none (Q-6, [#1085](https://github.com/AndresHG/hyperme/issues/1085)).

  *The joined call is measured only on the scored model, and neither the cleanup model nor its
  fallback is measured joined. So on a failure they get the path they run today. Stage 3 on the
  cleanup model when no fallback is set keeps commands working for a person whom Automatic
  moved off cleanup's provider (R-12), when the new provider fails (spec 27, R-21; spec 560,
  R-23 and R-24a).*
- R-6. *(On a stage 1 miss the offered rows are always several, so the skip below fires on a
  stage 1 hit, as today.)* In a mail thread, when the joined call's only tools besides
  `just_dictation` would be
  `draft_reply`, HyperMe shall skip the model as today (spec 381, R-23b). When other rows are
  offered too, the joined call is sent, and `draft_reply` is one of its tools. *This amends
  spec 381 R-23b for stage 1 misses. The owner agreed (Q-4).*
- R-7. The early ticket search (#476) shall start before the joined call is sent, when
  `create_ticket` is among its tools and a ticket word was said (`noted` over the union). It
  shall not start on a stage 1 miss with no ticket word, even with a tracker ready.
  *Today `warms_search` checks only `sure` and `create_ticket`.*
- R-8. The joined call shall record one `fields` span with `tools_offered` and no `classifier`
  span. Its "too long" label shall read "fields (stage 1 miss, joined)". Traces hold numbers and
  names only (spec 27, R-29).
- R-9. When the Commands model is scored and its host differs from cleanup's, the app shall
  open its connection on the command key's key-down (`Event::CommandKeyDown`). It is spawned
  after the key event is sent and never awaited, so key-down to recording stays under 50 ms.
  The engine's cleanup warm-up is unchanged. The plain dictation key does not warm it. *The
  owner chose this, Q-8 ("Solo con la tecla de orden", 18 December 2026,
  [#1087](https://github.com/AndresHG/hyperme/issues/1087)).*
  [check: live::command_key_warms_the_commands_host (rig/live-checks.txt), done once a scheduled
  night is green; commands::the_command_key_warms_only_a_measured_model_on_its_own_host;
  runtime::tests::only_the_command_keys_key_down_warms_the_commands_host]

### The Commands model setting

- R-10. Settings shall show the Commands model under Advanced, as "Voice commands model", and no
  longer on the AI models page. Its menu shall offer "Automatic" first, then every tool-calling
  model of each provider that has a key, listed as the AI models menus list them (spec 560,
  R-50).
- R-11. When `config.toml` has no `[models.commands]`, the setting shall be Automatic. Picking a
  model shall write `[models.commands]`, even when the pick equals `[models.default]`. Picking
  Automatic shall remove that section. *This amends spec 560 R-51, which removed the section
  when it equalled the default. Under this spec, a missing section means Automatic, so a pick
  of the default model must stay a pick (R-15).*
  - The same holds for a level change: `set_task_reasoning` shall not remove the section when
    the level lands on the default.
  - While the setting is Automatic, the level control is not shown (R-10a).
  - "Reset to recommended" (`reset_to_recommended`) sets the row to Automatic.
- R-12. While the setting is Automatic, HyperMe shall use the model this rule chooses:
  1. Candidates are catalogue models that have a score for the joined split and belong to a
     provider with a key.
  2. Drop a candidate whose p90 of stages 2 and 3, plus the speech allowance, passes the command
     deadline (spec 27, R-20).
  3. Keep the candidates whose share right is within one point of the highest share. The
     comparison is always against the highest share, so it does not chain.
  4. Among those, choose the lowest cost per command. Then choose the lowest p50.
  5. With no candidate, use `[models.default]` with today's split (R-1a), as today.

  The chosen model runs at the reasoning level its scores were measured at.
- R-12a. One pure function in `hyperme-core` shall implement R-12 and the setting, in
  `config/commands_model.rs`:

  ```rust
  pub fn automatic_commands(config: &Config, has_key: &dyn Fn(&str) -> bool) -> CommandsChoice;
  pub struct CommandsChoice { pub task: ResolvedTask, pub how: How, pub score: Option<CommandScore> }
  pub enum How { Picked, Automatic, Unmeasured }
  ```

  - It covers a pick too, so every reader calls it alone. A `[models.commands]` section that
    sets only `reasoning` is a pick of the default model at that level, as `Config::task` reads
    it today.
  - `score` is `Some` only for a `joined` score whose level equals `task.reasoning` exactly.
    `Config::command_score(provider, model, level)` reads it, for this function and the tests.
  - `has_key` means `any::key_ready`: a key, or a provider that needs none.
  - The app computes it once, where it builds the command models: at start-up and in
    `reload_providers` (`runtime.rs`). It holds the result in the runtime state beside
    `command_models`, even when those fail to build. Adding a key and taking a new provider
    file from Settings reach `reload_providers`. A hand edit of `config.toml` is read at the
    next provider change or restart, as the command models are today.
  - Every reader of which model runs commands uses the held choice, never
    `config.task(Task::Commands)`:
    - `any::command_models(config, choice, keys, cleanup)`, which keeps `score` and the R-5
      rescue model in `CommandModels`;
    - `any::check_commands(config, task, keys)`, the Settings Test;
    - `Config::destinations(&self, commands: &ResolvedTask)`, the Privacy section; core reads
      no key;
    - `settings::provider_for` and `roles_view`;
    - `pill::fallback_notice`.

    `cost::other_key_notes` is called for cleanup only, and `hints::hint` takes its model from
    the page: neither changes. Code that reads the configured row itself keeps doing so: the
    checks in `validate.rs`, the migrations in `models.rs`, `edit.rs`, `config_file.rs`, and
    `cost.rs`, whose Commands arm `other_key_notes` never reaches. A test scans the sources
    and allows `config.task(Task::Commands)` in those files and `commands_model.rs` only.

- R-13. A model's command scores shall be a nested table under its catalogue entry
  (`default-providers.toml`, `ModelEntry`), read with `serde(default)` so that entries without
  scores stay valid. A score holds:
  - the split (only `joined` for now; a score with any other value is ignored and logged, and
    the catalogue still loads) and the reasoning level measured;
  - the number of answers and the count right;
  - p50 and p90 of stages 2 and 3;
  - the cost per command in USD;
  - the date it was measured and the results file it comes from.

  Code shall name no model (CLAUDE.md: model names live in config). Scores are read from the
  user's own provider file too, as prices are: a user's `[providers.x]` entry replaces the
  built-in one whole, scores included. The `split` is a string, so an unknown value never fails
  the strict parse of the built-in catalogue.
- R-14. Settings shall show which model Automatic chose and why, in one line. For example:
  "Automatic: Claude Haiku 5.5, the most accurate of your providers on HyperMe's command test
  (December 2026)". With no candidate, it reads "Automatic: <default model>, not yet measured
  for commands".
- R-15. HyperMe shall work out Automatic again when a key is added or removed, or when the
  catalogue changes. That rebuilds `command_models`. HyperMe shall never replace a model the
  person picked.
- R-15a (Q-5). Spec 560 R-51 already removed `[models.commands]` for everyone who set the Commands row
  to the default model. After this change, those people read as Automatic. With a key to a
  provider that has a scored model, their commands move to that provider. The release notes of
  the version that ships this shall say so in one line: "Voice commands now pick their model
  automatically; if you had set them to your default model, check Settings → Advanced." *The
  owner chose this, Q-5 ("Automático y aviso", 18 December 2026, #1083). There is no migration.*
- R-10a. The menu shall show the reasoning level beside each model. A picked model is scored
  only at its measured level (R-1).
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

### How it fits the code (architect pass, 18 December 2026)

- R-24. `Stages` (`stages.rs`) shall gain `joined: Option<Joined<'a, F>>`, with
  `Joined { rescue: Option<Rescue<'a, F>> }` and `Rescue { model: &'a F, by: ReadBy }`. *As
  built (slice 3): `by` says which model the rescue is, the fallback or cleanup's, since
  `Stages` cannot tell them apart.*
  - `Some` means a scored model that is not a stand-in. The app sets it from
    `CommandModels.score.is_some() && !fields_by_fallback`.
  - `rescue` is R-5's stage 3 model: the cleanup fallback if built, else cleanup's model when
    the catalogue lists it with tools, else `None`. `command_models` builds it, because `Stages`
    cannot tell which models call tools.
  - Every caller that builds `Stages` changes: `voice_commands.rs`, flowbench's `split.rs`, and
    the tests.
- R-25. One `call` shall serve every path, generic over the model:
  `call(model, fallback: Option<&M>, …)`. Today's path is `call(fields, self.fallback)`. The
  joined call is `call(fields, None)`, which keeps the one re-ask for an invalid answer and
  skips the fallback branch. R-5 is `classify`, then `call(rescue, None)`.
  `Understood::Call { by_fallback: bool }` becomes `read_by: ReadBy { Commands, Fallback,
  Cleanup }`, with every caller and test.
- R-26. `fields_prompt(context, thread: Option<&str>)` shall add R-1b's line before the
  dictionary line. Every other path passes `None`, so AC-3's request is unchanged byte for byte.
  The line is built in `stages.rs` from the offered row whose command is
  `mail::summary::DRAFT_REPLY`, when the union holds that tool. The bench uses the same
  function, so AC-14 measures the app's text.
- R-27. `KeywordTable::offered_union(registry)` shall give the joined call's tools:
  deduplicated, `just_dictation` last. `Stages` and the bench both use it, and the bench's
  `joined_world` goes.
- R-28. The `noted` callback shall tell what was offered from what was chosen:
  `Noted::Chosen { tools, sure }` or `Noted::Offered { tools, said }`. `said` is
  `Stage1::Miss { rows }`: the rows whose words were said. The app warms the ticket search on
  `Offered` only when the ticket row is in `said` (R-7). R-5's later classifier does not call
  `noted` again.
  [check: stages::the_joined_call_notes_what_was_offered_and_said,
  stages::the_rescues_classifier_does_not_note_again]
- R-29. On an R-5 path the trace holds the failed joined `fields` span, then a `classifier`
  span and a second `fields` span. A Commands host that hangs uses up the deadline, and the
  command shows "too long" (R-5).

## Acceptance criteria

- AC-1. With a scored Commands model, a stage 1 miss sends exactly one request, to the Commands
  host. That request offers every offered row's tools once, and `just_dictation`. The cleanup host
  receives nothing. (R-1, R-3) [check:
  stages::a_stage_1_miss_on_a_measured_model_asks_it_once_with_every_row,
  commands_golden::a_joined_miss_reaches_only_the_commands_host]
- AC-2. With an unscored Commands model, a stage 1 miss asks the classifier on cleanup and then
  stage 3, exactly as before this change. (R-1a) [check:
  commands_golden::an_unmeasured_commands_model_keeps_the_classifier, and with a scored model at a level
  it was not measured at, command_scores::a_score_applies_only_at_its_level]
- AC-3. A stage 1 hit sends the same request as before this change, byte for byte. (R-2) [check:
  commands_golden::a_stage_1_hit_sends_the_request_it_sent_before, against requests recorded on
  master before slice 3]
- AC-4. The joined call never offers a turned-off command. With no tracker ready, it offers
  `create_ticket` only when a ticket word was said. (R-1) [check:
  stages::the_joined_call_offers_only_the_rows_the_classifier_would]
- AC-5. A joined answer of `just_dictation` shows the "didn't understand" card. An invalid
  answer is asked again once, then refused. (R-4) [check:
  stages::a_joined_dictation_answer_shows_the_card,
  stages::an_invalid_joined_answer_is_asked_again_once]
- AC-6. With the Commands model answering 429 and a fallback set, a stage 1 miss is answered
  with today's split: a classifier request to the cleanup host, then a stage 3 request to the
  fallback host. Neither host gets a joined request. The answer is read by `ReadBy::Fallback`
  and its step reads "Read by the fallback model". (R-5, R-25)
  [check:
  stages::a_limited_commands_model_falls_back_for_the_joined_call,
  voice_commands::a_rescued_command_names_who_read_it]
- AC-6a. With a scored Commands model chosen by Automatic, the Commands host answering 500, and
  no fallback set, a stage 1 miss is answered with today's split on the cleanup host: a
  classifier request, then a stage 3 request. Its step reads "Read by the cleanup model".
  (R-5, R-12) [check:
  stages::a_failed_joined_call_without_a_fallback_runs_todays_split_on_cleanup,
  voice_commands::a_rescued_command_names_who_read_it]
- AC-6b. A configured, scored Commands model whose provider has no key is replaced by the cleanup
  fallback (issue 868). A stage 1 miss then runs today's split, and no joined request is sent to
  the fallback. (R-1, R-5) [check:
  commands::a_stand_in_for_an_unbuilt_commands_model_runs_todays_split,
  commands::the_joined_call_names_its_rescue]
- AC-6c. With the default Groq setup and an Anthropic key, Automatic picks Haiku, and the
  Privacy section lists Anthropic as the commands destination. Settings' provider for commands
  is Anthropic too. (R-12a, R-20) [check:
  commands_model::destinations_name_the_automatic_commands_provider,
  settings::the_commands_row_names_automatics_provider,
  e2e::privacy_names_the_automatic_commands_provider]
- AC-6d. With the joined call failing and the fallback failing too, the command fails as today,
  with no third request. (R-5) [check:
  stages::a_failed_rescue_fails_the_command,
  stages::a_joined_call_failing_on_its_second_ask_is_rescued_once]
- AC-6e. No code outside the allowed files reads `config.task(Task::Commands)`. A
  `[models.commands]` section with only `reasoning` is a pick. (R-12a) [check:
  commands_model::only_the_allowed_files_read_the_commands_row,
  commands_model::a_level_only_section_is_a_pick]
- AC-7. In a mail thread with only `draft_reply` offered, no model is asked. With other rows
  offered too, the joined call includes `draft_reply`. (R-6) [check:
  stages::a_lone_draft_reply_still_skips_the_model,
  stages::a_joined_call_in_a_thread_offers_draft_reply]
- AC-7a. In a mail thread, the joined call's prompt carries the thread line, made from the
  draft_reply row's description in the config, after stage 3's prompt and before the dictionary
  line. Outside a thread, the prompt has no such line.
  (R-1b) [check: stages::a_joined_call_in_a_thread_carries_the_thread_line]
- AC-8. A ticket word on a stage 1 miss starts the early search before the joined call returns.
  A stage 1 miss with no ticket word and a tracker ready starts no search. (R-7) [check:
  voice_commands::the_joined_call_still_warms_the_ticket_search,
  voice_commands::a_miss_without_a_ticket_word_warms_nothing,
  stages::the_joined_call_notes_what_was_offered_and_said]
- AC-9. A joined call records a `fields` span with `tools_offered` and no `classifier` span.
  On an R-5 path it records the joined `fields` span, a `classifier` span and a second `fields`
  span. (R-8, R-29) [check: commands_trace::the_stages_are_spans_in_the_trace, one test for
  both, since spans in other tests of one binary race their callsites' registration]
- AC-10. A spoken command, on a stand-in Commands host that is not cleanup's, sends its words and
  selection to the Commands host once. No request to the cleanup host carries the words or the
  selection; the key-down warm-up may still reach it. (R-3, R-20) [check:
  e2e::a_spoken_command_reaches_only_the_commands_host, said with nothing selected, since a stage
  1 miss over a selection is a voice edit (spec 27, R-5);
  commands_golden::a_joined_miss_reaches_only_the_commands_host for the selection]
- AC-11. Automatic picks by R-12, from catalogue numbers: the most accurate reachable model; on
  a tie, the cheaper one; never one whose p90 plus the speech allowance passes the deadline;
  never one whose provider has no key; and `[models.default]` with today's split when none has
  scores. (R-12, R-12a, R-13) [check:
  commands_model::automatic_picks_the_most_accurate_reachable,
  commands_model::automatic_breaks_a_tie_on_cost,
  commands_model::automatic_drops_a_model_over_the_deadline,
  commands_model::automatic_skips_providers_without_a_key,
  commands_model::automatic_skips_a_model_without_tools_or_the_tasks_role,
  commands_model::automatic_falls_back_unmeasured]
- AC-12. Adding a key that brings a more accurate scored model changes Automatic's pick. It
  leaves a picked model alone. Picking the default model, with an Anthropic key present, keeps
  `[models.commands]`, and commands do not reach Anthropic. (R-11, R-15) [check:
  commands_model::automatic_follows_keys_and_never_overrides_a_pick,
  commands_model::picking_the_default_model_stays_a_pick,
  commands_model::a_level_change_onto_the_default_keeps_the_section,
  commands_model::reset_to_recommended_makes_commands_automatic,
  commands_model::a_level_under_automatic_picks_the_shown_model,
  commands_model::email_still_drops_a_pick_equal_to_the_default,
  commands_settings::ac23_the_row_set_to_the_default_removes_the_task_section,
  e2e::a_commands_test_checks_the_model_picked]
- AC-13. Settings → Advanced shows "Voice commands model" with "Automatic: <model>, …". Picking
  a model writes `[models.commands]`; picking Automatic removes it. The AI models page no longer
  shows the row. Test tests the model shown. (R-10, R-11, R-14, R-16) [check:
  e2e::the_commands_model_is_set_under_advanced]
- AC-14. Before release, `flowbench --split` is run on the real `Stages` path, with each scored
  model's settings, three runs, on `commands.json`, `routing.json` and `wide.json`, and on
  `thread.json` with `--in-mail` and the real R-1b line. Each score in the catalogue matches
  that run: the share right is not worse by a paired test (McNemar, p < 0.05) and within one
  point, and p90 is within 15 %. The thread run puts joined and b in one process, and joined's
  reply drafts are not worse than b's in that run. The thread run is done twice: with an empty
  personal dictionary, and with ten terms. This is a recorded run with paid calls, never a CI step. (R-1, R-1b, R-13)
  [record: docs/results/command-split-real-path.md]

## Prior art and reuse

- **This repository.**
  - `Stages` keeps its shape. The joined call sends stage 3's request over the deduplicated
    union of `KeywordTable::offered`, which already applies `commands.off` and the ticket
    filter. It does not use `call`'s fallback branch (R-1, R-5).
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
- Options b and c for measured models. The owner chose a (Q-1).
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
  known gap: [#1082](https://github.com/AndresHG/hyperme/issues/1082).
- **The fallback receives a joined prompt it was never measured on.** Answered by R-5: on a
  failure, the fallback runs today's split, not the joined call.
- **The default Groq setup gets an unmeasured joined call.** Answered by R-1a: unscored models
  keep today's split.
- **A user with many connectors offers a long tool list.** This is a non-goal for scores. R-8
  records the size of the list.
- **A Commands host that hangs instead of failing.** The joined call waits until the deadline,
  and the command shows "too long", with no rescue (R-29). A fast 429 or 500 leaves time for
  R-5: the joined call's p90 of 2,028 ms plus the 250 ms speech allowance is 2,278 ms of the
  4 s deadline.

## Open questions

- **Q-1 (answered by the owner, 18 December 2026): a, one joined call, on Haiku for now.** His
  words: "un paso haiku de momento, pero valoremos luego con openrouter". So:
  - **What ships.** A measured Commands model runs one joined call (R-1), with the thread line
    in a mail thread (R-1b).
  - **What is scored.** For now the catalogue holds a joined score for Claude Haiku 5.5 only,
    from the bigger set: 1,241 of 1,323 right, p50 1,270 ms, p90 2,028 ms, USD 0.38 per 1,000.
    GPT-6 Luna was measured too, but it gets no score yet. So a person with only an OpenAI key
    keeps today's split (R-1a) until the later study.
  - **Revisited later.** Other models and OpenRouter come back in #1074.
  - **The evidence** is in the research note, "Results on the bigger set". It covers 441 cases
    outside a mail thread and 60 inside one, three runs each, judged by Opus 5.5 and
    cross-checked by GPT-6.2 Sol.
- **Q-5 (answered by the owner, 18 December 2026, by button on card
  [#1083](https://github.com/AndresHG/hyperme/issues/1083), relayed by the coordinator):
  "Automático y aviso".** People whose earlier pick of the default model was removed by spec
  560 R-51 get Automatic, covered by Q-3. The release notes say so (R-15a).
- **Q-6 (owner, default and veto): an alert when the commands model keeps failing?** Card
  [#1085](https://github.com/AndresHG/hyperme/issues/1085). Default: none, as today; each card says which model read it.
- **Q-7 (owner, default and veto): the Voice commands page once the model moves to Advanced.**
  Card [#1086](https://github.com/AndresHG/hyperme/issues/1086). Default: the page stays with the tool switches and the key box, and
  one line points to Advanced; the "no key" card opens the Advanced row.
- **Q-8 (answered by the owner, 18 December 2026, by button on card
  [#1087](https://github.com/AndresHG/hyperme/issues/1087), relayed by the coordinator):
  "Solo con la tecla de orden".** The commands connection is warmed only on the command key
  (R-9).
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

- **Critic pass on PR 1071 (clean context, 18 December 2026): fix first.** Answered:
  1. The Goal claimed a baseline of today's Groq split: it now names b, and says Groq is
     unmeasured.
  2. The fallback would run an unmeasured joined call: R-5 and AC-6 now send it today's split.
  3. A score for a split other than joined fell between R-1 and R-1a: R-1a, R-12 and R-13 now
     read only joined scores.
  4. The thread-line run was not cited: the research note names it, with its commit and times.
  5. R-1b misstated the misses: 23 were pasted and 4 made into tasks.
  6. The placeholder issue: #1082.
  7. Compiled Python files were committed: they are removed and ignored.
- **Second critic pass on PR 1071 (clean context, 18 December 2026): fix first.** Answered:
  1. Spec 560 R-51 removed `[models.commands]` when a pick equalled the default, which would now
     read as Automatic: R-11 amends it, and AC-12 checks it.
  2. The fallback path was misdescribed: R-5 names the cleanup model for the classifier, and
     the fallback, or else the cleanup model, for stage 3. R-3 and AC-6 agree with it, and
     AC-6a covers a failure with no fallback set.
  3. AC-14 was tighter than the bench's own spread and left out the thread: it now uses a
     paired test and a one-point margin, names the case files, and runs the thread with and
     without a dictionary.
  4. A level with no score: R-1 and R-1a say a score applies only at its own level.
  5. R-12's tie rule compares shares within one point.
- **Third critic pass on PR 1071 (clean context, 18 December 2026): fix first.** Answered:
  1. A stand-in for an unbuilt Commands model would run a joined call unmeasured: R-1 reads the
     score of the model that answers, and AC-6b checks it.
  2. "Prior art" said the joined call is `call`, whose fallback repeats the request: the joined
     call skips that branch (R-1).
  3. People who had picked the default become Automatic: R-15a, for the owner.

  Smaller points:
  - R-7 never warms the search without a ticket word.
  - R-5 keeps the deadline and needs a cleanup model that can call tools.
  - R-12's equal shares are measured from the top.
  - R-13 ignores an unknown split.
  - R-10a shows the level.
  - A line reference was corrected.
- **Architect pass on the build (clean context, 18 December 2026): change first.** Answered:
  1. No commands streak exists: R-5 drops it, and Q-6 asks the owner.
  2. `automatic_commands` and what it returns: R-12a.
  3. Compute once and hold, `Config::destinations` takes the resolved task: R-12a.
  4. The `Stages` interfaces: R-24 to R-29.
  5. The slices: R-11's `edit.rs` changes go in slice 2, the release note goes in slice 4
     (tasks).
  6. Budgets: R-9 and the pre-mortem.
  7. A failing fallback: R-5.
- **Fourth critic pass on PR 1071 (clean context, 18 December 2026): fix first.** Answered:
  1. The Privacy section, the alert and the key notes read the Commands model directly:
     R-12a names every reader, and AC-6c checks it.
  2. R-15a needed a card: Q-5, #1083.
  3. R-5's label and streak were open: R-5 states them, and AC-6 and AC-6a check them.

  Smaller fixes:
  - The warm-up request is allowed in AC-10.
  - The thread run is paired with b in one process (AC-14).
  - The Goal says when the runs ran.
- **Q-1, the owner, 18 December 2026:** one joined call on Haiku for now, with the thread line
  (R-1b); OpenRouter and other models later (#1074). Luna gets no score until then.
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
  3. No baseline: the sittings interleave option b (the classifier and stage 3 on the same
     model) with a and c. Today's classifier on Groq gpt-oss-20b was not run, because the
     owner chose no paid Groq (Q-2). So the baseline in the Goal is b, not today's Groq path.
  4. Cost and tail: Q-1 and the research note show them per option.
  5. Confounds: the evening run is one process from a clean commit, and Luna's latency is shown
     by run.
  6. The rule: a named speech allowance, ties counted in answers, cost before p50, no "failing"
     state, scores tied to split and level, and staleness as a known gap.
  7. Q-3 was asked of the owner; he answered yes.
  8. If the owner picks b or c, the requirements of "Which split runs" are rewritten before
     approval. He picked a.
  9. The ACs are named, and AC-4's ticket condition is stated.
  10. Pre-mortem: the fallback, long tool lists and the default.
