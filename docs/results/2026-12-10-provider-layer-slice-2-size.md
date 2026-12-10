# Release binary size before and after provider layer slice 2 (R-72), 10 December 2026

Spec 560 slice 2 ([PR 635](https://github.com/AndresHG/hyperme/pull/635)) moved voice commands onto
the provider layer. Its follow-up ([#636](https://github.com/AndresHG/hyperme/issues/636), i8) asked
for the release binary size before and after.

**Result.** +112,368 bytes (+0.23%).

| Item | Value |
| --- | --- |
| Date | 2026-12-10 |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Toolchain | rustc 1.100.0 (0ef1bc386 2026-11-09) |
| Command | `CARGO_INCREMENTAL=0 cargo build --release -p hyperme-app`, each commit in a detached worktree with its own target folder |
| Measured | `target/release/hyperme`, `stat -f %z` |

| Build | Commit | Bytes |
| --- | --- | --- |
| before | 8ff12e9 (master before PR 635) | 49,567,088 |
| after | 2ed84ef (PR 635 merged) | 49,679,456 |

The after number is the same as PR 640's own measurement of 2ed84ef.
