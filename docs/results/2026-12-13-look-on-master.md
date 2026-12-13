# Look on master: every push run of 11 and 12 December 2026

For [#941](https://github.com/AndresHG/hyperme/issues/941) and [#977](https://github.com/AndresHG/hyperme/issues/977). Machine: GitHub-hosted `macos-26`
(the "Look" workflow, `.github/workflows/pages-look.yml`). Read on 13 December 2026 with
`gh run list --workflow pages-look.yml --branch master --event push` and `gh run view`; the
failed images from the `pages-look-sheet` artifacts. Numbers only.

## Every run

| Started (UTC) | Commit | Run | Page images | Bubble renders | Why not green |
| --- | --- | --- | --- | --- | --- |
| 11 Dec 14:04 | 5cc6aa0 | success | success | success | |
| 11 Dec 14:49 | 7d78afc | cancelled | cancelled after 18 steps | cancelled, no step | the next push, 4 min later, replaced it |
| 11 Dec 14:53 | 7bc76ce | success | success | success | |
| 11 Dec 16:31 | b20e520 | cancelled | **failed** | cancelled, no step | `calendar-week-fetch-on-stop` (light) |
| 11 Dec 17:01 | 05aa0b2 | success | success | success | |
| 11 Dec 17:56 | ea6777e | failure | success | cancelled, no step | a Mac job never started |
| 11 Dec 18:56 | fa70cf9 | failure | cancelled, no step | success | a Mac job never started |
| 11 Dec 19:56 | 76c44b2 | failure | cancelled, no step | success | a Mac job never started |
| 11 Dec 22:36 | 20230ba | failure | **failed** | success | `settings-language` (light) |
| 12 Dec 17:53 | 7aa1d70 | cancelled | cancelled after 18 steps | cancelled after 10 steps | the next push, 3 min later, replaced it |
| 12 Dec 17:56 | ce1982d | failure | **failed** | success | `settings-language` (dark) |

- 11 runs: 3 green, 3 red on a page test, 5 cancelled with no failure (2 replaced by the next
  push while running, 3 with a Mac job cancelled before any step).
- Page images: 7 jobs ran to an end, 4 green and 3 red. Bubble renders: 6 ran to an end, all green.
- No run on master was re-run: `rerun-cancelled.yml` followed CI only (#964).

## The three red page tests

| Test | Run | What differed | Cause | Fix (#977) |
| --- | --- | --- | --- | --- |
| `calendar-week-fetch-on-stop` | 48825852611 | one fetch too many: 11 to 18 January 2027, beside 1 to 8 February | the test pressed → ten times in real time; the page fetches a week shown for 300 ms, and the loaded runner let 300 ms pass after the seventh press. Pausing 400 ms there gives the same difference on a Mac | the test drives the page's clock; a case with that pause passes; with the page's wait at 100 ms both cases fail |
| `settings-language` (light) | 48890521887 | 344 pixels, all on the two mode radios | the radios are drawn by macOS (`appearance: auto`), not by the page; the runner drew them in another state (the selected one grey, the other blank), with no change to the page | the test checks which radio is selected and hides both while the image is taken (a mask is not enough: the drawn ring is about 16 px, the box a mask covers 12 px); its images remade on `macos-26` |
| `settings-language` (dark) | 49006822493 | none compared: the first screenshot did not finish within 5 s | not shown by the run; the saved image is the approved one | none beyond hiding the radios; if it comes back, it gets an issue of its own |
