# Command stages, 29 November 2026

Spec 27, slice 1 ([#276](https://github.com/AndresHG/hyperme/issues/276)): time stage 2 (the
classifier, on the cleanup model, C-8) and stage 3 (one tool call that fills the fields, C-3)
before building them, and check whether release to card can reach 1 s (AC-15, R-33).

**Result.** With the Luna-class default that C-3 names, AC-15 is **not reached**. OpenAI
`gpt-6-luna` takes 914 ms at the median for the tool call alone, so release to card is
1134 ms at the median when keywords pick the command and 1449 ms when the classifier runs too
(p90 1645 and 1948 ms; AC-15 asks for 1000 and 1500). The classifier is fast and was right on
all 60 calls (306 ms median). Groq `openai/gpt-oss-20b` as the stage 3 model does meet AC-15:
585 ms median when keywords decide, 881 ms with the classifier (p90 773 and 1085 ms). But it
returned an invalid tool call on 2 of 44 commands, both multi-task chains, which Groq refused
with HTTP 400. Haiku was not measured: there is no Anthropic key on this Mac.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-11-29, 13:10 to 13:20 CET (a 3-command smoke run at 13:09 is not counted) |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wi-Fi (en0) |
| Tool | `flowbench --commands` ([README, section 9](../../spikes/flowbench/README.md)) |
| Commands | 30 synthetic texts in [`commands.json`](../../spikes/flowbench/commands.json), 15 English and 15 Spanish: 10 add a task (4 chains of 2 or 3), 8 change a task, 6 questions (two "what's on today"), 4 GitHub tickets (2 with a selection as "this"), 2 that are plain dictation. Written for the bench; no one's audio or transcripts |
| Runs | 2, sequential, 1.5 s between commands; each connection warmed first, as the early connect of R-34 would |
| Stage 2 | Groq `openai/gpt-oss-20b`, `reasoning_effort` low, the owner's cleanup config. Fixed list of 5 command names, answer limited to one name, words between `<command>` tags |
| Stage 3 | One `/chat/completions` request, `tool_choice: required`, the command's tool plus `just_dictation`, today's date and time zone, the frontmost app, the dictionary line, the words (and selection) between tags. Timed from send to the full answer, not streamed |
| Speech (0.1) | Key release to final transcript from the owner's own trace store (spec 182): 35 dictations with Speechmatics `melia-1`, 27 to 29 November, numbers only. 193 / 309 / 567 ms (p50 / p90 / p95) |
| Cost | About 300 requests of under 1,000 tokens each; a few cents at most (not read back from the providers' billing) |

API shapes checked on 29 November 2026 against
[Groq tool use](https://console.groq.com/docs/tool-use),
[Groq reasoning](https://console.groq.com/docs/reasoning) and
[OpenAI function calling](https://developers.openai.com/api/docs/guides/function-calling).
Groq's gpt-oss models take `include_reasoning`, not `reasoning_format`, and do not support
parallel tool calls; Qwen needs `reasoning_format` parsed or hidden with tools. Model names
were checked against each key's `/models` list the same day.

## Stages

Milliseconds, nearest rank. "Fields" is a light check: the right tool, the number of tasks in a
chain, the change action, a non-empty ticket title. Whether the fields are right in full is the
owner's judgement in the quality harness (AC-14).

| Stage | Model | n | p50 | p90 | p95 | Right |
| --- | --- | --- | --- | --- | --- | --- |
| 2, classifier | Groq `openai/gpt-oss-20b`, effort low | 60 | 306 | 400 | 479 | 60/60 (en 30/30, es 30/30) |
| 3, fields | OpenAI `gpt-6-luna`, effort none | 44 | 914 | 1413 | 1607 | 44/44 tool and fields |
| 3, fields | OpenAI `gpt-5.4-nano`, effort none | 44 | 988 | 1858 | 2052 | 44/44 tool and fields |
| 3, fields | Groq `openai/gpt-oss-20b`, effort low | 42 of 44 | 356 | 515 | 523 | 42/42, **2 invalid calls** |
| 3, fields | Groq `qwen/qwen3.8-27b`, effort none | 42 of 44 | 482 | 831 | 1144 | 42/42, **2 invalid calls** |

- The slowest single stage 3 calls: `gpt-6-luna` 2970 ms, `gpt-5.4-nano` 2452 ms,
  `gpt-oss-20b` 581 ms, `qwen3.8-27b` 2457 ms. In the smoke run before, `gpt-6-luna` took 2474
  and 4579 ms on two of three commands.
- **Invalid calls.** Groq checks the tool call against the schema and answers HTTP 400
  `tool_use_failed` when it does not match. `gpt-oss-20b` failed on `es-add-5` (broken JSON)
  and `en-add-3` (two tasks as strings instead of objects); `qwen3.8-27b` failed on `en-add-4`
  and `en-add-3` (runaway output). All four were `add_tasks`, three of them chains. OpenAI's
  two models had none.
- The classifier was right on every command, including the two plain dictations and the
  Spanish task changes. In the smoke run it once read "pasa lo del seguro del coche al lunes"
  as adding a task, so 60/60 is not a promise for the owner's own samples (AC-14).

## Release to card

Speech plus the stages, each speech time paired with each command's stage times (the stages
are independent). Questions show their card (the route, R-18) after stage 2; the answer itself
is the Chat tab's model and is not timed here. AC-15 asks for p50 under 1000 ms and p90 under
1500 ms.

| Stage 3 model | Path | p50 | p90 | p95 | AC-15 |
| --- | --- | --- | --- | --- | --- |
| `gpt-6-luna` | speech + stage 3 (keywords decide) | 1134 | 1645 | 1849 | no |
| `gpt-6-luna` | speech + stage 2 + stage 3 | 1449 | 1948 | 2147 | no |
| `gpt-5.4-nano` | speech + stage 3 | 1195 | 2048 | 2350 | no |
| `gpt-5.4-nano` | speech + stage 2 + stage 3 | 1491 | 2365 | 2677 | no |
| `openai/gpt-oss-20b` (Groq) | speech + stage 3 | 585 | 773 | 888 | yes |
| `openai/gpt-oss-20b` (Groq) | speech + stage 2 + stage 3 | 881 | 1085 | 1171 | yes |
| `qwen/qwen3.8-27b` (Groq) | speech + stage 3 | 714 | 1275 | 1399 | yes |
| `qwen/qwen3.8-27b` (Groq) | speech + stage 2 + stage 3 | 1026 | 1561 | 1710 | no |
| (questions) | speech + stage 2 | 509 | 694 | 897 | yes |

The Groq rows leave out the 2 commands each model failed on; a failed call would need a second
request (about 350 ms more) or the R-23 card.

## What this means for the build

With the Commands model the spec names as default (Luna or Haiku class, C-3, R-25), the card
comes about 0.15 to 0.45 s too late at the median. The ways to 1 s that these numbers support,
for the owner to choose (not decided here):

1. **Groq `openai/gpt-oss-20b` as the default Commands model.** Meets AC-15 with room to spare,
   on the same warm host and key as cleanup. Costs: a schema refusal on about 1 in 20 commands
   in this set (all chains), which needs one retry of the model call (not of a write, so R-16
   still holds) or the best-guess card; and it is not the Luna or Haiku class the owner named.
2. **Luna for fields, and cut the time around it.** Stage 1 keywords decide most commands, so
   the classifier is skipped (saves about 300 ms, still 1134 ms median); stream the tool call and
   show the card as the title arrives; or start stage 3 speculatively on a partial transcript
   that starts with the name (R-34). None of these is measured yet, and Luna's own median of
   914 ms leaves almost nothing for speech.
3. **Measure Haiku.** Needs an Anthropic key on this Mac (`flowbench --commands --fields
   anthropic:<model>` is ready). Not run.
4. **Relax AC-15** for commands that leave the Mac (they wait for ↵ anyway) and keep 1 s for
   local task commands.

## Not measured

- Haiku-class models (no key), Cerebras, and streaming the tool call.
- The owner's own spoken commands: AC-14 and AC-15 proper need 30 to 40 of them on the owner's
  Mac (slice 10). These are synthetic texts, so the speech part comes from dictation traces.
- How often stage 1 keywords decide without the classifier. That table is slice 3.

## Decision

The owner chose option 1 (owner, 29 November 2026). Groq `openai/gpt-oss-20b` is the default
Commands model for stage 3. When it returns an invalid tool call, HyperMe retries the model call
once on its own; that is a model retry and never repeats a write. Luna- and Haiku-class models
stay selectable in Settings. Spec 27 (C-3, R-25) is amended in slice 4.
