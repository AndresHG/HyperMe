# Commands on the real path: AC-14's re-measure

Spec 1037, AC-14: before release, `flowbench --split` runs on the real `Stages` path with each
scored model's settings, and each score in the catalogue must match that run.

## The run

- **Date:** 19 December 2026. Reports were written at 16:07, 16:15 and 16:22 CET.
- **Machine:** MacBookPro18,3 (Apple M1 Pro, 16 GB, macOS 26.6.2), on Wi-Fi. Run at low priority.
- **Tool:** `spikes/flowbench --split` at commit 35e865d (#1110, merged as ac0a81c).
  - Three runs of every case, with a 300 ms pace and a hard stop at USD 2 overall (`--cap-usd` per run).
  - Every model call goes to the provider for real.
- **Scored model:** the catalogue holds one command score, Claude Haiku 5.5 at reasoning
  "low", joined (`[[providers.anthropic.models.commands]]`, measured 18 December 2026).
- **"b":** the separate setup with the same model for stage 2 and stage 3.
- **Cases:**
  - **Outside a thread:** `commands.json`, `routing.json` and `wide.json`, 480 cases. Stage 1
    decides 39; the other 441 are left to stage 2, which makes 1,323 asks over three runs.
  - **In a mail thread:** `thread.json`, 60 cases, 180 asks. `--in-mail` adds the app's R-1b thread line.
- **Dictionary:** the line the app sends, built by `dictionary::live`, so it always holds the built-in name "Hyper".
  - "Empty" is that name alone.
  - "Ten terms" is `spikes/flowbench/dictionary-ten.txt` plus the name.
- **Right:** the expected tool. "Reply drafts" counts the 30 cases whose only expected tool is
  `draft_reply` (90 asks), as in `docs/results/2026-12-18-command-split.md`.
- **Times:** stages 2 and 3, from the words to the tool call. p50 and p90 are by nearest rank.
- **Paired test:** McNemar, exact, two-sided, paired by case and run.
  - The catalogue's side is its own per-case output from 18 December, which reproduces its 1,241.

## Outside a mail thread, against the catalogue (1,323 asks)

| | Right | Share right | Stages 2+3 p50 / p90 (ms) | Over the 4 s deadline (with 200 ms of speech) | USD per command |
| --- | --- | --- | --- | --- | --- |
| Catalogue (18 December) | 1,241 | 93.8 % | 1,270 / 2,028 | 3 | 0.00038 |
| This run | 1,251 | 94.6 % | 1,203 / 1,948 | 1 | 0.000383 |

- **Paired test:**
  - 11 asks were right only in the catalogue's run, and 21 only in this run (p = 0.11).
  - This run is not worse. It is 0.8 points higher, within one point.
- **p90:** 1,948 ms against 2,028 ms, 3.9 % faster, within 15 %.
- **The spread between this run's three runs:** 416, 416 and 419 right out of 441 (3).
- **By language:** English 634 of 660, Spanish 617 of 663.

**The score holds.** The catalogue entry stays as it is.

## In a mail thread, joined and b in one process (180 asks each)

| Dictionary | Setup | Right | Reply drafts | Stages 2+3 p50 / p90 (ms) | USD per 1,000 |
| --- | --- | --- | --- | --- | --- |
| Empty (the name alone) | Joined, thread line | 180 | 90 / 90 | 1,091 / 1,795 | 0.380 |
| Empty (the name alone) | b, separate | 177 | 87 / 90 | 531 / 2,127 | 0.090 |
| Ten terms | Joined, thread line | 174 | 90 / 90 | 1,087 / 1,928 | 0.389 |
| Ten terms | b, separate | 177 | 87 / 90 | 523 / 2,157 | 0.093 |

- **Joined's reply drafts are not worse than b's in either run:** 90 of 90 against 87 of 90.
  - b misses the same reply case (`w-thr-es-12`) on every run, pasting it as dictation.
- **Joined against b on the share right:**
  - With the empty dictionary: 180 against 177 (3 and 0 asks right only in one, p = 0.25).
  - With ten terms: 174 against 177 (3 and 6, p = 0.51).
- **For comparison, the 18 December thread run** (joined with the line): 178 of 180, and 90 of 90 reply drafts.
  - This run's empty-dictionary result, 180, is 2 asks higher (p = 0.50).

**Finding, outside AC-14's criteria:** with ten dictionary terms, joined misses two Spanish thread
cases on all three runs. With the name alone, it gets both right on every run.
- `w-thr-es-18` expects `create_ticket`; joined answers instead.
- `w-thr-es-22` expects `add_tasks`; joined pastes it as dictation.
- Against joined with the empty dictionary, that is 6 asks and no gains (p = 0.031).
- b gets both cases right with either dictionary.
- The reply drafts are unaffected.

## Spend

| Run | Calls | USD at the catalogue's prices |
| --- | --- | --- |
| Outside a thread, joined | 1,323 asks | 0.5150 |
| Thread, empty dictionary, joined and b | 360 asks | 0.0846 |
| Thread, ten terms, joined and b | 360 asks | 0.0867 |
| **Total** | | **0.6863** |

- **What the price count includes:** list prices with no caching discount. Joined is priced at
  stage 3 alone; b's stage 2 is counted for each setup that uses it.
- **What it can miss:** requests cut off by the deadline and unbilled errors. This run had no
  failed or cut-off asks.
