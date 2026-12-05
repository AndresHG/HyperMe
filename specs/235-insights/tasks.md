# Insights: slices

Each slice is one pull request, starts from failing tests that cite its `AC-n`, and passes fmt,
clippy and tests before it merges. Every surface sat behind the 0.2 preview switch until it was removed (#497,
4 December 2026). Issues are
linked in the table, in the 0.2 milestone.

| # | Slice | Proves | Size | Depends on |
| --- | --- | --- | --- | --- |
| 1 (#316) | Daily totals: the `usage_day` table written after each dictation, command and question on the history writer's task, kept after retention, Keep usage stats, Reset stats and Clear history, the one-time fill from history and Chat threads (fixes start at zero) | AC-1 to AC-5 | M | none (command and question counts fill in as spec 27 slice 9, #284, and Chat slice 1 land) |
| 2 (#317) | Reading: one `insights(range)` command with the streak, time saved (shared with the Home page's 40 wpm formula), speaking speed from 200 words, tasks from `day_log` | AC-6, AC-9 | S | 1 |
| 3 (#318) | The page: Insights sixth in the sidebar with ⌘6, the four tiles, the 26-week grid, the blocks (commands by the six outcomes, questions, tasks, fixes, top apps), click-through to Commands and Chat, empty lines, token colours only and no chart library | AC-6a, AC-7, AC-8 | M | 2 |
| 4 (#319) | Live check ([live-check.md](live-check.md)): Home's gzipped JavaScript growth and `footprint` with Home closed; numbers to `docs/results/` | AC-10 | S | 3 |

Slice 1 can start now; its click-through in slice 3 needs the Commands page (#231) and Chat
(spec 271, slice 5) to open, and falls back to the section without a filter until they exist.
