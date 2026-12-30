# "Remind me" with the real model (spec 1291, AC-26): red

The 40 invented phrases of `spikes/flowbench/remind.json` and the 55 invented commands of `commands.json`, asked to
Claude Haiku 5.5 as the app asks it (one joined call, effort low), on 30 December 2026.

| Item | Value |
| --- | --- |
| Builds | before: 3c95e72, the commit before reminders by voice; after: 3bf0cca |
| Machine and network | MacBookPro18,3 (Apple M1 Pro, 16 GB, macOS 26.6.2), wired network |
| Requests | 5 rounds; each asks the commands to both builds and the reminders to the new one: 750 cases |
| Said at | Thursday 26 November 2026, 14:00, Madrid |
| Cost | USD 0.229, on Anthropic's own API |

The mark was fixed before the run: 38 of 40 reminders right (190 of 200 over five rounds), and no command that worked
gets worse.

| Set | Before | After | Mark |
| --- | --- | --- | --- |
| Reminders | not asked | **162 of 200** (33, 32, 32, 32, 33 of 40) | 190: **not met** |
| Usual commands | 273 of 275 | 273 of 275 | none worse: met |

No request went unanswered. One answer of the 475 to the new build took over the app's 4 seconds (5.1 s).

## What failed

All 38 misses are one thing. "Remind me of the budget in half an hour" means a to-do already on the list (R-41), and
the model called `add_tasks`, not `update_task`. The time was right in all 38, read from the saved answers. The person would have been reminded on
time, by a second to-do, and the first would have stayed where it was. It is 8 phrases of the 40, four in each language;
seven failed in all five rounds and one in three. The other 32 phrases were right every time.

The model cannot know what is on the list: it is never sent.

The two answers that missed, before and after, are to one phrase, "the blog post can't start until the design review is
finished", taken as a new to-do. `es-add-9` ("prepare the report and send it to the client") became one to-do or two
before, and always two after; its day was right in every round.

## What this does not show

- Groq's `gpt-oss-20b`, the free default, and OpenAI's models were not asked.
- Invented sentences, typed: no speech, and so no misheard words.
