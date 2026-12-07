# Stage 2 of voice commands: OpenAI Decisions against today's Groq step, 6 December 2026

Spec 567 (issue #567, PR 569), R-30 and AC-20. Numbers only: cases are named by id, never by
their words.

| Item | Value |
| --- | --- |
| Date | 2026-12-06, 03:12 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wi-Fi (en0) |
| Commit | 154be24 (branch `spec/decisions-choices`). The report says "with uncommitted changes": the only difference from the commit was an untracked shell history file, `spikes/flowbench/.histfile`, written by the terminal; no code, case or price file differed |
| Who ran it | The owner, in his own terminal, with his keys (README section 9b) |
| Command | `flowbench --stage2 groq:openai/gpt-oss-20b:low --stage2 openai-decisions:gpt-6-luna --stage2 openai:gpt-6-luna:none --runs 3 --pace-ms 3500` |
| Cases | 113 (`commands.json` and `routing.json`); 75 of them are left to stage 2 by the keywords (37 English, 38 Spanish), asked in all 3 runs; the other 38 only in run 1 |
| Rows offered | The owner's setup: tasks, ticket, event, mail, question, and dictation (0.3 preview on, GitHub, a calendar that may add events) |
| Scoring | By what the app would do: no single name, a refusal or a value outside the list is dictation; past 4 s is too long; 429, 5xx, timeouts and network failures asked again up to 3 times; accuracy on the pairs every classifier answered (all 263) |
| Connections | Warm: each classifier was asked one real question before the run. In the app only the cleanup host (Groq) is reliably warm (see "What the numbers do not show") |

## Results on the 75 cases left to stage 2, 3 runs (225 answers each)

| Classifier | Right | English | Spanish | Command as dictation | Dictation as command | Wrong row | Failed after retries | p50 / p90 ms | USD per 1,000 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Groq `openai/gpt-oss-20b`, low, words (today) | 200 | 98 / 111 | 102 / 114 | 3 | 11 | 11 | 0 | 309 / 427 | 0.028 |
| **OpenAI Decisions, `gpt-6-luna`** | **222** | **111 / 111** | **111 / 114** | **0** | **3** | **0** | **0** | **175 / 306** | **0.023** |
| OpenAI `gpt-6-luna`, words (reference) | 218 | 108 / 111 | 110 / 114 | 2 | 0 | 5 | 0 | 715 / 990 | 0.017 |

No request was rate limited, failed or had to be asked again. No answer passed the 4 s deadline.
Groq's 3 commands-as-dictation were answers that named no single row (`en-r-10`, all 3 runs).

### Run by run

| Classifier | Run 1 | Run 2 | Run 3 | Spread |
| --- | --- | --- | --- | --- |
| Groq, words | 65 / 75 | 67 / 75 | 68 / 75 | 3 |
| Decisions | 74 / 75 | 74 / 75 | 74 / 75 | 0 |
| Luna, words | 72 / 75 | 72 / 75 | 74 / 75 | 2 |

### All 113 cases, run 1 (secondary)

Groq 103, Decisions 110, Luna in words 110.

### Misses by case, routed, over the 3 runs

- Decisions: `es-dic-1`, dictation taken as a command, 3 of 3. Off the routed set: `es-chg-5`
  (command as dictation, once) and `es-ans-2` (wrong row, once).
- Groq: dictation as command `en-dic-1` ×3, `es-r-30` ×3, `en-r-27` ×2, `en-r-25`, `es-r-28`,
  `es-r-29`; wrong row `en-r-1` ×3, `es-r-1` ×3, `es-add-11` ×2, `en-add-4`, `es-r-3`, `es-r-27`;
  command as dictation `en-r-10` ×3 (no single name).
- Luna in words: wrong row `es-r-24` ×3, `en-r-19`, `en-add-5`; command as dictation `en-add-14`,
  `es-r-4`.

### Decisions' confidence on the routed cases

| Level | Answers at or above | Right among them |
| --- | --- | --- |
| 0.5 | 183 | 180 |
| 0.7 | 144 | 144 |
| 0.8 | 93 | 93 |
| 0.9 | 69 | 69 |

Mean 0.72 on right answers, 0.64 on misses. Every answer at 0.7 or above was right, but with 3
misses in all this is a direction, not a threshold (spec 567, R-12).

### The case set after this run

The task keywords added on master later on 6 December (issue 550: "don't let me forget", "que no
se me olvide", "como hecho", "off my list", "olvídate de lo de" and others) now decide six of the
cases above in stage 1: `en-r-2`, `en-r-11`, `es-r-2`, `es-r-10`, `es-r-13`, and `en-add-13` of
`commands.json` (now caught by "on my list"). In the app those commands no longer reach stage 2 at all. The five
`routing.json` cases were replaced by variants of the same kind, so the bench now has 74 routed
cases (36 English, 38 Spanish). The numbers in this file are from the 75 of the run, not rerun.
None of these six was missed by any classifier in the run (each was right on all its answers), so
the change touches neither side's misses.

## Verdict by R-30 (rule fixed before the run)

| Condition | Groq | Decisions | Met |
| --- | --- | --- | --- |
| No more commands routed to dictation | 3 | 0 | Yes |
| No more dictation routed to commands | 11 | 3 | Yes |
| No more failures after retries | 0 | 0 | Yes |
| No fewer right in English | 98 | 111 | Yes |
| No fewer right in Spanish | 102 | 111 | Yes |
| p50 at most 50 ms slower | 309 | 175 | Yes (134 ms faster) |
| p90 at most 100 ms slower | 427 | 306 | Yes (121 ms faster) |
| Wins: more than 50 ms faster at the median, or right on more cases than the largest spread (3) | | 134 ms faster; 22 more right | Yes, both |

**Decisions passes every condition and wins on both counts.**

## What the numbers do not show

- **Cold connections.** All three were timed on warm connections. In the app, Groq's host is
  warmed on every key-down for cleanup; OpenAI's would be opened only when the name is heard early
  (spec 567, R-19, built in slice 2). A cold request also pays the connection setup to OpenAI,
  which this run did not measure, so the 134 ms lead at the median may shrink, or be lost, on
  commands where the name is heard late. The accuracy lead does not depend on it. R-31's first
  week on the owner's copy counts the cold cases from his traces.
- **How often it matters.** The owner's traces (counts only) hold 14 voice commands, of which the
  keywords decided 13 and stage 2 one. The 75 cases are deliberately harder than his usual mix, so
  the switch changes few of his commands today.
- **`es-dic-1`.** Its words do not start with the name. In the app such words reach stage 2 only
  when the command key is held, when a command is meant, so this miss is unlikely in use; still,
  Decisions read that short casual Spanish line as a command every time, as Groq did with
  `en-dic-1`.
- **Where the gain comes from.** Luna asked in words is nearly as accurate (218) but slow (715 ms
  at the median); Decisions gets Luna's accuracy at less than a quarter of that time (OpenAI's "up
  to ten times" was about four times here) and faster than Groq. Output is free, so its cost is
  about the same as Groq's.
- **Not run.** Structured output on Groq (README 9b's second command); it informs spec 567's
  structured chooser, not this switch.

## Recommendation

Switch the owner's copy to Decisions for stage 2 (`[models.route]` on `openai`, `gpt-6-luna`)
when spec 567's slices land, after his yes to Q-1, which tells him that his words for these
commands would go to OpenAI instead of Groq and that OpenAI's pages don't say how long it keeps
them without zero data retention. Keep Groq as the shipped default for new users. Check the first
week from his traces (R-31); removing `[models.route]` goes back.
