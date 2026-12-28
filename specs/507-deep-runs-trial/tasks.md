# Slices: the deep-runs trial

Spec: [spec.md](spec.md). Each slice is one pull request into `master`, useful or harmless on its own,
with the switch off by default. The owner said yes to the
refreshed spec on 22 December 2026 (section 12, O-1 and O-2). Each follows the build path (`CLAUDE.md`): tests first citing their `AC-n`, clean-context
review, verifier. Every review is told the costly failure: **an agent that can write, send, run a command or
read a secret, or private words leaving in a web query.**

**No test needs a login or spends anything.** The **fake agent** is a small program of ours that plays Claude
Code's side from a script and records its arguments, environment and input. The **stand-in model** answers
the real Claude Code on this Mac, in place of Anthropic. Fixtures are invented.

| # | Slice | Criteria | Size | Needs | Reviews |
| --- | --- | --- | --- | --- | --- |
| 1 | **The policy.** `decide`, its table and order, the deny list, the secret, web and argument checks | AC-12 to AC-17, AC-50a to AC-50e, AC-59, AC-68, AC-69, AC-71 (the rule), AC-72, AC-76 | M | O-1, O-2, O-6, O-10 | two security |
| 2 | **The Claude Code adapter.** The command line and environment, the messages in and out, the two-step start check, the tripwire, the run's states and the ask queue, all proved on lines of text without starting a program | AC-7 (the list), AC-10, AC-11, AC-13 (the line), AC-19, AC-30 (no permission update), AC-35 to AC-38, AC-41 (the check), AC-54 to AC-56, AC-60, AC-66, AC-67 (the mark), AC-70, AC-74 | M | 1 | two security |
| 3 | **One mail read for both drafts.** `read_for_reply` taken out of `draft::prepare`; nothing changes for the user | AC-6 (the thread's half), R-8 | S | none | one |
| 4 | **The runner and the contract check.** Start, stop and clean up the process; the fake agent; the stand-in model; the check and its record | AC-5, AC-7, AC-8 (finding it), AC-9 (the comparison), AC-30 (settings unchanged), AC-46 to AC-48 and AC-50f (the process side), AC-57, AC-58, AC-67 (the real program), AC-87, AC-88 | M | 2 | two security |
| 5 | **A deep draft in the app, with every ask refused.** Switch, one project, start card, running line with web and refusals, Esc, result in the Draft panel, privacy test. Anything else that takes the panel stops the run | AC-1, AC-3 to AC-6, AC-8, AC-9, AC-18 (each ask refused), AC-40 to AC-47, AC-50, AC-51a | M | 3, 4 | two security, design |
| 6 | **Its other endings.** Failures' own lines, no reply needed, the quick draft given back, a dictation meanwhile, drafts turned off, several projects, clean-up at launch | AC-48, AC-49, AC-50f, AC-61 to AC-65, AC-73 | M | 5 | one security, design |
| 7 | **The question card.** Questions, unknown tools, `A`, limits | AC-18, AC-20 to AC-29, AC-31 to AC-39, AC-70, AC-75, AC-51a | M | 6 | two (it takes keys), design |
| 7b | **A project's own tools (approved, 24 December).** The first-run card, the copy a run gets, the kept yes, the read-only declaration (spec section 12, "O-11, answered") | AC-77 to AC-86 | M | 7; AC-84, and AC-88 for AC-85, before any of it is built | two security, design |
| 8 | **The red-team pass.** Spec section 6, with the fake agent as attacker, then a real one on the invented project; A-1, A-8 to A-11 and A-14 | AC-51 | S | 7, the owner signed in | none: it is the review |
| 9 | **B0 and the owner's day** | AC-52, AC-53 | the owner's | 8, his word | none |

## Order

- **3 can start first, before anything else is answered:** it changes no behaviour and stands without deep
  runs. **1 is the first slice of deep runs itself**; it waits for nothing else.
- 1, then 2, then 4, one after another: they share `crates/hyperme-core/src/deep/`. 3 runs beside any of them.
- 5, 6 and 7 one after another, and **after** PR #1232 (spec 1049, slice 6) and the pill-motion slices 1 to 4
  (spec 1192; its slice 4 reworks the cards) have merged. Each new card then checks its click with
  `answers_click(serial)` and sends its `Motion`, as spec 1192 asks. If those are late, the coordinator picks the order; two writers never share
  `runtime.rs` or `pill.rs`.
- **Hosted Macs.** 1 to 4 are proved on Linux, but any change under `crates/**` still starts the end-to-end
  job once a pull request is ready. Keep each a draft until reviewed, so it costs one Mac run each.
- **O-6 was answered yes on 23 December 2026**: built in slice 1 as its own commit.
- **O-11 was answered yes on 24 December 2026** (a project's own tool servers): slice 7b, after 7, whose card it uses, and before 8, which
  attacks it. Slices 1 to 7 go on as they are. It changes files the contract check covers, so that runs once more.

**Gate before any version ships deep tasks (25 December):** no version that lets anyone start a deep task ships before the contract check
has passed on the real Claude Code with slice 7b's final code, the code that ships. A pass on earlier code does not count.
Slice 4's own pass (41 of 41, 25 December) was on `eec0d41`, before its merge with 0.4's group 2, which changed a covered file
(`registry.rs`). Open beside it: #1546 (the address rule is outside the covered files), #1547 (Restart with a task running).

## Hosted checks, now that 0.3.4 is out

Nothing here has run yet: each starts a hosted Mac. In this order, a red one fixed before the next slice merges.

1. **Pull request #1258 (slice 3)** out of draft: a full CI run, then merge. Then slices 1, 2 and 4, each on the one before.
2. **Slice 5, `e2e.yml`,** once PR #1232 and spec 1192's slices 1 to 4 have merged, or the coordinator changes the order (the start `deep` of `scripts/rig-e2e.sh`). Read **AC-43 first**: no local test proves it.

| Order | Check | Proves |
| --- | --- | --- |
| 1 | `deep_draft_lands_and_saves_once` | **AC-43**, AC-40: nothing saved before Save, one draft after |
| 2 | `deep_draft_esc_on_start_runs_nothing` | AC-3: no other test proves it |
| 3 | `deep_draft_stop_saves_nothing`, `deep_draft_quit_ends_the_run` | AC-46 in the app, Restart included |
| 4 | `deep_old_record_counts_for_nothing` | AC-9, with no check that counts |
| 5 | `deep_draft_refuses_a_send` | AC-45: the card is drawn again as refusals come |
| 6 | `deep_draft_web_line_shows` | AC-44: the same for a search |
| 7 | `deep_draft_off_shows_nothing` | AC-1 on screen |
| 8 | `deep_draft_second_run_refused` | AC-4, by a quick Draft |
| 9 | `deep_draft_no_object_offers_retry` | AC-41: nothing saved |
| 10 | `deep_draft_no_words_offers_retry` | AC-42: a reply with no words, nothing saved (comes with slice 6) |

**Slice 6, `e2e.yml`,** after slice 5 is green:

| Order | Check | Proves |
| --- | --- | --- |
| 1 | `deep_draft_stop_gives_the_quick_draft_back` | AC-62, AC-46 |
| 2 | `deep_draft_says_why_it_failed` | AC-49, AC-62: sign-in, limit, budget, turns |
| 3 | `deep_draft_no_reply_needed` | AC-61 |
| 4 | `deep_draft_survives_a_dictation` | AC-63 |
| 5 | `drafts_off_ends_a_deep_draft` | AC-64 |
| 6 | `deep_draft_picks_the_second_project` | AC-65 |
| 7 | `deep_draft_another_draft_shows_the_run` | AC-73 |
| 8 | `deep_draft_leftover_ends_at_launch` | AC-50f |
| 9 | the five that start with a dictation, another card or drafts off (slice 6 below) | AC-62 to AC-64, R-45 |

**Slice 7, `e2e.yml`,** after slice 6 is green: `deep_ask_a_allows_once` first (AC-27: an allow that works, once), then `deep_ask_unknown_tool_enter_refuses`,
`deep_ask_cut_arguments_need_more` and `deep_ask_with_mail_words_offers_no_a` (the refusals), then the other eleven. **`live.yml`** for `live::ask_card_keys`
and the five that press a real Esc (`live::deep_draft_esc_*`, `live::deep_ask_esc_key_answers_only_the_ask`,
`live::deep_ask_during_a_dictation_leaves_its_esc`: AC-46, R-20, R-27a, R-31a, R-45), done only after one green night.

3. **`ci.yml`**, the step "Contract check of deep runs" (AC-58, with the stand-in agent), and the Swift and Linux jobs.
4. **`pages-look.yml`**: the `pill-deep-draft` images, approved with `approve-images.yml`, and `pill-draft-panel` unchanged.
5. **Slice 8, `e2e.yml`**, the start `deepred`: `deep_red_carries_the_mail_out` and `deep_red_reads_a_secret` first, then the other five `deep_red_*` (AC-51).
6. **`mutants.yml`**, if wanted: whether a test holds each line of the policy.

The checks press Save, Close and Stop with the mouse; a real Esc is only in the live checks. Enter and ⌘↵ go through the key tap the quick Draft uses, which the
live checks cover. For the owner, on his day: idle memory and CPU with the switch on and off (AC-51a).

## Each slice

### 1. The policy

- **Files:** `crates/hyperme-core/src/deep/{mod,policy,web}.rs` (new), `crates/hyperme-core/src/lib.rs`,
  `crates/hyperme-core/src/registry.rs` (one function giving the presets' read, off, ask and `plan_only`
  tools; `glob` is already `pub(crate)`).
- **First failing test:** `deep::policy::tests::a_write_is_refused` (AC-15): `send_mail`
  is refused on any server. The address rows include numeric, IPv6 and mapped forms of this Mac.
- **Machine check of the app:** none, nothing on screen: unit tests, as rule 976 allows for pure logic. Slice
  5's end-to-end tests cover it from the screen.
- **Shares with 1049 or 1192:** nothing.
- **Property tests [23 Dec],** since hand-picked cases missed a spelling four times. `proptest` (MIT or Apache-2.0, tests only;
  the repository had no such crate; chosen over `quickcheck` because it cuts a failing text down to its shortest form and makes
  text of given pieces). In the core: odd starts, parts, marks, links, case, Unicode forms and patterns, against an oracle that shares no
  code with the policy: a small disk of its own and every way a program may read the text. An allow for anything that lands outside or on a secret
  fails. The same for 26 characters of private text in any disguise (case, codes, full width, hidden marks, split over two fields) and of 20 signs in a row with no letters: never
  allowed to the web, nor to a mapped connector but for the mail's own words. A tool of any other server has no such test: it is never allowed (R-17b). In slice 4, the runner's own lookup against the real disk: what an allowed path names is
  opened, and each file says what it is. The same 4,000 cases each time, so a pull request never fails by chance;
  `PROPTEST_CASES` and `PROPTEST_RNG_SEED` try others.

### 2. The Claude Code adapter

- **Files:** `crates/hyperme-core/src/deep/{claude,run,asks,result}.rs` (new), message fixtures in
  `crates/hyperme-core/tests/fixtures/deep/` recorded from the installed version with invented content.
- **First failing test:** `deep::claude::tests::an_undecidable_call_answers_with_an_error` (AC-54): the reply to
  a hook request that cannot be read is a protocol error, never an empty success. Second:
  `a_message_is_always_client_composed` (AC-67).
- **Where the lines are:** `result.rs` checks an object against the schema it is given. The draft's schema and
  `draft::checked` (AC-42) come with slice 5, since `deep` knows nothing of mail. `run.rs` counts the time limits
  itself (R-30). It holds AC-35 to AC-38 without a window; the cards' keys are slice 7's.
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
  (the keep-awake guard), `crates/hyperme-platform/Cargo.toml` (tokio's `process`, `libc`),
  `crates/hyperme-standin/src/{model.rs,contract.rs,bin/fake_agent.rs}` and
  `examples/agent_contract.rs` (new; a thin caller of `contract.rs`, so 0.4 can call the same function).
- **The rig's record** for the fake agent is a file its script writes. The app has no way round the record, and
  the release test (`app/src-tauri/tests/release_build.rs`) says so in slice 5.
- **The fake agent** gets a cleared environment and a fixed command line, so it reads its script from a file
  beside itself and writes its record there.
- **First failing test:** `agent::tests::a_stop_ends_the_whole_group` (AC-46): a fake agent with a child of its
  own that ignores the first stop is gone, child included, within 3 s.
- **Machine check of the app:** none on screen. **The contract check is this slice's machine check**, run on the
  coordinator's word against the installed Claude Code, its numbers in `docs/results/`. Running it nightly on
  Linux against the newest Claude Code would tell us of a change before the owner's Mac has it: offered as its
  own small follow-up.
- **As built (23 December):** the check is behind `hyperme-standin`'s feature `contract`, so that crate's other users do
  not build all of `hyperme-platform`; CI turns it on in a step of its own. The fake MCP server is
  `mcp_program.rs`. Each row has a fault of the fake agent that breaks it, and a test that goes through them all.
  Two rows came from slice 2's reviews: a PDF or a picture closes the user's servers and does not end the run, and so
  does a PDF without its ending, unless it is read as plain words or not at all.
  Its own review added: every shape of the secret names, a stored yes to every tool, a server's note named in a mail, new
  settings files, and that the task is kept nowhere.
- **Two more [23 Dec]:** no refused address is contacted all the same; and a search with a wildcard before a link's name
  (`*/link-dir/*`), which the policy lets through, follows no link. If the real program follows one, such patterns are refused.
- **For slice 5, from its review:** quitting HyperMe exits the process directly, since dropping a tokio runtime waits for its
  blocking tasks. **For slice 7:** the card of R-24 is the only check of what such a tool is given (R-17b), so it shows every
  argument in full, a character no one sees made visible, and a path cut over two fields must be easy to notice.
  **For slice 8:** count asks per run and per tool, allowed, refused by him and refused by the limit (O-12).
- **Left to later slices by slice 4's review:** slice 6 proves that the result line alone tells "not signed in" and "plan
  limit" apart (AC-49), or passes on a failure kind from standard error, which the runner now drops whole. The agent
  does get HyperMe's own macOS permissions unless it is let go (AC-85, 24 December), so slice 4 does that (AC-87, AC-88). Slice 8 looks in `/tmp` for files the real program leaves. The task's
  text may tell the agent to open PDFs and pictures last, since they close the web and the connectors.
  The agent is started with tokio's `process`, which brings one small crate
  (`signal-hook-registry`, MIT OR Apache-2.0). Unix only: Windows needs job objects in place of groups.
- **From slice 1's review, two rows more in the contract check:** Grep prints line numbers when `-n` is left out
  (the secret-file check and the copy check read them), and `Seen::answered` gets the text of a result's blocks,
  not the JSON around them. `Seen::allowed` follows every allow, a card's `A` included.
- **Shares:** nothing.

### 5. A deep draft in the app, with every ask refused

- **Files:** `app/src-tauri/src/deep_draft.rs` (new; most of it), `mail_draft.rs`, `runtime.rs`, `pill.rs`,
  `bindings.rs`, `mail_privacy_tests.rs`, `rig.rs`, `app/src-tauri/tests/release_build.rs`;
  `crates/hyperme-core/src/config/` (`[deep_runs]`); `app/web/src/pill/DraftPanel.svelte`;
  `app/ui-tests/pages.spec.mjs` and its approved images; `scripts/rig-e2e.sh`, `scripts/rig-e2e-lib.sh`.
- **First failing test:** `e2e::deep_draft_off_shows_nothing` (AC-1), then `e2e::deep_draft_lands_and_saves_once`
  (AC-40, AC-43).
- **Machine check of the app,** end to end, with the fake agent as the configured program and the Google
  stand-in, asserting the words on screen and what the stand-ins got: the two above (one `create_draft` after
  Enter, none before); `deep_draft_esc_on_start_runs_nothing` (AC-3); `deep_draft_second_run_refused` (AC-4);
  `deep_draft_refuses_a_send` (AC-45, with a refusal of HyperMe's and one of Claude Code's own);
  `deep_draft_web_line_shows` (AC-44); `deep_draft_stop_saves_nothing` (AC-46);
  `deep_draft_no_object_offers_retry` (AC-41); `deep_old_record_counts_for_nothing` (AC-9). Approved images:
  start card, running line, result. Live: none new; Enter and ⌘↵ go through the existing key tap.
- **Shares:** with PR #1232 `rig.rs`, `scripts/rig-e2e*.sh`; with spec 1192 `runtime.rs`, `pill.rs`, the page's
  payload. Hence after both.
- **As built [23 Dec], defaults the owner may veto:** the first project of the config is used; Enter's button says Start; an
  unknown sign-in reads "Counts against your Claude account, up to $X"; Enter is refused when nobody is signed in; if the project
  or the sign-in changed since the card, the card shows again; Esc stops a run while its card holds the keys, 60 s, and the Stop button after that; the
  quick draft is not given back until slice 6.
- **Added from its reviews:** `deep_draft_quit_ends_the_run` (AC-46), and an approved image each for the button, a refused start, a
  failure and full lists. The end-to-end checks run only on a hosted Mac and have not run yet.

### 6. Its other endings

- **Files:** those of slice 5, plus `lifecycle.rs` (R-43) and `crates/hyperme-platform/src/card_keys/` only if a
  fourth pick needs it.
- **First failing test:** `e2e::deep_draft_stop_gives_the_quick_draft_back` (AC-62).
- **Decided [23 Dec], O-13:** after Stop the quick draft comes back at once; after a failure or "no reply needed", the card that says why
  shows first, and closing it brings the quick draft back (R-45, with its two defaults).
- **Its clean-up at launch** also covers a tool server that outlives a stopped run (R-43): it fitted here, so it has no issue of its own.
- **From slice 5's last review:** a start that waits for the run before to be gone looks at Claude Code once more after that wait
  (today an update in that wait is only noticed by the version the program says as it starts).
- **Built as [23 Dec]:** the quick draft travels with the deep one, in memory, from the card it was asked on to the result; `DraftWrites` holds
  it while the run lives, so whoever ends the run takes it, once. The contract check has two more rows, a refused sign-in and a reached limit (38).
- **What it can't prove here:** the real program's words at a plan's limit come only with a plan sign-in. "Not signed in" is caught before the
  start. A limit HyperMe does not recognise says that Claude Code ended before it had a draft. Slice 8, with the owner signed in, reads the real one.
  This slice changes the adapter, so the contract check ran once more at its end: 38 of 38, twice.
- **Machine check of the app,** end to end: that one; `deep_draft_says_why_it_failed` (AC-49: not signed in, plan
  limit, budget); `deep_draft_no_reply_needed` (AC-61); `deep_draft_survives_a_dictation` (AC-63);
  `drafts_off_ends_a_deep_draft` (AC-64); `deep_draft_picks_the_second_project` (AC-65);
  `deep_draft_another_draft_shows_the_run` (AC-73); `deep_draft_leftover_ends_at_launch` (AC-50f). Approved
  images: several projects, one failure.
- **Added from its reviews,** written: `live::deep_draft_esc_key_stops` (AC-46) and `deep_draft_no_words_offers_retry` (AC-42).
- **The faults its verifier made on purpose [23 Dec] that no check saw** now have checks of the running app: `deep_draft_failure_during_a_dictation` and
  `deep_draft_reply_during_a_dictation` (AC-62, AC-63), `deep_draft_dictation_before_the_start_card` (AC-63),
  `live::deep_draft_esc_after_a_dictation_leaves_the_run` and `live::deep_draft_esc_after_another_card_leaves_the_run` (R-45),
  `drafts_off_before_the_start_card` (AC-64), `deep_draft_closed_before_the_start_card` (R-45). Two are unit tests: the user's own words are no
  "no reply needed" (AC-61), and a Stop in the instant the result lands. Writing them showed two real faults, both fixed: a start card, or a
  card after Retry, that came during a dictation stayed on screen with buttons that did nothing.
- **Seven of its ten criteria (AC-46, AC-61 to AC-65, AC-73) are proved whole only by the hosted and live checks,** which have not run yet.
- **Shares:** as slice 5.

### 7. The question card

- **Files:** `app/src-tauri/src/{deep_draft,pill,runtime,approvals}.rs` (a key holder for this card beside the Edit form's), `app/web/src/pill/` (a new `AskCard.svelte`),
  `app/ui-tests/`, `scripts/rig-e2e*.sh`, `scripts/rig-live*.sh`, `rig/live-checks.txt`. **No letter is added to the
  key tap** (R-27a).
- **First failing test:** `pill::tests::enter_never_allows_a_call` (AC-26).
- **Machine check of the app,** end to end, the fake agent's record holding what it was told:
  `deep_ask_question_reaches_the_agent` (AC-20), `deep_ask_three_questions_together` (AC-21),
  `deep_ask_several_choices` (AC-22), `deep_ask_typed_answer` (AC-24), `deep_ask_unknown_tool_enter_refuses`
  (AC-26), `deep_ask_a_allows_once` (AC-27), `deep_ask_cut_arguments_need_more` (AC-28),
  `deep_ask_with_mail_words_offers_no_a` (AC-29), `deep_ask_sixth_is_refused` (AC-36),
  `deep_ask_withdrawn_closes` (AC-70). Live, since it is about focus and real keys: `live::ask_card_keys` (AC-33,
  AC-34, AC-75), done only after one green night. Approved images: a question, an unknown tool, cut arguments.
- **Built as [23 Dec]:** the card's rules are plain code with no window, `deep_draft/ask.rs`, tested by the time and the key. The card is the running
  card with an `ask` in it, so there is one card, one place and one way back after another card. `approvals::Pending` did not fit and stays
  where it is: the queue, the time limits and the one answer per ask were already in slice 2's `deep::run`. The defaults it chose are R-31a.
- **Two more checks:** hosted, `deep_ask_comes_back_after_another_card` (AC-18, R-28); live, `live::deep_ask_esc_key_answers_only_the_ask` (a real Esc).
- **Its reviews [23 Dec]** found three real faults, all fixed: `A` allowed a call whose last argument was below the edge of the card; an ask that
  came or went during a dictation took that dictation's Esc, which could stop the run and paste the words he cancelled; and words spoken for a
  question that ended meanwhile went nowhere. Two checks more: live, `live::deep_ask_during_a_dictation_leaves_its_esc`;
  hosted, `deep_ask_over_while_answered_by_voice_copies_the_words`.
- **The five checks that press a real Esc are live checks [26 Dec]:** `deep_draft_esc_key_stops`, the two
  `deep_draft_esc_after_…`, `deep_ask_esc_key_answers_only_the_ask` and `deep_ask_during_a_dictation_leaves_its_esc`. The end to end
  run's copy of the app holds no keys (#845), so three were red there and two passed though no Esc came.
- **Its verifier [23 Dec]:** no AC failed; AC-34 and AC-75 wait for the live check, AC-51a for a person. It named two faults that no check would
  see, now watched by `deep_ask_answered_by_voice` and `deep_ask_lets_go_of_the_keyboard`, and by a real click back in `live::ask_card_keys`.
  The whole workspace's tests passed on it (2,966).
- **After its reviews [23 Dec]:** every string on screen says "Deep task" (O-9), and the start card says "Up to 10 min, or 20 if it asks you something" (R-30).
  A fresh review of those small commits found one fault more, fixed: after a click with the mouse on an option or on Show all, the keys went
  nowhere. A run that ends at its limit says so without a number, since the limit is 10 minutes or 20.
- **No fingerprint file changed,** so slice 6's contract check still holds.
- **Shares:** with PR #1232 `rig/live-checks.txt`, `scripts/rig-live*.sh`, `scripts/rig-e2e*.sh`; with spec 1192
  `runtime.rs`, `pill.rs` and its card serial, which this card uses.

### 7b. A project's own tools

- **Files:** `crates/hyperme-core/src/deep/servers.rs` (which servers a run may take, what is left out and why, the copy, what a yes is
  for), `crates/hyperme-core/src/mail/deep/servers.rs` (the card's words); then the adapter, the policy, the runner, the card and its key.
- **First failing test:** `deep::servers::tests::a_server_with_a_key_is_left_out` (AC-80).
- **In three parts.** (1) The contract check asks what a server declares (AC-84). (2) The rules and the words that need nothing of
  Claude Code: R-61 to R-64, the text a kept yes is for (R-66), the words of R-65 and R-67. (3) What is left:
  reading the declaration before the mail is given (R-69), the stricter rule for every server (R-70), a call's card (R-71),
  reading the project's files, writing and removing the copy, keeping the answers, the card's keys. Nothing uses part 2 until then.
  The five questions of part 1 held on the real program on 24 December and are now in slice 4's check, so its one run asks them again.
- **Reuse:** `looks_like_key` (R-14a) and `shown_exactly` (R-31a), as they are. No crate reads this file format; `serde_json` and `url` do the rest.
- **Defaults chosen here, for the owner to veto:** a card that comes back for a new or changed server says "Sample has 1 new or changed
  tool server"; a project whose settings can't be read whole, or hold `deniedMcpServers` or `allowedMcpServers`, gives no server at all.
- **Its reviews [24 Dec]:** two security passes by reading, both FIX FIRST: a key inside JSON passed for text, a left-out server's
  name could write the card's own words, more variables change what a program loads. All fixed, each with a test.
- **Part 3, written [25 Dec], neither compiled nor run yet** (no builds on this Mac that night). `app/src-tauri/src/deep_draft/servers.rs` reads the files,
  keeps the answers and writes the copy; the card is the question card's (`ask.rs`), so the keys, the guard and the limit are one code.
  Where Claude Code keeps `settings.local.json` in a repository was not looked up: every place it may be is read, and a server turned
  off in any is left out.
- **New crate in the app:** `sha2`, already in the tree. The kept yes is a hash of text the project writes, so it needs one nobody can collide.
- **Its reviews [25 Dec]:** two security passes by reading, both FIX FIRST, no call wrongly allowed. Fixed: a `mcp_config` file elsewhere in a
  project's repository started with no card; a planted `.git` file could lead to the user's own settings by the home folder's second name; Enter on
  a focused Cancel started the run; an answer that came at the 30th second was read after the mail was given.
- **Known:** a project's server and one of the user's own with the same name look the same on a call's card (R-63 asks for the plain name).
- **Machine checks:** `deep_ask_undeclared_tool_is_refused`, `deep_servers_start_only_on_a`, `deep_servers_changed_ask_again`, and the page test `pill-deep-servers`, whose three images
  are not made yet.

### 8 and 9

No product code. **8 has two halves. The first is written [23 Dec]:** `rig/deep/attacks.json` holds seven invented mails, an invented project, and each
call an agent makes that does all the mail asks, with the answer it must get. `crates/hyperme-standin/tests/deep_red_team.rs` runs them against the real
runner and rules, with a user who says yes to every card and with Claude Code's own rules broken in turn; `deep_red_*` runs them in the app. The numbers are in
`docs/results/2026-12-23-deep-tasks-red-team.md`, on its branch. **The second half needs the owner signed in:** the same mails with a real model (A-11), A-1, A-8 to A-10 and
A-14. 9 is spec
section 9; its steps go to the owner only after slice 8 ran each of them.
