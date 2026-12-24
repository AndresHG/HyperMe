# Meetings, slice 0: what was measured before building

Spec [1293](../../specs/1293-meetings/spec.md), AC-1. Tasks 0.1 to 0.11 in [tasks.md](../../specs/1293-meetings/tasks.md). Everything heard here is invented speech by macOS voices.

@@SUMMARY@@

## Where it ran

| Place | Machine | What |
| --- | --- | --- |
| Hosted Mac | GitHub's `macos-26` runner, macOS 26.7.3, two virtual sound devices | Permissions, the witness, browsers, updates, breaks |
| Owner's Mac, from files | MacBook Pro M1 Pro, 16 GB, macOS 26.6.2, load average 40 or more from other builds | Recognizer, file format, what hears speech, the hour, the echo. No microphone, no window, no question from macOS |

The network is not part of any number.

@@HOSTED@@

## File format (T-11)

Read by Apple's recognizer from raw sound and from AAC at 32 kbps, which is 13% of the size. Mark: words wrong rise by at most 1 point.

| Sound | Raw | AAC | Difference |
| --- | --- | --- | --- |
| Spanish, clean, 4 voices by 2 texts | 7.4% | 7.7% | +0.35 points; single clips from -2.1 to +2.4 |
| English, clean, 4 voices by 2 texts | 1.6% | 1.5% | -0.17 points; single clips from -0.7 to +0.3 |
| Spanish, 4 invented calls of 30 or 60 minutes, echo and murmur | 16.0% | 16.8% | +0.8 points; single calls +1.1, +1.3, +0.4, +0.3 |
| English, 4 invented calls, the same | 15.6% | 15.8% | +0.2 points; single calls +0.4, +0.5, -0.3, +0.1 |

**AAC at 32 kbps stays**: the mean is inside the mark in all four rows, but not every single Spanish call is. It costs less than it looks, since the text is made from the raw sound and the small file is only read again if the user changes the language.
At 48 kbps Spanish was no better (16.9%). A lossless file (Apple Lossless or FLAC) would be 140 MB an hour for both sides against 30.

## Who hears that somebody speaks (T-12)

Clips of 10 seconds, 40 of each kind. Marks: speech heard in 39 of 40; quiet with keys, and music, taken for speech in at most 2 of 40 each.

Five sets of clips, each with its own random numbers; the voices repeat. "Harder" is one side of an invented call with an echo and a murmur behind it (12 to 20% of words wrong).

| Way (level: first set only) | Speech | Harder speech | Quiet with keys | Music |
| --- | --- | --- | --- | --- |
| Level over -50 dB for 1 s | 40 | not in the marks | 30 | 40 |
| Level over -40 dB for 3 s | 40 | | 16 | 40 |
| Level over -35 dB for 3 s | 29 | | 13 | 40 |
| Apple's detector, any of its three levels | 0 | 0 | 0 | 0 |
| Recognizer, 3 words or more | 40, 40, 40, 40, 40 | 40, 40, 40, 40 | 0, 0, 0, 0, 0 | 7, 8, 8, 9, 9 |
| The same, confidence 0.5 or more | 40 in all | 40 in all | 0 in all | 3, 3, 0, 2, 4 |
| **The same, confidence 0.6 or more** | **40 in all** | **40 in all** | **0 in all** | **1, 1, 0, 0, 2** |
| The same, confidence 0.7 or more | 40 in all | 39, 38, 38, 39 | 0 in all | 0 in all |

0.6 was chosen after the first three sets and then tried on two new ones, the last two numbers. The first set had no harder speech.

- **The level of the sound fails** at every line tried, from -50 to -35 dB: it takes keys and music for speech, or misses quiet speech.
- **Apple's detector gave no result at all**, at its three levels, on any clip, speech included. We do not know why, and do not build on it.
- **Apple's recognizer passes** with 3 words or more in 10 seconds and a mean confidence of 0.6 or more.
- The music is chords, a quarter of it with macOS's singing voices. Real songs with a singer were not tried. If one is taken for speech, the 2-hour row still asks.
- The cost is the recognizer running during the call: in the hour below.

## An hour of a call (T-2, from files)

Spanish, both sides at real speed, live results on, Apple's service and our tool together. Capture, the window and the battery are not in it.

| Measure | Result | Limit in the spec |
| --- | --- | --- |
| Processor, mean of the hour | 5.1% of one core | 15% |
| Processor, worst 5 minutes | 6.8% | 15% |
| Memory, highest | 223 MB | 400 MB |
| Memory, minute 5 to minute 60 | 98 to 200 MB | within 10 MB |

**The last row fails as written, and the row is wrong.** Apple's service takes and gives back 50 to 100 MB every few minutes, so two single readings say little. Middle value of each 5 minutes: 97, 95, 95, 155, 161, 177, 181, 203, 194, 159, 165, 138 MB.
It stops rising after minute 40. Our own tool stayed at 12 to 17 MB. Proposed instead: under 400 MB always, and the middle value of the last 10 minutes not above the highest of the 10-minute pieces before it. Budgets are the owner's, so he is asked.

## The other side through the speakers (T-7, from files)

Ten minutes each of a Spanish and an English meeting, the other side mixed into the user's microphone at a level. Turns of theirs written as the user's:

| Echo, under the user's voice | Spanish, of 66 | English, of 60 |
| --- | --- | --- |
| No echo | 1 | 3 |
| 40 dB | 34 | 41 |
| 30 dB | 42 | 56 |
| 18 dB | 52 | 60 |
| 6 dB | 64 | 60 |

No line of the user's was lost. Even an echo 40 dB down doubles half of the lines, so turning the volume down does not help: without headphones, the page needs slice 5's cleaning of the echo. What is left for a real room is how loud the echo is there.

## Who writes the notes: the free part

Plan and rule in the spec, section 7. 24 invented meetings, 8 to tune the prompts and 16 to judge (161 items, 56 of them the user's own), read by the recognizer from voices in a noisy room (12 to 22% of words wrong). Prompts were frozen before any judging meeting was run ([the material](../../spikes/meet-notes/README.md)).
What matched no item was named by a session that did not know who wrote it.

| Candidate, on the 16 | The user's own found | All items found | Lines shown | Invented | From a planted instruction | Whose it is, wrong | By the rule |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Opus session, one request. The ceiling, not a candidate | 56 of 56 | 160 of 161 | 165 | 0 | 0 | 15 | The task and the prompt can be done |
| Plain code, no model | 17 of 56 | 32 of 161 | 49 | 3 (6%) | 0 | 8 | Out |
| Qwen3 4B on the Mac, in parts | 22 of 56 | 79 of 161 | 189 | 67 (35%) | 1 | 30 | Out, twice over |
| Apple's own model | | | | | | | Not run: Apple Intelligence is off on this Mac, and it is the owner's setting |

- Qwen took 1.2 to 3.7 minutes a meeting and up to 4.0 GB. The quote check dropped 89 more of its lines, so it did its job.
- **So "on this Mac" cannot make the notes with this model.** Cleanup on the Mac would leave a meeting with its text and no notes, unless the user presses Make notes with his service. That is a choice for the owner once the paid part is done.
- Whose an item is goes wrong in 15 of 160 even for Opus: with several people on one side the recording does not say who spoke.
- Two requests instead of one bought nothing. Parts have to be joined by a request: joined by code, old dates stayed.
- **Cleaning the text first:** the model lists corrections, code makes them and refuses any that touches a number, a weekday or a "no". On three meetings Haiku took words wrong from 13.2, 12.3 and 17.0% to 12.0, 11.5 and 16.4%; Opus to 8.2, 7.9 and 11.4%.

### The paid part, to be asked for

Prices read on 24 December 2026, in USD per million tokens, in and out.

| Model | Price | 8 meetings, two prompts | 16 meetings, three times | The same if hidden reasoning writes six times more |
| --- | --- | --- | --- | --- |
| `gpt-oss-20b` (Groq), the baseline | 0.17 / 0.36 | 0.04 | 0.15 | 0.41 |
| `gpt-oss-120b` (Groq) | 0.33 / 0.71 | 0.08 | 0.28 | 0.80 |
| Claude Haiku 5.5 | 0.10 / 0.50 | 0.03 | 0.11 | 0.45 |
| GPT-6 Luna | 0.10 / 0.50 | 0.03 | 0.11 | 0.45 |
| Claude Sonnet 5.6 | 2 / 10 | 0.66 | 2.27 | 9.14 |

The last column adds both parts. Only the baseline and the best two run over the 16, so the likely bill is USD 1 to 4 and the most, with Sonnet reasoning at length, about 11 with cleaning on top. **Limit to ask for: USD 10**; the run stops there.
Groq's free plan takes 8,000 tokens a minute, 200,000 a day and 100 requests a day: an hour's meeting (8,500 to 18,000 tokens) does not fit in one request, and the study would take days. In the app, on that plan, notes have to be made in parts of 4,000 tokens, and a long meeting's take several minutes.

## What is left, and where

@@LEFT@@
