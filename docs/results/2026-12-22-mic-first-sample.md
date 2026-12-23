# The first captured sample on an idle microphone, 22 December 2026

The run of `docs/research/2026-12-22-mic-start.md`, section 5, item 1, for issue 1224 (AC-6).
Numbers only.

- Date: 22 December 2026, 12:15:33 to 12:44:44 CET.
- Machine: MacBookPro18,3 (10 cores), macOS 26.6.2, on mains power.
- Network: not used; every tap is cancelled before any audio is sent.
- Build: a release test copy from `72ab416`. The one commit after it at the time of the run,
  `218e008`, changes tests only.
- Method: `scripts/mic-first-sample.sh`, 20 synthetic taps 90 s apart, under `caffeinate -i`. The
  taps start inside the app, so the event tap's delivery of a real key is not in these numbers.
- Load: `iostat` every 5 s. The one-minute load was 8.5 at the start. No runner job ran.

## Result

**Headline: synthetic press inside the app to first sample, 57.1 ms at the median and 109.5 at the
90th percentile**, all 20 taps, on the Mac's uptime clock (`CLOCK_UPTIME_RAW`). It leaves out the time
macOS takes to hand a real key to HyperMe, so a real key press reads higher; how much is not measured
yet. The measure to quote from now on is key press to first sample, and the target is set on it from
the 100 real dictations (below), not from these taps.

Median / 90th percentile (nearest rank), in ms.

| Measure | All 20 taps | 16 taps, load under 20 | 14 taps, also CPU at least 10% idle |
| --- | --- | --- | --- |
| **Synthetic press to first sample, perf marks** | **57.1 / 109.5** | **54.5 / 76.1** | **54.5 / 68.0** |
| Engine to first sample, trace (`first_sample_ms` as it was then) | 55.4 / 87.6 | 53.4 / 75.0 | 53.4 / 65.8 |
| Engine to first 20 ms frame, trace (`first_audio_ms`) | 74.2 / 111.0 | 72.7 / 97.5 | 72.5 / 87.1 |
| First sample to first frame, trace | 21.1 / 23.3 | 21.1 / 21.5 | 21.1 / 21.4 |
| Key-down to the device's start call (the `mic play` mark) | 2.1 / 7.4 | 2.1 / 4.9 | 2.1 / 4.9 |
| Start call to first sample | 53.3 / 76.5 | 52.6 / 71.6 | 52.6 / 64.9 |

- **Under 50 ms:** 5 of all 20 taps; 4 of the 16.
- **Where the time goes:** macOS starting the input device is nearly all of it. HyperMe's own part,
  before the start call, is about 2 ms at the median.
- **The old measure reads high:** the first 20 ms frame reaches the dictation 21 ms after the first
  sample, at the median.
- **Clocks (AC-6):** the trace and the perf marks differ by 1.1 ms at the median, so the check
  (2 ms at the median) passed. On the 16 taps the most they differ is 4.6 ms.

**Two starting points, so two sets of numbers.** Both rows cover the same 20 taps, end at the same
first sample and use the same percentile rule. The perf marks count from the press; the trace counts
from when the engine takes the key-down, a little later:

- On 18 taps the trace reads 0.3 to 4.6 ms less, on tap 18 it reads 5.0 ms less, and on tap 19 (load
  32.6) 43.4 ms less.
- That is the 1.7 ms between the medians, 57.1 and 55.4.
- The 90th percentile of 20 is the 18th value. In the marks that is tap 10 (109.5). In the trace, tap
  19 falls from 131.0 to 87.6 and becomes the 18th. Without tap 19 the two read 109.5 and 108.6.

Since this run the trace also holds that wait (`press_wait_us`, #1224 AC-10), so `first_sample_ms` and
the next section's query now count from the press, as the marks do. This run's own traces have no
wait: its trace row stays as measured.

The script's own report says 57.2 for all taps: it takes the median of values already rounded to
0.1 ms. The table is from the unrounded marks.

## Taps under load

The load limit of 20 was set before the run, as its start condition. The CPU limit was chosen after
seeing the data, so it is only a check on the first. Load is the highest one-minute average, and
idle CPU the lowest sample, from 10 s before a tap to 5 s after it.

| Tap | First sample, marks | First sample, trace | First frame, trace | Start call | Load | Idle CPU | Marked |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 58.2 | 57.9 | 70.3 | 0.5 | 10.2 | 19% |  |
| 2 | 56.1 | 54.3 | 75.5 | 2.4 | 8.6 | 44% |  |
| 3 | 76.1 | 75.0 | 97.5 | 4.6 | 13.6 | 1% | CPU |
| 4 | 60.5 | 56.5 | 77.0 | 7.4 | 15.9 | 47% |  |
| 5 | 52.9 | 52.5 | 72.5 | 0.8 | 9.3 | 46% |  |
| 6 | 45.1 | 44.8 | 65.2 | 0.7 | 5.9 | 70% |  |
| 7 | 63.3 | 62.2 | 81.9 | 2.3 | 6.2 | 49% |  |
| 8 | 59.1 | 57.9 | 78.9 | 2.4 | 4.0 | 65% |  |
| 9 | 52.9 | 48.3 | 69.5 | 4.9 | 4.3 | 48% |  |
| 10 | 109.5 | 109.0 | 130.5 | 2.4 | 9.2 | 27% |  |
| 11 | 52.6 | 51.4 | 72.6 | 1.6 | 8.1 | 38% |  |
| 12 | 52.2 | 51.8 | 72.9 | 0.9 | 8.6 | 3% | CPU |
| 13 | 73.4 | 72.4 | 95.7 | 1.4 | 29.1 | 20% | load |
| 14 | 49.6 | 49.3 | 70.3 | 0.5 | 33.5 | 51% | load |
| 15 | 68.0 | 65.8 | 87.1 | 3.1 | 9.7 | 80% |  |
| 16 | 47.2 | 45.5 | 66.7 | 1.9 | 5.4 | 60% |  |
| 17 | 45.0 | 44.6 | 65.8 | 0.5 | 7.1 | 59% |  |
| 18 | 113.6 | 108.6 | 156.8 | 23.1 | 62.4 | 0% | load, CPU |
| 19 | 131.0 | 87.6 | 111.0 | 54.6 | 32.6 | 28% | load |
| 20 | 49.5 | 49.0 | 69.2 | 0.8 | 13.3 | 45% |  |

## What to keep in mind

- **Tap 10 took 109.5 ms with no heavy load in the log** (load 9.2, CPU at least 27% idle). It stays
  in every column. One slow start in 16 is too few to say how often this happens.
- **The 90th percentiles are rough:** with 14 to 20 taps each rests on one tap.
- **Under load, this run's trace row reads low.** It starts when the engine takes the key-down, not at
  the press. On tap 19 it read 87.6 ms where the marks read 131.0. The count of real dictations adds
  that wait (AC-10).
- **Disk activity was not logged.** A disk search by another session ran on this Mac from about 12:18 for some
  minutes; those taps are judged by load and CPU only.
- These are synthetic taps on one Mac and its current input device. Real dictations still set the
  budget (next section).

## The next 100 real dictations: how to read them

**The count has not started.** It runs until the query's `dictations` column says 100 (each has a
press time and a first sample), not for a fixed week: the 7 days to 21 December had 47, so expect
about two weeks. No release holds this change yet: the owner's Mac has 0.3.3, which does not log the first sample. The count starts on the day a release
with the press's wait (`press_wait_us`, the pull request after 1230) is installed there. Older
dictations have no first sample, so the query leaves them out by itself and needs no start date.

Read it with this query and no other, so that two readings compare. `-readonly` cannot change the
store, HyperMe can stay open, and only numbers come out. Run it before the history's retention (30
days by default) deletes the first days.

```bash
sqlite3 -readonly -header -column "$HOME/Library/Application Support/HyperMe/history/history.sqlite3" <<'SQL'
WITH starts AS (  -- every microphone start, with the end of its recording
  SELECT t.started_ms AS down_ms,
         t.started_ms + COALESCE(c.start_us + c.duration_us, t.duration_us) / 1000 AS up_ms,
         json_extract(d.fields, '$.press_wait_us') + m.start_us + m.duration_us
           - json_extract(m.fields, '$.first_sample_ago_us') AS sample_us,  -- from the press
         json_extract(m.fields, '$.first_sample_ago_us') IS NOT NULL AS sampled,
         COALESCE(json_extract(m.fields, '$.input'), 'unknown') AS input
    FROM trace t
    JOIN span d ON d.trace_id = t.id AND d.idx = 0
    JOIN span m ON m.trace_id = t.id AND m.name = 'mic_start'
    LEFT JOIN span c ON c.trace_id = t.id AND c.name = 'capture'
), gaps AS (
  SELECT sample_us / 1000.0 AS ms, sampled, input,
         (down_ms - LAG(up_ms) OVER (ORDER BY down_ms)) / 1000.0 AS gap_s
    FROM starts
), sets AS (
  SELECT 'all' AS input, 'all' AS since_previous, ms FROM gaps WHERE sampled
  UNION ALL
  SELECT input, 'all', ms FROM gaps WHERE sampled
  UNION ALL
  SELECT k.input, CASE WHEN gap_s IS NULL THEN 'no previous'
              WHEN gap_s < 10 THEN 'under 10 s'
              WHEN gap_s < 30 THEN '10 to 30 s'
              ELSE '30 s or more' END, ms
    FROM gaps JOIN (SELECT 'all' AS input UNION SELECT input FROM gaps) k
      ON k.input IN ('all', gaps.input)
   WHERE sampled
), ranked AS (
  SELECT input, since_previous, ms,
         ROW_NUMBER() OVER (PARTITION BY input, since_previous ORDER BY ms NULLS LAST) AS r,
         COUNT(ms) OVER (PARTITION BY input, since_previous) AS n
    FROM sets
)
SELECT input, since_previous, n AS dictations,
       ROUND(AVG(CASE WHEN r IN ((n + 1) / 2, (n + 2) / 2) THEN ms END), 1) AS median_ms,
       ROUND(MAX(CASE WHEN r = (9 * n + 9) / 10 THEN ms END), 1) AS p90_ms,
       ROUND(100.0 * SUM(ms < 50) / n) AS under_50_pct,
       COUNT(*) - n AS no_press_time
  FROM ranked GROUP BY input, since_previous, n
 ORDER BY input <> 'all', since_previous <> 'all', input, since_previous;
SQL
```

- **The figure:** key press to first sample. It starts at the time macOS stamped on the key event and
  ends at the first sample's capture time, both on the Mac's uptime clock.
- **Against this run:** the taps here start inside the app, so 57.1 and 109.5 ms leave out the time
  macOS takes to hand a real key to HyperMe. Real dictations include it and can read higher for that
  reason alone.
- **What it counts:** every dictation, question and spoken command started with a key and whose first
  sample was logged, cancelled ones too, since the microphone started for each. One started from the
  ask box's microphone button has no key press. The 90th percentile is the nearest rank, as in
  `scripts/mic-first-sample.sh`.
- **Check the first few real dictations before trusting the count.** No test here has seen a physical
  key's stamp. `no_press_time` should stay near zero, and `median_ms` in the tens or low hundreds: a
  stamp on another clock would read as days.
- **`no_press_time`** counts the starts that have a first sample but no press time, and are in no other
  number of the row: the ask box's button, a key event with no usable stamp, or a press time that was
  lost. If it is more than the few times that button was used, dictations are missing, and may be the
  slow ones: find out why before reading the percentiles.
- **Time since the previous dictation** is from the end of the last recording to this key-down. This
  run's taps are all 90 s apart, so they measure only a cold microphone, the "30 s or more" row. The
  limits follow the earlier probe, which read 56 ms after a 3 s pause and 72 ms after 30 s
  (`docs/research/2026-12-22-mic-start.md`).
- **Why 100:** with 100 dictations in a row of the result, the true 90th percentile lies between the
  84th and the 96th of what was measured (95% confidence). Under 36 the data gives no upper limit at
  all, so read only the median there. The "all" row gets to 100 first; the rows by gap take longer.
- **By microphone:** `input` is how the microphone that recorded is connected: `built_in`,
  `bluetooth`, `usb` (a display's included), `virtual` or `other`, never its name or id (spec 671,
  AC-18). `unknown` is a kind HyperMe could not tell without waiting, usually an input first met at
  that key-down: its kind is learnt after the recording. A headset in the 3.5 mm jack probably
  counts as `built_in` (not checked).
- **Compare two microphones only within the same pause**, in the rows that name both. A headset used
  after long pauses reads slower than a built-in microphone used in a row even if neither is slower.
  Each row needs its own 100 for a 90th percentile, as above.
- **The output's kind is not the microphone's:** HyperMe can record from the built-in microphone
  while Bluetooth headphones play (`output_mute`).
- **What it misses:** the time from the finger to macOS's stamp (the keyboard and its link).
