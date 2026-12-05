# Calendar: what a week step costs, before and after #499

- **Date:** 5 December 2026, 03:41 to 05:14
- **Machine:** Apple M1 Pro (MacBookPro18,3), 16 GB, macOS 26.6.2
- **Network:** not involved (invented data, no Google account)
- **Builds:** branch `perf/499-calendar-step` at 42de6f3 (master d73ab7a merged), release,
  `--features custom-protocol`, `CARGO_INCREMENTAL=0`. "Master" is the same tree with the page
  change of #499 reversed, so the two copies differ only in that change.
- **Load:** 1.0 to 7.0 (1-minute average). Under 5 at every reading except three in the fix's
  second run, around its cycles 5 and 6: 5.6, 6.3 and 7.0.

Numbers only. The data are invented, as in `2026-12-04-calendar-measure.md`: weekdays have six
timed events (two overlapping), weekends one, Mondays one all-day event, every day two tasks.

## Verdict

| AC-12 (D-11) | Master, 20 cycles | Fix, 20 cycles | Verdict |
| --- | --- | --- | --- |
| On opening, under 130 MB, 10 s after ⌘7 | 100.3 / 104.5 / 113.3 MB | 98.4 / 100.9 / 104.4 MB | Both pass |
| After a 20-week walk, under 160 MB, 30 s after the last move | 114.5 / 123.1 / 146.4 MB | 109.4 / 112.5 / 132.4 MB | Both pass; the fix is 10.6 MB lower at the median and 14 MB lower at the maximum |
| 30 s after close, under 100 MB | 62.5 / 65.5 / 68.4 MB | 57.0 / 63.9 / 65.5 MB | Both pass |

Values are minimum / median / maximum over 20 cycles (two runs of ten each). 30 s after the walk,
the fix is under the old 130 MB limit in 19 of 20 cycles (master: 14 of 20).

## Method

- A test copy with a temporary patch (not committed): the invented events and tasks, a 200 ms
  wait in place of Google for weeks outside the cache, a driver that runs each step at set times
  and writes a mark, and a keychain that answers "no key" without reading the macOS keychain, so a
  test copy never asks for, or reads, the owner's keys. The 0.3 switch was on in the test copy's
  config only (`HyperMe Dev`), put back afterwards. Started with `HYPERME_NO_WALKTHROUGH=1`,
  stopped by its own pid. The installed HyperMe was not touched.
- Each copy: 40 s idle, then ten cycles of: open Home on Home; after 8 s, ⌘7 and **W**; the
  opening reading 10 s after ⌘7; 20 presses of → 1.2 s apart; readings 10, 20, 30 and 60 s
  after the last press; close Home; a reading 30 s later.
- Four copies back to back, in the order master, fix, fix, master, so that neither side always
  ran first.
- Footprint is `footprint -p` of the copy and the WebKit processes it is responsible for, summed.
- Each → is a week outside the cache: a cache read at once, then the fetch after the page's
  300 ms wait (R-15), so two `calendar_range` calls per step on both sides.

## After the walk, all readings

Totals, minimum / median / maximum over 20 cycles.

| Reading | Master | Fix |
| --- | --- | --- |
| 10 s | 114.6 / 121.0 / 143.4 MB | 108.5 / 112.4 / 131.5 MB |
| 20 s | 114.5 / 122.6 / 144.4 MB | 109.4 / 112.5 / 132.5 MB |
| 30 s | 114.5 / 123.1 / 146.4 MB | 109.4 / 112.5 / 132.4 MB |
| 60 s | 114.5 / 123.1 / 149.4 MB | 109.5 / 112.5 / 132.4 MB |
| Home's page process, WebKit malloc, at 30 s | median 34.0, max 52.0 MB | median 28.0, max 45.0 MB |
| Home's page process, graphics, at 30 s | 8.4 to 8.9 MB | 8.4 to 9.0 MB |
| GPU process at 30 s | 16 to 46 MB; 38 to 46 MB in 4 cycles | 16 to 17 MB in every cycle |

30 s after the walk, cycle by cycle:

| Run | Cycles 1 to 10 |
| --- | --- |
| Master, run 1 | 127.3, 143.4, 143.3, 141.4, 144.4, 146.4, 124.4, 117.4, 122.4, 121.4 MB |
| Fix, run 1 | 113.4, 113.4, 109.4, 112.5, 114.5, 109.5, 111.5, 113.5, 113.4, 116.5 MB |
| Fix, run 2 | 111.4, 112.5, 110.5, 112.5, 112.4, 132.4, 112.5, 112.5, 112.5, 114.5 MB |
| Master, run 2 | 116.5, 135.5, 127.5, 116.5, 122.5, 114.5, 118.5, 123.6, 119.6, 120.6 MB |

- Most of the difference is WebKit malloc in Home's page process after the walk: 6 MB lower at
  the median and 7 MB lower at the maximum. The rest is the GPU process.
- Readings barely move from 10 s to 60 s on either side: at this load, what WebKit keeps after
  a walk is in place within 10 s and stays until Home closes.
- The fix's highest reading (132.4 MB, run 2, cycle 6) is page malloc at 45 MB, in the cycle
  that opened at load 7.0. In the other 19 cycles it is 25 to 30 MB.

## The graphics held after a walk

- **Not seen at this load.** In none of the 40 cycles was the page's graphics above 9.0 MB after
  a walk, against 25 MB in the outlier of 4 December (load 13 to 15). No reading was above 160 MB.
- **The GPU process held 38 to 46 MB through 60 s in 4 of 20 master cycles** (run 1, cycles 2,
  3, 4 and 6), with the page's graphics already back to 8.4 to 8.8 MB. It never did so in the
  fix's 20 cycles (16 to 17 MB in every reading). The cause in WebKit is not known. The fix draws
  less on each step, since the grid is no longer taken down and put back.
- What the page itself could keep busy, ruled out by reading the code: nothing in Home's
  Calendar has a CSS animation or transition (only the pill, the quick sheet, onboarding and
  switches do). The minute tick only moves the now line, which is drawn only on a range that holds
  today; 20 weeks on, the range does not, so the tick changes nothing on the page.

## What each step cost, in the page

Headless Chromium with the page tests' stand-in for Rust (`mock-tauri.js`), the sampling heap
profiler keeping collected objects, ten week steps outside the cache. Svelte's effects counted
in an unminified build.

| Per week step | Master | Fix |
| --- | --- | --- |
| `calendar_range` calls | 2 | 2 |
| Answer size (mock JSON): cache read, fetch | 1.9 KB, 6.2 KB | same |
| JS allocated | 1,070 KB | 590 KB |
| Svelte effects created | about 480 | 225 |
| Reactions run | about 1,280 | about 1,090 |

Each change on its own, in the order tried (JS allocated per step):

| Change | JS per step |
| --- | --- |
| Master | 1,070 KB |
| The range answer held raw (`$state.raw`), not proxied | 780 KB |
| Columns keyed by position alone | 780 KB (no change: the grid did not survive the step) |
| The grid kept mounted through a step, columns keyed by position | 590 KB (kept) |
| One set of hour lines for the whole grid, on top | 560 KB (not kept: it darkens 63 points where lines cross column borders) |
| Block geometry once per grid instead of per block | no gain (not kept) |
