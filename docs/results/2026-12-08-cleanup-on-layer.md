# Cleanup on the provider layer, before and after (spec 560 slice 3, AC-33), 8 December 2026

Spec 560, AC-33 ([#638](https://github.com/AndresHG/hyperme/issues/638)): cleanup before and after slice 3 (PR 640), which moved cleanup and voice edits onto the provider layer. Measured with the owner's yes for about 120 cleanup calls.

**Result.** Passes. Key release to cleaned text has a median of 396 ms before and 410 ms after (+3.5%). That is under the 5% limit and far under the 800 ms budget. Idle memory, idle CPU and binary size did not change in any way that matters.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-08, 00:17 to 00:28 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wired LAN (en13) |
| Commits | before 0f8f585 (the owner's installed build), after da10eef (master with PR 640) |
| Cleanup | Groq `openai/gpt-oss-20b`, reasoning low, deadline 1500 ms, no fallback provider: the owner's setup |
| Texts | `crates/hyperme-quality/sets/formatting`: 12 invented texts (5 es, 7 en); no one's audio or dictations |
| Tool | `hyperme-quality run --reuse-raw … --pace-ms 2500`, built at each commit; 5 rounds per build, with the order alternating each round |
| Spend | 120 cleanup calls, under 1 US cent |

The replay runs the app's own cleanup code and times the cleanup call alone. Speech is not part of slice 3. For key release to cleaned text, the speech median of the owner's daily use, 153 ms ([#631](https://github.com/AndresHG/hyperme/issues/631)), is added to the cleanup median.

## Cleanup time

| Build | Calls | Median ms | p90 ms | Slowest ms | First token median ms | Fallbacks to raw text |
| --- | --- | --- | --- | --- | --- | --- |
| before | 60 | 243 | 414 | 710 | 204 | 0 |
| after | 60 | 257 | 405 | 673 | 218 | 1 |

The fallback is one answer that ran past the 1500 ms deadline, so the raw text would have been pasted. One in 60 is within what Groq does on a slow moment. It is noted here so that a repeat shows up.

## Idle copy and binary

Each copy was started from a temporary folder, left idle for 60 s, then measured over 100 s, and stopped by its own pid. Memory and CPU are the main process alone (`footprint <pid>`, `top -pid <pid>`). WebKit helper processes are not counted, because the owner's installed copy was running and its helpers could not be told apart from the test copy's. So the two rows compare with each other, not with whole-app figures from `scripts/measure-idle.sh`.

| Build | Idle memory (footprint) | CPU over 100 s | Hyper's window | Binary |
| --- | --- | --- | --- | --- |
| before | 26 MB | 0.0% | 96 pt, on screen | 49.74 MB |
| after | 25 MB | 0.0% | 96 pt, on screen | 49.94 MB (+0.4%) |

The owner touched the Mac at the start of both idle runs. CPU read 0.0% both times, so neither run was repeated.
