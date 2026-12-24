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
dictations per run. Before is master at 4f442b4; after is this branch (the first version of the
fix, with the 1 s busy retry since removed; the retry is not on this path). The two builds stand
on different base commits, and the Mac was loaded, so these runs show only that nothing got
worse, not a precise difference. Runs alternated, three rounds each, plus one earlier run each.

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

## Tests that fail before the fix

`tests/speechmatics_quota.rs` was first run against master's client (4f442b4), with only the
new `ErrorKind::Busy` variant added so it compiles: all five tests failed (busy reported as
`Other`, finished, cancelled and half-open sessions all still holding their place). The busy
fallback test failed with the 1 s retry in place (the fallback waited 1 s). The early-refusal
test read 0 of 200 refusals as busy on master's client, and 145 to 186 of 200 with the fix; the
rest were put down to the kernel throwing the refusal away unread. Corrected on 23 December 2026
(#810): the test's own server had not sent them yet when it reset the connection. Sent at once,
200 of 200 read as busy.

## Live, on the owner's key (free plan), 30 November 2026

`crates/hyperme-providers/tests/speechmatics_live.rs`, run by hand with the key from the keychain
(never printed), silence only.

**Probe** (`probe_how_long_a_closed_session_is_counted`): one 1.5 s session. `EndOfTranscript`
came 45 ms after the forced end of utterance, and the close handshake finished 1 ms later. Then
Speechmatics' own counter (`Info` `concurrent_session_usage`, sent after each handshake) was read
every 0.9 s:

| Time after the close | What the probe got |
| --- | --- |
| 0.9 s | usage 2 of 2 (the closed session, plus the probe itself) |
| 1.8 to 8.1 s | `quota_exceeded` at the handshake, before any StartRecognition |
| 9.0 s | usage 2 of 2 (a place came free) |
| then | one place every ~10 s |

So:
- A bare WebSocket connection takes a place, even without StartRecognition.
- A place stays taken for about 10 s after its connection opens, however quickly and cleanly it
  closes. `last_updated` advances on a ~10 s cycle.
- A refused handshake takes no place.

**Dictations a moment apart** (`dictations_and_cancels_a_moment_apart_all_open_at_once`): 18
dictations and cancels, ~2.4 to 2.9 s apart, with this branch's client. 9 failed with "Speechmatics
is busy", in a pattern of two through, two refused. So on the free plan, at most about 2
dictations get through per 10 s, whatever the client does.

## Reading

- The clean close is right (the session ends at Speechmatics 45 ms after the text), but it does
  not shorten Speechmatics' ~10 s hold. On the free plan, the cause of the speed test's failures
  is the plan's 2 places, held about 10 s each.
- The owner chose to move to a plan with more places (Pro: 50) rather than have the app keep
  retrying (30 November 2026). The live test above is the check after the upgrade: it should
  then show 0 failed and no open over 1 s.
- The 1 s retry of the first version is gone (review of PR 367): with a place held ~10 s, a
  retry a second later almost never helps (the live run above had it, and still lost 9 of 18),
  and it only delayed the speech fallback. A busy refusal now goes to the fallback at once, or
  ends the dictation with Retry, the audio kept.

## Not solved

- A tap or Esc still takes one of the free plan's 2 places for about 10 s. The connection opens
  at key-down, so that recording starts within budget, and a bare handshake counts. Delaying the
  open would cost key-down latency, so it stays. On the free plan, a cancelled dictation followed
  at once by two more can meet "busy". Issue #368.
