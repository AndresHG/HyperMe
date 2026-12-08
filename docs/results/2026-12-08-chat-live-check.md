# Chat live check (spec 271 slice 6, AC-13), 8 December 2026

[#315](https://github.com/AndresHG/hyperme/issues/315). The owner judged spoken questions "ok" on 7 December 2026. The numbers below are counts and times from his local trace store; no text was read.

**This rests on 7 spoken questions, not the 30 the check asked for.** The owner asked only 7 questions out loud between 3 and 7 December, so the times below are a small sample.

| Item | Value |
| --- | --- |
| Builds | the owner's installed builds, 3 to 7 December 2026 |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2, home network |
| Questions | 7 spoken questions, from `question` traces |

| Measure | Median | Slowest |
| --- | --- | --- |
| Question sent to the model, to its first word | 329 ms | 1,124 ms |

The two questions on 7 December ran on Claude Haiku 5.5 at low reasoning and took 906 and 1,124 ms; the earlier five took 138 to 591 ms. For key release to first word, add speech (median 153 ms, [#631](https://github.com/AndresHG/hyperme/issues/631)) and the routing step.

Idle memory with Chat on, the installed copy at 0f8f585 on 7 December, idle for 15 minutes: 29 MB footprint and 0% CPU, for the main process only, without WebKit helpers.
