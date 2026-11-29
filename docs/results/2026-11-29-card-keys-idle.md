# Card keys: idle CPU with no card shown

**Date:** 29 November 2026. **Machine:** MacBookPro18,3, Apple M1 Pro, macOS 26.6.2. **Network:** not used.
**Builds:** release, `master` at the parent of the card keys commit ("before") and the card keys
branch ("after"), each run as a test copy from a temporary folder (its own `HyperMe Dev` data,
no window) beside the owner's running HyperMe, and stopped by its pid.

**Method:** 20 s after launch, `ps -o %cpu` every 10 s for 100 s; the app process only (WebKit
helpers are not its children and are not counted). `scripts/measure-idle.sh` refuses to run while
another HyperMe is running, so it was not used.

| Build | CPU % samples (10 s apart) | Resident memory at the end |
| --- | --- | --- |
| before | 0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0 | 37 984 KB |
| after | 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0 | 23 040 KB |

With no card shown no card-keys tap exists; the only new idle work is one timestamp stored per
key-down in the existing hotkey callback. The memory difference is within the run-to-run spread
of a freshly launched process and is not attributed to the change.
