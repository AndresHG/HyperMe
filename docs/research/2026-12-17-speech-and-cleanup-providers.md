# Speech and cleanup providers: the full comparison, 17 and 18 December 2026

Theme A, thread 2. This report is meant to be read on its own. It answers three questions:

1. which speech provider turns his voice into text;
2. which model cleans that text up;
3. whether he needs a paid Groq plan.

The verdict comes first, then one table per question. Every table covers every candidate and
every measure, and each measure has a one-line meaning. Raw numbers are in
[the results](../results/2026-12-17-speech-and-cleanup-providers.md). This replaces the first
round of 17 December, which the owner found too thin ("una tabla con tres datos"). The update of
18 December adds Groq's 120b and Qwen on his real dictations, his 9 newest corrections, and keeps
the corrections he took from Wispr Flow out of the speech numbers (under "What was measured").

Labels:
- **[M]** measured here;
- **[V]** a vendor's own page or claim, read on 17 December 2026;
- **[I]** an independent third party;
- **[U]** unverified.

## Verdict

**The owner's decision on speech (17 December 2026):** AssemblyAI becomes a speech provider he can
select; the default stays Speechmatics for now, and he may switch his own copy later. His words:
"parece que funciona muy bien … que se pueda seleccionar … habilitémoslo". A separate thread builds
it. This overrules, for his own choice, the rule below that said stay: the default is unchanged,
so the rule still holds for everyone else.

The rules for each decision were written down before the runs (under "The decision rules").
Where a recommendation goes against them, the table says so, and the choice is the owner's.

| Decision | What the agreed rules say | Recommendation | The numbers that decide it | Confidence |
| --- | --- | --- | --- | --- |
| Speech | **Stay on Speechmatics.** AssemblyAI meets 3 of the 4 rules on the 57 clips: names, time (just: about 791 ms at p90 with 20b, estimated per clip) and limits (on a paid account). On his real dictations time is not met with either cleanup (842 ms with 20b, 939 ms with Qwen, same 42), so 2 of 4. It misses on the word error rate: its interval reaches 1.3 points worse, and the rule allows 1. | **The owner's call** (taken: AssemblyAI selectable, Speechmatics the default). | On his voice (93 clips), names right: **55 of 60 against 28 of 60** (+33 to +58 points). Word error rate: a tie, between 2.8 points better and 1.3 points worse. Final text with the same cleanup model: the edit count is a tie, and the blind judge prefers AssemblyAI. | **Rules: stay, on word errors alone. Names: clear gain. Everything else: a tie or just inside the budget.** |
| Cleanup | **Not a tie.** On his real dictations, Groq's `qwen3.8-27b` beats today's 20b on the blind judge (+0.3 to +0.8, 42 dictations; +0.2 to +0.8 without the Wispr-style corrections). So do 120b (+0.2 to +0.7) and Flash-Lite (+0.2 to +0.6, 27). Edits against his gold: a tie for all of them. The rule does not say what to do when the judge separates and the edit count ties; this report follows the judge, because the gold was made by editing 20b's own output. | **The owner's call: Qwen for quality, or 20b for time.** The agreed cleanup rule does not decide this case (it falls back to time only when quality is a tie, and here the judge separates). Against the 800 ms budget: on the same 42 real dictations, timed the evening of 18 December, Speechmatics + 20b comes to an estimated **481 / 770 ms** (p50 / p90, 4 of 42 over 800 ms) and Speechmatics + Qwen to **480 / 860 ms** (6 of 42 over), so on this run only 20b is under at p90. On the 57 clips the order was the other way (Qwen 656 against 20b 771 at p90), and the p90 difference here is −136 to +229 ms, so neither order is settled. The average difference per dictation is a tie (Qwen +31 ms, −17 to +80), and each model ran once, about 8 hours apart, so the 90 ms gap at p90 may be the network as much as the model. Qwen's gain is on the judge only. 120b is clearly over (737 / 1130 ms); Flash-Lite misses deadlines and is slow. | In the same judged pass: 20b 2.52, 120b 2.98, Qwen 3.07. The gain is in sentences (+0.3 to +1.0); faithfulness is a tie. On a paid Groq plan Qwen costs 0.74 against 0.11 USD per 1,000 dictations, under USD 2 a month on his busiest days; on the free plan both cost nothing. | **Likely on quality; time is close.** One judged pass (5 of 47 refused by the judge, so 42); one timed run of each model, at different hours; and Groq lists Qwen as a preview model, not a production one [V], so it could change or be withdrawn. Keep 20b in the catalogue as the way back. |
| Groq plan | Plan threshold: about 90 dictations a day | **Stay on the free plan** while one Groq model does only cleanup (each model has its own daily quota) | His busiest day had 86 dictations. 469 real cleanups with 20b had no refusal and 1 deadline miss; Qwen has no record in his real use yet. The cap of 100 a day per model is read from Groq's page, where its plan label is unclear [U]; on 18 December the guard read 93 and 94 requests left before the runs. | **Likely, with a thin margin** (86 against about 90). Revisit if commands or a second feature move to a Groq model. |

In plain words:

- **Speech, AssemblyAI.** Names on his word list come out right about twice as often.
  - The rules agreed beforehand say not to switch for that alone: its word error rate could be up
    to 1.3 points worse. Its time with today's cleanup is estimated just inside the budget.
  - On machine voices (a stress test, which decides nothing), Spanish commands that start with
    "Hyper" were pasted as text 1 time in 14 against 9 in 17. The 3 clips its free plan refused
    are not counted.
  - It is about 60 ms slower at the median and 110 ms slower for the slowest one dictation in ten.
    It also means building a provider.
  - Its free plan refuses a sixth new session within a minute, so it needs a paid account. By
    default it trains on the audio it receives, so that has to be switched off.
- **The cheap alternative: Speechmatics Enhanced with the word list.** Today's vendor, so no new
  provider to build. It got 57 of 60 names on his voice. The catches:
  - The language has to be fixed before he speaks, because Enhanced cannot both detect the
    language and take the list. So the app would need a language choice.
  - Its word error rate is worse: +0.2 to +3.6 points on his voice, and +1.4 to +5.8 on his real
    dictations.
  - It costs twice what Melia does.
  - It pasted 7 of 25 commands as text.
- **Cleanup.** Every cleanup model makes the text clearly better than no cleanup.
  - On his real dictations, Groq's Qwen beats today's 20b on the judge, mostly on sentences. On
    the same 42 dictations, today's 20b stays under the time budget (770 ms at p90 with
    Speechmatics) and Qwen goes over it (860 ms), though on average the two are a tie, and on
    the 57 clips Qwen was the faster one: the order flips between runs. 120b and Flash-Lite beat 20b too, but they are clearly too slow, and
    Flash-Lite misses too many deadlines.
  - On the wider set, the cheap models tie with each other.
  - Opus 5.5 is better than all of them, but it takes 2 to 6 seconds and costs about 35 times as
    much. It is a reference here, not a candidate.

Not finished yet, and why:

- **No measured run of a candidate pipeline end to end.** AssemblyAI + Qwen has no quality score,
  and its time is AssemblyAI's speech time plus Qwen's cleanup time on the same clips, measured
  apart.
- **Flash-Lite on the 30 new Spanish clips and his 20 newest dictations.** It hit the daily quota of
  his Gemini key.

## The decision rules

Written before the runs, as defaults the owner can overrule (study plan, quoted):

- **Speech.** "Switch from Speechmatics only if all of these hold:
  1. On his voice (79 clips), names right is better, with a paired 95% bootstrap interval that
     leaves out 0.
  2. WER is not worse by more than 1 point at the interval's upper end.
  3. The estimated p90 from key release to cleaned text stays at or under 800 ms with the
     chosen cleanup.
  4. No limit blocks normal back-to-back use. Otherwise stay, because a switch means building a
     provider."
  (For speech, his voice is now 93 clips: his 20 newest corrections were added and the 6 taken
  from Wispr Flow left out. For cleanup it is 99.)
- **Cleanup.** "If every interval against the incumbent crosses 0, the models are tied on quality.
  The choice then falls to deadline misses, p90 time, cost and limits, in that order." The primary
  measures are edits per 100 against his gold and the judge's overall score.
- **End to end.** The primary measure is edits per 100 against his gold on his voice. (The Holm
  correction for several primary measures changes nothing here: none of them separates the
  providers.)

How AssemblyAI does against each speech rule:

| Rule | Result |
| --- | --- |
| 1. Names right | **Met**: +33 to +58 points (93 clips) |
| 2. Word error rate | **Not met**: −2.8 to +1.3 on his 93 clips. The upper end is 1.3 points worse; the rule allows 1. On his read clips alone it is better (−5.9 to −0.9), but that subset was not chosen in advance. On his Spanish clips it is a tie (−2.3 to +3.0). With the 6 Wispr-style corrections counted, it would be −3.0 to +0.6 and pass; they are left out because their gold is not what he said. |
| 3. Time, p90 ≤ 800 ms with the chosen cleanup | **Met on the 57 clips only, just, on an estimate**: with today's 20b, 535 / 791 ms. This is AssemblyAI's speech time plus 20b's cleanup time on the same 57 clips, measured apart and added clip by clip, never run together. With Qwen it is 495 / 697 ms on the same 57 clips. On his 42 real dictations (longer) it is 537 / 842 ms with 20b and 558 / 939 ms with Qwen: neither meets this rule. |
| 4. Limits | **Met on a paid account** (100 to 200 new sessions a minute [V]). **Not met on the free one** (5 a minute, run B). |

## What was measured

| Set | Clips | Voice | Reference ("gold") text | Use |
| --- | --- | --- | --- | --- |
| p0 | 50 (25 es, 25 en) | his, reading set sentences | the sentences | **His voice, no bias**: the main test for speech |
| gt | 49 (33 es, 16 en; 20 added on 17 and 18 December: 19 Spanish and 1 unmarked). For speech, 43: the 6 below are their own group, gtw | his, real dictations from History | his own corrections | **His real use**, but biased toward today's pipeline (below) |
| es30 (new today) | 30 es | 8 macOS Spanish voices | invented texts | Spanish stress test: 10 "Hyper" commands, comma pauses, paragraph breaks |
| gen | 20 (10 es, 10 en) | macOS voices | invented "Hyper" commands | Commands stress test |
| long | 8 (4 es, 4 en) | macOS voices | invented 25–31 s dictations | Paragraph breaks |

- 157 clips in total, about 37 minutes. "His voice" means p0 and gt: 99 clips, 58 of them Spanish;
  93 (52 Spanish) for speech, without the Wispr-style corrections.
- Every decision quotes his voice. The machine-voice sets (58 clips, every name on the word list)
  are stress tests only, and never decide anything.
- **Paired block:** for 47 of the gt dictations, History kept the raw transcript that his app
  produced. Every cleanup model ran on exactly those 47 transcripts (Flash-Lite on 27), so today's `gpt-oss-20b`
  (what his app pasted) can be compared fairly without calling it again.

**Bias, stated plainly.** He made the gt gold by editing what Speechmatics + 20b had pasted
(9.6 character edits per 100 on average). Wording he left alone favours today's pipeline. So on
gt, the edit count favours 20b and Speechmatics; there, the blind judge is the measure that counts.

**Corrections taken from Wispr Flow.** For 6 of his newest corrections (all Spanish) he started
from the text Wispr Flow produced (owner, 17 December 2026). That text is a transcript plus a heavy
cleanup: it breaks the text into paragraphs and sometimes fixes words he misspoke, so it is not
what he said word for word. They were found by their paragraph breaks; one without breaks would be
missed. They are their own group (gtw):
- left out of every speech number (word errors and names), where they would punish a provider
  for writing what he said;
- kept in the cleanup and end-to-end numbers, where they favour models that rewrite more. The
  Qwen result on his real dictations holds without them (+0.2 to +0.8, 36 dictations).

## Every measure, in one line each

| Measure | What it means | A difference that matters |
| --- | --- | --- |
| **WER** (word error rate) | Words wrong against the gold text: wrong, missing or extra, divided by the number of gold words. Case, punctuation and filler words are ignored. 10% means about one word in ten. | About 1 point (one word per hundred) |
| **Names right** | Of the names and terms from his word list that appear in the gold text, how many the transcript has, spelled as on the list | Several names in fifty |
| **Wrong names** | A list word written where it was not said | Any |
| **"Hyper" kept** | For a dictation that starts with "Hyper", whether the transcript has "Hyper" in its first three words, which the router needs to treat it as a command | Any miss is a command pasted as text |
| **Routed / pasted as dictation** | The transcript put through the app's own dictionary, router and keyword stage: whether a command is recognised as one, or pasted as text (the worst miss) | Any |
| **Edits per 100** | Characters to change to turn the output into the gold text, per 100 gold characters. 0 means identical. | About 1 |
| **Judge overall, 1 to 5** | A blind judge (Claude Opus 5.5) reads the gold text and several anonymous outputs and scores how little he would have to fix before sending: 5 is as good as the gold, 3 is some fixing, 1 is a rewrite | About 0.3. The same text, scored twice, moves 0.2 on average. |
| **Judge faithful / sentences / paragraphs** | The same judge on meaning kept (nothing invented or dropped), full stops and commas where he meant them, and paragraph breaks | About 0.3 |
| **Answered or ran on** | The output is far longer than the gold. For a model, it answered or added text instead of cleaning; for the raw transcript (no cleanup), it only means the gold is much shorter | Any |
| **Clean** (judge) | The same judge on fillers, false starts and repeats removed | About 0.3 |
| **Fallback** | The cleanup missed the app's 1.5 s deadline (or failed), so the raw transcript was pasted | A few in a hundred |
| **p50 / p90** | The median time, and the time 9 dictations in 10 beat, from key release | About 50 ms |
| **Total time (estimated)** | Each clip's own speech time plus its own cleanup time, measured in separate runs and added clip by clip. Not a true end-to-end measurement. | Against the 800 ms budget |
| **Interval** | Paired 95% bootstrap: the same clips resampled 10,000 times; the range the true difference likely lies in. A range that crosses zero is a **tie**. | |

## Table 1: speech alone

Every clip of his voice without the Wispr-style corrections (p0 + gt, 93 clips: 52 es, 41 en) [M]. Each interval is the difference
from Speechmatics on the same clips.

| Provider | WER | WER vs today | Names right | Names vs today | Wrong names | Speech p50 / p90 ms | $/hour [V] | His month: typical / heavy [V×M] | Plan limit seen |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Speechmatics `melia-1`, today** (no list possible) | 11.1% | – | 28/60 | – | 2 | 148 / 220 | 0.40 | 2.72 / 7.74 | none |
| Speechmatics Enhanced, word list, language given | 13.0% | +0.2 to +3.6 (worse) | **57/60** | +37 to +62 | 3 | 190 / 259 | 0.80 | 5.44 / 15.48 | none |
| **AssemblyAI STT-3.7, word list** | **10.2%** | −2.8 to +1.3 (tie) | **55/60** | **+33 to +58** | **1** | 207 / 329 | 0.30, billed while the socket is open | 2.04 / 5.81 | **free plan: 5 new sessions a minute** |
| Soniox `stt-rt-v6`, word list, es+en strict | 11.1% | −2.0 to +1.9 (tie) | 50/60 | +23 to +51 | 4 | 272 / 330 | 0.12 | 0.82 / 2.33 | none |
| Soniox, no list | 11.9% | −1.2 to +2.6 (tie) | 32/60 | tie | 4 | – | 0.12 | 0.82 / 2.33 | none |
| Google `gemini-transcribe-live-1`, list | 11.9% (89 clips) | −0.8 to +2.8 (tie) | 50/60 | +24 to +51 | 2 | 474 / 657 (all clips) | about 0.38 | 2.58 / 7.36 | refused 4 of his clips (7 in all) for "high demand" |
| OpenAI `gpt-transcribe` (upload, not streamed) | 9.1% | **−3.9 to −0.3** | 38/60 | tie | 3 | 742 / 1584 (upload: not comparable) | 0.27 | 1.84 / 5.23 | none |
| Deepgram Nova-3 `multi`, list | 22.1% | +9.1 to +12.8 (worse) | 26/60 | tie | 1 | 140 / 227 (all clips) | 0.35 + 0.08 for the list | 2.90 / 8.26 | none |
| Deepgram, no list | 22.2% | +9.3 to +13.0 (worse) | 15/60 | worse | 1 | 138 / 203 (all clips) | 0.35 | 2.37 / 6.73 | none |

"His month" is in USD. Typical is 30 dictations a day at 27 s average, about 6.8 hours a month
(from History, counts only). Heavy is 86 a day, his busiest day so far, about 19.4 hours. The cost
is list price × audio hours: none of these vendors publishes a minimum per session [V], and the
vendors' own billing pages could not be read here (no logins). **Cost does not decide this:** every
option is under USD 8 a month in a typical month.

**The same, by subset** (WER, then names right):

| Provider | His read clips (p0, 50, no bias) | His real dictations (gt, 43 without Wispr-style, leans to today) | Spanish machine voices (es30, 30) | Command scripts (gen, 20) |
| --- | --- | --- | --- | --- |
| Speechmatics today | 12.3%, 15/30 | 10.5%, 13/30 | 8.5%, 31/49 | 18.0%, 22/34 |
| Speechmatics Enhanced + list | 10.8%, 30/30 | 14.1% (worse: +1.4 to +5.8), 27/30 | 4.0%, 39/49 | 10.4%, 27/34 |
| AssemblyAI | **9.0% (better: −5.9 to −0.9)**, 28/30 | 10.8% (tie), 27/30 | 3.9% (26 done: 4 refused), 43/43 | 2.7%, 33/34 |
| Soniox + list | 10.8% (tie), 23/30 | 11.3% (tie), 27/30 | 4.5% (better), 42/49 | 7.1%, 32/34 |
| Gemini | 11.8% (tie), 24/30 | 11.9% (39 clips, tie), 26/30 | not run | 4.9%, 29/34 |
| OpenAI upload | 7.2% (better), 18/30 | 10.1% (tie), 20/30 | not run | 12.0%, 21/34 |
| Deepgram + list | worse | worse | not run | worse |

Deepgram, Gemini and OpenAI were not run on es30, by the rule set in advance: only the top three
on his voice and today's provider go on. Gemini and OpenAI are close on accuracy but slow (Gemini)
or upload-only (OpenAI).

**Commands** (the app's own dictionary, router and keyword stage, no model called) [M]. There
are 25 clips whose gold text the app routes as a command: 24 machine voices and 1 of his. Read
these as counts.

| Provider | Commands transcribed | Routed as a command | Same keyword decision as the gold text | **Pasted as text** | of which Spanish |
| --- | --- | --- | --- | --- | --- |
| Speechmatics today | 25 | 15 | 14 | **10** | **9 of 17** |
| Speechmatics Enhanced + list | 25 | 18 | 14 | 7 | 6 of 17 |
| **AssemblyAI** | 22 (3 refused, free plan) | 20 | 20 | **2** | **1 of 14** |
| Soniox + list | 25 | 18 | 16 | 7 | 6 of 17 |
| Soniox, no list | 15 | 7 | 6 | 8 | – |
| Deepgram + list | 15 | 9 | 8 | 6 | – |
| Gemini | 15 | 12 | 12 | 3 | – |
| OpenAI upload | 15 | 6 | 6 | 9 | – |

(The last four did not run es30, so they have 15 commands each.)

**AssemblyAI's limit (run B)** [M]: 20 short sessions back to back, in one process.

- Both times, the first 5 within a minute passed and the rest were refused with "Too many
  concurrent sessions".
- Waiting for each session to close first did not help (6 passed instead of 10).
- So the cause is his free plan's limit of 5 new sessions a minute [V: AssemblyAI rate limits],
  not our tool. The error's wording is misleading. A paid account allows 100 to 200 a minute [V].
- The same limit refused 4 of the 30 Spanish clips, even with one clip per process and 3 s gaps.

## Table 2: cleanup alone

**2a. On the same input for every model:** Speechmatics transcripts of his voice (99 clips, the Wispr-style corrections included;
Flash-Lite on 79 and the Groq models on 57, below the table). Each interval is the judge's overall score against Luna on the
same clips [M].

| Cleanup model | Judge overall | vs Luna | Faithful | Sentences | Edits/100 vs gold | Answered or ran on | Fallbacks (missed 1.5 s) | Cleanup p50 / p90 ms | $ per 1,000 dictations [V] | His month: typical / heavy |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| None (raw transcript) | 2.74 | −0.6 to −0.3 (worse) | 3.35 | 3.53 | 10.5 | 1 | – | 0 | 0 | 0 |
| **`gpt-oss-20b` (Groq), today** | see 2b | – | – | – | – | – | 0/57 (first round); 1 of 469 in his real use | 323 / 596 (first round) | 0.11 | 0.10 / 0.28 |
| `gpt-oss-120b` (Groq) | 3.25 | tie | 3.51 | 4.19 | 11.4 | 1 | 3/57 | 430 / 892 | 0.21 | 0.19 / 0.54 |
| **`qwen3.8-27b` (Groq, preview), best on the judge** | 3.40 | tie | 3.53 | 4.44 | 11.6 | 1 | **0/57** (0/47 on his real dictations) | **246 / 481** | 0.74 | 0.67 / 1.91 |
| GPT-6 Luna (OpenAI) | 3.16 | – | 3.51 | 4.11 | 10.4 | 1 | 24/99 (second run 18/79) | 812 / 1504 | 0.09 | 0.08 / 0.24 |
| Haiku 5.5 (Anthropic) | 3.11 | tie | 3.37 | 4.10 | 16.9 | **3** | 7/99 (second run 2/79) | 779 / 1294 | 0.09 | 0.08 / 0.24 |
| Gemini 3.1 Flash-Lite (79 clips) | 3.30 | tie | 3.52 | 4.18 | 11.0 | 0 | 8/79 (second run 2/79) | 660 / 1451 | 0.26 | 0.23 / 0.67 |
| *Opus 5.5, reference* | *3.55* | *+0.2 to +0.6* | *3.68* | *4.34* | *9.7* | *1* | *0 (10 s deadline)* | *2675 / 5534* | *about 3.7* | *3.35 / 9.60* |

Notes on the table:
- Haiku's high edit count comes from 3 dictations it answered or ran on. It is one of the risks
  of Haiku.
- The Groq models ran on 57 of these clips. The first round used up the daily quota, and the
  clips Groq refused are left out, never counted as fallbacks.
- The cost assumes about 430 tokens in and 100 out per dictation; reasoning tokens would add a
  little for gpt-oss.

**2b. His 47 real dictations, paired with what his app pasted** (the fair test of today's 20b;
judged blind) [M]:

| Cleanup | Judge overall | vs today's 20b | Faithful | Sentences | Clean | Fallbacks |
| --- | --- | --- | --- | --- | --- | --- |
| None | 2.36 | −0.4 to −0.1 (worse) | 3.04 | 3.23 | 2.55 | – |
| **`gpt-oss-20b`, what his app pasted** | **2.57** | – | 3.00 | 3.40 | 2.85 | – |
| GPT-6 Luna | 2.66 (second run, 27 clips: 2.81) | tie (both runs) | 3.11 | 3.57 | 2.85 | 27/47 (second run 8/27) |
| Haiku 5.5 | 2.77 (second run, 27 clips: 2.74) | tie (both runs) | 2.98 | 3.81 | 3.13 | 6/47 (second run 1/27) |
| Gemini 3.1 Flash-Lite (27 clips; quota refused the other 20) | 2.93 | +0.2 to +0.6 | 3.04 | 4.22 | 3.48 | 4/27 |
| *Opus 5.5, reference* | *3.51* | *+0.7 to +1.2* | *3.53* | *4.38* | *3.66* | *0* |
| `gpt-oss-120b` (separate pass, 42) | 2.98 (20b: 2.52 in the same pass) | **+0.2 to +0.7** | 3.14 | 3.98 | 3.14 | 0/47 |
| **`qwen3.8-27b`** (separate pass, 42) | **3.07** (20b: 2.52 in the same pass) | **+0.3 to +0.8** | 3.17 | 3.98 | 3.17 | **0/47** |

Notes on the table:
- The scores are low for every model, because the raw transcripts of his real dictations already
  have names wrong, which no cleanup can fix. That is why speech matters more than cleanup.
- 120b and Qwen were judged on 18 December in a pass of their own, with 20b in the same prompts
  (and the Opus reference where it existed, 22 of the 42), so their intervals compare them with
  20b scored in that pass. The judge refused 5 of the 47 dictations in that pass; they are left out.
- Three cheap models beat 20b here: Qwen, 120b and Flash-Lite. Qwen comes closest to the time and
  deadline rules: 0 of 47 misses, cleanup p50 / p90 of 336 / 627 ms on these dictations, an
  estimated 466 / 824 ms in total with Speechmatics (just over). 120b took 602 / 957 ms, 737 / 1130
  in total. 20b, timed on the same 42 on the evening of 18 December (table below), took 316 / 604
  ms, 481 / 770 in total: under the budget, where Qwen is not (480 / 860 on the same 42). Flash-Lite is rejected on deadline misses (4 of 27),
  time (p90 1451 ms) and the free-tier quota and training terms of his Gemini key.
- Qwen's gain is in sentences (+0.3 to +1.0); faithful to what he said is a tie (−0.1 to +0.3). It
  won 18 dictations, lost 3 and tied 21; all 6 Wispr-style ones are among its wins, so without them
  the gain is smaller (+0.2 to +0.8, 36 dictations). Qwen ran once; there is no second run.
- On edits per 100, 20b leads here (9.9 against 10.8 for 120b and 10.7 for Qwen: both ties, −0.9 to
  +2.3 and −1.5 to +3.3). That is the bias of a gold text made by editing 20b's own output, so the
  judge is the measure here.

**Noise.** The same model on the same input, run twice:
- On the first 27 real dictations, Luna's judged score moved by 0.29, and its fallbacks went from
  16 to 8.
- On the 79 clips, Haiku's fallbacks went from 4 to 2 and Flash-Lite's from 8 to 2.

Differences of this size between models are not real. Fallbacks depend on the provider's load
at that moment: on his voice, Luna's fallbacks ranged from 24 of 99 (on Speechmatics text) to 44 of 99 (on Soniox
text).

**The judge checked.**
- A second judge, not a Claude model (GPT-6 Luna at effort medium, 40 clips, 17 pipelines), ranks
  the pipelines almost the same way as Opus: rank correlation 0.91 per output, 0.90 on the
  averages. It does not rate Haiku higher.
- Opus gives scores about 0.1 to 0.2 higher across the board.
- Each prompt showed at most 7 outputs, shuffled, with the raw Speechmatics text repeated in every
  prompt as an anchor. The anchor's own score moved 0.2 on average between prompts.

## Table 3: everything with everything (speech × cleanup, end to end)

His voice, 99 clips with the Wispr-style corrections (Flash-Lite 79) [M].

- **The primary measure agreed in advance, edits per 100 against his gold, is a tie** in every
  cleanup row. AssemblyAI against Speechmatics with the same cleanup:
  - Luna: 9.21 against 10.39 (−2.7 to +0.3);
  - Haiku: 15.11 against 16.89 (−12.2 to +8.5);
  - Flash-Lite: 10.00 against 11.01 (−2.8 to +0.6);
  - Opus reference: 8.60 against 9.70 (−2.7 to +0.3).
  - With no cleanup at all, AssemblyAI's raw text needs fewer edits than Speechmatics' (8.93
    against 10.51, −3.2 to −0.1).
- The judge's overall score, below, is the secondary measure. It does separate the providers. It
  is shown in full because two independent judges rank the pipelines almost the same way
  (rank correlation 0.91).
- Each interval below is "same cleanup, AssemblyAI or Soniox instead of Speechmatics".

| Speech → / Cleanup ↓ | Speechmatics (today) | AssemblyAI | vs Speechmatics | Soniox + list | vs Speechmatics |
| --- | --- | --- | --- | --- | --- |
| None | 2.74 | 3.42 | +0.5 to +0.9 | 2.89 | tie |
| GPT-6 Luna | 3.16 | **3.56** | **+0.2 to +0.6** | 3.22 | tie |
| Haiku 5.5 | 3.11 | **3.52** | **+0.1 to +0.7** | 3.44 | +0.1 to +0.6 |
| Gemini Flash-Lite (79 clips) | 3.30 | **3.66** | **+0.1 to +0.6** | 3.44 | tie |
| *Opus 5.5 reference* | *3.55* | *3.79* | *+0.0 to +0.5* | *3.68* | *tie* |
| `gpt-oss-120b` / `qwen3.8-27b` | 3.25 / 3.40 (57 clips) | not run (Groq quota) | | not run | |

**Spanish machine voices (es30)**, the same measure: AssemblyAI + Luna 3.92 against Speechmatics +
Luna 3.17 (+0.2 to +1.4). AssemblyAI + Haiku 3.92 against 3.33 (+0.0 to +1.2). Soniox + Luna
3.70 (+0.1 to +1.0).

**Time and cost per dictation**, his voice:
- The time is each clip's speech plus cleanup, added clip by clip. It is an estimate, measured on
  17 December over a home connection. Groq rows cover the 57 clips Groq did not refuse.
- The cost uses list prices and his 27 s average dictation.

| Pipeline | Total p50 / p90 ms | Clips over 800 ms | Fallbacks | USD per dictation | His month: typical |
| --- | --- | --- | --- | --- | --- |
| Speechmatics + none | 148 / 220 | 0/99 | – | 0.0030 | 2.72 |
| **Speechmatics + `gpt-oss-20b` (today)** | **470 / 771** | 6/57 | 0/57 (1 in 469 in his real use) | 0.0031 | 2.82 |
| **Speechmatics + `qwen3.8-27b`** | **429 / 656** | 4/57 | 0/57 (0/47 on his real dictations) | 0.0037 | 3.39 |
| Speechmatics + `gpt-oss-120b` | 574 / 1018 | 13/57 | 3/57 | 0.0032 | 2.91 |
| Speechmatics + Haiku | 959 / 1478 | 73/99 | 7/99 | 0.0031 | 2.80 |
| Speechmatics + Flash-Lite | 803 / 1581 | 41/79 | 8/79 | 0.0033 | 2.95 |
| Speechmatics + Luna | 1001 / 1689 | 66/99 | 24/99 | 0.0031 | 2.80 |
| AssemblyAI + none | 207 / 329 | 0/99 | – | 0.0023 | 2.04 |
| **AssemblyAI + `gpt-oss-20b`** | **535 / 791** (cleanup times from the Speechmatics run) | 6/57 | 0/57 | 0.0024 | 2.14 |
| AssemblyAI + `qwen3.8-27b` | 495 / 697 (same) | 4/57 | 0/57 | 0.0030 | 2.71 |
| AssemblyAI + `gpt-oss-120b` | 641 / 1112 (same) | 18/57 | 3/57 | 0.0025 | 2.23 |
| AssemblyAI + Haiku | 945 / 1468 | 74/99 | 6/99 | 0.0024 | 2.12 |
| AssemblyAI + Flash-Lite | 968 / 1736 | 50/79 | 24/79 | 0.0025 | 2.27 |
| AssemblyAI + Luna | 1475 / 1747 | 87/99 | 26/99 | 0.0024 | 2.12 |
| Soniox + Haiku | 1055 / 1625 | 91/99 | 6/99 | 0.0010 | 0.90 |
| Soniox + Luna | 1621 / 1816 | 93/99 | 44/99 | 0.0010 | 0.90 |

What the time table says:
- On the 57 clips, only a Groq cleanup (20b or Qwen) keeps a pipeline under the 800 ms budget at
  p90. On his 47 real dictations, which are longer, Speechmatics + Qwen is estimated at 466 / 824 ms
  and AssemblyAI + Qwen at 535 / 915 ms.
- Haiku, Luna and Flash-Lite are over it for most dictations, whatever the speech provider.
- Opus takes 2 to 6 s and is a reference only.

Same 42 real dictations, 20b against Qwen (estimated totals, speech and cleanup measured apart and
added per dictation; 20b ran at 22:20, Qwen at about 14:10, one run each):

| Pipeline | Cleanup p50 / p90 | Total p50 / p90 | Over 800 ms | Meets 800 ms at p90 |
| --- | --- | --- | --- | --- |
| Speechmatics + `gpt-oss-20b` (today) | 316 / 604 | **481 / 770** | 4/42 | yes |
| Speechmatics + `qwen3.8-27b` | 344 / 675 | 480 / 860 | 6/42 | no |
| AssemblyAI + `gpt-oss-20b` | 316 / 604 | 537 / 842 | 7/42 | no |
| AssemblyAI + `qwen3.8-27b` | 344 / 675 | 558 / 939 | 10/42 | no |

Per dictation, Qwen minus 20b: +31 ms on average (−17 to +80, 95% bootstrap), a tie; Qwen was
faster on 15 of 42. The p90 difference is −136 to +229 ms. No fallbacks for either. The 20b times come from a fresh run for timing, not from the app's own 20b output that the judge and the edit counts used.

## Plan limits and data use [V, read 17 December 2026]

| Vendor | Limit on his kind of plan | Seen here | Keeps or trains on his audio? |
| --- | --- | --- | --- |
| Speechmatics | Free 2 sessions at once, pay-as-you-go 50 | none | Realtime: not stored; training only if opted in (for a 33% discount) |
| AssemblyAI | Free 5 **new sessions a minute**, paid 100 (pricing page) or 200 (docs); no cap on sessions at once | refusals after 5 a minute (run B) | **Trains by default**; switch off under Data Controls. The free plan may not be allowed to opt out [V, support article, possibly old]. |
| Soniox | none stated | none | Not stored, never trains |
| Deepgram | 150 streams at once | none | **Trains by default** unless each request opts out |
| Google Gemini API | Free tier: tokens a minute; daily quotas shown in AI Studio | "high demand" refusals (speech); daily quota used up (Flash-Lite) | **Free tier: used to improve Google products, and humans may read it**; paid: not used |
| OpenAI | – | none | Not used for training; transcription has zero retention |
| Groq | 100 requests a day and 10 a minute per model (the page labels these Developer limits but they look like free-tier ones [U]) | quotas used up by the first round; the guard now refuses to start without a margin | – |

His clips have already gone to all of these under the approved plan of the first round. Before a
switch to AssemblyAI, the training setting is the first thing to turn off. His Gemini key looks
like a free-tier key (the quota error asks to check plan and billing) [U].

## Public benchmarks, next to ours

None of these measures his case: Spanish dictation, streamed, with a word list. The Spanish
numbers come from read speech or from vendors' own tests.

| Source, date, who | Language, method | Result for our candidates |
| --- | --- | --- |
| Open ASR Leaderboard paper v4, 30 March 2026, Hugging Face and academic co-authors [I] | Spanish, batch, read speech (FLEURS, MLS, CoVoST) | ElevenLabs Scribe v2 2.33, **AssemblyAI U3 Pro 2.34**, **Speechmatics Enhanced 2.78**, Voxtral 3.04, Whisper v3 3.65. Soniox, Deepgram, Gemini and OpenAI are not in it. |
| Artificial Analysis AA-WER v2.2, 2026 [I] | English only, batch, about 8 h | Scribe v3 1.87, MAI 1.88, Gemini Transcribe 2.14, **AssemblyAI 2.44**, **Soniox 2.86**, GPT Transcribe 3.25, **Speechmatics Melia 4.80**, Deepgram Nova-3 5.10 |
| AssemblyAI benchmarks, runs August to November 2026 [V, vendor claim] | Spanish FLEURS, streaming | Gemini Live 3.8, Scribe 3.9, AssemblyAI 4.0, GPT-4o 4.3, Soniox 4.5, Speechmatics Enhanced 4.7, Nova-3 6.7 (read from a partial page; approximate) |
| Soniox benchmarks, November 2026 [V, vendor claim] | English voice-agent clips, "semantic WER" | Soniox 0.74, AssemblyAI 0.89, Speechmatics 1.1, Nova-3 1.32, Gemini 1.93 |
| Wispr Canto-2 report, 23 November 2026 [V, Wispr's own data] | Spanish WER on Wispr's own dictations | Canto-2 5.9, Soniox 5.9, Nova-3 6.5, GPT Transcribe 7.5, AssemblyAI 8.6, Gemini Live 17.7 |
| Voice Arena dictation bench [I, a San Francisco startup] | US English, macOS apps end to end, 757 clips, scored as "zero edits needed" by 5 language models | **This is where Wispr Flow is listed as best**: #1 at 79.4% in Wispr's post of 12 November; now **#2 at 83.5%**, behind Speechify (85.5%). Soniox 77.7%, Gemini 75.8%. |

**Wispr Flow** is an app, not a speech service: it has no public API, so it cannot be one of his
choices. Its "best" ranking comes from Voice Arena, an English-only test of whole apps (speech and
cleanup together). Wispr's own Spanish table, on its own data, puts Soniox level with it and
AssemblyAI behind; our Spanish results disagree (AssemblyAI ahead). On his voice, our measurements
override every public table.

## Spent

| Item | USD |
| --- | --- |
| Paid speech and cleanup calls, both rounds and the 20 newest dictations (cap USD 5) | about 2.25 |
| Anthropic credits: judges | 2.52 on 17 December, 0.74 on 18 December, 0.95 in round 1 |
| Anthropic credits: Opus reference cleanup, 518 calls | estimated 2 to 4; the exact figure is on the Anthropic console |
| Anthropic credits, total | about 6 to 8, under the hard stop of 9 |

Of the paid calls, today's second judge (GPT-6 Luna) was USD 0.03 and the Groq guard used 2
requests on 17 December. On 18 December 120b and Qwen ran on the free Groq plan (47 requests each,
plus 4 for the guard), so they cost nothing. The paid figure is from list prices; the vendors' billing pages could not be read here.

## What the vendors say (field scan, 17 December 2026) [V]

### Speech: the three questions per provider

The owner's wish is a word list together with automatic language, limited to Spanish and English.

| Provider, model | Auto language | Limit to es + en | Word list with auto language | Streaming | $/hour | EU host |
| --- | --- | --- | --- | --- | --- | --- |
| Speechmatics `melia-1` (today) | yes | hints only | **no**: realtime `melia-1` rejects `additional_vocab` ("coming soon") | yes | 0.40 | yes |
| Speechmatics Enhanced | no, one language per session | n/a | yes, one language only | yes | 0.80 | yes |
| Deepgram Nova-3 `multi` | yes | no (hint) | **yes**, stated: `keyterm` works for monolingual and multilingual | yes | 0.35 + keyterms ~0.08 | yes |
| Soniox `stt-rt-v6` | yes | **yes**, `language_hints_strict` (best effort) | yes in practice (`context.terms`; measured below) | yes | 0.12 | yes |
| AssemblyAI STT-3.7 realtime | yes, code-switches | no (bias) | `keyterms_prompt` (100); with auto language not stated (measured below) | yes | 0.30, billed per second the session is open | yes |
| Google `gemini-transcribe-live-1` | yes | no (bias) | **yes**, the doc example pairs an empty language list with `customVocabulary` (1,000) | yes | ~0.38 (free tier exists) | not stated |
| OpenAI `gpt-transcribe` (upload) | yes | `languages` list | `keywords` and a prompt | no (upload) | 0.27 | no EU named |
| OpenAI `gpt-live-transcribe` | not stated | `languages` list | `keywords` | yes | 1.02 | no EU named |
| ElevenLabs Scribe v3 Live | multilingual mode | not stated | keyterms (100); with auto language not stated | yes | 0.22 + 0.05 | Enterprise only |
| Mistral Voxtral realtime 3 | yes | no | `context_bias`; with auto language not stated | yes | 0.48 | not stated |
| Microsoft Azure Speech | yes, from 4 to 10 candidates | **yes**, a fixed candidate set | phrase list (200), multilingual | yes | not read | yes |
| Microsoft MAI-Transcribe-2 streaming | yes | not stated | no biasing in streaming | yes | not read | not stated |
| Google Chirp 3 | yes (`auto`) | yes, a language set | PhraseSet | yes | ~0.96 | yes |
| Gladia Solaria-3 | yes | expected languages | custom vocabulary | yes | not read | yes |
| xAI Grok Voice Transcribe 2 | not stated | not stated | 100 terms | yes | 0.20 | not stated |
| Cartesia `ink-preview` | not stated | not stated | 500 keyterms | yes | not read | not stated |
| Groq Whisper | yes | no | prompt (224 tokens) | no | 0.04 to 0.11 | not stated |

Measured here: the first seven rows (Speechmatics `melia-1`, Deepgram, Soniox, AssemblyAI,
Gemini, OpenAI upload). The rest have no key here and nothing was signed up for: they are
candidates only.

### Cleanup: fast models

| Model | Host | $/M tokens in / out | Reasoning fully off? |
| --- | --- | --- | --- |
| `openai/gpt-oss-20b` (today) | Groq | 0.17 / 0.36 (the app's catalogue says 0.075 / 0.30: #1032) | no, `low` is the least |
| `openai/gpt-oss-120b` | Groq | 0.33 / 0.71 | no, `low` is the least |
| `qwen/qwen3.8-27b` (preview) | Groq | 0.80 / 4.00 | yes, `none` |
| `gpt-oss-120b` | Cerebras | 0.35 / 0.75 | not stated |
| `qwen-3.8-27b` | Cerebras | 0.99 / 1.49 | yes |
| `claude-haiku-5-5` | Anthropic | 0.10 / 0.50 | yes, thinking disabled |
| `gpt-6-luna` | OpenAI | 0.10 / 0.50 | yes, `none` |
| `gemini-3.1-flash-lite` | Google | 0.25 / 1.50 | no, `minimal` is the least |

Cerebras has no key here: listed, not measured.

## How to rerun it

All under `spikes/flowbench` and `crates/hyperme-quality`. Every tool prints numbers only, never
a text.

- `flowbench --samples-dir DIR --no-cleanup --speech-json FILE`: speech only, one line per clip.
  `--assemblyai-wait-close` waits for each AssemblyAI session to close (run B).
- `flowbench --score-speech FILE`, `--score-cleanup FILE` and `--score-routing FILE` (new: the
  app's own dictionary, router and keyword stage, no model called). `--per-clip FILE` writes each
  clip's counts for the paired statistics.
- `hyperme-quality run --reuse-raw FILE --pasted FILE`: a cleanup replay on saved transcripts.
- `judge/cleanup_judge.py`: the blind judge, with `--max-per-prompt`, `--anchor`, and
  `--judge openai:MODEL` for a second judge.
- `judge/stats.py`: the paired bootstrap intervals.
- `judge/times.py`: the time estimate, clip by clip.
- `judge/positions.py`: commas turned into full stops, and paragraph breaks, by position.
- `judge/groq_guard.sh`: refuses `gpt-oss-20b`, and runs a Groq batch only if the day's quota
  leaves 40 requests to spare.

The study plan, and its answers to an analyst pass and the project's critic gate, were agreed
before the runs. Recordings, transcripts and outputs stay on the owner's Mac, outside the
repository.

## Sources

All opened on 17 December 2026 unless marked otherwise.

Speech, vendor pages:

- Speechmatics: [models](https://docs.speechmatics.com/speech-to-text/models),
  [languages](https://docs.speechmatics.com/speech-to-text/languages),
  [custom dictionary](https://docs.speechmatics.com/speech-to-text/features/custom-dictionary)
  (realtime `melia-1` rejects `additional_vocab`), [pricing](https://www.speechmatics.com/pricing).
- Deepgram: [keyterm prompting](https://developers.deepgram.com/docs/keyterm),
  [multilingual code-switching](https://developers.deepgram.com/docs/multilingual-code-switching),
  [streaming reference](https://developers.deepgram.com/reference/speech-to-text/listen-streaming),
  [regional endpoints](https://developers.deepgram.com/reference/regional-endpoints),
  [pricing](https://deepgram.com/pricing).
- Soniox: [models](https://docs.soniox.com/stt/models),
  [language hints](https://docs.soniox.com/stt/concepts/language-hints),
  [language restrictions](https://docs.soniox.com/stt/concepts/language-restrictions),
  [context](https://docs.soniox.com/stt/concepts/context),
  [data residency](https://docs.soniox.com/stt/data-residency),
  [pricing](https://soniox.com/pricing).
- AssemblyAI: [streaming WebSocket spec](https://assemblyai.com/docs/streaming/api-spec/streaming-websocket.md),
  [keyterms prompting](https://www.assemblyai.com/docs/streaming/keyterms-prompting),
  [endpoints and data zones](https://assemblyai.com/docs/streaming/endpoints-and-data-zones.md),
  [session errors](https://assemblyai.com/docs/streaming/common-session-errors-and-closures.md),
  [Dictation API](https://www.assemblyai.com/docs/dictation), [pricing](https://www.assemblyai.com/pricing).
- Google: [live transcription](https://aistudio.google.com/docs/live-api/live-transcribe),
  [pricing](https://aistudio.google.com/docs/pricing),
  [Chirp 3](https://docs.cloud.google.com/speech-to-text/v2/docs/chirp_3-model).
- OpenAI: [speech to text](https://developers.openai.com/api/docs/guides/speech-to-text),
  [realtime transcription](https://developers.openai.com/api/docs/guides/realtime-transcription),
  [gpt-transcribe](https://developers.openai.com/api/docs/models/gpt-transcribe),
  [gpt-live-transcribe](https://developers.openai.com/api/docs/models/gpt-live-transcribe),
  [pricing](https://developers.openai.com/api/docs/pricing).
- ElevenLabs: [speech to text](https://elevenlabs.io/docs/capabilities/speech-to-text),
  [realtime reference](https://elevenlabs.io/docs/api-reference/speech-to-text/v-1-speech-to-text-realtime),
  [data residency](https://elevenlabs.io/docs/overview/administration/data-residency),
  [API pricing](https://elevenlabs.io/pricing/api).
- Mistral: [realtime transcription](https://docs.mistral.ai/studio/audio/speech-to-text/transcribe-in-realtime),
  [context bias](https://docs.mistral.ai/studio/audio/speech-to-text/bias-context-and-vocabulary),
  [Voxtral realtime 3](https://docs.mistral.ai/models/voxtral-mini-transcribe-realtime-3-0).
- Microsoft: [language identification](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-identification),
  [phrase lists](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/improve-accuracy-phrase-list),
  [MAI-Transcribe](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/mai-transcribe),
  [pricing](https://azure.microsoft.com/en-us/pricing/details/speech/).
- Gladia: [custom vocabulary](https://docs.gladia.io/chapters/audio-intelligence/custom-vocabulary),
  [pricing](https://www.gladia.io/pricing).
- xAI: [Grok Voice Transcribe 2](https://grok.com/news/grok-voice-transcribe-2).
- Cartesia: [STT models](https://docs.cartesia.ai/build-with-cartesia/stt-models), [pricing](https://cartesia.ai/pricing).
- NVIDIA: [NIM ASR](https://docs.nvidia.com/nim/speech/latest/asr/index.html).
- Groq: [speech to text](https://console.groq.com/docs/speech-to-text).

Public benchmarks:

- Open ASR Leaderboard paper, [arXiv 2510.06961 v4](https://arxiv.org/html/2510.06961v4)
  (version of 27 March 2026). The live leaderboard
  ([Hugging Face space](https://huggingface.co/spaces/hf-audio/open_asr_leaderboard)) did not load
  as text on 17 December, so its current table is unverified.
- [Artificial Analysis, speech to text](https://artificialanalysis.ai/speech-to-text): the page
  shows no date for its run.

Cleanup models:

- Groq: [models and prices](https://console.groq.com/docs/models),
  [reasoning](https://console.groq.com/docs/reasoning),
  [gpt-oss-120b](https://console.groq.com/docs/model/openai/gpt-oss-120b).
- Cerebras: [models](https://inference-docs.cerebras.ai/models/overview),
  [pricing](https://www.cerebras.ai/pricing).
- OpenAI: [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna),
  [pricing](https://developers.openai.com/api/docs/pricing).
- Google: [models](https://aistudio.google.com/docs/models),
  [thinking](https://aistudio.google.com/docs/thinking), [pricing](https://aistudio.google.com/docs/pricing).
- Anthropic: model ids, prices and thinking rules from the Claude API reference bundled with
  Claude Code (models table cached 3 November 2026): Haiku 5.5 $0.10 / $0.50, Opus 5.5 $4 / $20
  per million tokens. [U]: an older reference, not a page opened on 17 December.
- Third-party speed figures: Artificial Analysis model pages for
  [gpt-oss-20b](https://artificialanalysis.ai/models/gpt-oss-20b/providers),
  [gpt-oss-120b](https://artificialanalysis.ai/models/gpt-oss-120b/providers),
  [Haiku 5.5](https://artificialanalysis.ai/models/claude-haiku-5-5),
  [GPT-6 Luna](https://artificialanalysis.ai/models/gpt-6-luna) [U].

Added in the second round (all opened on 17 December 2026):

- Prices, limits and data use: [Speechmatics pricing](https://www.speechmatics.com/pricing),
  [Speechmatics realtime limits](https://docs.speechmatics.com/speech-to-text/realtime/limits),
  [Speechmatics security](https://docs.speechmatics.com/administration/security-and-compliance),
  [AssemblyAI pricing](https://www.assemblyai.com/pricing),
  [AssemblyAI streaming rate limits](https://www.assemblyai.com/docs/streaming/rate-limits),
  [AssemblyAI data retention and training](https://www.assemblyai.com/docs/data-retention-and-model-training),
  [Soniox pricing](https://soniox.com/pricing), [Soniox security](https://soniox.com/docs/security-and-privacy),
  [Deepgram pricing](https://deepgram.com/pricing),
  [Deepgram data](https://developers.deepgram.com/trust-security/your-data),
  [Gemini pricing](https://aistudio.google.com/docs/pricing),
  [Gemini rate limits](https://aistudio.google.com/docs/rate-limits),
  [Gemini terms](https://aistudio.google.com/docs/terms),
  [OpenAI pricing](https://developers.openai.com/api/docs/pricing),
  [OpenAI data](https://developers.openai.com/api/docs/guides/your-data),
  [Groq rate limits](https://console.groq.com/docs/rate-limits),
  [Anthropic pricing](https://platform.claude.com/docs/en/about-claude/pricing).
- Benchmarks: [Artificial Analysis methodology](https://artificialanalysis.ai/speech-to-text/methodology),
  [AssemblyAI benchmarks](https://www.assemblyai.com/benchmarks) (vendor),
  [Soniox benchmarks](https://soniox.com/benchmarks) (vendor),
  [Voice Arena dictation bench](https://voicearena.com/dictation-bench),
  [Wispr on Voice Arena](https://wisprflow.ai/research/voice-arena) (vendor),
  [Wispr Canto-2](https://wisprflow.ai/canto-2) (vendor),
  [Willow benchmark](https://willowvoice.com/blog/dictation-accuracy-zero-edit-rate-benchmark) (competitor),
  [Superwhisper benchmarks](https://superwhisper.com/benchmarks) (competitor).
