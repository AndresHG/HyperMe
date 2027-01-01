# What Knowledge adds to the app at rest, before and after reading a page at a time

1 January 2027. Two runs on a hosted Mac (VirtualMac2,1, 3 cores, macOS 26.7.3), release builds, with no
provider. Each compares a commit with release 0.4.0. For [#1689](https://github.com/AndresHG/hyperme/issues/1689).

**AC-32 isn't passed: Forget's card adds 22.48 MB, the limit is 5** ([spec 12](../../specs/12-knowledge-base/spec.md)). The
page opened again after Forget is over it too, with 12.08 MB. Both runs end in FAIL. The second shows that the page and
its clicks are no longer the cause.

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

## The numbers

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

## What it does not show

- Facts that wait for a yes: these worlds have none. The run that decides AC-32 has to include many.
- The rests after a rebuild of the index and after lookups: there is no index yet.
- The owner's own Mac.
