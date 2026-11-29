# Speechmatics sessions at once: the failures, and the budgets before and after the fix

**Date:** 29 and 30 November 2026. **Machine:** MacBookPro18,3, Apple M1 Pro. **Network:** loopback
only (no provider is called). **Load:** busy (load average 7 to 16, other sessions building), so
compare medians.

## The failures (owner's history, counts only)

| Hour | Failed (`quota_exceeded`) | Pasted | Cancelled |
| --- | --- | --- | --- |
| 28 Nov 17h (about 30 test copies running) | 42 | 0 | 18 |
| 29 Nov 23h (speed test, installed app only) | 21 | 31 | 1 |

Speed test, by the outcome of the previous dictation and the time from its end to the next key-down:

| Previous | Gap | Failed | Pasted |
| --- | --- | --- | --- |
| pasted | under 3 s | 12 | 10 |
| pasted | over 3 s | 0 | 7 |
| failed | under 3 s | 8 | 13 |

Every failure ended about 0.3 s after key-down, at the session's start. Speechmatics' free plan
allows 2 realtime sessions at once (docs.speechmatics.com/speech-to-text/realtime/limits, checked
29 November 2026).

## Budgets, microseconds

`cargo test --release -p hyperme-providers --test speechmatics_latency -- --ignored --nocapture`:
the engine with the real Speechmatics client against a loopback server that answers at once, 300
dictations per run. Before is master at 4f442b4; after is this branch. Runs alternated, three
rounds each, plus one earlier run each.

| Run | Key-down to recording p50 / p90 / p99 | Release to text p50 / p90 / p99 |
| --- | --- | --- |
| before 0 | 29 / 78 / 1666 | 417 / 691 / 1842 |
| after 0 | 50 / 785 / 2928 | 370 / 832 / 3742 |
| before 1 | 44 / 431 / 2642 | 529 / 1233 / 2824 |
| after 1 | 47 / 936 / 2222 | 496 / 1402 / 3328 |
| before 2 | 57 / 1218 / 3277 | 666 / 1310 / 2425 |
| after 2 | 51 / 976 / 2545 | 516 / 1204 / 3756 |
| before 3 | 51 / 1027 / 2477 | 594 / 1340 / 2815 |
| after 3 | 47 / 796 / 3628 | 492 / 1279 / 4098 |

Medians are the same within noise. The fix does not touch key-down. At release it spawns the
close instead of dropping the socket, so cleanup does not wait for it. Budgets: 50 ms and 800 ms.

## Retry cost

A refused session is retried once after 1 s. The retry runs while the user is still speaking, so
it adds nothing at release for a dictation longer than about 1.3 s (the 1 s wait plus a 0.3 s
open). For a shorter one it adds the difference.
