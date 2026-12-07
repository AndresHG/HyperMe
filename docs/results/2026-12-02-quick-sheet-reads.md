# Quick sheet: what reading its data costs

**Date:** 2 December 2026. **Spec:** [391](../../specs/391-dot-quick-sheet/spec.md), slice 2 (AC-7).
**Machine:** Apple M1 Pro, 16 GB, macOS 26. **Network:** none: the sheet reads only local stores,
and a test server fails the test if anything connects (`the_sheet_reads_make_no_network_request`).
**Load:** busy. Other sessions were building on the same Mac, so compare the medians.

## How

`cargo test --release -p hyperme-app opening_the_sheet -- --nocapture` (debug builds, as CI runs
it, check ten times the bound).

The stores are real SQLite files in a temporary folder: 10 000 tasks, 200 of them in today and the
rest planned for the next four weeks; 1 000 dictations with audio; 200 chat threads of five turns;
50 dictionary suggestions; one connector server saved as "Needs your OK". Each read goes through
the functions the app's commands use:

- **Open (Today, Waiting):** `sheet_open`'s work: one task snapshot (`load_snapshot`), today's
  meetings, `sheet_tasks` (Today built once as Home builds it, then cut to 20 lines; stale tasks),
  `needs_ok_waits`, the dictionary's suggestions and `open_view` (waiting items, opening tab).
- **Chat:** Home's `chat_threads` with a limit of 1, then `chat_turns`.
- **Dictations:** Home's `home_page` with a limit of 10.

## Results, milliseconds (21 runs each)

| Read | Release median | Release max | Debug median | Debug max |
| --- | --- | --- | --- | --- |
| Open (Today, Waiting) | 3.75 | 4.07 | 8.64 | 9.32 |
| Chat | 0.03 | 0.06 | 0.06 | 0.12 |
| Dictations | 0.04 | 0.08 | 0.07 | 0.12 |

## Reading

AC-7 asks for under 20 ms per tab. A whole open is under 4 ms, and most of that is the task
snapshot, which Home's Today already pays. Chat and Dictations read a handful of rows.

Worst case, not kept as a test: with all 10 000 tasks in today, the snapshot alone took about 23 ms,
and up to 46 ms while other builds ran. That is over AC-7's bound, and it is the task store's
existing query, so the remedy (an index, or a narrower snapshot) belongs there, not in the sheet.
