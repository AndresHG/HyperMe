# Going back to an older HyperMe: lines to remove from config.toml

From [issue 327](https://github.com/AndresHG/HyperMe/issues/327) on, HyperMe keeps and ignores any key it does not know. The Setup check names those keys. So a newer build's settings never stop a build from 327 onwards.

Builds from before 327 stop at launch with "unknown field". That includes the 0.1 build installed on 29 November 2026. Before you open such a build, remove the lines below from `~/Library/Application Support/HyperMe/config.toml`. A 0.2 build writes them only when you change a setting or add one by hand, so your file may have some, all or none of them. Keep a copy of the file first.

| Where | Remove | There if you… |
| --- | --- | --- |
| `[dictation]` | the line `command_hotkey = …` | set a command key (Settings → Shortcuts, with the 0.2 preview on) or added one by hand |
| `[dictation]` | the line `sheet_hotkey = …` | changed the quick-sheet shortcut (Settings → Shortcuts, with the 0.2 preview on) or added one by hand |
| `[history]` | the lines `keep_chats = …`, `chats_retention_days = …` and `keep_usage = …` | changed Keep chats, how long chats are kept, or Keep usage stats (Settings → Privacy) |
| `[preview]` | the whole section: the `[preview]` line and `v0_2 = …` | turned on the 0.2 preview (Settings → Advanced) |
| `[commands]` | the whole section, with every `[[commands.keywords]]` and `[commands.day]` block under it, including `off = …` | chose a Voice commands model or turned a tool off (Settings → AI models → Voice commands, with the 0.2 preview on), or added command settings by hand |
| `[providers.<name>]` | `"commands"` from a provider's `roles`, and the line `tools = …` from its models | gave a provider of your own the commands role by hand |
| `[edit]` | the whole section | added voice-edit settings by hand (no Settings row yet) |
| `[answers]` | the whole section | added Chat answer settings by hand (no Settings row yet) |
| `[[connectors.accounts]]` | the lines `default_repo = …` and `repos = …` | set a GitHub account's repositories (Settings → Connectors → GitHub) |

Your dictation, speech, cleanup, history, timing, task, provider and connector settings stay as they are: the older build reads them.

One exception from 327 on: the `[connectors]` block stays strict, because saving a connector rewrites that whole block and would drop a line it does not know. A connector setting from a newer build stops an older one with "unknown field". Remove that line.

To check, open the older build. If it still stops, its message names the line it does not know: remove that line too.
