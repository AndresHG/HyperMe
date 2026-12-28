# What the check of Claude Code adds to the app (spec 507-check-it, R-28)

28 December 2026, a MacBook with Apple silicon, `cargo build --release --features custom-protocol`, two builds of the
same head without and with the check reachable from the app (the check, its model and tool server, `hyper`'s server part,
and `toml_edit` for the folders). Neither was opened. No network.

| The app's program | Without | With | Added |
| --- | --- | --- | --- |
| As a release ships it, with its symbols | 59,790,512 bytes | 61,011,840 bytes | **1,221,328 bytes (1.22 MB, 2.0%)** |
| Without its symbols | 44,071,896 bytes | 45,062,424 bytes | 990,528 bytes (0.99 MB, 2.2%) |
| Without its symbols, compressed (gzip) | 16,094,317 bytes | 16,511,235 bytes | 416,918 bytes (0.42 MB) |

The limit of R-28 was 1 MB, and what ships is over it. The coordinator raised it to 1.5 MB the same day. The page's own code, the check's thread and its clean-up came after this
measurement and are not in it: it is measured again at the end.
