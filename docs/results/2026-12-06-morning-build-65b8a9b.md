# Morning build 65b8a9b: idle budget and the slice 1a migration, 2026-12-06

| Item | Value |
| --- | --- |
| Date | 2026-12-06, 05:20–05:31 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Build | 65b8a9b, release, `--features custom-protocol`, signed with Team ID (no keychain dialog) |
| Copy | unattended test copy from `$TMPDIR`, its own `HyperMe Dev` data folder; the installed app kept running |
| Load average at start | about 4 (other sessions' work on the same Mac) |

`scripts/measure-idle.sh` refuses to run while the installed app is running (it cannot tell the WebKit
helpers apart), so the copy was measured directly. The helpers were the WebKit processes that
appeared after the launch. All samples were taken after 120 s idle.

## Idle memory (physical footprint)

| Process | Footprint |
| --- | --- |
| hyperme | 23 MB |
| WebKit GPU | 11 MB |
| WebKit Networking | 6.5 MB |
| WebKit WebContent | 15 MB |
| **Total** | **55 MB** (budget: under 100 MB) |

## Idle CPU

0.0% in each of the four processes at the end. The sum over app and helpers, sampled every 10 s for
5 min in an earlier run of the same build, was between 0 and 0.7%. Budget: near 0%.

## Slice 1a migration (spec 560) on the copy's own config

- The old-style `[commands]` section (provider `anthropic-messages`, model `claude-haiku-5-5`, effort
  `low`) moved to `[models.commands]` (provider `anthropic`, model `claude-haiku-5-5`, reasoning
  `low`). The old lines were kept as comments under "# Moved to [models.commands] by HyperMe (spec 560)."
- The copy's `[answers]` section moved to `[models.default]`.
- `config.toml.before-models` was left next to it.
- One line was logged: "config.toml: moved … to [models] (spec 560); the old file is kept as
  config.toml.before-models".
- No keychain dialog appeared.
