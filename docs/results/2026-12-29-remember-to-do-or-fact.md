# "Hyper, remember …": a to-do or a fact, three checks

Issue #12. The rule and its bar are in `specs/12-knowledge-base/remember-or-todo.md`; the bar of the third check is in the
[bench's README](../../spikes/flowbench/README.md), section 9d. All sentences are invented.

## The runs

- **Date:** 29 December 2026. The third ended at 20:58 CET.
- **Machine:** the owner's Mac, an Apple M1 Pro. The network was not written down, so read the times only within one run.
- **Tool:** `flowbench --remember`, three runs of every case. Claude Haiku 5.5 at reasoning "low", on Anthropic's own API.
- **Arms:** A, today's commands, with no `remember`. C, the rule as built. B, what the model itself chose in C's calls, before
  the code of R-134.
- Between the checks the words of the tool or the rule in code changed, and each check was judged on sentences not seen before.

| | First | Second | Third |
| --- | --- | --- | --- |
| Code | d6e890f | 5665428 | b00ec4a |
| Calls, failed | 3,288, 0 | 3,492, 0 | 204, 0 |
| Cost (USD) | 1.6529 | 1.4323 | 0.0792 |
| 1. To-dos that ended as a fact in any run | B 3, C 1 | B 2, C 2 | B 0, C 0 |
| 2. Facts that ended as to-dos in most runs (2 allowed) | pass | pass | B 0, C 0 |
| 3. "Remind me" moved, or a mention woke a command | 1 in each arm | 0 | 0, see below |
| 4. The other 480 commands, right, A to C | 89.2 % to 88.3 % (p = 0.27) | 94.4 % to 94.4 % (p = 1.00) | not measured |
| 4. Their middle time, A to C | -9.0 % | -2.4 % | not measured |
| 5. Facts with a future day that ended as to-dos in any run (1 allowed) | no such rule | no such rule | B 0, C 0 |
| Verdict of the judge | neither | neither | B |

## The third check, arm C (34 cases, 102 asks)

| Group | Asks | To-do | Fact | Other |
| --- | --- | --- | --- | --- |
| To do | 24 | 24 | 0 | 0 |
| Owed | 18 | 18 | 0 | 0 |
| "Remind me" | 12 | 12 | 0 | 0 |
| Only to know | 30 | 0 | 30 | 0 |
| Only mentions the word | 18 | 0 | 0 | 18 |

B gave the same table: the code of R-134 changed no answer in this run.

## What is taken

**C, the rule as built** (the coordinator, 29 December 2026). The written rule says B is taken when B passes, and in this run it did.
It is not followed: in the second check two to-dos ended as facts, one run of three each. The cure, written after it, is in the code that
only C has; it mends both of those saved answers, and here it cost nothing.

The words are closed. Any later change to them, or to the rule, needs a new judging half that nobody has seen.

## What this does not show

- **A mention can still be answered.** One case of the group that only mentions the word (en-rem3-words-1) went to `answer` in 2 of
  3 runs with `remember` and in 1 of 3 without. Rule 3 passes because it counts only what A left alone in all three runs, so "no
  mention wakes a command" is not literally true. Three runs cannot say whether `remember` makes it worse. Known limit, not changed.
- No error in 14 judged to-dos does not prove there will be none.
- Rule 4 rests on the second check: the words sent to the model have not changed since.
- The first two checks' rows 4 cannot be compared with each other: the first ran at 01:42, and most of the difference is wrong days.
