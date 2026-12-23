# Several of Apple's recognizers at once, 23 December 2026

Test T-1 of the [meetings research](../research/2026-12-23-meetings-0-4.md): can macOS 26 transcribe both sides of a call
live? Apple says it "normally limits simultaneous analyses to a conservative number" and does not publish the number.

**Result, for Spanish on this Mac.** Yes. Two and three recognizers ran at the same time, live, with no error, the same
accuracy as one alone and the same delay. We did not find the limit: 24 at once also ran, for 40 s, same language, one program. The first grey words come about 0.6 s after
they are said, but only with Apple's "fast results" option; without it they come in blocks, up to 11 s late. **Final text is slow**: a middle value of
6 s when people take turns, and up to a minute when someone talks without a pause.

**English, and Spanish with English, were not run.** They need the owner's yes (see "Not run").

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-23, 02:15 to 04:07, Madrid |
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

## The reviewer's check

A reviewer in a clean context recomputed the results from the raw logs with separate code. Confirmed: the recognizers advance together with the clock and are
not queued (three at once, and 24); the feed runs at real speed; no error in 58 logs; the error rates, delays and times. It corrected the limit, the CPU remark, the
order of the runs and the reason for the better text after the call; this page has those corrections. It did not run the tool again or listen to the clips.

## What synthetic voices cannot tell us

- **How accurate it is on real people.** These voices are clean, steady, never hesitate, never talk over each other and have no noise, echo or
  call compression. The error rates here only compare one case with another. The real figure so far is 15 to 18% on
  [dictation clips](2026-11-26-local-meetings.md).
- How final text behaves with real pauses, "um" and interruptions. Final text waits for pauses, so real delays will differ.
- Several people on the "them" track, accents, names, or both sides talking at once.

## Not run

- **English, Spanish with English, and one recognizer with both languages.** Apple's English model is on this Mac's disk (400 MB, from 26 November), but macOS
  reports it as not installed for this tool. Apple's pages do not say whether claiming it can start a download, so it waits for the owner's yes. Then:
  `python3 live_bench.py english`. The limit may differ with two languages, since two models would be loaded.
- Telling the language from a one-minute sample: it needs both models.
- Real capture (microphone and system sound) at the same time, dictation at the same time, battery, an hour live, other Macs.
