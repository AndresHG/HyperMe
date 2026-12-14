# The stand-in Google connector in the E2E run: time and compile cost (spec 975, slice 3)

Measured 13 December 2026 (UTC) on GitHub-hosted `macos-26` runners (the `e2e.yml` job "End to end
(macos-26)"), loopback only for the app. Spec 975, section 8, rule 1: if the Google block passes 6
minutes, it moves to its own job behind a path filter.

## The E2E step (`scripts/rig-e2e.sh`)

| Run | Tests | Step time |
| --- | --- | --- |
| master 49169137832 | 5 | 41 s |
| master 49171685701 | 5 | 53 s |
| master 49174645057 | 5 | 53 s |
| PR 998 49178702363 (613532b) | 11, all ok | 70 s |

The five Google switch tests and the end check add about 20 to 30 s, including the packet capture's
3 s start and the end check's 2 s wait. The Google block is well under 6 minutes, so it stays in the
one E2E job (rule 1 does not apply).

## The rig build ("Build the rig build with the driver")

| Run | Build |
| --- | --- |
| master 49169137832 | 72 s |
| master 49171685701 | 160 s |
| master 49174645057 | 160 s |
| PR 998 49176655798 (fff8d38) | 149 s |
| PR 998 49178702363 (613532b) | 130 s |

`hyperme-standin` and rmcp's server half add no time that stands out from the cache's own spread
(72 to 160 s on master).
