# Command bench before and after spec 560 slice 2, 7 December 2026

Spec 560, AC-24 ([#585](https://github.com/AndresHG/hyperme/issues/585)): the voice-command bench before and after slice 2 (PR 635), which moved stage 3 onto the provider layer. Run with the owner's yes for two runs.

**Result.** The owner's model, Claude Haiku 5.5 at effort low, was 55 of 55 right before and 54 of 55 after. Its stage 3 median was 1345 ms before and 1182 ms after, and no case went over the deadline in either run. The one miss is within the noise of a single run (see [5 December](2026-12-05-command-models.md)).

The shipped default, Groq `openai/gpt-oss-20b` at low, has no fair before number. In the before run, 23 of its 55 cases hit Groq's free-plan rate limit (HTTP 429). The after run was paced 12 s per case to avoid this, and got 44 of 55 right, with 5 cases refused after two invalid tool calls.

A read of the slice 2 diff found no change in the request sent to Groq, or in how its answers are read, that could produce invalid calls. The one difference applies to arguments sent as a JSON object, which Groq does not send (#636). The Groq row is therefore a direction, not a verdict, until a paced before run exists.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-07, 23:24 and 23:27 CET |
| Machine | MacBookPro18,3, Apple M1 Pro, 16 GB, macOS 26.6.2 |
| Network | Wi-Fi (en0) |
| Commits | before 0f8f585 (installed build), after 2ed84ef (PR 635 merged) |
| Tool | `flowbench --commands --runs 1` ([README, section 9](../../spikes/flowbench/README.md)), built at each commit |
| Cases | 55 synthetic texts in [`commands.json`](../../spikes/flowbench/commands.json), 29 English and 26 Spanish; no one's audio or transcripts |
| Stage 2 | Groq `openai/gpt-oss-20b`, effort low |
| Stage 3 | Groq `openai/gpt-oss-20b` low (chat completions); Claude Haiku 5.5 low (Messages) |
| Pacing | before: none; after: 12 s between cases (`--pace-ms 12000`) |
| Spend | about 1.5 US cents for both runs |

## Results

| Run | Stage 3 model | Right | Wrong tool | Pasted as dictation | Invalid | Failed | Stage 3 p50 / p90 ms | Stages 1 to 3 p50 / p90 ms | Over deadline | USD per 1,000 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| before | Claude Haiku 5.5, low | 55/55 | 0 | 0 | 0 | 0 | 1345 / 2050 | 1345 / 2305 | 0 | 0.234 |
| after | Claude Haiku 5.5, low | 54/55 | 0 | 1 | 0 | 0 | 1182 / 1889 | 1203 / 2104 | 0 | 0.221 |
| before | Groq gpt-oss-20b, low | 30/55 | 0 | 0 | 1 | 23 (HTTP 429) | 233 / 503 | 335 / 690 | 0 | 0.080 |
| after | Groq gpt-oss-20b, low | 44/55 | 4 | 1 | 5 | 0 | 382 / 724 | 437 / 919 | 0 | 0.094 |

Right by language, after: Haiku 29/29 English and 25/26 Spanish; Groq 26/29 English and 18/26 Spanish.

## Next

- A paced before run of Groq alone, to settle whether its after numbers are noise. It costs under 1 US cent and needs the owner's yes.
- Have flowbench name the kind of refusal behind each "invalid call, twice", so a rerun shows the cause (#636).
