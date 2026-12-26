# What the knowledge base's index adds to the app at idle: the plan and the rule

For [spec 12](../../specs/12-knowledge-base/spec.md), slice 0. Written 23 December 2026, before the run. The coordinator chose
to measure inside the app, on a hosted Mac, because a bare program cannot show how much the app really grows
([the trials](../results/2026-12-23-knowledge-spike.md)). Invented data only, no key, no provider.

## Question 1: does the index add less than 5 MB to the idle app?

**What runs.** One app commit, built without and with the index behind a build flag (`kb-spike`, off by default), on a
throwaway branch that is never merged. Slice 1 is written again from the spec, tests first. The index file is the
very one the bare program checks. Its requests run on the app's own runtime, and each opens and closes the index.

**How it is read.** With the idle check's own functions (`scripts/idle-compare.sh`): Home opened once and closed, 30 s to
settle, then the footprint of the main process and every WebKit helper, so the figure compares with the 54.6 MB of
[21 December](../results/2026-12-21-whole-app-idle.md). Five rests of 30 s in each start:

1. after start-up, once the app has looked at which pages changed;
2. after a whole rebuild over an index that is already there;
3. after 200 searches: one in four a meeting of the 6 people with most facts among those drawn, one in ten only the
   commonest words;
4. after 50 pages edited, one in ten the largest;
5. after 200 more searches.

Then 60 s of processor time. The build without the index waits through the same rests.

| Arm | Facts | Starts |
| --- | --- | --- |
| Without the index | – | 5 |
| With it | 10,000 | 5, a different world each |
| With it | 100,000 | 3 |
| Without it, allocator setting on | – | 3 |
| With it, allocator setting on | 10,000 | 3 |

The order is mixed and fixed in the script. One start of each build is thrown away first; if neither can be read at
all five rests, the job stops there. A reading counts only with exactly the four processes of an app at rest (the app, one WebContent, GPU and
Networking); otherwise it is read again for up to a minute, then marked unreadable. After the list, a start of the
first two arms that could not be read at all five rests is made up for, at most twice in each arm. What it did read still
counts, and a high reading or a crash is never repeated away.

**The rule**, in this order. "Added" at a rest is the **highest** whole-app reading with the index, less the **median**
without it at that same rest. The worst of the five rests decides.

1. A crash with the index at 10,000 facts, the start thrown away included, or a step that does not end in 10 minutes:
   **fail**, and the job runs no more starts.
2. 5.0 MB or more added at any rest, 10,000 facts: **fail**, even if other readings are missing.
3. The whole app at 100 MB or more with 10,000 facts: **fail**.
4. Fewer than five readings at any rest, or of processor time, in either arm, or fewer than five of the bare program: **no result**. The same if, at a rest, the app without the index
   moves by more than 2 MB between starts **and** the highest reading with the index less the **lowest** without it
   is 5.0 MB or more.
5. More than 0.1 points of one core added at idle, on average: **fail**.
6. Otherwise a guard for the owner's Mac, which is another machine. The bare program does the same searches and edits in five
   worlds in the same job. If it leaves less there than the 5.3 MB it leaves at most on his ([seven worlds, twice each](../results/2026-12-23-knowledge-spike.md): 4.55 to 5.29), the difference is added. Still under 5.0:
   **pass**. If not: **not settled**, and only a reading on his Mac could settle it, which needs his yes.

A fail or "not settled" goes back to the design before any app code that depends on it. 100,000 facts are reported to
the coordinator and do not decide slice 1. The main process alone is reported beside the whole app. No number is changed
after the run; a second run is asked for only after "no result", and both are reported.

**What it cannot show:** more than a guard for his Mac: if the bare program leaves 5.3 MB or more on the runner, nothing is
added, and a pass close to 5.0 has no margin there. Nor hours of use, a signed-in account, Home left open, and the owner's hardware.

## Question 2: is macOS's allocator setting worth an issue of its own?

`MallocSpaceEfficient=1`, set when the app starts, makes the system give freed memory back at once. It changes the whole app, so
it **cannot decide question 1**, and it is no part of the knowledge base.

- **Memory:** the two arms with the setting on, above. It reaches the main process; WebKit's helpers are started by
  macOS and may not get it.
- **Time:** a rig build, three starts with it and three without, in mixed order: 25 scripted dictations each against
  stand-ins (key-down to recording, release to text, from the app's own traces), then Home opened 11 times until its page
  has loaded, the first left out.
- **Worth an issue** if the whole app without the index idles at least 3 MB lower at the last rest, and the median of
  each of the three timings is no more than 5% or 5 ms slower, whichever is larger. The issue would then need its own measurement.

## Review before the run

A fresh reader answered FIX FIRST on 23 December 2026, with nine findings, and all nine were fixed before any run. The costly
ones: the five worlds were only three; the 200 searches were nearly one search, repeated; a missing or an extra process could turn
a miss into a pass; one unreadable start would have wasted the job; some crashes did not fail. The rule changed in points 1, 4 and 6 above;
the 5 MB did not. The script was then rehearsed whole with a stand-in for the app: no fault, an extra process, no
reading at all, one bad start, and a crash. The same reader looked again: all nine fixed, and four smaller points more, which are fixed too.

## Cost

One hosted Mac job of about two and a half hours, by estimate. No money. It starts when the branch is pushed, after the 0.3.4 candidate's
checks and the fifth #1221 run, when the CI session says a Mac is free. No other run follows without the coordinator's word.
