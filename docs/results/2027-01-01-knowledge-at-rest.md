# What Knowledge adds to the app at rest, before and after reading a page at a time

1 January 2027. Three runs on a hosted Mac (VirtualMac2,1, 3 cores, macOS 26.7.3), release builds, with no
provider. Each compares a commit with release 0.4.0. For [#1689](https://github.com/AndresHG/hyperme/issues/1689).

**Memory passes in the third run: 2.31 MB added at the worst rest, the limit is 5** (AC-32 of [spec 12](../../specs/12-knowledge-base/spec.md),
for what exists today). **One time of AC-110 fails in it: the first look for deleted lines, 223 ms at the highest, the limit is 100.** The owner
accepted it for 0.5, as not passed (2 January 2027). The
first two runs end in FAIL: Forget's card added 22.48 MB in the second.

The job of each run is green on GitHub. That tick only says that the report was made; the verdict is the report's last line.

## The rule, written before each run

- **Worlds:** five, invented, each with 10,000 facts on 200 pages and 10,000 dictations. 0.4.0 gets the dictations only.
- **Steps,** in the same app, with a rest of 30 s after each: Home opened and closed; the Knowledge page with 250 facts and
  a search; 50 facts marked Wrong and taken back with Undo; Forget's card opened and cancelled; the page again.
- **Added** is the highest of five starts, less 0.4.0's median at the same rest. The whole app counts, WebKit's processes too.
- **AC-32:** under 5.0 MB at every rest. The worst one decides.
- **For the second run,** one more question: does the new reading bring the first three rests under 5.0 MB? Forget's
  card did not change, and what it leaves is still counted when the page opens again, so the last two are written down and
  not judged for it.

## The first two runs

| Rest | Before, 11253c6: MB added | After, 6922252: MB added | Whole app after, highest |
| --- | --- | --- | --- |
| Home opened and closed | 0.45 | 0.14 | 61.6 MB |
| The Knowledge page | 21.03 | 1.22 | 62.4 MB |
| 50 Wrong and 50 Undo | 181.25 | 0.73 | 60.0 MB |
| Forget's card | 23.19 | **22.48** | 81.8 MB |
| The page again, after Forget | 50.33 | **12.08** | 70.9 MB |

| Also | Before | After |
| --- | --- | --- |
| 50 Wrong and 50 Undo, median of five | 40.1 s | 24.3 s |
| Program, over 0.4.0's 61.4 MB | 5.1 MB | 5.2 MB |

Processor time at rest, after: 0.032% of a core, against 0.033% in 0.4.0. 0.4.0 itself moved by up to 3.0 MB between starts
at a rest; against its lowest start the first three rests add 2.5 MB at most, so the answer stays.

## The third run: the page, deleted lines and Forget together

ab17422 ([run 53199106329](https://github.com/AndresHG/hyperme/actions/runs/53199106329)). The same worlds with 500 facts more, which wait for
a yes, and one rest more, after Forget's yes. Each step has its own highest of five starts less 0.4.0's median.

| Rest | MB added, the highest | MB added, medians | Whole app, highest |
| --- | --- | --- | --- |
| Home opened and closed | 0.84 | 0.61 | 62.1 MB |
| The Knowledge page | 2.11 | 1.31 | 63.2 MB |
| 50 Wrong and 50 Undo | **2.31** | 0.78 | 60.8 MB |
| Forget's card | 1.67 | 1.23 | 60.1 MB |
| The page again | 1.75 | 1.28 | 60.1 MB |
| After Forget's yes | 1.47 | 1.14 | 59.9 MB |

Verdict: PASS. Processor time at rest: 0.040% of a core, against 0.036% in 0.4.0. The program is 66.9 MB, 5.5 over 0.4.0's 61.4.

**The look for deleted lines** (AC-110), 10,200 facts on 300 pages, three runs, each line judged by its highest:

| Line | Run 1 | Run 2 | Run 3 | Limit | Verdict |
| --- | --- | --- | --- | --- | --- |
| Nothing gone, the first time | 126 ms | 143 ms | 223 ms | 100 ms | **FAIL** |
| Nothing gone, after that | 50 ms | 57 ms | 55 ms | 100 ms | pass |
| 3,060 private, and the log knows | 51 ms | 74 ms | 59 ms | 100 ms | pass |
| 3,060 marked by hand since | 67 ms | 65 ms | 88 ms | none | written down |
| 204 gone | 0.68 s | 0.63 s | 0.82 s | 5 s | pass |

By reading, the first look does the same work as the next ones, and nothing is kept between them. Why it takes longer is not known.
The owner accepted it for 0.5 on 2 January 2027, as not passed. The limit stays, and the cause is looked for in a later performance pass ([#1719](https://github.com/AndresHG/hyperme/issues/1719)).

## What it does not show

- The rests after a rebuild of the index and after lookups: there is no index yet.
- The first look after the Mac starts, when none of the files is in memory. Nobody has measured it, and it may take longer.
- The owner's own Mac.
