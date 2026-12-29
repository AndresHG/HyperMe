# What emptying History's log costs a dictation, 28 December 2026

What is deleted from History is taken out of its write-ahead log about a second later. Does a dictation that is being saved wait
for that? The rule, set before the runs: every write of every save under 50 ms, and each cut of the log under 33 ms.

**Result, on one Mac: within the rule.** The slowest write of any save took 39.9 ms while the log was emptied, and 35.4 ms
without it. The cut, the only part that holds up a write, took 4.4 ms at most.

The slowest write of a save in each of 20 rounds:

| | Median | 90th percentile | Longest |
| --- | --- | --- | --- |
| Without emptying the log | 33.9 ms | 35.1 ms | 35.4 ms |
| While it is emptied | 33.4 ms | 35.9 ms | 39.9 ms |

| Item | Value |
| --- | --- |
| Machine | The owner's Mac (Apple M1 Pro, 16 GB, macOS 26.6.2), shared with his other work; load 4.0 before and 3.0 after |
| Build | Debug build, at `nice` 15 |
| Network | Not used |
| File | Invented: 10,000 dictations and 50,000 trace spans; 400 dictations replaced before each round |
| Saves | One every 100 ms, far denser than a person dictates |

- 20 cuts emptied the log, from 0.44 to 4.4 ms. Two more found a save writing, gave up at once and were tried again later.
- Two earlier runs the same day are not comparable, since their saves were 20 ms apart and less was deleted. The first timed only
  the end of a save: 43.0 ms at most with it, 30.0 without. The second: 45.9 and 39.3.
- One Mac at one load. A slower disk was not measured.

To run it again: `cargo test -p hyperme-platform --test history_deleted_words -- --ignored --exact a_save_meanwhile --nocapture`
