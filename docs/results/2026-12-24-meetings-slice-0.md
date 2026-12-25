# Meetings, slice 0: what was measured before building

Spec [1293](../../specs/1293-meetings/spec.md), AC-1. Tasks 0.1 to 0.11 in [tasks.md](../../specs/1293-meetings/tasks.md). Everything heard here is invented speech by macOS voices.

**In short.** Nothing found so far stops meetings from being built as the spec says. **AC-1 is not met yet**: the rows marked "left" wait for the owner's Mac, so of slice 1 only the plain parts and 1a can start; the last piece of 1a waits for Google Meet in Chrome (0.10 and O-3).
Three things change: the recognizer, and not a detector, is what hears that somebody speaks, and it needs both languages; a refusal of system sound shows only as silence; and the notes cannot be made on this Mac with the model tried.

| The choice | Answer | State |
| --- | --- | --- |
| Capture in the app or in a helper | **In the app.** Neither a refusal nor an unanswered question harmed the microphone of the same program | Waits for key-down with a meeting open, on his Mac |
| The same call or another | **It always asks**, in Chrome and Firefox: a page that lets go of the microphone at a mute looks the same as one that hung up | On a page of ours. A real Meet waits for 0.10 and the owner's short call (O-3); the other apps are not tried, since he calls only with Meet |
| File format | **AAC at 32 kbps** | Settled |
| Who hears speech | **Apple's recognizer**, in either language: 3 words or more in 10 seconds, confidence 0.6 or more | Provisional: the written rule was changed (below), the voices are synthetic and no real song was tried |
| The hour's budget | Not settled. The recognizers' part is about 5.4% of a core and a footprint of 45 to 50 MB (estimated), against 15% and 400 MB | Capture, the window and a second language are to be added. That part alone grows about 9 MB in the hour, at 8 times real speed, against the rule's 10 for everything |

| Test | Answer |
| --- | --- |
| T-2 | The hour from files, below. Key-down and capture's cost are left |
| T-3, T-10, T-11 | Below, complete |
| T-6 | Below; after a change of signature only the first question was seen |
| T-12 | Below; provisional |
| T-4 | Left: real Bluetooth |
| T-5 | Browsers below, on a page of ours; real call apps are left |
| T-7 | From files, below; the real room's level is left |
| T-8 | Below, but for another user's session and a real lid |

## Where it ran

| Place | Machine | What |
| --- | --- | --- |
| Hosted Mac, four runs | GitHub's `macos-26` runner, macOS 26.7.3, two virtual sound devices | Permissions, the witness, browsers, updates, breaks |
| Owner's Mac, from files | MacBook Pro M1 Pro, 16 GB, macOS 26.6.2, load average 40 or more from other builds | Recognizer, file format, what hears speech, the hour, the echo. No microphone, no window, no question from macOS |

The network is not part of any number.

## What a hosted Mac can prove (T-10)

| Piece | There? |
| --- | --- |
| Apple's recognizer and its two models | **No.** `SpeechTranscriber` says it is not available, and the install is refused. Checks that need it use the fake recognizer or the owner's Mac |
| System sound allowed or refused by a written record | Yes |
| macOS's own questions, seen and pressed by a script | Yes, one at a time: an unanswered one stays in front of the next, even after its program has ended |
| Two sounds kept apart | Yes, with two virtual devices: what the Mac plays and the microphone. The two sides came in together for 20 seconds with no gap |

One thing slice 1 needs: when the output device also has a microphone (a headset), its own sound comes first in what the tap's device delivers, and the tap's is the last buffer.

## Who is in a call, from outside (0.2)

A program with no permission at all sees, for every app, whether it uses the microphone and whether it plays sound, our own recorder and its tap included. macOS's notices arrive for both, on the process's list of devices (`pdv#`) and its output (`pir?`).
**The notice named for the microphone never came by itself**; it has to be read again when the devices' one arrives. In the second run, every one of the 50 changes that a reading every 100 ms saw had its notice, the latest 0.1 s after the reading; in the third one came 0.5 s after. A program that ends may give no last change, only that it is gone. So R-11's reading every 2 seconds during a meeting stays.

| What the page did | Chrome | Firefox |
| --- | --- | --- |
| Opened the microphone and played the other side | Seen at once, as `com.google.Chrome.helper` | Seen within 1.4 s, as `org.mozilla.firefox` |
| Muted, keeping the microphone | Nothing changes | Nothing changes |
| Muted, letting it go | Seen in 0.1 s, the same as hanging up | The same |
| Hung up, with music in another tab | Microphone free in 0.1 s; still "plays sound" | The same |
| Changed the microphone's state | Its sound stops for up to 0.2 s and comes back | The same, up to 2.4 s |

Safari is not in the table: it asks inside its own window, and neither a click nor a key sent by a script pressed Allow, in three runs. It is not tried in slice 0: the owner calls in Chrome.

So the end of a call in a browser is the microphone, never the sound; and a page that lets go of it at a mute cannot be told from one that hung up: R-14's question stays.

## System sound: allowed, refused, no answer (T-3)

| State | What the program gets | The microphone in the same program |
| --- | --- | --- |
| Allowed | The other side, from the first 0.1 s | Whole |
| Refused | **No error at any step. Frames of pure zeros** | Whole |
| No answer | The start call waits. When the question was left alone it came back after 90 s saying all was well, and no frame ever arrived | Whole, 103 s with no gap |

So the sign (6.5) can only go by the sound itself: the call app plays, and what arrives is zeros or nothing. **Zeros do not prove a refusal**: a call where nobody speaks yet, or everybody is muted, may give the same. We only tried allowed sound with a tone in it.
The start that came back after 90 s also asks for care: the meeting may have been closed by then, and a stream must not stay open behind it (R-16).

**Does an open question hold up a dictation?** It depends on which question.

| On screen, unanswered | Who opens the microphone, already allowed | Open after |
| --- | --- | --- |
| "…would like access to record your system audio" | Another program | 0.3 s, as with no question |
| The same | The program that asked, 5 s later | 0.3 s (two runs of each: none over 0.4 s) |
| "…would like to access the Microphone", from any program | Another program | **26 s, when the question was closed** (the same in three runs) |

So the question meetings bring does no harm to dictation. The microphone's question, from any app, stops every other app's microphone until somebody answers. HyperMe cannot prevent that, but a dictation begun then should say why it waits; that is dictation's work, not this spec's.

## After an update (T-6)

Allowed by pressing macOS's own question.

| Build | Does macOS ask? | Sound |
| --- | --- | --- |
| 1.0, signed with HyperMe's local identity | Yes, and Allow was pressed | Yes |
| 1.1, the same identity | No | Yes, from the first second |
| 1.2, another signature | Yes, for the **microphone**, although the old permission was still in the records | None: that question was left open, so whether it asks for system sound too was not seen |

An update signed as today asks nothing. If the signing identity ever changes, every user is asked again, for the microphone at least: dictation stops until they answer.

## Recordings that break (T-8)

| What happened | The microphone | System sound | On disk |
| --- | --- | --- | --- |
| Killed, or asked to stop, after 13 s | Ends with the program | The same | All that was captured. Only the length in the header says zero, which dictation's repair already mends |
| The output changes to another device, and back | **macOS stops it.** Opened again at once by the tool, it has sound within 2 to 3 s (one run; in the one before, frames came but silent, most likely because the test's own tone had moved to another device) | Goes on, no gap | |
| The sound service restarts and the output device is gone | macOS stops it twice; opened again both times, and no frame ever comes | No frames, and no error | What there was before |
| The screen is locked | Goes on | Goes on | Everything |
| Another user's session | Not built | | |

- The recording must listen for the microphone's stop and open it again, on any change of the *output* too. Without that, in the second run, the microphone stayed dead and nothing said so.
- "Opened again" is not "working": after the service restarted, only the lack of frames told. So 6.5's "one side stops" is judged by frames that arrive. The plan is to build both sides anew then; it was not tried, and slice 1c brings a live check for it.
- macOS does not stop a recording when the screen locks. Frames keep coming, so a lock can only be known from macOS's own lock notice, which HyperMe already listens to (`presence.rs`). Closing then is HyperMe's work, and needs its own test.

## File format (T-11)

Read by Apple's recognizer from raw sound and from AAC at 32 kbps, which is 13% of the size. Mark: words wrong rise by at most 1 point.

| Sound | Raw | AAC | Difference |
| --- | --- | --- | --- |
| Spanish, clean, 4 voices by 2 texts | 7.4% | 7.7% | +0.35 points; single clips from -2.1 to +2.4 |
| English, clean, 4 voices by 2 texts | 1.6% | 1.5% | -0.17 points; single clips from -0.7 to +0.3 |
| Spanish, 4 invented calls of 30 or 60 minutes, echo and murmur | 16.0% | 16.8% | +0.8 points; single calls +1.1, +1.3, +0.4, +0.3 |
| English, 4 invented calls, the same | 15.6% | 15.8% | +0.2 points; single calls +0.4, +0.5, -0.3, +0.1 |

**AAC at 32 kbps stays**: the mean is inside the mark in all four rows, but two of the four single Spanish calls are not. The rule did not say mean or single; the mean is our reading of it. It costs less than it looks, since the text is made from the raw sound and the small file is only read again if the user changes the language.
At 48 kbps neither language was better (16.9% and 16.0%), and macOS refuses 64 kbps for this sound. A lossless file (Apple Lossless or FLAC) would be 140 MB an hour for both sides against 30.

## Who hears that somebody speaks (T-12)

The spec named two candidates and said what to do if neither passed on music: ask by time alone, and tell the owner. **Neither passed. The third row below, the recognizer itself, was added after seeing that**, and its line of 0.6 was chosen from results too.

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
- **Apple's recognizer passes** with 3 words or more in 10 seconds and a mean confidence of 0.6 or more, **if it reads in the language spoken**.
- **With the wrong language chosen it fails completely one way.** Spanish read as English: speech heard in 0 of 120 clips. English read as Spanish: 120 of 120. Then R-19's question would never come, and the 10-minute row would close a call in full swing.
- **Asking in both languages mends it.** When the chosen one hears nothing in a stretch, that stretch is read in the other. Speech in either counts: 240 of 240 with either choice, and quiet and music still 2 of 240 (three sets).
- **Live**, on the two hours below, 10 seconds at a time: with the fast option 497 of 501 stretches with a voice were heard, without it 500, and none of 91 without a voice in either. The other 126 of the 718 stretches had less than 2 s of voice and are not counted: they are the hardest ones, and what happens there is not known from this. Only final text carries a confidence. Where people take turns it came 0.7 s after the words with the fast option, and 6 s without; but not when somebody talks without a pause.
- **Ten minutes without a pause** (one voice in each language, every silence over 0.12 s cut out, fast option): Spanish final text came in blocks of a minute, 63 s after its first word; English after 11 s at most. All 60 stretches of each were heard in the end, and live text never stopped for more than 1.2 s. So text counts for the stretch it was said in, and a stretch whose text is pending is not silence.
- The music is chords, a quarter of it with macOS's singing voices. Real songs with a singer were not tried. If one is taken for speech, the 2-hour row still asks.
- All the music taken for speech was read as Spanish (4 of 100 clips; none of 100 as English), so the check with real songs has to run in Spanish.
- The cost is the recognizer running during the call: in the hour below, with one language. **The second language is not in it.** Most stretches of a call have one side silent, so most would be read twice; slice 1c measures that before anything else.

## An hour of a call (T-2, from files)

The same Spanish hour twice, both sides at real speed, Apple's service and our tool together. Capture, the window, the battery and a second language are not in it. Slice 1 uses the fast option.

| Measure | Default option | **Fast option** | Limit in the spec |
| --- | --- | --- | --- |
| Processor, mean of the hour | 5.1% of one core | **5.4%** | 15% |
| Processor, worst 5 minutes, any start | 7.5% | **8.9%** | 15% |
| In RAM, highest (not the budget's measure, see below) | 223 MB | **203 MB** | none |
| Final text after the words, middle and most | 6.5 s, 12.5 s | **0.7 s, 1.3 s** | none |

The Mac was busy with other builds, more in the first hour than in the second; T-1 found that a busy Mac tends to show lower processor figures, so take them as a lower bound.

### Memory: what was wrong, and what grows

**The first reading failed the approved rule** (minute 60 within 10 MB of minute 5): 98 to 200 MB in the first hour, 156 to 188 in the second. We then wrote two other rules after seeing those results. **Both are withdrawn: the measure was wrong, not the rule.**
We had counted what each process has in RAM. That includes the model files of Apple's recognizer, which macOS maps in and drops as it likes, and leaves out what it compresses. The project's budgets count the footprint, what macOS charges to the process. Measured again that way, from files, at 8 times real speed:

| Process | In RAM | Footprint | It grows |
| --- | --- | --- | --- |
| Apple's recognizer service, both sides | 145 to 197 MB, up and down | **32 to 36 MB at the start, 48 after three hours** | About 4 MB for each hour of sound, steadily, in all three hours |
| Our tool, with Apple's library inside it | 20 to 23 MB | **9 MB** (27 minutes of sound) | About 5 MB in the first hour and 6 an hour over three |

- **Where the jumps were:** in Apple's service, in what it has in RAM and not in its footprint: most likely the model files mapped into it. They are not growth.
- **Where the growth is:** about 4 MB an hour in the same service, and 5 to 6 in our own process. Our tool keeps no text and, in the last run, no sound either, so it is most likely Apple's library or our printing of the words; which of them is not known. The three-hour run used an older build that held all the sound (753 MB, fixed), so only its growth counts.
- **Does it level off?** No, not in three hours. At this pace a meeting of three hours adds about 30 MB, against a limit of 400.
- **Against the approved rule: not settled.** The recognizers' part alone grows about 9 MB from minute 5 to minute 60, at 8 times real speed, just under the rule's 10, before capture, the window and a second language. The rule and the 400 MB stand as approved. If the full hour breaks them, it goes to the owner.
- `aned`, a service of the system, gives no footprint and is not in these totals: 3 to 8 MB in RAM.
- By footprint 400 MB is a much looser limit than it looked when it was set, from T-1's RAM figures. The owner should know when he is next asked about it.
- **Left then, done the next night:** the same at real speed, below.

### Three hours at real speed, with and without starting again

Night of 24 to 25 December 2026, on the owner's Mac, from files: 68 minutes of Spanish repeated until three hours were full, both sides at once, the fast option. No microphone, window or battery in it. The second run started the recognizer again at the first pause after every 30 minutes, five times on each side.

| Measure | Left running | Started again every 30 minutes |
| --- | --- | --- |
| Footprint of Apple's service and our tool together, minute 5 | 52 MB | 55 MB |
| The same, minute 60 | 59 MB | 62 MB |
| The same, minute 177 | 74 MB | 63 MB |
| Highest reading | 81 MB | 73 MB |
| Processor, mean of the three hours | 6.8% of one core | 6.6% |
| Processor, worst 5 minutes | 8.1% | 7.7% |
| Final text after the words, middle and most | 0.9 s, 2.0 s | 0.7 s, 1.3 s |

- **Against the approved rule** (minute 60 within 10 MB of minute 5): 7 MB in both, so the recognizers' part passes at real speed. Capture and the window are still to be added, in slice 1.
- **It still grows without a restart**, by about 22 MB in three hours, far under the limit of 400.
- **Starting again holds the memory from the first hour on, and no lost words were found.** Two runs on the same sound never give quite the same text, so the 30 seconds around each restart are compared with the rest of the night. On the user's side 1.8% of the words around a restart are not in the other run, against 1.3% elsewhere; on the other side, whose sound is harder, 14.7% against 10.7%. That is inside chance: five windows taken at random elsewhere lose that much more often than one time in twenty. Ten restarts are few: this rules out a lost sentence at each one, not a word now and then.
- **Decision: the recognizer is not started again during a meeting.** The rule passes without it, and it would be one more thing to go wrong. It is kept in hand if slice 1's measure with capture breaks the rule.
- The Mac was in light use for some minutes of both runs (shell checks, git). Their processor figures, 5.5 to 7.5%, lie around the hourly ones, 6.3 to 7.2%, so nothing was left out.

## The other side through the speakers (T-7, from files)

Ten minutes each of a Spanish and an English meeting, the other side mixed into the user's microphone at a level. Turns of theirs written as the user's:

| Echo, under the user's voice | Spanish, of 66 | English, of 60 |
| --- | --- | --- |
| No echo | 1 | 3 |
| 40 dB | 34 | 41 |
| 30 dB | 42 | 56 |
| 18 dB | 52 | 60 |
| 6 dB | 64 | 60 |

No line of the user's was lost. In this made-up echo, with no room noise, even 40 dB down doubles half of the lines. A real room has noise that may hide so faint an echo, so whether a lower volume helps, and how loud the echo is, waits for 0.9.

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

### The paid part

**The owner said yes on 24 December, up to USD 10, with these five models.** What runs, in what order and by what rule is in [the spec, 7.1](../../specs/1293-meetings/spec.md). It has not run yet. **Changed before the run:** 40 meetings read once, not 16 read three times; and the 24 new ones made harder after a free try showed the first version was too easy (Haiku: 37 of 37 of the user's own to-dos, then 32 of 37). The table is the older estimate he was shown.

Prices read on 24 December 2026, in USD per million tokens, in and out, from [Groq](https://groq.com/pricing), [Anthropic](https://platform.claude.com/docs/en/about-claude/pricing) and [OpenAI](https://developers.openai.com/api/docs/pricing); Groq's limits from [its page](https://console.groq.com/docs/rate-limits).

| Model | Price | 8 meetings, two prompts | 16 meetings, three times | Both parts, if hidden reasoning makes the output six times as long |
| --- | --- | --- | --- | --- |
| `gpt-oss-20b` (Groq), the baseline | 0.17 / 0.36 | 0.04 | 0.15 | 0.41 |
| `gpt-oss-120b` (Groq) | 0.33 / 0.71 | 0.08 | 0.28 | 0.80 |
| Claude Haiku 5.5 | 0.10 / 0.50 | 0.03 | 0.11 | 0.45 |
| GPT-6 Luna | 0.10 / 0.50 | 0.03 | 0.11 | 0.45 |
| Claude Sonnet 5.6 | 2 / 10 | 0.66 | 2.27 | 9.14 |

For the 40 our guess is USD 2.6 with no hidden reasoning, 4.8 with three times as much written, and 8.1 with six times; the stops hold it at 10 ([the sums](../../specs/1293-meetings/spec.md), 7.1).
**What the free part already decided:** plain code and Qwen are out, asking in two requests is dropped, and two prompts go on. It chose no paid model, and the paid part may end with none good enough. **Limit: USD 10.**
Groq's free plan takes 8,000 tokens a minute, 200,000 a day and 100 requests a day: an hour's meeting (8,500 to 18,000 tokens) does not fit in one request, and the study would take days. In the app, on that plan, notes have to be made in parts of 4,000 tokens, and a long meeting's take several minutes.

**Who is paid, with which key.** He starts it.

| Key | Models | What it does | Likely | Planned stop |
| --- | --- | --- | --- | --- |
| Anthropic, an API key | Haiku 5.5, Sonnet 5.6 | Notes from 4 meetings to measure, then from the 40 | USD 2 to 4 | 7.8 |
| OpenRouter, an API key | `gpt-oss-20b` and `gpt-oss-120b` | The same | USD 0.5 to 0.9 | 1.65 |
| OpenAI, an API key | GPT-6 Luna | The same | USD 0.1 to 0.2 | 0.55 |
| None | The Mac's voices, Apple's recognizer, Claude sessions | The meetings, their text, judging the wording with names hidden | No bill; it uses the owner's Claude plan | |

- **The owner's rule, 24 December:** Claude is always paid with his Anthropic key; OpenAI's own models go to OpenAI's API with its key; OpenRouter is for open models only. Luna was first planned through OpenRouter; that was changed before any request. The program refuses to start, and to make a request, with a model on the wrong key. With no OpenAI key, or no credit there, Luna is left out.
- **Who gets the text:** Anthropic; OpenAI, which does not train on it and may keep it 30 days to look for abuse ([its page](https://developers.openai.com/api/docs/guides/your-data)); OpenRouter, and through it Groq. OpenRouter's settings hold a request to one maker, with no other in its place and none that keeps the data (`only`, `allow_fallbacks: false`, `data_collection: "deny"`); one test request proves it first.
- **What the text is:** invented. The 44 meetings were written for this by Claude sessions, each from a list of known tasks, decisions and traps; people, companies and amounts are made up. macOS's voices read them, and Apple's recognizer wrote them down. No real meeting, dictation or note is in them. They are all in [`spikes/meet-notes`](../../spikes/meet-notes), and Anthropic has already had them, through those sessions.
- **How the stop works:** before each request the program adds the most that request could cost, with a cap on the answer's length, and does not send it if that would pass the stop. A request that comes back without its cost counts at its most. The program is [`run.sh`](../../spikes/meet-notes/run.sh), tested against a stand-in; `run.sh dry` shows it with no key and no money. The safest second lock is the provider's: credit paid in advance, with no automatic top-up.
- **On top of the 10:** OpenRouter charges 5.5% for buying credit, at least USD 0.80 by card, if there is not enough already. Anthropic sells credit from USD 5, unless the owner's plan brings its own.
- **The stop should not come before the end.** After the 4 measured meetings, and after each block of 8, the program makes a new forecast. It goes on alone only if a fifth of each stop would stay unspent; if not, it says how many blocks fit and asks. No model gets a block ahead. One with fewer than 3 blocks is reported as unfinished, never as a loser, and more money needs a new yes.
- **Why OpenRouter, and what it breaks.** A free Groq key would take four or five days for a model that goes through both parts, out of the same allowance that cleans the user's dictations. But [our rule](../HOW_WE_DECIDE.md) is that a cheap model is tried through the API the app would call before it is called not good enough. So before a model is dropped, or a time is quoted for the app, a small check runs directly: Groq's with the key the app has, a few requests. Luna is asked at OpenAI's own API from the start.
- **How a key is given:** typed by the owner at a hidden prompt in his own terminal, for that run only; never in a file, a log or a session.

## What is left, and where

**On a hosted Mac:** another user's session (T-8) was not built. The spec closes a meeting then, as it does on a lock, and slice 1's live check has to prove it.

**On the owner's Mac.** Slice 0 planned about 20 minutes of his (now 11, or 12 with the battery) and 3 hours of his Mac. **We propose** to bring the second down to under an hour. The three cuts below are proposals, and the owner's to accept; until then [tasks.md](../../specs/1293-meetings/tasks.md) stands as written.

| What | Before | Now | Why it cannot be done elsewhere |
| --- | --- | --- | --- |
| Key-down with a meeting open and without, and what capture costs (0.8) | 2 hours and a bit, Mac alone | 15 minutes, Mac alone, microphone open, no sound kept | Needs his Mac's real microphone and the recognizer together. What the cut loses: nobody measures a whole hour with capture until slice 1's nightly 20 minutes |
| The battery for an hour (0.8, O-5) | 1 hour of those, and 1 minute of his | Proposed: leave it to slice 1's first real use | It has no limit in the spec, and is only reported |
| How loud the echo of his speakers is (0.9) | 10 minutes, empty room | 3 minutes, empty room | One number is missing: the level. What each level does is above |
| Google Meet in Chrome with the project's test account (0.10) | 30 minutes, Mac alone | 6 minutes, Mac alone, made by a program; somebody signs the account in once before | A real call page, and an account |
| Allow the test tool (O-1) | 2 minutes of his | The same | A first permission on his Mac |
| Bluetooth headset (O-2) | 4 minutes of his | The same | Real Bluetooth |
| One short Google Meet call with a second device (O-3) | 12 minutes of his at most, in four other apps | 3 minutes of his. He calls only with Meet (his answer, 24 December); the other apps are known by id only, not tried | His account, in Chrome |
| Lid closed and opened (O-4) | 2 minutes of his | The same | A real lid |

## Where the numbers are

The counts behind the format, the speech and the hour are in [`spikes/localmeet/numbers`](../../spikes/localmeet/numbers); those of the notes in [`spikes/meet-notes`](../../spikes/meet-notes). The hosted runs are 51488142745, 51501759109, 51511918597 and 51513813194 of `rig-probe.yml`; GitHub deletes their files after some weeks. Not kept in the repository: the echo counts, the AAC results for the invented calls, and the script that cut the pauses out.
