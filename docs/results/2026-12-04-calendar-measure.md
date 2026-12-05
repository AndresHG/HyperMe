# Calendar section: footprint, ⌘7 and the range read (spec 232, slice A4)

- **Date:** 4 December 2026
- **Machine:** Apple M1 Pro (MacBookPro18,3), 16 GB, macOS 26.6.2
- **Network:** not involved (invented data, no Google account)
- **Build:** master at 4f8de1c, release, `--features custom-protocol`, `CARGO_INCREMENTAL=0`
- **Load:** other sessions were building on the same Mac. The load average was 28 to 74 on 10
  cores for most of the session and fell to about 5 at the end. It is given next to each timing.

Numbers only. The data are invented: weekdays have six timed events (two overlapping), weekends
one, Mondays one all-day event, and every day two tasks.

## Verdict

| Budget | Measured | Verdict |
| --- | --- | --- |
| AC-11: range read of 1,000 events and 10,000 tasks under 20 ms, release | Medians of 16 to 85 ms over eight runs | **Not shown to pass:** 2 of 8 medians under 20 ms; both runs at load about 11 are 24 ms; best single read 15.5 ms. See #474 |
| AC-12: ⌘7 to rows under 100 ms | 62, 84 and 68 ms to the first rows | Passes |
| AC-12: Home open on Calendar after moving through 20 weeks under 130 MB | 182.3, 181.3 and 187.3 MB, read 3 s after the last move | **Fails**, #478 (Home's page process alone 110 to 116 MB) |
| AC-12 as amended (D-9): the same, read 10 s after the last move | Master 168.2 to 173.2 MB; fix 1 of #478 141.4 to 162.5 MB (section below) | **Still fails** |
| AC-12: 30 s after Home closes under 100 MB | 64.3 to 70.4 MB | Passes |
| AC-12: Home's WebContent process gone after close | Gone after every close | Passes |
| AC-12: five open and close cycles grow it by no more than 5 MB | 65.3 MB after cycle 1, 68.3 MB after cycle 5: +3.0 MB, last minus first. The five closes spread over 6.1 MB (64.3 to 70.4). Cycles 1 and 2 did not exercise Calendar; after the three that did: 70.4, 68.4, 68.3 MB | Passes on last minus first |
| Idle CPU after close near 0% | 0.07 to 0.13% over 30 s after the three Calendar cycles | Passes |

## AC-11: the range read

`cargo test --release -p hyperme-platform --test calendar_range`, test `a_busy_range_reads_fast`:
one week with 1,000 events and 10,000 tasks, plus 40,000 tasks on other days, and the median of
five reads (events from the cache, tasks from the task store, then `calendar::layout`).

| Run | Load average (1 min) | Median |
| --- | --- | --- |
| 1 (with the build) | about 49 | 55.0 ms |
| 2 | 48.6 | 84.7 ms |
| 3 | 44.7 | 41.4 ms |
| 4 | 41.7 | 17.5 ms |
| 5 (30 reads, timed by step) | 33.0 | 23.5 ms |
| 6 (30 reads, timed by step) | 27.6 | 16.2 ms |
| 7 | 10.8 | 24.8 ms |
| 8 | 11.7 | 24.4 ms |

Runs 5 and 6 used a temporary copy of the test (not committed) that also timed 30 reads step by
step:

| Step | Min | Median |
| --- | --- | --- |
| Events (`events_overlapping`) | 0.73 ms | 0.76 to 0.79 ms |
| Tasks (`tasks_on_days`) | 13.2 to 13.6 ms | 14.4 to 19.9 ms |
| Layout (`calendar::layout`) | 1.43 ms | 1.5 to 1.7 ms |
| Whole read | 15.5 ms | 17.0 to 22.8 ms |

Not shown to pass: 2 of the 8 medians are under 20 ms, and both runs at the lowest load (about
11) are 24 ms. The tasks query takes 13 to 20 ms of the 20 ms budget; issue #474 is open for it.
The load never fell under about 5 while a run was going, so there is no fully quiet run.

## AC-12: footprint and ⌘7

**Method.** A test copy was built from master with a temporary patch (not committed): a made-up
Google account, the invented events and tasks above, and a 200 ms wait in place of Google for
weeks outside the cache. The patch also added a driver that ran each step at set times and wrote
a timestamp at each one. The 0.2 and 0.3 switches were on in the test copy's config only (`HyperMe
Dev`), and the config was put back afterwards. The copy was started with
`HYPERME_NO_WALKTHROUGH=1` and stopped by its own pid. The installed HyperMe was not touched.
The patch was not kept, so this footprint run cannot be repeated exactly.

- 45 s after launch: footprint before.
- Five cycles: open Home on the Home page; after 6 s, send ⌘7 to the page; once the week has
  rows, press → 20 times, each time waiting for the next week to show its rows; footprint 3 s
  later; close the window; footprint 30 s after the close.
- Footprint is `footprint -p` (physical footprint) of the copy and of the WebKit processes it is
  responsible for (as in `scripts/gate-391.sh`). CPU is CPU time from `ps`.
- ⌘7 and → were sent to the page as keyboard events (`dispatchEvent`). Each timing runs from
  that event to the first frame drawn with the rows (`requestAnimationFrame`, then a task). So it
  leaves out the time macOS takes to deliver a real key press.
- Load average was about 54 when the run started and about 5 when it ended.

Cycles 1 and 2 did not finish the script. Under the load at the start, the page was not ready
6 s after opening, so the ⌘7 and → keys were never sent. Their footprint while open is left out.
Their closes are kept.

| Step | Copy | GPU | Network | Pill page | Home page | **All** |
| --- | --- | --- | --- | --- | --- | --- |
| Before, Home never opened | 22 MB | 11 MB | 6.3 MB | 15 MB | none | **54.3 MB** |
| Cycle 3, open on Calendar after 20 weeks | 31 MB | 19 MB | 6.3 MB | 16 MB | 110 MB | **182.3 MB** |
| Cycle 4, open on Calendar after 20 weeks | 28 MB | 19 MB | 6.3 MB | 16 MB | 112 MB | **181.3 MB** |
| Cycle 5, open on Calendar after 20 weeks | 29 MB | 20 MB | 6.3 MB | 16 MB | 116 MB | **187.3 MB** |
| 30 s after close, cycles 1 to 5 | 28 to 30 MB | 18 MB | 6.3 MB | 16 MB | gone | **65.3, 64.3, 70.4, 68.4, 68.3 MB** |

For comparison, Home on its Home page was 107 to 111 MB in all with its page process at 38 to
39 MB (`2026-11-27-settings-sheet-memory.md`), and 113.4 MB with its page process at 42 MB
(`2026-11-26-home-window-memory.md`). This run did not
measure Calendar right after ⌘7, before moving, so it does not show how much of the 110 to 116 MB
comes from the 20 weeks.

| Timing (cycles 3, 4, 5) | Result |
| --- | --- |
| ⌘7 to the first rows (the cached days of this week) | 68, 84, 62 ms |
| ⌘7 to the whole week (the days outside the cache come after the page's 300 ms wait and the 200 ms fake fetch) | 596, 579, 558 ms |
| → to the next week's rows (all outside the cache), 20 steps each | 546 to 582 ms; the 300 ms wait and the 200 ms fake fetch are part of each |
| CPU while stepping the 20 weeks (about 25 s) | 2.75, 2.47, 1.80 s of CPU (7 to 11% of one core) |
| CPU in the 30 s after close | 0.02, 0.04, 0.03 s (0.07 to 0.13%) |

## Fix 1 of #478: the head and border stop adding layers

The same test copy and invented data, with a driver (not kept) that ran five cycles of: open Home,
⌘7, Week, 20 weeks with → (1.2 s apart), the reading **10 s after the last move** (AC-12 as
amended, D-9), close, a reading 30 s later. Two copies, one after the other: master at fa9ea01, and
the same with the Week head above the grid's scroller instead of sticky inside it and the
scroller's top border on a wrapper. Two readings of master's run (before Home opened, and right after ⌘7) also
caught WebKit processes of another session's development build. Those are left out.

| Reading | Master (load 41 to 54) | Fix (load 5, rising to 39) |
| --- | --- | --- |
| Before Home opened | 54.3 MB | 54.5 MB |
| Calendar right after ⌘7, Week, no moves: page process (malloc, graphics) | 58 MB (21, 28) | 57 MB (22, 25) |
| Open on Calendar after 20 weeks, 10 s settled, five cycles | 168.2, 169.3, 170.3, 171.3, 173.2 MB | 156.4, 147.5, 141.4, 162.5, 148.5 MB |
| Its page process: graphics | 27 to 28 MB | 20 MB in every cycle |
| Its page process: WebKit malloc | 60 to 63 MB | 42 to 64 MB |
| 30 s after close, cycles 1 to 5 in order | 65.3, 66.3, 69.3, 70.3, 70.3 MB | 61.5, 67.5, 67.5, 78.4, 72.4 MB |
| Five cycles, last minus first (AC-12: no more than 5 MB) | +5.0 MB: passes, at the limit | +10.9 MB: **fails** |

- The fix takes 7 to 8 MB of graphics off the settled page, the same in every cycle.
- The growth over five cycles is not in Home's page process, which was gone after every close.
  With the fix, the GPU process went from 12 MB after cycle 1 to 18 MB after cycle 5 (25 MB after
  cycle 4), the copy itself from 27 to 30 MB, and the pill's page from 16 to 18 MB. The load rose
  from 5 to 39 during that run. Without the GPU process, the closes grow from 49.5 to 54.4 MB
  (+4.9 MB). On master the copy itself grew from 26 to 30 MB, and the GPU process stayed at 18 MB.
- WebKit malloc 10 s after the walk is freed garbage that WebKit has not yet collected. It depended
  on load in both copies: 29 to 32 MB in the probe of the same afternoon at load 4, and 42 to 64 MB
  here. Chromium's forced collection showed no memory kept by the page.
- AC-12 still fails with this fix alone: 141 to 162 MB against 130. The hour window (owner,
  4 December 2026), which stops the grid drawing all 24 hours, follows in its own pull request.

### Regression check: master and fix 1 one after the other (review of PR 484)

The +10.9 MB growth over five cycles (above) came under load rising from 5 to 39. So four copies
ran back to back at load 4 to 6: master, fix 1, master, fix 1, each with five cycles, the same
driver as above.

| Run | Closes, cycles 1 to 5 | Last minus first | GPU process after close | The copy after close |
| --- | --- | --- | --- | --- |
| Master | 74.3, 71.3, 71.3, 66.3, 72.4 MB | −1.9 MB | 18, 18, 18, 12, 18 MB | 34, 32, 32, 32, 32 MB |
| Fix 1 | 71.5, 72.5, 72.5, 72.6, 72.6 MB | +1.1 MB | 18 MB each | 31, 32, 32, 32, 32 MB |
| Master | 66.5, 70.5, 71.4, 71.5, 71.5 MB | +5.0 MB | 14, 18, 18, 18, 18 MB | 30, 31, 32, 32, 32 MB |
| Fix 1 | 70.5, 70.5, 71.4, 71.4, 71.5 MB | +1.0 MB | 18 MB each | 31, 31, 32, 32, 32 MB |

- No regression: under the same load, fix 1's closes stay inside master's on every reading, and
  both settle at about 71 to 72 MB after the first cycle. The earlier +10.9 MB was load.
- The reading 10 s after a 20-week walk swung between about 135 and 230 MB in both copies at
  this load. In some cycles the page's graphics were still 40 to 62 MB and the GPU process 45 to
  54 MB; in others both had dropped back (page graphics 20 to 27 MB, GPU process 15 to 19 MB). So
  10 s does not always find WebKit settled.

## Fix 2 of #478: the hour window

The grid shows 10 hours instead of all 24 and does not scroll (spec 232 R-3a to R-3e, D-10,
owner, 4 December 2026). Same test copy, data and driver as fix 1 (five cycles, a 20-week walk,
the reading 10 s after the last move), at load 2.8 to 3.6.

| Reading | Fix 1 (earlier runs) | Fix 2 |
| --- | --- | --- |
| Calendar right after ⌘7, Week, settled: all | 124 to 133 MB | 119.4 MB |
| Its page process (malloc, graphics) | 57 to 60 MB (21 to 22, 25 to 29) | 38 MB (20, 9.0) |
| 10 s after a 20-week walk, five cycles: min, median, max | 134.5, 169.5, 230.5 MB (alternating runs, load 4 to 6) | 166.4, 193.4, 194.5 MB |
| Its page process's graphics: min, median, max | 20, 20, 48 MB | 17, 25, 26 MB |
| Its GPU process: min, median, max | 19, 45, 54 MB | 42, 44, 46 MB |
| 30 s after close, cycles 1 to 5 | (alternating runs above) | 70.5, 70.5, 70.5, 70.4, 70.5 MB (+0.0 MB) |

### How it drains after a walk

Three cycles each, readings 10, 20, 30 and 60 s after the last move of a 20-week walk (load 7 at
the start, 21 at the end). Totals are all processes. That run's copy of fix 2 also idled higher (72.5 MB before Home
opened, with its GPU process at 19 MB and the pill's page at 20 MB, against about 55 MB, 8 to 11
MB and 15 MB in the other runs).

| Copy, cycle | 10 s | 20 s | 30 s | 60 s | Page malloc at 60 s | Page graphics at 60 s | GPU at 10 s → 20 s |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Fix 2, 1 | 170.4 | 138.4 | 135.4 | 135.4 MB | 33 MB | 8.6 MB | 28 → 18 MB |
| Fix 2, 2 | 173.5 | 157.5 | 157.5 | 157.5 MB | 57 MB | 9.0 MB | 34 → 18 MB |
| Fix 2, 3 | 131.5 | 131.5 | 131.5 | 131.5 MB | 31 MB | 8.6 MB | 18 → 18 MB |
| Fix 1, 1 | 143.3 | 138.3 | 137.3 | 124.3 MB | 31 MB | 20 MB | 18 → 18 MB |
| Fix 1, 2 | 204.4 | 138.4 | 137.4 | 137.4 MB | 34 MB | 20 MB | 41 → 17 MB |
| Fix 1, 3 | 163.4 | 163.4 | 163.4 | 163.4 MB | 59 MB | 20 MB | 18 → 18 MB |

- Graphics drain within 20 s in every cycle: the GPU process is back to 17 to 18 MB and the page's
  graphics to their resting size. The hour window keeps the page's graphics at 8.6 to 9.0 MB
  against 20 MB.
- WebKit malloc does not always drain. In some cycles it stays flat from 20 s to 60 s (57 and 59
  MB), and only closing Home frees it. Earlier, Chromium's forced collection found no memory kept
  by the page, so this is memory WebKit has not collected while the page is idle. No later settle
  time makes the reading after a walk reliable.
- Fix 2 meets 130 MB when Calendar opens (119.4 MB). After a 20-week walk it does not: 131.5 to
  157.5 MB from 20 s on, and 166 to 195 MB at 10 s.

### Against AC-12 as amended (D-11, owner, 4 December 2026)

Five cycles of fix 2, with the fixes from the review of PR 498 in the copy: open Home, ⌘7, Week,
the opening reading 10 s after ⌘7, a 20-week walk, the walk reading 30 s after the last move,
close, a reading 30 s later. The load was 13 to 15 for most of the run and 7.5 at its end.

| Cycle | Opening (10 s after ⌘7) | Walk (30 s after the last move) | Walk: page malloc, page graphics, GPU process | 30 s after close |
| --- | --- | --- | --- | --- |
| 1 | 108.4 MB | **203.5 MB** | 57, 25, 49 MB | 77.5 MB |
| 2 | 118.5 MB | 134.5 MB | 34, 9.0, 18 MB | 77.6 MB |
| 3 | 117.4 MB | 154.4 MB | 54, 8.6, 18 MB | 79.4 MB |
| 4 | 119.5 MB | 125.5 MB | 26, 8.6, 18 MB | 78.5 MB |
| 5 | 119.5 MB | 133.5 MB | 31, 8.6, 18 MB | 79.5 MB |

| AC-12 | Measured | Verdict |
| --- | --- | --- |
| On opening, under 130 MB, 10 s after ⌘7 | 108.4 to 119.5 MB, all five | Passes |
| After a 20-week walk, under 160 MB, 30 s after the last move | min 125.5, median 134.5, max 203.5 MB | **Fails in 1 of 5 cycles** |
| 30 s after close: under 100 MB, Home's page process gone | 77.5 to 79.5 MB, gone every time | Passes |
| Five cycles grow it by no more than 5 MB | +2.0 MB | Passes |

- In cycle 1 the graphics had not drained 30 s after the walk: the page's graphics were still
  25 MB and the GPU process 49 MB, where the other cycles were back to 8.6 to 9.0 MB and 18 MB.
  In the drain run above, they drained by 20 s in all six cycles, at load 7 to 21. So 30 s is
  usually, not always, enough for WebKit to free them.
- Without that cycle, the walk readings are 125.5 to 154.4 MB, under 160 MB with 5.6 MB to
  spare. The page's WebKit malloc still decides most of the spread (26 to 57 MB). #499 looks for
  less work per step.
- The pill's page went from 16 to 21 MB during cycle 1's walk and stayed there. That is outside
  Calendar.
