# The sittings ledger: bugs the owner found against bugs caught before him

A measure promised to the owner from 0.3.1 on, brought to him at the end of each version: how
many bugs he found in a sitting, against how many were caught before reaching him. A sitting
where he finds a bug is a failure of the process, not a normal step: each one is counted here,
with why no check caught it and the check that was added.

Numbers and issue links only, as everything in `docs/results/`.

## How it is counted

- **Found by the owner**: a fault he met in a sitting (a hands-on check he was asked to do) or
  in his daily use of a published version, that is a bug in what was built. One line each.
- **Caught before him**: a fault found after a thread called its change done and before it
  reached him: a FIX FIRST from the clean-context review or the design pass, a "failed" from the
  verifier on the built app, or a red run of the rig. Counted per pull request from its review
  and verifier records. A test that fails while a thread is still writing is not counted.
- The count starts with 0.3.1. The 0.3.0 line is the baseline, from the record of its sitting
  ([#716](https://github.com/AndresHG/hyperme/issues/716)); what was caught before him in 0.3.0
  was not counted.

## Totals

| Version | Found by the owner | Caught before him |
| --- | --- | --- |
| 0.3.0 (baseline) | 2 | not counted |
| 0.3.1 | 2 | 172 |

## Found by the owner

"The check added" holds one or more exact test names, each in a code span and nothing else, as the
ledger (`scripts/rig-ledger.sh`) names them: `<crate>::<test file or module>::<test>` for Rust, or
`scripts/<test script>.sh::<case>`. The version gate (`scripts/version-gate.sh ledger`, R-2)
refuses a row in prose, and for the version it is asked about, a name absent from the tree or
not passed on the candidate's commit (test-system plan, T-12 AC-2).

| Version | What | Issue | Why no check caught it | The check added |
| --- | --- | --- | --- | --- |
| 0.3.0 | Today hid open undated to-dos from earlier days | [#737](https://github.com/AndresHG/hyperme/issues/737) | no test held Today against to-dos made on earlier days | `hyperme_core::tasks_older_arrivals::an_undated_task_from_an_earlier_day_stays_in_today`, `hyperme_core::tasks_older_arrivals::a_finished_undated_task_leaves_today`, `hyperme_core::tasks_older_arrivals::older_undated_tasks_come_last_oldest_first`, `hyperme_core::tasks_older_arrivals::roll_over_does_not_count_undated_tasks`, `hyperme_platform::task_store::the_snapshot_holds_undated_tasks_from_earlier_days` |
| 0.3.0 | Archived mail never left: a saved sync job kept an old tool list | PR 739 | the test fake did not apply the job's tool list, so the tests passed while the live app failed; PR 739 made the fake apply the list and rebuilt saved jobs from code | `hyperme_core::mail::the_fake_applies_the_jobs_allowlist`, `hyperme_core::mail::an_archived_todo_closes_under_a_job_saved_before_the_recheck`, `hyperme_core::scheduler::seed_refreshes_built_in_tools_and_keeps_state` |
| 0.3.2 | Found in the 0.3.1 sitting: an open Draft stayed on screen after signing in again with Drafts unticked (step O-16); the fix ships in 0.3.2, whose gate holds its checks | [#968](https://github.com/AndresHG/hyperme/issues/968) | PR 822's tests held the decision (the Draft's step ends, `settle` names its serial) but not the runtime line that closed the card, which matched a command's serial against the panel's key serial, a different count; that line was "held by reading" | `hyperme_app::hyperme::mail_draft::issue639::issue968_ac1_the_ended_drafts_card_on_the_panel_closes`, `hyperme_app::hyperme::mail_draft::issue639::issue968_ac2_no_draft_ended_closes_nothing`, `e2e::signing_in_without_drafts_closes_the_draft` |
| 0.3.2 | Found in the 0.3.1 sitting: Save on a Draft showed no Gmail approval card (step O-18); the fix ships in 0.3.2, whose gate holds its checks | [#978](https://github.com/AndresHG/hyperme/issues/978) | the approval tests answered the card from the code that showed it; none had the page start listening after the card was sent, as the Settings sheet does while its code loads | `hyperme_app::hyperme::approvals::issue978_ac1_a_card_shown_before_the_page_listened_is_still_there`, `hyperme_app::hyperme::approvals::issue978_ac2_a_closed_card_is_not_shown_again`, `hyperme_app::hyperme::approvals::issue978_ac2_a_dropped_ask_leaves_no_card`, `hyperme_app::hyperme::approvals::issue978_ac3_save_asks_gmail_and_a_late_page_answers`, `e2e::save_asks_gmail_and_saves_once`, `e2e::drafts_off_before_approval_saves_nothing` |
| 0.3.3 | Found in the 0.3.3 candidate's sitting: Save on a new provider's key in Settings → Language model blinked to the provider in use and back, and lost the green "Works · answered in … ms" line | [#1146](https://github.com/AndresHG/hyperme/issues/1146) | no check drove Save on a provider picked without a key; the page dropped the waiting provider before the view named it in use, a moment no unit test sees and no E2E reached | `e2e::a_saved_key_keeps_its_works_line` |
| 0.3.4 | Found in his daily use: a long dictation stopped by itself at 2 minutes, four times, with nothing on screen to say why | [#1233](https://github.com/AndresHG/hyperme/issues/1233) | the limit worked as spec 25 asked (R-7) and its test passed; the spec asked for no warning, and no check watched a dictation reach its limit in the running app | `hyperme_core::dictation::the_last_ten_seconds_are_counted_with_one_sound`, `hyperme_core::dictation::the_warning_tone_is_taken_out_of_the_audio`, `e2e::a_dictation_at_its_limit_counts_down`, `e2e::a_hands_free_dictation_counts_down`, `e2e::an_old_length_limit_is_raised` |
| 0.3.5 | Found in daily use of 0.3.4: a dictation said "pasted" and did not appear in the app; one of the two seen that day is explained (the old clipboard came back before a busy app read it), the other is not | [#1390](https://github.com/AndresHG/hyperme/issues/1390) | every test and rig check pasted into an app that reads the clipboard at once, and the trace says "pasted" as soon as ⌘V is sent | `hyperme_platform::paste::a_busy_app_still_reads_the_dictation`, `hyperme_platform::paste::pastes_of_two_inserters_restore_the_users_clipboard`, `hyperme_platform::selection::a_restore_due_during_the_copy_is_no_selection` |
| 0.4.0 | Found with the 0.4.0 candidate: in a real Google Meet call in Brave, the "Transcribe?" card did not come by itself; **Start meeting** recorded the call. In a second real call, with the same candidate, it came | [#1293](https://github.com/AndresHG/HyperMe/issues/1293) | the cause is not known. Every check of that card plays its call from a small program that stands in for Brave, or from an invented call; none has a real browser in a real call. The check named here holds a fault found while looking for the cause, a card that rises by itself taking the place of the call's card; it is not shown to be what happened. It is not in 0.4.0: it comes with its fix in 0.5 | `pill::draft_card_tests::ac28_1293_nothing_that_rises_takes_the_place_of_a_calls_card` |

Also from that sitting, not bugs in the build but faults of the process: a step that named the
wrong screen, and a tool that stopped in its first second on its first real run (PR 710). Both
are rules now ([platform theme](../themes/platform-build-tests.md), [mail theme](../themes/mail-calendar-connectors.md)).

## Caught before him, 0.3.1

| Pull request | Gate | What |
| --- | --- | --- |
| 757 (the 0.3.1 plan, documentation) | review | The plan's criteria for issue 745 left out the case of the check tool alone set to Off, against the decision on the issue; a thread working from the plan would have built it wrong |
| 761 (rig slice 3, the ledger tool) | review, nine rounds (22), and the ledger's own first real run (1) | 23: ways a check that did not run could read "passed" (skipped, quarantined or repeated cases, reports from another commit, a reused server) |
| 762 (issue 692, the missing permission) | two reviews and the design pass | 7 |
| 765 (issue 749, the mail recheck), before its merge | verifier | 1: a to-do closed because the user replied came back when he started a draft in that thread; the tests and the review had passed it |
| 763 (issue 748, a ticket for a tracker that is not connected) | review, six rounds, and the design pass | 9: eight from the reviews, mostly phrasings that were refused or accepted wrongly, and one wording from the design pass |
| 765 (issue 749), the same verifier pass | verifier | 1 more: an answer of an unknown shape was read as an empty inbox, which would have closed every mail to-do |
| 767 (rig slice 5, the probe on a hosted Mac) | review | 4 |
| 770 (issue 731, quarantined tests with their features) | review | 2 |
| 775 (issue 374, History details under another sheet) | review | 1 |
| 771, 776, 779, 783 (issues 400, 587, 732, 704) | review and verifier | 0: no FIX FIRST and no failed criterion |
| 773 (issue 702, the replay microphone and the key-down script) | reviews, ten rounds (11), and the verifier (1) | 12: the verifier's was the costly one, the key-down script took the installed app for a test copy through a symlink or a `..` path, after two reviews had passed it |
| 777 (issue 634, Quit asks for an unsaved correction) | verifier | 1: the only test of the Quit decision had been removed, so a Quit that never asks passed every test |
| 780 (issue 703, a mail moved back to the inbox) | review | 1 |
| 782 (issue 733, the release runs CI's test command) | review | 4 |
| 781, 785, 792 (the Chat row, issue 734, a refusal message) | review and verifier | 0 |
| 801 (issue 753, the replay device in the quality harness) | reviews (3) and the verifier, two passes (2) | 5: the verifier's were a report that could say "late" for a run that was not, and a late run's cut transcripts that could be kept for reuse, each with every test passing |
| 802 (issue 711, the documentation-only guard) | reviews, six rounds and one more after the fix (21, counting each finding named, not each round), and the verifier (1) | 22: the verifier's was a link at a documentation path that the new check followed and passed |
| 805 (issue 745, a tool set to Off stops its sync) | review | 7: the first was a check that said "works, 0 threads" when it had run nothing |
| 807 (issue 707, answer cards) | reviews (2) and the verifier (3) | 5: the reviews found, twice, that with Keep chats off a card closing deleted a thread the Chat page was using; the verifier found protections held only by tests that matched source text, and two more ways the same thread was lost |
| 795, 806, 811 (issues 708, 721 and a quarantine entry) | review and verifier | 0 |
| 798 (issue 722, the ask box and the full name) | review after card 809 | 1: the body's section "Card 809": "A fresh review answered FIX FIRST on 08fc818. R-2 promised the card for typed text too." (Its first two reviews, under "Review", had no FIX FIRST) |
| 821 (issue 788, the test-copy verdict on the resolved path) | review | 1: "Round 1: FIX FIRST, one finding. F-1", Linux dead code. The verifier passed AC-1 to AC-7 with one gap, closed in the thread; a note on a change the verifier passed is not counted (below) |
| 822 (issue 639, drafts off for one account) | review (3) and the verifier (6) | 9: "Round 1 … FIX FIRST, three findings" (items 1 to 3), and "Verifier round (NOT VERIFIED at e8828f1)" items 1 to 6 (a draft created after drafts were off, AC-4 held by a source read, the discard on arrival held by no test, the write in flight not stopped, a failed Disconnect left the Draft open, the person steps missing the read and the approval case). Item 7, a test gap of issue 740 filed as #830, is another change's and not counted |
| 823, 825 (issues 636, 740) | review | 0: "Both answered MERGE. No FIX FIRST findings"; "MERGE, no FIX FIRST" |
| 824 (issue 723, microphones with Bluetooth headsets) | reviews (2), the design pass (3) and the verifier, two NOT VERIFIED passes (7) | 12: "Round 1 … both FIX FIRST", one must-fix each; "Verifier … NOT VERIFIED", items (1) to (6); the design pass "FIX FIRST, then PASS", findings (1) to (3); "the coordinator's verification (NOT VERIFIED on one hole)", T7. Not counted: round 2's "FIX FIRST on CI alone" (no fault named), round 5's should-fix (both reviews said MERGE), and the verifier's third pass, whose two surviving mutations (T10, T11) the body does not report as NOT VERIFIED |
| 826 (issue 750, a test copy never updates or relaunches) | verifier | 7: "Verifier, at 8e5a5ed: NOT VERIFIED. Seven edits at the call sites passed every test", each named there. The review had no FIX FIRST |
| 829 (issue 641, cleanup on every early stop) | verifier | 4: under "The verifier's NOT VERIFIED at 4890692": the gap (a chat stream that closed with no end pasted half a sentence as whole) and the three "Mutations that used to survive" (`stop_sequence`, `pause_turn`, a whole `incomplete`). All four reviews said MERGE |
| 837 (issue 754, the budget report) | review (2) and the verifier (4) | 6: "Round 1: FIX FIRST", findings 1 and 2, the two marked FIX FIRST (the other ten were nits, kept items or follow-ups); "Verifier: NOT VERIFIED on 7edef05", the survivors M2, B1, B2 and S5. M1 is not counted: the body shows it is an equivalent mutant, not a fault |
| 840 (issue 754, the `-shm` read-only) | review | 2: "Round 1: FIX FIRST", findings 1 and 2, the two marked FIX FIRST (a test flaky in a new way, wording that said the reader never takes the write lock) |
| 844 (issue 841, HyperMe Dev.app) | reviews, two rounds | 7: the review table's FIX FIRST findings, counted per reviewer as the 807 row counts "twice": three in round 1 (the first reviewer's Applications spellings; the second reviewer's Linux clippy and the same spellings) and four in round 2 (the first reviewer's `--binary` with `..`; a link to an existing Applications folder, raised by both reviewers; the first reviewer's `missing/../..`). Not counted: round 2's row "FIX FIRST: CI green on every check" (no fault named), and the four call sites the coordinator's verifier listed as unheld, sent to #847: the body reports no NOT VERIFIED |
| Issues 868, 869, 902 (fixed by PRs 872 and 913) | the coordinator's machine pass on the test copy "HyperMe Dev" (a red run of the rig), 10 and 11 December 2026 | 3: a typed command whose Commands model had no key went to Chat, which said it was done ([#868](https://github.com/AndresHG/hyperme/issues/868), step M-10); a ticket for a tracker not connected saved a to-do ([#869](https://github.com/AndresHG/hyperme/issues/869), steps M-7 and M-8); a typed "what's on today?" got Chat's answer with no to-dos ([#902](https://github.com/AndresHG/hyperme/issues/902), seen on the copy, then step M-3). The reviews and verifiers of PRs 872 and 913 are not counted in this row |
| Issue 870 | the coordinator's first machine pass on the test copy "HyperMe Dev" (built at 2d58c35), 10 December 2026 | 4: items 1, 2, 5 and 6 of [#870](https://github.com/AndresHG/hyperme/issues/870) (the web view's own menu on a to-do row, a synced account listed as not synced, Escape not closing the quick sheet, an unrelated question added to the open Chat thread). Not counted: item 3 (asks which is intended), item 4 (a product question) and item 7 (a limit of the desktop tools) |
| 909 (T-5, the look on the runner) | the look check's first day on `macos-26` | 2: two wrong test fixtures that had made wrong approved images: the settings mock's empty reasoning-effort list and the connector fixture without `read_allowed` ([#946](https://github.com/AndresHG/hyperme/issues/946)) |
| 918 (T-12 follow-up of PR 910, the version gate) | the coordinator's verifier of PR 910, mutations | 3: "Three lines of `scripts/version-gate.sh` whose mutation survived", each given a case |
| 931 (T-8, the update test) | the coordinator's verification, mutations | 4: "The four surviving mutants" (commit c8b2c39), each killed by a case |
| 932 (T-6 slice 6, the rig build) | verifier, mutations | 1: "The surviving mutant (the fallback conditions in `ports_in`)", killed by `a_restart_finds_the_stand_ins_ports` |

Not counted, the gate doing its job: a hands-on pass by the coordinator recorded four steps
without their state or screenshot; the runner refused them; repeated on 11 December 2026 (M-1,
M-7, M-8 and M-14 of 0.3.1 on 491bc41).

What a verifier noted on a change it passed is not counted here; each such note went back to
its thread or into an issue ([#764](https://github.com/AndresHG/hyperme/issues/764),
[#766](https://github.com/AndresHG/hyperme/issues/766), [#784](https://github.com/AndresHG/hyperme/issues/784),
[#786](https://github.com/AndresHG/hyperme/issues/786), [#847](https://github.com/AndresHG/hyperme/issues/847)).
