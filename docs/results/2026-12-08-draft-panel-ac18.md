# Draft panel: live check and idle numbers (spec 577, AC-18 and AC-19)

## AC-18, live, on the owner's Mac

Date: 8 December 2026. Installed build from master d5ff69a, 0.3 preview on. Steps and yes or no only.

| Step | What was checked | Result |
| --- | --- | --- |
| 1 | Draft from a mail to-do opens the draft panel beside Hyper, at the quick sheet's size and look | Yes. The title and the account line mostly repeat each other; this goes to a follow-up |
| 2 | Edit, then dictate into the draft; Esc cancels the form; with the form closed, dictation pastes into the app in front | Yes |
| 3 | "Hyper, add a task …" with a draft open: the draft steps aside and comes back with its edits | Yes |
| 4 | Drop saves nothing; Save draft saves in Gmail's Drafts, not sent | Yes |
| 5 | Key hints fade after 60 s, clicks still work | Yes ("I think so"), backed by the test copy below |

**AC-18 passed.**

## Test copy check, 8 December 2026

PR 646 at cbe622c, run from a temporary folder with the shared test data folder and `HYPERME_PILL_DEMO=draft` (invented mail, no account, no network). The owner's installed copy kept running. Mac: the owner's development Mac. No dialog appeared.

- Panel 420 × 520 pt, centred above the copy's Hyper (96 pt), with its bottom edge 8 pt above Hyper.
- Hints shown at 8 s and gone at 70 s; the bar did not move.

## AC-19, idle

### Measured alone, 8 December 2026, 01:27 to 01:32

The owner typed his yes in the coordinator's session before his installed copy was closed. Each copy settled 45 s, then CPU was averaged over 90 s (`top`) and memory read with `footprint`. The figures cover the main process plus its three WebKit helpers. The 0.3 preview was off in the test data folder.

| Build | CPU | Main process | Helpers | Total | Binary |
| --- | --- | --- | --- | --- | --- |
| before PR 646 (0fc286f) | 0.0% | 23 MB | 11 MB, 6.5 MB, 16 MB | about 56.5 MB | 49,944,800 bytes |
| after PR 646 (d5ff69a) | 0.0% | 26 MB | 11 MB, 6.3 MB, 15 MB | about 58.3 MB | 49,922,032 bytes |

### Earlier the same night, with the owner's copy running

The same method, with 30 s to settle and 60 s for CPU: 0fc286f read about 56.3 MB (main process 26 MB), and PR 646 at cbe622c read about 58.2 MB (main process 26 MB). CPU was 0.0% for both.

### Verdict

No measurable change beyond run-to-run noise. The same build's main process read 23 MB and 26 MB on two runs, so the noise is about 3 MB on the main process. CPU was 0.0%. This is not a pass under AC-19's 1 MB, which single runs can't judge (noted on #441). Closed on this record, far under the 100 MB idle budget.

The owner's copy was back after 4 min 45 s, on the same commit, with Hyper on screen, 0.0% CPU, 26 MB, and the same settings.
