# Spec 1037: slices

Each slice is one pull request into `master`, tests first. Each gets a clean-context review, and a
verifier against its ACs. Slice 3 is on the live dictation path and gets two independent
reviews. A slice that changes what the user sees brings its machine check (CLAUDE.md, #976).

## Slice 1: command scores in the catalogue

- R-13. A nested `commands` table under `ModelEntry`, `serde(default)`, `split` a string.
- Claude Haiku 5.5 at `low` gets its joined score: 1,241 of 1,323, p50 1,270 ms, p90 2,028 ms,
  USD 0.38 per 1,000, measured 18 December 2026, `docs/research/2026-12-18-command-stage-split.md`.
  No other model gets one.
- `Config::command_score(provider, model, level)`.
- Tests: the built-in catalogue still loads; an unknown split is ignored and logged; Haiku has
  its joined score at `low`; a score at another level is not read (AC-2); a user's own
  `[providers.x]` entry replaces the scores with the rest.
- Nothing reads the scores yet, so nothing the user sees changes.

## Slice 2: `automatic_commands` and its readers (with slice 1 in parallel; uses its type)

- R-11, R-12, R-12a, R-15, R-15a. `config/commands_model.rs`, `CommandsChoice` held in the
  runtime state, and every reader in R-12a's list.
- `Config::destinations(&self, commands: &ResolvedTask)`.
- R-11's `edit.rs` changes, for `Task::Commands` only: `choose_task_model` and
  `set_task_reasoning` keep `[models.commands]` when it equals the default;
  `reset_to_recommended` removes it. Chat and Email keep spec 560 R-51.
- Tests: AC-11, AC-12, AC-6c, AC-6e.
- Until slice 3 lands, a scored pick changes which provider commands go to but not the split,
  so slices 2 and 3 are released together (no release in between).

## Slice 3: the joined path in `Stages` (after 1 and 2)

- R-1, R-1a, R-1b, R-3 to R-9, R-24 to R-29.
- First commit: AC-3's golden request recorded on the old code.
- Tests: AC-1 to AC-9 with fakes, AC-6a to AC-6e, AC-7a; AC-10 as an E2E with a scored
  stand-in provider from the test config.
- flowbench switched to `offered_union`, the shared thread line and the real route.
- R-9's plain-key warm-up waits for Q-8 (#1087); the command key's warm-up is built.

## Slice 4: Settings and the release note (after 2)

- R-10, R-10a, R-14, R-16. "Voice commands model" under Advanced, Automatic and its line; the
  level control hidden under Automatic.
- The copy that still says "Settings → AI models → Voice commands": `voice_commands.rs`,
  `validate.rs`, `event_card.rs`, `CommandTools.svelte`, the theme file. Where the page goes
  follows Q-7 (#1086).
- The release-note line of R-15a.
- Tests: AC-13 as an E2E, an approved image of the Advanced page, and the design pass on it.

## Slice 5: the real-path re-measure (last; paid, asked first)

- AC-14, with the coordinator's and owner's yes before any paid run.
