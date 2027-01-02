# Going back to an older HyperMe: lines to remove from config.toml

From [issue 327](https://github.com/AndresHG/HyperMe/issues/327) on, HyperMe keeps and ignores any key it does not know. The Setup check names those keys. So a newer build's settings never stop a build from 327 onwards.

Builds from before 327 stop at launch with "unknown field". That includes the 0.1 build installed on 29 November 2026. Before you open such a build, remove the lines below from `~/Library/Application Support/HyperMe/config.toml`. A 0.2 build writes them only when you change a setting or add one by hand, so your file may have some, all or none of them. Keep a copy of the file first.

| Where | Remove | There if you… |
| --- | --- | --- |
| `[dictation]` | the line `command_hotkey = …` | set a command key (Settings → Shortcuts) or added one by hand |
| `[dictation]` | the line `sheet_hotkey = …` | changed the quick-sheet shortcut (Settings → Shortcuts) or added one by hand |
| `[dictation]` | the line `built_in_mic_with_bluetooth = …` | turned "With Bluetooth headphones, listen with the Mac's microphone" off or on (Settings → General) or added it by hand |
| `[speech]` | the line `english_and_spanish_only = …` | turned "I dictate in English and Spanish" off or on (Settings → AI models → Speech to text) or added it by hand |
| `[history]` | the lines `keep_chats = …`, `chats_retention_days = …` and `keep_usage = …` | changed Keep chats, how long chats are kept, or Keep usage stats (Settings → Privacy) |
| `[preview]` | the whole section: the `[preview]` line, `v0_2 = …` and `v0_3 = …` | turned on the 0.2 preview (Settings → Advanced, until it was removed on 4 December 2026) or the 0.3 preview |
| `[commands]` | the whole section, with every `[[commands.keywords]]` and `[commands.day]` block under it, including `off = …` | turned a voice-commands tool off (Settings → AI models → Voice commands), or added command settings by hand |
| `[providers.<name>]` | `"commands"` or `"tasks"` from a provider's `roles`, and the lines `tools = …`, `reasoning = …` and `reasoning_off = …` from its models | gave a provider of your own the commands role by hand |
| `[models]` | the whole section: every `[models.default]`, `[models.commands]`, `[models.chat]` and `[models.email]` block. A build from spec 560 on moved your Voice commands and Chat models there and left the old lines in `[commands]` and `[answers]` commented out under a line naming where they went: remove the `# ` before them, or put back `config.toml.before-models`, the copy it kept | updated to a build with spec 560 (it moves them once), or set a task's model |
| `[alerts]` | the whole section: `todos = …`, `meetings = …` and `no_hour = …` | changed a row of Settings → General → Alerts |
| `[edit]` | the whole section | added voice-edit settings by hand (no Settings row yet) |
| `[answers]` | the whole section | added Chat answer settings by hand (no Settings row yet) |
| `[deep_runs]` | the whole section, with every `[[deep_runs.projects]]` block under it | turned on deep tasks by hand (no Settings row yet) |
| `[[connectors.accounts]]` | the lines `default_repo = …` and `repos = …` | set a GitHub account's repositories (Settings → Connectors → GitHub) |

Your dictation, speech, cleanup, history, timing, task, provider and connector settings stay as they are: the older build reads them.

One exception from 327 on: the `[connectors]` block stays strict, because saving a connector rewrites that whole block and would drop a line it does not know. A connector setting from a newer build stops an older one with "unknown field". Remove that line.

Hyper's own chats ([spec 922](../specs/922-hyper-agent/spec.md)) need no line removed, but an older build does not know their mark: it shows them as plain chats, so a follow-up there sends the answers, which may hold what was read from your calendar, to Chat's model. Delete those chats first if you do not want that.

To check, open the older build. If it still stops, its message names the line it does not know: remove that line too.
