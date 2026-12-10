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
| 0.3.1 | 0 | 106 |

## Found by the owner

| Version | What | Issue | Why no check caught it | The check added |
| --- | --- | --- | --- | --- |
| 0.3.0 | Today hid open undated to-dos from earlier days | [#737](https://github.com/AndresHG/hyperme/issues/737) | no test held Today against to-dos made on earlier days | the tests of PR 738 |
| 0.3.0 | Archived mail never left: a saved sync job kept an old tool list | PR 739 | the test fake did not apply the job's tool list, so the tests passed while the live app failed | the fake applies the list; saved jobs are rebuilt from code (PR 739) |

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
| 795, 798, 806, 811 (issues 708, 722, 721 and a quarantine entry) | review and verifier | 0 |

What a verifier noted on a change it passed is not counted here; each such note went back to
its thread or into an issue ([#764](https://github.com/AndresHG/hyperme/issues/764),
[#766](https://github.com/AndresHG/hyperme/issues/766), [#784](https://github.com/AndresHG/hyperme/issues/784),
[#786](https://github.com/AndresHG/hyperme/issues/786)).
