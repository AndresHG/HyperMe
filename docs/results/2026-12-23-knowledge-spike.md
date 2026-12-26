# Knowledge base: speed and memory of the index and lookup, before any app code

Slice 0 of [spec 12](../../specs/12-knowledge-base/spec.md). A throwaway Rust program with the app's SQLite
version and invented pages. It is not the app: AC-32 is proven again on the app in slice 3.

## The rule (written before the run, 23 December 2026)

Five invented worlds at each size, a fresh process for each, on the owner's Mac (M1 Pro, 16 GB) in use, one world
at a time. A world counts only if the load is at most 4.0 before and after it and swap grows by 200 MB or less.
Fewer than three valid worlds at a size is no result there. **The worst valid world decides, not the median.**

| At 10,000 facts | Bar | From |
| --- | --- | --- |
| Slice for a question or a draft, 95th percentile, each kind, the busiest page included | 50 ms | AC-32 |
| Slice for a meeting with 6 people, 95th percentile | 100 ms | The proposal, 6.9 |
| Checking which files changed, 95th percentile | 50 ms | AC-32 |
| Rebuilding the whole index, pages read included | 2 s | AC-32 |
| Idle memory added, after a rebuild and 200 slices in one process, all closed | under 5 MB | AC-32 |
| That, on top of the whole app's 55 MB ([21 December](2026-12-21-whole-app-idle.md)) | under 100 MB | The project's budget |
| Processor time in 20 s idle | at most 0.02 s (0.1%) | The project's budget: near 0 |

- **All met: passed**, and slice 1 starts. **Any missed: failed**, and the design is reviewed before more code.
- **At 100,000 facts** the proposal's bars (slice 100 ms, rebuild 15 s) are reported. A miss there is written down
  and does not fail: no user is near that size in the first years.
- **Saving a fact** on three pages has no agreed bar; it is reported.
- **Key release to text (800 ms).** Nothing of the knowledge base runs between the key's release and the text,
  so there is nothing to time here. What could touch it is the 50 names in the dictionary (R-23): that is
  measured in slice 1, on the app's own request, and is **not shown by this run**.

## Attempts

- **17:44, stopped, no result.** The program crashed on its first world: its own "save a fact" step wrote the fact
  as an original on three pages, where the design has one original and copies, and the next rebuild met the same id
  three times. The step now writes one home and two copies, and the program's check rebuilds after a save. That
  world's figures are discarded; the rule above has not changed.
- **19:30 to 20:19, complete.** Two of five worlds valid at 10,000 facts, none at the other sizes: other work on
  the Mac pushed the load over 4.0.

## Result: failed on memory, so the design is reviewed

With two valid worlds the rule gives no result at any size. It is still taken as a **failure**, not run again in
the hope of a better one: idle memory is over its bar in both valid worlds and in the three others, and the worst
valid world decides, so more worlds cannot make it pass.

| 10,000 facts, 95th percentile | Bar | World 1 (valid) | World 4 (valid) | Worlds 2, 3 and 5 (busy Mac) |
| --- | --- | --- | --- | --- |
| **Idle memory added** | **under 5 MB** | **7.57** | **11.55** | **7.86, 11.86, 8.70** |
| Slice for a draft | 50 ms | 37.4 | 35.1 | 35.1, 35.1, 37.7 |
| Slice for a question | 50 ms | 42.4 | 39.2 | 37.4, 36.7, 41.4 |
| Slice, busiest page | 50 ms | 42.4 | 39.3 | 37.7, 38.6, 45.7 |
| Slice, no name, words only | 50 ms | 15.0 | 13.8 | 13.3, 12.5, 14.1 |
| Slice, only the commonest words | 50 ms | 23.4 | 20.2 | 19.2, 18.9, 20.3 |
| Slice for a meeting, 6 people | 100 ms | 47.9 | 43.1 | 42.4, 43.3, 91.8 |
| Which files changed | 50 ms | 3.9 | 2.4 | 2.0, 1.9, 3.9 |
| Whole rebuild, reading included | 2 s | 0.55 s | 0.45 s | 0.48, 0.48, 0.50 s |
| With the app's 55 MB | under 100 MB | 62.6 | 66.6 | 62.9, 66.9, 63.7 |
| Processor time in 20 s idle | 0.02 s | 0.00 | 0.00 | 0.00, 0.00, 0.00 |
| Saving a fact on 3 pages (no bar) | reported | 42.8 ms | 41.0 ms | 36.0, 35.3, 43.2 ms |

Every other bar is met in the two valid worlds, which is not proof: the rule asks for three. The project's own
budget (100 MB) is not at risk. The bar missed is the knowledge base's own, 5 MB.

## Where the memory goes

A diagnosis after the result, on worlds 1 and 4 made again. One run of each case, load not checked, so it guides
the review and proves nothing. MB left after closing everything:

| Rebuild | SQLite's cache | After one rebuild and 200 slices | After three rounds |
| --- | --- | --- | --- |
| As measured: every page in memory at once | 2,000 KB | 9.8, 11.7 | 9.2, 12.9 |
| One page in memory at a time | 2,000 KB | 6.2, 6.2 | 7.3, 5.6 |
| One page at a time | 500 KB | 5.0, 4.7 | 4.2, 4.4 |
| One page at a time, in a process of its own that ends | 2,000 KB | 5.3, 5.0 | 5.1, 5.1 |
| **One page at a time, in a process of its own** | **500 KB** | **3.2, 3.2** | **2.8, 3.1** |

- Reading every page at once leaves more than reading one at a time: 3.6 and 5.5 MB more after one round. *Corrected
  the same evening after the review: this line said "15 MB of pages" and "about 6 MB". 15 MB was the space on disk; the
  text is 4.8 MB. Row 1 also differs in having no other store open.*
- 200 slices alone leave about 5 MB with SQLite's usual cache and 3 MB with 500 KB.
- Opening the index and counting its facts leaves 2.8 MB, also when SQLite is already in use for another store.
- The small cache does not slow the slices: 33 to 39 ms with either, in turns on the same worlds. Reading one page
  at a time keeps the rebuild at about 0.4 s, up to 0.6 s in a process of its own.
- Rows 2 to 5 had another small SQLite store open, as the app has. Row 1 did not.
- These figures are read at once after closing; the measurement waits 3 s.

**In use, or only held?** Read apart, on the same two worlds. After everything is closed, **0.2 to 1.9 MB is in
use in the whole program**, nearly all of it SQLite's for the other store, which the test left open and which grew from
run to run. The rest is freed memory that macOS's allocator keeps for the next request.

- **Asking for it back does nothing**: `malloc_zone_pressure_relief` returned 0 bytes in every case.
- **`PRAGMA shrink_memory` adds nothing** to closing the connection (within the spread, both ways).
- The system marks only 0.5 to 1.4 MB as reclaimable, and has already left that out of the figures above. The other
  few MB it can compress or swap out when short of memory, but not simply drop.
- So it does not leak: it is reused by the next request and levels off. The way to lower it is to need less at once.

With 500 KB of cache, a rebuild and 200 slices then left 4.1 to 5.4 MB in the five cases read, four of them over 5.

## What 10,000 facts means in time

From the pilot's counts: about 46 facts a meeting (185 in 4) and 6 a mail thread (295 in 50). His own number of
meetings a week is not known here, so these are examples, and they are fast on purpose: repeated facts merge, and
mail facts wait for his yes.

| A week | Facts a week | 10,000 after | 100,000 after |
| --- | --- | --- | --- |
| 10 mail threads, no meetings | 60 | 3 years | 32 years |
| 5 meetings and 10 threads | 290 | 8 months | 7 years |
| 10 meetings and 20 threads | 580 | 4 months | 3 years |
| 20 meetings and 20 threads | 1,040 | 10 weeks | 2 years |

So 10,000 is a size of the **first year** once meetings feed it, not a far limit, and the rule's "no user is near
100,000 in the first years" is wrong for someone with many meetings.

## The rule for the second run (written 23 December 2026, never run)

**On hold.** The architect's second pass found three faults in it: worlds thrown out for load could hide a memory
miss, seed 9 was in the list of worlds, and the memory part used only small requests. The program was corrected (a
memory miss is to count in every world, valid or not; a second attempt only when fewer than three are valid, both
counted; a crash is a failure). The trials below then showed what the figure measures, so the run was not made.

**What is measured:** the design after the review, in the same throwaway program (`src/two.rs`, commit `b922b96` on
the local branch `spike/kb-speed`). It keeps one page in memory at a time, updates only the lines that changed, gives
SQLite a 500 KB cache, opens and closes the index for each request, and erases removed words for good.

**The bars of the first rule stay**, the 5 MB one included. What changes is stricter, except where said:

- **Idle memory is read at four rests**, 3 s each: after a rebuild over an existing index, after 200 slices, after 50
  edits, after 200 more slices. **The worst of the four counts.** (The first run read one, after the slices.)
- **A margin: 4.0 MB or less** in every valid world, in the app. Over 4.0 and under 5 meets the limit without the
  margin: the design then goes back to the review, with the rebuild in a process of its own as the next candidate. That
  one is measured in the same run.
- **A slice's time includes opening and closing the index.** (The first run left that out.)
- **Worlds**: five valid ones at each size, in order, trying up to ten; at least three, or no result. Every valid
  one counts and the worst decides. The limits on load and swap are the same.
- **100,000 facts**: the bars are slice 100 ms and rebuild 15 s. A miss does not stop slice 1, but it is brought to
  the coordinator with the table above, since a heavy user gets there in 2 to 3 years.
- One edited page is reported, with no bar.

**Seen before writing this**: a trial on one spare world (seed 9, not used in the run) gave 3.1 and 3.7 MB in the app, 3.6 and 2.2 in a
process of its own, and 30 ms for a question.

## Trials with the largest requests (23 December 2026, evening)

One invented world of 10,000 facts (seed 9), on the Mac in use, load up to 17. Trials, not a measurement. Idle memory is the worst
of four rests. One request in four is now a meeting of 6 people, some have only the commonest words, and the largest
page is edited too.

| Version | Runs | Idle memory added, MB |
| --- | --- | --- |
| The reviewed design, small requests only | 2 | 3.1, 3.7 |
| The same, largest requests included | 2 | 5.8, 7.7 |
| Ids sorted instead of whole lines | 5 | 5.6 to 7.6 |
| And indexes made first, small buffers, the file mapped, 200 KB cache | 4 | 3.2 to 4.2 |
| The same, rebuild in a process of its own | 6 | 2.9 to 4.2 |
| SQLite's cache as one block | 12 | 3.2 to 9.2 |
| And the best 40 kept while reading, pages a line at a time | 20 | 4.1 to 5.2 |
| The same, rebuild in a process of its own | 4 | 4.6 to 4.8 |
| The same, at most three pools (`MallocMaxMagazines=3`) | 5 | 2.7 to 4.8 |
| The same, one pool (`MallocMaxMagazines=1`) | 5 | 1.6 to 3.8 |
| The same, `MallocLargeCache=0` | 5 | 2.5 to 2.7 |
| The same, `MallocAggressiveMadvise=1` | 5 | 3.8 to 4.7 |
| **The same, `MallocSpaceEfficient=1`** | 10 | **0.03 to 0.5** |

- **The leftover is not the knowledge base's data.** At rest 0.3 MB is in use; about 4 MB is free space the
  allocator keeps. With `MallocSpaceEfficient=1`, set when a program starts, nearly nothing stays. **Corrected the same
  evening:** this note first said the space was one pool for each core. It is not mainly that: with a single pool most of
  it stays. What exactly that setting changes was not found out; no page of Apple's was read on it.
- **A process of its own does not solve it**: the slices, not the rebuild, leave most of it.
- **Asking for less at once does not lower it much**, though it is worth having for speed. The most SQLite holds in
  a meeting's slice went from 2.4 to 1.3 MB, and in a rebuild from 1.9 to 0.7 MB.
- **Speed, same world, opening and closing included** (95th percentile): question 19.6 ms, busiest page 23.3, meeting
  21.4, commonest words 18.9; one page edited 5.3, the largest 6.8; rebuild 0.53 to 0.63 s.
- **What this cannot show**: a bare program starts with its pools untouched. The app has already used its own, and the
  knowledge base may reuse that space. Only the app can say how much it really adds.

## The bare program in seven worlds, before the run inside the app

Memory left at the worst rest, MB, 10,000 facts, on the owner's Mac (10 cores), 23 December 2026. The worlds of the earlier trials were
fewer than they looked: the program makes an even seed odd, so seeds 2 and 3 gave one world.

| Seed | 1 | 3 | 5 | 7 | 11 | 13 | 17 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| First | 5.10 | 4.62 | 4.87 | 4.88 | 4.80 | 5.14 | 4.95 |
| Second | 5.29 | 4.85 | 4.75 | 5.14 | 4.55 | 5.00 | 4.88 |

The most, 5.29, sets the 5.3 used as a guard in [the plan](../plans/2026-12-23-kb-idle-in-app.md).
