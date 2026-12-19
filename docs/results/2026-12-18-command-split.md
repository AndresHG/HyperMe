# Command stages 2 and 3 in one call: the bigger case set

- Date: 18 December 2026, 13:57 to 20:05.
- Machine: MacBookPro18,3 on Wi-Fi.
- Tool: `spikes/flowbench --split` at commit b3fea92 (outside a thread, and the in-thread rows
  without the line). The "joined + thread line" rows ran from 3799f8d with one change not yet
  committed, committed unchanged as 82461df. The case files are `commands.json`, `routing.json` and `wide.json` (441 cases), and
  `thread.json` (60 cases).
- Analysis and method: `docs/research/2026-12-18-command-stage-split.md`.
- What "right" means: the expected tool, judged against Opus 5.5 labels. Stages 2+3 is the time
  from the words to the tool call.

## Outside a mail thread (441 cases x 3 runs)

| Setup | Reasoning | Right / 1,323 | Stages 2+3 p50 / p90 (ms) | Over 4 s | USD per command |
| --- | --- | --- | --- | --- | --- |
| Claude Haiku 5.5, joined | low | 1,241 | 1,270 / 2,028 | 3 | 0.00038 |
| Claude Haiku 5.5, separate | low | 1,238 | 1,866 / 2,661 | 19 | 0.000235 |
| GPT-6 Luna, joined | none | 1,226 | 1,212 / 1,641 | 5 | 0.000151 |
| GPT-6 Luna, separate | none | 1,205 | 2,042 / 3,732 | 124 | 0.000088 |

## In a mail thread (60 cases x 3 runs)

| Setup | Right / 180 | Reply drafts / 90 | Stages 2+3 p50 / p90 (ms) |
| --- | --- | --- | --- |
| Claude Haiku 5.5, joined | 153 | 63 | 1,299 / 2,096 |
| Claude Haiku 5.5, joined + thread line | 178 | 90 | 1,066 / 1,951 |
| Claude Haiku 5.5, separate | 177 | 87 | 626 / 2,319 |
| GPT-6 Luna, joined | 146 | 59 | 1,127 / 1,690 |
| GPT-6 Luna, joined + thread line | 160 | 85 | 877 / 1,204 |
| GPT-6 Luna, separate | 157 | 72 | 944 / 2,175 |
