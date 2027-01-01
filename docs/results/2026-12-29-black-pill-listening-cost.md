# What the black pill costs while it listens (#1659), 29 December 2026

**Not shown yet: that the app is under 1.0 % CPU while listening.** These figures are the pill's
Swift part and its test timer only, in a test that opens no window on the screen. The limit is for
the whole app, which measured 1.05 to 1.10 % before this change; that needs `pill-timing` on a
screen.

Machine: Apple M1 Pro, macOS 26.6.2. No network used. Release build, `PillCostTests`
(`HYPER_PILL_COST=1`), 30 levels a second. "Before" is 1781981; "after" is 3c53c64, where a level
changes only the bars and no longer lays the whole bubble out again.

## First turn, 20:59 to 21:06, 20 s a part, % of a core

| Pair | Part | Before | After |
| --- | --- | --- | --- |
| 1 | the timer alone | 0.315 | 0.315 |
| 1 | the bars alone | 1.011 | 0.937 |
| 1 | the whole way | 1.073 | 0.981 |
| 2 | the timer alone | 0.269 | 0.292 |
| 2 | the bars alone | 0.843 | 1.065 |
| 2 | the whole way | 1.039 | 0.842 |
| 3, discarded | the timer alone | 0.285 | 0.128 |
| 3, discarded | the bars alone | 0.810 | 0.313 |
| 3, discarded | the whole way | 0.399 | 0.249 |

Pair 3 is discarded because shellcheck and a Python script ran beside it: even the timer alone fell
to under half. In the two pairs kept the whole way fell 0.09 and 0.20 points; the bars alone moved
as much between runs, so the size of the saving is not settled. Another program was busy for a moment
between the two runs of pair 1.

## Second turn, 22:14 to 22:19, 10 s a part: every run contaminated

The rule was to discard any pair with something over about half a core beside it. All six runs had
it: other programs, then Python and shellcheck at a full core. **No
CPU percentage of this turn is used.** They ran from 0.27 to 1.08 % for the whole way.

The count of instructions depends far less on the clock. It is given as a sign, not as a result
that passed the rule (millions a second, first and second run):

| Part | Before | After | After, bars skipped under 0.25 pt |
| --- | --- | --- | --- |
| the timer alone | 1.66, 1.69 | 1.80, 1.61 | 1.62, 1.75 |
| one bar | 4.75, 4.39 | 4.45, 4.19 | 4.41, 4.42 |
| the bars alone | 6.51, 6.07 | 5.71, 5.75 | 5.62, 5.49 |
| the whole way | 8.34, 7.94 | 5.63, 5.71 | 5.48, 5.35 |

## What it says

- The whole way takes about 30 % fewer instructions than before, and now costs the same as the bars
  alone: nothing is left around them to remove.
- Changing one bar already costs about three quarters of the whole way (4.3 of 5.7), the timer
  included. That is the price of any change on the layer, 30 times a second.
- Skipping bars that move less than 0.25 pt would save about 5 %. Not worth it.
