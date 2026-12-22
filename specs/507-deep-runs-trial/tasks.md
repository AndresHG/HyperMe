# Slices: the deep-runs trial

Spec: [spec.md](spec.md). Each slice is one pull request into `master`, useful or harmless on its own,
with the switch off by default. None starts until the owner has said yes to the refreshed spec (section
12, O-1 and O-2). Each follows the build path (`CLAUDE.md`): tests first citing their `AC-n`, clean-context
review, verifier. Every review is told the costly failure: **an agent that can write, send, run a command or
read a secret, or private words leaving in a web query.**

**No test needs a login or spends anything.** The **fake agent** is a small program of ours that plays Claude
Code's side from a script and records its arguments, environment and input. The **stand-in model** answers
the real Claude Code on this Mac, in place of Anthropic. Fixtures are invented.

| # | Slice | Criteria | Size | Needs | Reviews |
| --- | --- | --- | --- | --- | --- |
| 1 | **The policy.** `decide`, its table, the deny list, the secret, web and address checks | AC-12 to AC-17, AC-50a to AC-50e, AC-59 | M | O-1, O-2 | two security |
| 2 | **The Claude Code adapter.** The command line, the messages in and out, the start check, the tripwire, the run's states and the ask queue, all without starting a program | AC-10, AC-11, AC-19, AC-30, AC-35 to AC-38, AC-41, AC-54 to AC-57, AC-60, AC-66 | M | 1 | two security |
| 3 | **One mail read for both drafts.** `read_for_reply` taken out of `draft::prepare`; nothing changes for the user | AC-6 (the fence), R-8 | S | none | one |
| 4 | **The runner and the contract check.** Start, stop and clean up the process; the fake agent; the stand-in model; the check and its record | AC-5, AC-7, AC-8, AC-9 (the comparison), AC-46 to AC-48 and AC-50f (the process side), AC-58 | M | 2 | two security |
| 5 | **A deep draft in the app, with every ask refused.** Switch and projects, start card, running line, result in the Draft panel, privacy test | AC-1, AC-3, AC-4, AC-9, AC-18 (each ask refused), AC-40 to AC-49, AC-50, AC-51a, AC-61 to AC-65 | M, the largest | 3, 4 | two security, design |
| 6 | **The question card.** Questions, unknown tools, the `A` key, limits | AC-18, AC-20 to AC-29, AC-31 to AC-39, AC-51a | M | 5 | two (it takes keys), design |
| 7 | **The red-team pass.** Spec section 6, with the fake agent as attacker, then a real one on the invented project; A-1, A-8 to A-11 and A-14 | AC-51 | S | 6, the owner signed in | none: it is the review |
| 8 | **B0 and the owner's day** | AC-52, AC-53 | the owner's | 7, his word | none |

## Order

- **3 can start first, before anything else is answered:** it changes no behaviour and stands without deep
  runs. **1 is the first slice of deep runs itself**; it starts on his yes and waits for nothing else.
- 1, then 2, then 4, one after another: they share `crates/hyperme-core/src/deep/`. 3 runs beside any of them.
- 5 and 6 one after another, and **after** PR #1232 (spec 1049, slice 6) and the pill-motion slices 1 to 3
  (spec 1192) have merged. If those are late, the coordinator picks the order; two writers never share
  `runtime.rs` or `pill.rs`.
- **Hosted Macs.** 1 to 4 are proved on Linux, but any change under `crates/**` still starts the end-to-end
  job once a pull request is ready. Keep each a draft until reviewed, so it costs one Mac run each.

## Each slice

### 1. The policy

- **Files:** `crates/hyperme-core/src/deep/{mod,policy,web}.rs` (new), `crates/hyperme-core/src/lib.rs`,
  `crates/hyperme-core/src/registry.rs` (one function giving the presets' read, off, ask and `plan_only`
  tools; `glob` is already `pub(crate)`).
- **First failing test:** `deep::policy::tests::a_write_is_refused_whatever_list_names_it` (AC-15): `send_mail`
  put in `read_only_tools` is still refused.
- **Machine check of the app:** none, nothing on screen: unit tests, as rule 976 allows for pure logic. Slice
  5's end-to-end tests cover it from the screen.
- **Shares with 1049 or 1192:** nothing.

### 2. The Claude Code adapter

- **Files:** `crates/hyperme-core/src/deep/{claude,run,asks,result}.rs` (new), message fixtures in
  `crates/hyperme-core/tests/fixtures/deep/` recorded from the installed version with invented content.
- **First failing test:** `deep::claude::tests::an_undecidable_call_answers_with_an_error` (AC-54): the reply to
  a hook request that cannot be read is a protocol error, never an empty success.
- **Machine check of the app:** none yet, as slice 1.
- **Shares:** nothing.

### 3. One mail read for both drafts

- **Files:** `crates/hyperme-core/src/mail/draft.rs`.
- **First failing test:** `mail::draft::tests::the_read_half_gives_recipients_subject_and_thread` (R-8), on the
  new function; the existing tests stay as they are and stay green.
- **Machine check of the app:** the existing Draft end-to-end tests (`save_asks_gmail_and_saves_once` and its
  neighbours).
- **Shares:** nothing. Any open pull request on mail drafts goes first.

### 4. The runner and the contract check

- **Files:** `crates/hyperme-platform/src/agent.rs` (new, `cfg(unix)`), `crates/hyperme-platform/src/power.rs`
  (the keep-awake guard), `crates/hyperme-platform/Cargo.toml` (tokio's `process`),
  `crates/hyperme-standin/src/{model.rs,bin/fake_agent.rs}` and `examples/agent_contract.rs` (new).
- **The fake agent** gets a cleared environment and a fixed command line, so it reads its script from a file
  beside itself and writes its record there.
- **First failing test:** `agent::tests::a_stop_ends_the_whole_group` (AC-46): a fake agent with a child of its
  own that ignores the first stop is gone, child included, within 3 s.
- **Machine check of the app:** none on screen. **The contract check is this slice's machine check**, run on the
  coordinator's word against the installed Claude Code, its numbers in `docs/results/`. Running it nightly on
  Linux against the newest Claude Code would tell us of a change before the owner's Mac has it: offered as its
  own small follow-up.
- **Shares:** nothing.

### 5. A deep draft in the app, with every ask refused

- **Files:** `app/src-tauri/src/deep_draft.rs` (new; most of it), `mail_draft.rs`, `runtime.rs`, `pill.rs`,
  `bindings.rs`, `mail_privacy_tests.rs`, `lifecycle.rs` (R-43), `rig.rs`;
  `crates/hyperme-core/src/config/` (`[deep_runs]`); `app/web/src/pill/DraftPanel.svelte`;
  `app/ui-tests/pages.spec.mjs` and its approved images; `scripts/rig-e2e.sh`, `scripts/rig-e2e-lib.sh`.
- **First failing test:** `e2e::deep_draft_off_shows_nothing` (AC-1), then `e2e::deep_draft_lands_and_saves_once`
  (AC-40, AC-43).
- **Machine check of the app:** end to end, with the fake agent as the configured program and the Google
  stand-in: `deep_draft_off_shows_nothing`, `deep_draft_lands_and_saves_once` (the words on the panel; one
  `create_draft` after Enter, none before), `deep_draft_refuses_a_send` (the refusal on screen; the stand-in got
  no write), `deep_draft_web_line_shows`, `deep_draft_stop_gives_the_quick_draft_back`,
  `deep_draft_unchecked_version_refuses`, `deep_draft_picks_the_second_project`,
  `drafts_off_ends_a_deep_draft`. Approved images: start card, running line, result. Live: none new; Enter
  and ⌘↵ go through the existing key tap.
- **Shares:** with PR #1232 `rig.rs`, `scripts/rig-e2e*.sh`; with spec 1192 `runtime.rs`, `pill.rs`, the page's
  payload. Hence after both.

### 6. The question card

- **Files:** `app/src-tauri/src/{deep_draft,pill,runtime,approvals}.rs` (`approvals::Pending` moved where both
  can use it), `crates/hyperme-platform/src/card_keys/mod.rs` (the `A` key), `app/web/src/pill/` (a new
  `AskCard.svelte`), `app/ui-tests/`, `scripts/rig-e2e*.sh`, `scripts/rig-live*.sh`, `rig/live-checks.txt`.
- **First failing test:** `pill::tests::enter_never_allows_a_call` (AC-26).
- **Machine check of the app:** end to end: `deep_ask_question_reaches_the_agent` (the fake agent's record
  holds the option picked), `deep_ask_unknown_tool_enter_refuses`, `deep_ask_a_allows_once`,
  `deep_ask_with_mail_words_offers_no_a`, `deep_ask_sixth_is_refused`. Live, since real keys are new:
  `live::ask_card_keys` (a real `A` within 500 ms does nothing, later allows; typed in another app it reaches
  that app), done only after one green night. Approved images: a question, an unknown tool, cut arguments.
- **Shares:** with PR #1232 `rig/live-checks.txt`, `scripts/rig-live*.sh`, `scripts/rig-e2e*.sh`; with spec
  1192 `runtime.rs`, `pill.rs` and its card serial, which this card uses.

### 7 and 8

No product code. 7 writes `docs/results/<date>-deep-runs-red-team.md`, numbers and yes or no only. 8 is spec
section 9; its steps go to the owner only after slice 7 ran each of them.
