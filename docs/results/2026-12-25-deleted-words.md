# What overwriting deleted words costs, 25 December 2026

For [#1429](https://github.com/AndresHG/HyperMe/issues/1429): what a delete, a calendar sync and the one rebuild cost now that
HyperMe overwrites what it deletes in the to-dos' and the dictionary's files.

**Result, on Linux.** A delete takes about 1.5 ms more, a sync of a week of events 6 ms in all, and the one rebuild of an 11 MB
file 0.17 s, a minute after the start. **Not measured on a Mac**, where each delete and the rebuild also wait for the disk itself.

| What | Middle | Worst | Times run |
| --- | --- | --- | --- |
| Delete one to-do, as it was | 0.20 ms | 9.78 ms | 100 |
| Delete one to-do, now | 1.66 ms | 89.39 ms | 100 |
| A sync replacing 50 events of 8 guests, now | 6.04 ms | 65.10 ms | 50 |
| The one rebuild of the to-dos, 11.2 MB | 170.57 ms | | 1 |
| The one rebuild of a dictionary of 1,000 words | 3.81 ms | | 1 |

| Item | Value |
| --- | --- |
| Machine | GitHub's hosted Linux runner, image ubuntu-26.04 (20261214.36.1), shared with other tests of the same run |
| Build | Test build, SQLite itself with full optimisation |
| Network | Not used |
| File | Invented: 20,000 to-dos with 300 letters of notes each, and 10,000 mail summaries |
| Run | [Job 159810698022](https://github.com/AndresHG/HyperMe/actions/runs/51697487521/job/159810698022). It fails on purpose, to print the numbers |

- One run, so the worst values say little. The first delete also moves the log left by the filling of the file; that may be the 89 ms.
- How long the sync took before the change was not measured.
- The rest of the app waits for the to-dos while they are rebuilt, once in the life of the file.

To run it again: `cargo test --release -p hyperme-platform --test deleted_words -- --ignored --nocapture costs`
