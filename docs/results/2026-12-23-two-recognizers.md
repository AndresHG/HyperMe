# Several of Apple's recognizers at once, 23 December 2026

Test T-1 of the [meetings research](../research/2026-12-23-meetings-0-4.md): can macOS 26 transcribe both sides of a call
live? Apple says it "normally limits simultaneous analyses to a conservative number" and does not publish the number.

**Result, for Spanish, English and both together, on this Mac.** Yes. Two and three recognizers ran at the same time, live, with no error, the same
accuracy as one alone and the same delay. We did not find the limit: 24 at once also ran, for 40 s, same language, one program. The first grey words come about 0.6 s after
they are said, but only with Apple's "fast results" option; without it they come in blocks, up to 11 s late in Spanish and 4 s in English. **Final text is slow in Spanish**: a middle value of
6 s when people take turns, and up to a minute when someone talks without a pause. In English it is about 3 s, and 6 to 8 s at the 95th percentile, with the same option.

The night runs were Spanish only. The owner allowed Apple's English model in the morning, and the English half is in
["English, and both languages"](#english-and-both-languages-the-morning-run). There, reading 30 seconds of sound in both languages told Spanish from English
16 times out of 16, on clean voices reading two texts per language, sometimes by a small margin.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-23, 02:15 to 04:07, Madrid (Spanish); 09:31 to 10:43 (English and both). The figures up to "After the call" are from the night |
| Machine | MacBook Pro M1 Pro (10 CPU cores, 16 GB), macOS 26.6.2, on mains power |
| Network | Not used by the test. The recognizer runs on the Mac, and the tool refuses to start if a model is missing |
| Other load | Shared with compiles. Mean load per run 2.1 to 8.3 for the live cases, up to 17.6 for the 12, 24 and after-the-call cases |
| Speech | Four short invented texts, about 290 words each, read by macOS voices. "Clear voice" is Mónica, "harder voice" is Eddy, a more robotic one. 16 kHz, mono |
| Feeding | 0.1 s of sound at a time, each piece handed over once it would have been spoken. Pieces were at most 0.1 s late |
| Order | The cases with one, two, three and 16: three rounds between 02:15 and 03:17, shuffled each time. The 12, 24 and after-the-call cases came next, together (03:18 to 03:23), then two programs, the 24-minute live run (once), and the forced final text (03:55 to 04:07). So the last ones are compared with runs from an hour or more before |
| Repeats | The three runs replay the same sound. They show that the result repeats; they are not three samples. Accuracy rests on two texts and two voices |
| Tool | `apple/live.swift` and `live_bench.py` in `spikes/localmeet/`, on the branch `spike/t1-live-recognizers`. Files only: no microphone, no system audio, no permission prompt appeared, no key |

**Measures.** *Words wrong* is the word error rate against the text that was read, lower case, no punctuation. *Grey delay* runs from the end of
a word in the sound to the first result that has it; *final delay* to the result Apple marks as final. Each is given as the middle
value and the 95th percentile. *CPU* is a share of one core, for Apple's service (`localspeechrecognition`, one for each program that uses it) plus our tool.
*Memory* is the highest resident size.

## Did the second and third really run?

Every recognizer in every run gave results until its own sound ended and finished within 0.7 s of it. None gave an error.

| At once | Runs | All ran | Slowest recognizer: grey delay, middle / 95% |
| --- | --- | --- | --- |
| 1 | 18 | yes | 0.7 / 1.2 s (fast option) |
| 2 | 9, and 6 more with forced final text | yes | 0.6 / 1.1 s (fast option) |
| 3 | 3 | yes | 0.6 / 1.1 s |
| 2 programs with 2 each | 3 | yes | not computed |
| 12 | 3, of 40 s | yes | 0.6 / 1.1 s |
| 16 | 3, of 40 s | yes | 0.7 / 1.1 s |
| 24 | 3, of 40 s | yes | 0.7 / 1.2 s |

The 12, 16 and 24 cases repeat the same two clips. So the limit is at least 24 here, for
40 s, one language and one program; 25 was not tried. The two-program runs overlapped fully, but their load and CPU were not recorded.

## Accuracy: alone and together

Words wrong, the three runs in order.

| Sound | Alone | Two at once | Three at once |
| --- | --- | --- | --- |
| Clear voice, default | 1.7, 1.7, 1.7% | 1.7, 1.4, 1.7% | |
| Harder voice, default | 8.0, 8.0, 8.0% | 8.4, 7.7, 8.4% | |
| Clear voice, fast | 1.7, 1.7, 1.7% | 2.1, 1.7, 1.4% | 1.7, 1.7, 1.7% |
| Harder voice, fast | 14.0, 14.0, 14.0% | 13.3, 13.3, 13.3% | 14.3, 12.9, 13.6% |
| Taking turns, clear voice, fast | 0.7, 0.7, 0.7% | 0.7, 0.7, 0.7% | |
| Taking turns, harder voice, fast | 14.0, 14.0, 14.0% | 14.7, 15.4, 14.7% | |

One word is 0.35 points, so the differences are of one to four words. In "taking turns" each track is silent (zeros) while the other talks, as in a call.

The fast option costs nothing on the clear voice and a lot on the harder one: 8% becomes 14%.

## Delay

| Case | Grey delay, middle / 95% | Final delay, middle / 95% |
| --- | --- | --- |
| Default option, no pauses | 5.4 to 6.0 / 11 s | 15 to 23 / 28 to 54 s |
| Fast option, no pauses | 0.6 to 0.7 / 1.0 to 1.2 s | 9 to 21 / 20 to 59 s |
| Fast option, taking turns | 0.6 / 1.0 to 1.1 s | 6 / 10 s |
| Fast option, final text asked for every 5 s | 0.5 to 0.6 / 1.0 s | 2 to 3 / 5 s |

One, two or three at once give the same delays. Asking for final text every 5 s has a price: words wrong go from about 2 to 6%
and from 13 to 22% without pauses, and from 0.7 to 9% and from 15 to 26% taking turns, because sentences are cut in the middle.

## Load

| Case | Apple's service, CPU | Our tool, CPU | Service memory |
| --- | --- | --- | --- |
| One, live, fast | 1.4 to 3.3% | 0.5 to 1.5% | 83 to 159 MB |
| Two, live, fast | 3.0 to 6.7% | 0.8 to 3.0% | 151 to 232 MB |
| Three, live, fast | 9.0 to 11.6% | 2.9 to 3.5% | 310 to 335 MB |
| 24, live, fast | 72 to 106% | 19 to 21% | 1.6 to 1.8 GB |
| Two, live, 24 minutes (once) | 3.2% | 0.9% | 156 MB, no more than the 3-minute runs (our tool: 119 MB, it keeps its own log) |

CPU moved by up to two times between equal runs, and was usually *higher* when the Mac was *less* loaded (correlation −0.59 over 45 runs). We do not know why, and the
quieter runs were also the later ones. Read it as a range, and as a lower bound: it was sampled every 0.5 s, only this service, our tool and
`aned` were watched, and work on the Neural Engine is not in it.

*Added on 24 December:* memory here is what the process has in RAM, Apple's model files included, not the footprint the budgets count. By that measure two recognizers take 32 to 48 MB ([slice 0](2026-12-24-meetings-slice-0.md), "Memory").

## After the call

The same two 24-minute tracks, read as fast as the Mac allows, default option.

| | Time, three runs | Service CPU | Our tool, CPU |
| --- | --- | --- | --- |
| One track | 8.6, 10.3, 8.7 s | about 1.5 cores | 0.35 to 0.39 cores |
| Both at once | 12.4, 15.0, 12.9 s | 2.3 to 2.7 cores | 0.62 to 0.70 cores |

So an hour of call with both tracks would take about 31 to 38 s, by proportion. Half of each track is silence, as when
two people take turns; more talk over each other would take longer. The 24 minutes are one 3-minute exchange repeated eight times.

On the harder voice this reading had 10% of words wrong, against 15% for the live fast text. The likely reason is the option, not the second
reading: live, the default option was already better than the fast one (8% against 14%).

## English, and both languages: the morning run

**The model.** It was on the disk already. Turning it on took 1 second and the files on the disk did not change, so nothing was downloaded.

**Load.** The Mac was compiling: mean load per run from 4.6 to 203, most of the first round above 60. So three Spanish cases were run again in the same rounds:
their error rates are the same as at night. Grey text with the fast option kept its 0.4 to 0.7 s even at a load of 203. The rest slowed a little in the most loaded runs:
grey text by default 6.1 s against 5.4, final text 0.4 to 1.5 s later, and the end up to 1.3 s after the sound against 0.7 s. No recognizer in any of the 48 runs gave an error, and all ran to the end of their sound.
"Clear voice" is Mónica as before; the English voices are Samantha (first) and Daniel (second).

| Case, three runs each | Words wrong | Grey delay, middle / 95% | Final delay, middle / 95% |
| --- | --- | --- | --- |
| English alone, first voice, default / fast | 2.0% / 2.3% | 2.1 to 2.3 / 3.8 s; fast 0.7 / 1.1 s | 4.5 to 4.9 / 7 to 8 s; fast 2.9 / 6 s |
| English alone, second voice, default / fast | 1.0% / 1.0% | 2.1 / 3.8 to 3.9 s; fast 0.7 / 1.0 s | 4.7 to 4.9 / 9 s; fast 2.9 / 7 s |
| English and English, fast | 2.3%, 1.0% | 0.7 / 1.1 s | 3 / 6 to 8 s |
| **Spanish and English, default** | 1.7%, 1.0% | 5.5 / 11 s, 2.1 / 3.8 s | 23 / 54 s, 4.8 / 9 s |
| **Spanish and English, fast** | 1.4 to 1.7%, 1.0% | 0.4 to 0.6 / 1.0 s, 0.7 / 1.0 s | 21 / 59 s, 2.9 / 7 s |
| **Spanish and English taking turns, fast** | 2.1%, 0.7% | 0.6 / 1.1 s, 0.7 / 1.1 s | 6 / 10 s, 2.9 / 7 s |
| Spanish, English and Spanish (harder voice), fast | 1.7%, 1.0%, 13.3 to 14.7% | 0.5 to 0.7 / 1.1 s | as above |
| 12 Spanish and 12 English at once, 40 s, fast | not computed | 0.9 / 1.2 s for the slowest | not computed |

- Together they are as good as alone, for the clips that were also run alone. The Spanish turns clip (2.1%) was not, live; read from the file it had 1.4%. Final text is much quicker in English than in Spanish.
- Load for Spanish and English, live and fast: 4.0 to 5.2% of one core for Apple's service and 139 to 217 MB; our tool 1.0 to 1.9%. 24 at once: 1.1 to 1.3 cores and up to 1.7 GB.
- After the call, a 175 s pair in both languages took 2.1, 2.2 and 4.3 s, or 2.4, 2.6 and 5.6 s with the program's start. Too short to project to an hour.

**One recognizer with both languages attached** works too: the same sound gives one text for each language, side by side. The right one is as good
as alone (1.0 to 1.7% wrong). It does not choose: the text in the other language comes too. It costs two to four times one language (6 to 11% of one core, 177 to 244 MB), more than two separate recognizers.

**A wrong language can look right.** Spanish read as English is nonsense: 53 to 58% of words wrong, confidence 0.32. English read as Spanish is almost readable: 17 to 18% wrong,
confidence 0.87. A user could miss it.

### Telling the language from a sample

Sixteen invented clips: two texts in each language, four voices each (Spain and Mexico; United States, United Kingdom, Australia, India). The start of each was read as fast as the
Mac allows, once in Spanish and once in English. The guess is the language whose words have the higher mean confidence. Load 11 to 22.

| Sound read | Right | Confidence in the right language | In the wrong one | Smallest gap | Time for both readings, middle value |
| --- | --- | --- | --- | --- | --- |
| 60 s | 16 of 16 | 0.91 to 0.98 | 0 to 0.87 | 0.08 | 2.8 s |
| 30 s | 16 of 16 | 0.91 to 0.99 | 0 to 0.88 | 0.08 | 1.7 s |
| 10 s | 15 of 16 | 0.91 to 0.99 | 0 to 0.93 | −0.01 | 1.0 s |
| 5 s | 14 of 16 | 0.90 to 1.00 | 0 to 0.95 | −0.01 | 0.8 s |

All three misses are English taken for Spanish. At 30 s the gap is 0.08 to 0.17 for English clips and 0.31 to 0.92 for Spanish ones. The confidence of 0 is two Spanish clips where the
English reading gave no words. So this can *suggest* a language, not
settle it. Only clean speech, one voice per clip, no silence and no mixing of languages; each clip was read once. Grey text carries no confidence, so the live text alone cannot
tell until the first final words.

## The reviewer's check

A reviewer in a clean context recomputed the results from the raw logs with separate code. Confirmed: the recognizers advance together with the clock and are
not queued (three at once, and 24); the feed runs at real speed; no error in 58 logs; the error rates, delays and times. It corrected the limit, the CPU remark, the
order of the runs and the reason for the better text after the call; this page has those corrections. It did not run the tool again or listen to the clips. This was the night half.

It then checked the morning half the same way: the main result is sound (two languages advance together with the clock, 48 runs without an error, tables and language test
reproduced). It corrected the claim that the wrong language always gives nonsense, the effect of the load, the cost of two languages in one recognizer, and the limits of the
language test. The time to turn the model on was seen on screen and has no log.

## What synthetic voices cannot tell us

- **How accurate it is on real people.** These voices are clean, steady, never hesitate, never talk over each other and have no noise, echo or
  call compression. The error rates here only compare one case with another. The real figure so far is 15 to 18% on
  [dictation clips](2026-11-26-local-meetings.md).
- How final text behaves with real pauses, "um" and interruptions. Final text waits for pauses, so real delays will differ.
- Several people on the "them" track, accents, names, or both sides talking at once.

## Not run

- Two languages mixed inside one track, a long run with both languages, English in two programs at once.
- Real capture (microphone and system sound) at the same time, dictation at the same time, battery, an hour live, other Macs.
