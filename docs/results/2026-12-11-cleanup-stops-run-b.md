# Cleanup stops, Run B: OpenAI Responses, before and after (issue 641, AC-33), 2026-12-11

Issue 641, AC-33, Run B (PR 829, steps 1 to 6 and 9; hands-on step P-1): cleanup and voice edits on OpenAI Responses, before and after PR 829. PR 829 makes every stop before the end fail cleanup and edits, and drops `include: ["reasoning.encrypted_content"]` from cleanup and edit requests. The owner ran it in his own terminal with his key; sessions read only the numbers.

**Result.** Fails. Key release to cleaned text has a median of 913 ms before and 934 ms after (+2.8%). The limits are 5% over before and 800 ms.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-11, 22:22 CET to 22:31 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wi-Fi (en0) |
| Commits | before fdadee2 (PR 829's base), after 1812482 (PR 829 merged) |
| Cleanup | OpenAI `gpt-6-luna` (Responses), reasoning low, deadline 1500 ms, no fallback provider; the default config otherwise, with no keys in it |
| Texts | `crates/hyperme-quality/sets/formatting`: 12 invented texts; `crates/hyperme-quality/sets/edits`: 32 invented edits; no one's audio or dictations |
| Tool | `hyperme-quality run --reuse-raw … --pace-ms 2500`, built at each commit; 5 rounds per build, order alternating each round; then `hyperme-quality edit` once per build |
| Spend | 120 cleanup calls and 64 edit calls on OpenAI, about 2 US cents by the catalogue's prices |

For key release to cleaned text, the speech median of the owner's daily use, 153 ms ([#631](https://github.com/AndresHG/hyperme/issues/631)), is added to the cleanup median. Times are the harness's total per text (cleanup alone; speech reused).

## Cleanup time

| Build | Calls | Median ms | p90 ms | p95 ms | Slowest ms | First token median ms | Fallbacks to raw text | Failed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| before | 60 | 760 | 1220 | 1501 | 1503 | 614 | 4 | 0 |
| after | 60 | 781 | 1234 | 1438 | 1502 | 628 | 1 | 0 |

Each round:

| Round | Order | before median / p95 ms | after median / p95 ms | Fallbacks before / after |
| --- | --- | --- | --- | --- |
| 1 | before first | 1024 / 1501 | 737 / 1073 | 2 / 0 |
| 2 | after first | 820 / 1503 | 850 / 1502 | 1 / 1 |
| 3 | before first | 863 / 1227 | 853 / 1277 | 0 / 0 |
| 4 | after first | 750 / 1502 | 742 / 1438 | 1 / 0 |
| 5 | before first | 647 / 974 | 743 / 1492 | 0 / 0 |

## Pass rule

- After no more than 5% over before: 781 ms against a limit of 760 × 1.05 = 798 ms (+2.8%). **Yes.**
- Under 800 ms with speech: before 760 + 153 = 913 ms, after 781 + 153 = 934 ms. **No.**

## Voice edits

| Build | Edits | Text | Not an edit | Errors | Language kept or asked | Shape kept | First token p50 / p90 ms | Total p50 / p90 ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| before | 32 | 30 | 2 | 0 | 28 of 28 | 25 of 27 | 326 / 453 | 436 / 757 |
| after | 32 | 30 | 2 | 0 | 28 of 28 | 25 of 27 | 316 / 553 | 474 / 736 |

The edits show whether edits behave the same without `include`.
