# What the check of Claude Code adds to the app (spec 507-check-it, R-28)

## Before the page

28 December 2026, a MacBook with Apple silicon, `cargo build --release --features custom-protocol`, two builds of the
same head without and with the check reachable from the app (the check, its model and tool server, `hyper`'s server part,
and `toml_edit` for the folders). Neither was opened. No network.

| The app's program | Without | With | Added |
| --- | --- | --- | --- |
| As a release ships it, with its symbols | 59,790,512 bytes | 61,011,840 bytes | **1,221,328 bytes (1.22 MB, 2.0%)** |
| Without its symbols | 44,071,896 bytes | 45,062,424 bytes | 990,528 bytes (0.99 MB, 2.2%) |
| Without its symbols, compressed (gzip) | 16,094,317 bytes | 16,511,235 bytes | 416,918 bytes (0.42 MB) |

The limit of R-28 was 1 MB, and what ships is over it. The coordinator raised it to 1.5 MB the same day. The page's own code,
the check's thread and its clean-up came after this measurement and are not in it.

## With everything in

The same day, machine and command, each build with its own pages: 767d3da, the last commit before the check, and 3a7a89e.

| The app's program | Without | With | Added |
| --- | --- | --- | --- |
| As a release ships it, with its symbols | 59,790,512 bytes | 61,523,392 bytes | **1,732,880 bytes (1.73 MB, 2.9%)** |
| Without its symbols | 44,071,904 bytes | 45,430,912 bytes | 1,359,008 bytes (1.36 MB, 3.1%) |
| Without its symbols, compressed (gzip) | 16,149,369 bytes | 16,682,235 bytes | 532,866 bytes (0.53 MB) |

Over the 1.5 MB, so it went back to the coordinator, who raised the limit to 1.8 MB. Of about 0.98 MB of new machine code the
check itself is about 0.36 MB, `tokio` 0.11, `toml_edit` 0.08 and `hyper` 0.07; the rest of what was added is mostly symbols and
the tables for unwinding. The parts are read from the names of the symbols, so they are rough: code made for two crates counts
for one. No single part brings it under 1.5 MB. Idle memory and CPU are not in this measurement (AC-17).

## On the last row, with the wait for the stores

The same day, machine and command: 767d3da again, and 83063fb, the last row with the change that keeps a dictation from
waiting behind a task that waits for a store.

| The app's program | Without | With | Added |
| --- | --- | --- | --- |
| As a release ships it, with its symbols | 59,790,512 bytes | 61,530,272 bytes | **1,739,760 bytes (1.74 MB, 2.9%)** |
| Without its symbols | 44,071,904 bytes | 45,431,984 bytes | 1,360,080 bytes (1.36 MB, 3.1%) |
| Without its symbols, compressed (gzip) | 16,149,378 bytes | 16,682,216 bytes | 532,838 bytes (0.53 MB) |

Within the limit of 1.8 MB. That is 6,880 bytes more than 3a7a89e, for everything the row took in since then.
