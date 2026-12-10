# The owner's last 30 days of traces, read once, 10 December 2026

Spec 671 slice 2, step 3 (AC-11, for #754). The budget report's table of the owner's last 30
whole days, numbers only: per day, whether the day had enough dictations to count, the median and
90th percentile of each measure, and key-down's share over 150 ms. Never how many dictations
(`--no-counts`, as the owner allowed in spec Q-2).

- Date of the run: 10 December 2026, in the coordinator's slot, on the owner's yes given that
  day ("Sí, léelas": numbers only, the table may go to `docs/results/`).
- Machine: MacBookPro18,3.
- Tool: `hyperme-quality`, release build at commit `46a5388` (master).
- Command, as in [`docs/BUDGETS.md`](../BUDGETS.md):

  ```sh
  "$HOME/Library/Application Support/HyperMe Dev/tools/hyperme-quality" budgets \
    --db "$HOME/Library/Application Support/HyperMe/history/history.sqlite3" \
    --days 30 --utc-offset "$(date +%z)" --no-counts \
    --out docs/results/2026-12-10-budgets-30-days.md
  ```

- One read, read-only: the store's size and change time were the same before and after.
- The output below is the tool's, unchanged. Its last lines say the thresholds were not agreed:
  that was true at the time of the run. The pull request that added this file agreed them; the
  rules, their reasons and the days red under them are in `crates/hyperme-quality/src/budgets.rs`
  (`RULES`) and [`docs/BUDGETS.md`](../BUDGETS.md), "The thresholds, agreed from this table".

---

# Budget report

Window: 30 whole days, 2026-11-10 to 2026-12-09 (UTC+01:00).
Verdict: red

- Key-down to recording: red, 24.7% over 150 ms (threshold 5.0%), since 2026-12-03
- Release to command card: red, median 1585 ms (threshold 1000 ms), 90th percentile 2532 ms (threshold 1500 ms), since 2026-12-07

## The window

| Measure | Status | Median ms | 90th ms | Over 150 ms |
| --- | --- | --- | --- | --- |
| Key-down to recording | red | 83 | 267 | 24.7% |
| Key release to cleaned text | ok | 563 | 867 | - |
| Release to command card | red | 1585 | 2532 | - |
| Release to an answer's first word | too few | 1261 | 2681 | - |
| Release to replaced, voice edits | too few | 560 | 629 | - |

## Per day

| Day | Enough to count | Key-down median / 90th ms | Over 150 ms | Release to text median / 90th ms | Card median ms | First word median ms | Replaced median ms | Colour |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-10 | no | - | - | - | - | - | - | no data |
| 2026-11-11 | no | - | - | - | - | - | - | no data |
| 2026-11-12 | no | - | - | - | - | - | - | no data |
| 2026-11-13 | no | - | - | - | - | - | - | no data |
| 2026-11-14 | no | - | - | - | - | - | - | no data |
| 2026-11-15 | no | - | - | - | - | - | - | no data |
| 2026-11-16 | no | - | - | - | - | - | - | no data |
| 2026-11-17 | no | - | - | - | - | - | - | no data |
| 2026-11-18 | no | - | - | - | - | - | - | no data |
| 2026-11-19 | no | - | - | - | - | - | - | no data |
| 2026-11-20 | no | - | - | - | - | - | - | no data |
| 2026-11-21 | no | - | - | - | - | - | - | no data |
| 2026-11-22 | no | - | - | - | - | - | - | no data |
| 2026-11-23 | no | - | - | - | - | - | - | no data |
| 2026-11-24 | no | - | - | - | - | - | - | no data |
| 2026-11-25 | no | - | - | - | - | - | - | no data |
| 2026-11-26 | no | - | - | - | - | - | - | no data |
| 2026-11-27 | no | 190 / 308 | 61.5% | 595 / 1323 | - | - | - | no data |
| 2026-11-28 | yes | 71 / 120 | 9.0% | 580 / 1127 | - | - | - | red |
| 2026-11-29 | yes | 68 / 117 | 3.7% | 458 / 605 | - | - | - | green |
| 2026-11-30 | yes | 264 / 481 | 72.4% | 740 / 926 | - | - | - | red |
| 2026-12-01 | no | - | - | - | - | - | - | no data |
| 2026-12-02 | no | 226 / 496 | 53.8% | 667 / 905 | - | - | - | no data |
| 2026-12-03 | yes | 137 / 276 | 40.0% | 620 / 1126 | - | - | - | red |
| 2026-12-04 | yes | 161 / 421 | 57.1% | 588 / 1011 | - | - | - | red |
| 2026-12-05 | yes | 71 / 138 | 6.7% | 534 / 774 | 1528 | - | - | red |
| 2026-12-06 | yes | 90 / 288 | 30.2% | 567 / 827 | 1487 | - | - | red |
| 2026-12-07 | yes | 194 / 284 | 57.4% | 520 / 931 | 1553 | 1261 | 560 | red |
| 2026-12-08 | yes | 76 / 238 | 21.5% | 519 / 794 | 1799 | - | - | red |
| 2026-12-09 | yes | 70 / 94 | 0.0% | 517 / 812 | 2373 | 2681 | - | green |

Idle: not sampled (the app was not running, or no sample was given).

Thresholds: the starting values of spec 671 section 7.4, not agreed until the owner's last 30 days are read (slice 2, step 3).
Filters: dictation traces only; key-down is the microphone span, counting a dictation released before any audio with its full length; release to text is the end of capture to the start of insert, for pasted and copied dictations that are not voice edits; voice edits are measured as release to replaced; questions typed in Chat are left out. A measure needs 20 rows (10 for cards, first words and edits) or it is too few, not red; none at all while there were enough dictations is not measured, and red.
