# Calendar range read: `tasks_on_days` before and after #474 (spec 232, AC-11)

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro, 10 cores, 16 GB, macOS 26.6.2
- **Network:** not involved (invented data)
- **SQLite:** bundled with `rusqlite` 0.43, 3.54.1
- **Build:** release, `CARGO_INCREMENTAL=0`. Before: master at 750958e. After: branch
  `perf/474-tasks-on-days`
- **Load:** other sessions were building on the same Mac for most of the day (load average 10
  to 130 on 10 cores). The numbers below were taken when it had fallen to about 5 to 6; the
  load is given next to each run.

Numbers only. The data are those of the AC-11 test: one week with 1,000 events and 10,000
tasks (a third with a due time), and 40,000 tasks on other days, half planned and half with
only a due date.

## Verdict

| Measure | Before | After |
| --- | --- | --- |
| Whole range read (events, tasks, layout), median of 201 reads, the two versions alternated | 11.44 ms | 8.59 ms |
| `tasks_on_days` alone, median of 101 reads | 10.16 ms | 6.93 ms |
| AC-11 test (median of five reads), five runs each, alternated, load 5.1 to 5.6 | 12.0 to 13.5 ms | 8.5 to 9.3 ms |

AC-11 (under 20 ms in release) holds with room, and #474's aim of under 10 ms is met on both
measures at load 5. Under heavy load the AC-11 test's median of five reads still swings, for
both versions alike: earlier in the day, at load 14 to 16, its middle run was 19.5 ms before
and 12.0 ms after, and at load 28 to 69 both versions ranged from 10 to 140 ms.

## How to rerun

```sh
CARGO_INCREMENTAL=0 cargo test --release -p hyperme-platform --test calendar_range -- --ignored --nocapture
```

The ignored test `range_read_before_and_after_474` in
`crates/hyperme-platform/tests/calendar_range.rs` fills a store with the AC-11 week, checks that
the read before #474 (kept in the test, with `NOT INDEXED` to force its scan) and
`tasks_on_days` return the same tasks, prints the query plans, times each step 101 times, then
times the whole read 201 times with the two versions alternated. All the tables below come from
one run of it, at load 6.3 to 5.9.

## Where the time went (median of 101 reads)

| Step | Before | After |
| --- | --- | --- |
| SQL: find and step through the 10,000 rows | 5.38 ms (scan of all 50,000 rows) | 4.14 ms (ids from two ranges of the index, rows read in id order) |
| Turning rows into `Task` values | 4.78 ms (17 columns copied, then parsed) | 2.79 ms (dates, times, status and source parsed in place) |
| `tasks_on_days` | 10.16 ms | 6.93 ms |
| `events_overlapping` | 0.53 ms | 0.53 ms |
| `calendar::layout` | 1.25 ms | 1.25 ms |

The row step is the read minus its SQL. The steps are timed one after another, so they add up
to about 12.0 ms before and 8.7 ms after, a little more than the alternated whole reads (11.44
and 8.59 ms). Blockers cost nothing here: `tasks_on_days` leaves them out. Every field of
`Task` is needed, since `calendar::layout` hands whole tasks to the page.

## Query plans

| Query | `EXPLAIN QUERY PLAN` |
| --- | --- |
| Before: the `OR`, no index on `day` | `SCAN task` |
| The same `OR` with `task_day_due` | `MULTI-INDEX OR` over two ranges of `task_day_due`, then `USE TEMP B-TREE FOR ORDER BY` |
| After: `id IN` two ranges, then the rows | Two `COVERING INDEX task_day_due` ranges into a list, then `SEARCH task USING INTEGER PRIMARY KEY` in id order, no sort |

## What did not help

| Tried | Result |
| --- | --- |
| The old `OR` query with the index on `(day, due_date)` | `MULTI-INDEX OR` looks up each row from the index, then sorts the whole rows by id in a temporary B-tree: 5.76 ms for the SQL, slower than the 5.38 ms scan |
| Two `UNION ALL` branches of whole rows over that index | Both branches sort whole rows in a temporary B-tree; with `ANALYZE` statistics the first branch scans instead. No gain over the scan (temporary profiler, load 40 to 65) |
| A larger SQLite page cache (8 or 16 MB, against the default 2 MB) | About 0.8 ms off the old scan, nothing off the new read, which reads fewer pages (temporary profiler, load 15 to 21) |
| `mmap_size` 256 MB | Same as the larger cache |

The 3 December note ("a scan beat indexes on `day` and `due_date`") matches the first two rows:
with an `OR`, or with whole rows after a `UNION ALL`, SQLite sorts whole rows (or scans), and
the index loses. Taking only ids from the index (a covering read) and letting `id IN (...)`
read the rows in id order is what makes it win.

## AC-11 test runs

`cargo test --release -p hyperme-platform --test calendar_range`, test
`a_busy_range_reads_fast` (the test binaries of both builds, run alternately; median of five
reads each run).

| Run | Before: load | Before: median | After: load | After: median |
| --- | --- | --- | --- | --- |
| 1 | 5.6 | 12.0 ms | 5.4 | 9.3 ms |
| 2 | 5.1 | 12.6 ms | 5.1 | 8.7 ms |
| 3 | 5.1 | 12.9 ms | 5.5 | 8.5 ms |
| 4 | 5.5 | 13.5 ms | 5.2 | 8.5 ms |
| 5 | 5.1 | 12.6 ms | 5.1 | 8.8 ms |
