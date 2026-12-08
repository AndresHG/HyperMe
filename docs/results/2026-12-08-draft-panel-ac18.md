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

## AC-19, idle (not yet passed)

Each copy settled 30 s, then CPU was averaged over 60 s (`top`) and memory read with `footprint`. The figures cover the main process plus the three WebKit helpers that started after its launch. The owner's copy kept running, and the 0.3 preview was off in the test data folder.

| Build | CPU | Memory (app + 3 helpers) | Binary |
| --- | --- | --- | --- |
| master 0fc286f | 0.0% | about 56.3 MB | 49,944,800 bytes |
| PR 646 cbe622c | 0.0% | about 58.2 MB | 49,922,032 bytes |

The difference is about +1.9 MB, against AC-19's 1 MB. Footprint rounds to whole MB above 10 MB, and one helper read 8.3 MB on master and 11 MB on the branch. This is to be measured again with only the test copies running.
