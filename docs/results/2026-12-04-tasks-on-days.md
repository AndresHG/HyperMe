# Calendar range read: `tasks_on_days` before and after #474 (spec 232, AC-11)

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro, 10 cores, 16 GB, macOS 26.6.2
- **Network:** not involved (invented data)
- **Build:** release, `CARGO_INCREMENTAL=0`. Before: master at 750958e. After: branch
  `perf/474-tasks-on-days`
- **Load:** other sessions were building on the same Mac all along. The 1-minute load average
  was 10 to 130 on 10 cores; it is given next to each run.

Numbers only. The data are those of the AC-11 test: one week with 1,000 events and 10,000
tasks (a third with a due time), and 40,000 tasks on other days, half planned and half with
only a due date.

## Verdict

| Measure | Before | After |
| --- | --- | --- |
| Whole range read (events, tasks, layout), median of 201 reads, A/B in one process | 11.85 ms | 8.62 ms |
| Whole range read, thread CPU time, median | 11.83 ms | 8.62 ms |
| `tasks_on_days` alone, median of 101 reads | 10.46 ms | 6.93 ms |
| AC-11 test, median of five reads, five runs each, alternated | 13.2 to 24.3 ms (middle run 19.5 ms) | 9.1 to 19.4 ms (middle run 12.0 ms) |

AC-11 (under 20 ms in release) holds with room: the whole read takes 8.6 ms when the machine
gives it a core. The AC-11 test's own median of five reads still swings with the load, for
both versions alike; the A/B rows above are the ones to compare.

## How it was measured

A temporary profiling test (not committed) filled a store with the AC-11 data, checked that the
old and new reads return the same tasks, then timed each step 101 times and the whole read 201
times with old and new alternated, so both saw the same load. It took the wall time and the
thread's CPU time (`CLOCK_THREAD_CPUTIME_ID`); with the load at 15 to 21 the two agreed within
0.1 ms. Earlier runs at load 40 to 130 gave medians two to five times higher and were dropped.

## Where the time went (load 15 to 21)

| Step | Before | After |
| --- | --- | --- |
| SQL: find and step through the 10,000 rows | 5.79 ms (scan of all 50,000 rows) | 4.16 ms (ids from two ranges of an index, rows read in id order) |
| Turning rows into `Task` values | 4.67 ms (17 columns copied, then parsed) | 2.77 ms (dates, times, status and source parsed in place) |
| `tasks_on_days` | 10.46 ms | 6.93 ms |
| `events_overlapping` | 0.52 ms | 0.52 ms |
| `calendar::layout` | 1.24 ms | 1.24 ms |

Blockers cost nothing here: `tasks_on_days` leaves them out. Every field of `Task` is needed,
since `calendar::layout` hands whole tasks to the page.

## What did not help

| Tried | Result |
| --- | --- |
| An index on `(day, due_date)` with the old `OR` query | The planner keeps the scan (`EXPLAIN QUERY PLAN`: `SCAN task`): no gain |
| Two `UNION ALL` branches of whole rows over that index | The first branch still scans, and both sort whole rows in a temporary B-tree: no gain (6.2 ms for the SQL against 6.2 ms for the scan, both at load 40 to 65) |
| A larger SQLite page cache (8 or 16 MB, against the default 2 MB) | Saves about 0.8 ms on the old scan, nothing on the new read, which reads fewer pages |
| `mmap_size` 256 MB | Same as the larger cache |

The 3 December note ("a scan beat indexes on `day` and `due_date`") matches the first two rows:
with an `OR`, or with whole rows sorted after a `UNION ALL`, the index loses. Taking only ids
from the index (a covering read) and letting `id IN (...)` read the rows in id order is what
makes it win.

## AC-11 test runs

`cargo test --release -p hyperme-platform --test calendar_range` (test binaries of both builds,
run alternately; median of five reads each run).

| Run | Before: load | Before: median | After: load | After: median |
| --- | --- | --- | --- | --- |
| 1 | 14.2 | 19.5 ms | 14.4 | 14.1 ms |
| 2 | 14.6 | 19.5 ms | 15.1 | 12.0 ms |
| 3 | 15.4 | 24.3 ms | 15.1 | 9.8 ms |
| 4 | 14.8 | 17.2 ms | 14.8 | 19.4 ms |
| 5 | 14.5 | 13.2 ms | 15.9 | 9.1 ms |

An earlier set of ten alternated runs at load 28 to 69 gave 13 to 124 ms before and 10 to
138 ms after: at that load the test says nothing about either version.
