# The black pill's timing (spec 1364, AC-13)

Date: 2026-12-29. Machine: Apple M1 Pro, macOS 26.6.2. Replay microphone, no network. One session, run to its end.

| Read | Black | Old pill | Limit | Result |
| --- | --- | --- | --- | --- |
| Key-down to the drawn pill, median | 16.6 ms | 17.4 ms | under 8.3 ms slower | passed (-0.8 ms; 95%: -2.3 to -0.3) |
| The same, 90th percentile | 23.1 ms | 21.4 ms | under 16.7 ms slower | passed (+1.6 ms; 95%: -0.9 to +2.6) |
| Memory at rest | 24.0 MB | 24.0 MB | at most 2 MB more | passed, both runs |
| CPU at rest | 0.010%, 0.020% | 0.010%, 0.020% | at most 0.10% | passed, both runs |
| CPU while listening | 1.099%, 1.049% | 1.264%, 1.263% | at most 1.0% | **missed by both pills; accepted by the owner for 0.4 on 29 December 2026** (section 7, rule 3) |
| Key-down to the drawn pill, own median | see below | see below | at most 87.0 ms | **not settled** |

- 87.0 ms: the replay microphone leaves out the real one's start. `recording` to the drawn pill took 14.9 ms with the black pill, which leaves 72.1 ms for a real key-down to `recording`.
- Late taps: 0 of 260 with the black pill, 0 of 220 with the old one.
- Three runs went over the load limit and were repeated once each, as rule 2 allows; every counted run was within it.
- The limit of 1.0% while listening does not change; [#1659](https://github.com/AndresHG/HyperMe/issues/1659) follows it up. What was accepted covers the pill's code as measured here: a later change to it is measured again.
- The spec quotes 0.683% while listening from the gate of 5 December. The gap is not explained.
