# Who hears a voice: the plan of the choice, 25 December 2026

**A plan. Nothing here was run, built or downloaded.** Issue
[1384](https://github.com/AndresHG/HyperMe/issues/1384), spec
[1293](../../specs/1293-meetings/spec.md) (R-53, 6.5, 12.1), a full choice by
[how we decide](../HOW_WE_DECIDE.md). Sources were read on 25 December 2026. **Theirs** marks a
number from the maker of the thing it praises; **unverified**, one that no primary source gave.

## 1. What is chosen, and what hurts

The owner wants a notice after 2 minutes, and the end after 5, when nobody is heard in a recording.
Something has to say "somebody spoke", on either side, once. Then it is let go for the whole meeting.

What matters, in this order (proposed; the first two come from the issue):

1. **No missed voice.** A real meeting of people who speak softly would be closed. The cost is a call lost.
2. **Quiet is quiet.** A detector that takes the noise of a room for a voice ends the rule every time,
   and he never gets what he asked for.
3. **Music and keys are not a voice.** A mistake here only means the old behaviour: it is recorded
   until Stop or the 2-hour question.
4. **Weight**: least new code, no new runtime, little processor time and memory.

It gets 16 kHz mono sound in pieces of about 100 ms, on a thread of its own.

## 2. What we know already

From [slice 0](../results/2026-12-24-meetings-slice-0.md) (T-12), 40 clips of 10 seconds of each kind:

- **The level fails** at each line tried: it takes keys and music for a voice, or misses soft speech.
- **Apple's `SpeechDetector` gave nothing**, speech included.
- **Apple's recognizer passed**: 3 words or more at a confidence of 0.6 heard all the speech and took 4
  of 200 clips of music for it. But Spanish read as English was heard in 0 of 120, so it has to
  read in both languages. Two sides in one language cost about 5% of a core and 45 to 50 MB.
- **Not known:** speech softer than about -42 dB, a voice under noise, hiss, a real song with a singer.

## 3. The options

| Option | Licence and upkeep | Weight | Fits our pieces? | Goes to the run? |
| --- | --- | --- | --- | --- |
| **Nothing** (today) | - | 0 | - | A row of the table: no meeting is ever closed |
| **Level**, plain code | Ours | About 0 | Yes | **Yes, the baseline.** It failed T-12 and is not expected to win |
| **Apple's recognizer**, until its first phrase | In macOS 26; we ship a reader for it | Two languages on two sides: 4 at once, some 11% of a core and 90 to 100 MB (our estimate from T-12). Its language models must be on the Mac | Yes | **Yes.** What we have. Needs confidence, quicker answers ([an option of Apple's](https://developer.apple.com/documentation/speech/speechtranscriber/reportingoption)) and two languages, which our reader does not ask for |
| **Apple's sound classifier** ([SoundAnalysis](https://developer.apple.com/documentation/soundanalysis), version 1) | In macOS 12 and later | No download. Processor time and memory unverified | It takes a stream in buffers of a stated format; 16 kHz unverified. A window is ½ to 15 s | **Yes.** It tells speech from music and singing, among [over 300 kinds](https://developer.apple.com/videos/play/wwdc2021/10036/). Needs a small piece of Swift, or the crate `objc2-sound-analysis`. macOS only |
| **[`earshot`](https://github.com/pykeio/earshot) 1.2.2** | MIT or Apache-2.0. In practice one author; 273 stars; changed 24 December 2026 | Pure Rust, no dependencies. 56 KB to download; about 5 KiB for each detector and 58 KiB in the program (theirs) | Yes: 256 samples at 16 kHz | **Yes.** The smallest real detector, and works on Linux and Windows. 2.0.0 needs Rust 1.95 (ours is 1.90) and has an [open report](https://github.com/pykeio/earshot/issues/9) of white noise taken for a voice, so 1.2.2 |
| **[Silero](https://github.com/snakers4/silero-vad)** | MIT; 10,984 stars; active | Model 1.3 to 2.2 MB, and a runtime for it: ONNX Runtime (8 MB or more in the program, according to `earshot`, a rival) or `tract`. The Rust wrappers are small projects | Yes | **Second round only**, if neither the classifier nor `earshot` passes. Same job as `earshot`, and much heavier |
| **[Apple's `SpeechDetector`](https://developer.apple.com/documentation/speech/speechdetector)** | In macOS 26 | - | - | **Out.** Apple's page says it works only together with a transcriber, and it gave us nothing |
| **WebRTC's detector** (`webrtc-vad` 0.4.0 on libfvad) | MIT and BSD-3. The crate's last version is of 2019 | Small, but needs a C compiler | Yes | **Out.** The same weight as `earshot`, unkept, and worse at speech against noise by [Silero's own comparison](https://github.com/snakers4/silero-vad/wiki/Quality-Metrics) (a rival) and `earshot`'s |
| **[TEN VAD](https://github.com/TEN-framework/ten-vad)** | Apache-2.0 with added conditions on its use | - | Yes | **Out**: not a licence we allow |
| **RNNoise** (`nnnoiseless` 0.5.2) | BSD-3 | Small | No: made for 48 kHz | **Out**: it removes noise, and our sound would have to be made bigger for it |

`earshot`'s table (theirs) scores it 0.93 to 0.94, Silero 0.94 to 0.95 and WebRTC 0.65 to 0.74, where 1
is perfect and 0.5 is chance. Their speech is not soft speech in a meeting, so it decides nothing here.

## 4. The sound

Never anybody's meeting. Two sets, with other voices, texts and random numbers in each. The first
**tunes** each option's line; the second **judges**, once, with the lines fixed.

| Kind | To judge | To tune | Made how |
| --- | --- | --- | --- |
| Speech, normal | 40 clips | 20 | Half Spanish, half English. Half the Mac's own voices (`say`), half real people from open sets |
| Speech, soft | 40 | 20 | The same at -45 to -55 dB, over the hiss of a microphone |
| Speech over noise | 40 | 20 | The same with keys, a murmur or a fan, 5 dB under the voice |
| Keys | 40 | 20 | The maker of T-12 (`rig/probe/meet/speech.py`) |
| Music | 40 | 20 | Half made up as in T-12; half real songs, with a singer in most |
| Silence, room, hiss, pure zeros | 40 | 20 | Made up, at several levels |

Clips last 10 seconds. Then **30 starts of 5 minutes**, only to judge, since that is what the rule sees:
10 quiet with 10 seconds of soft speech somewhere, 10 of only silence, room and hiss, 10 with keys and
now and then a cough or a door. A detector that is wrong in 1 clip of 40 is wrong nearly every time in 5
minutes of 30 such clips, and the clips alone would hide it.

**To download, none of it done:**

| What | Source | Size | Licence |
| --- | --- | --- | --- |
| `earshot` 1.2.2 (and 2.0.0, only to see the hiss) | crates.io | 56 KB (75 KB) | MIT or Apache-2.0 |
| Spanish voices, `es_weather_messages.zip` | [OpenSLR 61](https://www.openslr.org/61/) | 32.4 MiB | CC BY-SA 4.0 |
| English voices, `midlands_english_female.zip` | [OpenSLR 83](https://www.openslr.org/83/) | 98.3 MiB | CC BY-SA 4.0 |
| 10 songs, most with a singer | To be named, with size and licence, before the run | Some 50 MB (estimate) | CC0 or CC BY only |

The sound stays out of the repository; only the numbers come in. The English set has only women, so
the men's voices in English are the Mac's. Left out: MUSAN (10.3 GiB, too big) and
[ESC-50](https://github.com/karolpiczak/ESC-50) (its licence forbids commercial use).

## 5. What is measured

For each option, on the same files in mixed order:

- clips and starts with a voice said, by kind, and by language and by real or made-up voice for speech;
- how long after the first word it says so (median and the worst);
- in a run at real speed with two sides for 5 minutes: processor time and memory (footprint, Apple's
  service included), and memory 10 seconds after it is let go;
- failures, counted as failures and not as "no voice";
- new lines of ours, new crates, size added to the app.

## 6. The rule, written before the run

**Limits. One broken and the option is out:**

1. In **each** of the three kinds of speech, a voice said in at least 39 of 40 clips, and in at least 19
   of 20 in each language.
2. **All 10** starts with soft speech keep the meeting.
3. Pure zeros are never a voice, and at least 9 of the 10 starts with silence, room and hiss close. If
   not, the rule would never run for him.
4. It stays inside the budget of a call (15% of a core, 400 MB, spec section 8) and gives the memory back.

**Among those left:** the fewest voices said in the 80 clips of keys and music. Up to 4 clips apart is a
tie. **On a tie**, the smallest: no new model or runtime, then least processor time and memory, then
least new code. Keys and music have no limit of their own, since a mistake there only keeps what we
have today; the number goes to the owner in plain words.

**If none is left:** a second round with Silero, same files, same rule. If that fails too, the rule stays
off and he is told. No line is moved to let one through.

**No mixing of two options in this round.** If the winner fails only on music, "the classifier says music"
may be tried later as a change of its own.

## 7. Bias

- **40 clips say little.** 40 of 40 still allows some 9% missed (95% interval), and 39 of 40 some 13%. Starts
  have many chances to hear a voice, which helps, but one person who is too soft is too soft every time.
- **Made-up voices are clear voices.** Speech turned down is not whispering, and a room far from the
  microphone is not made here. The real check is his first calls with the detector only writing down
  what it would have done, closing nothing. That is the coordinator's to propose.
- **The first idea is `earshot`.** Against it: one author, numbers of their own, a next version with a
  known fault. The best case for the recognizer: it passed already, it is in the app, and it knows
  words from noise. The best case for the classifier: nothing to download or to keep, and it knows music.
- **T-12 leans to the recognizer**: its 0.6 was chosen after seeing results. Here it is a line like any
  other, fixed on the tuning set.
- **The maker of the sound is ours**, so real voices and real songs are counted apart from made-up ones.

## 8. What the run needs

- **The Mac, about 45 minutes in one go, after the build** (estimate). Some 3.5 hours of sound (360 clips
  and 30 starts). At the speed seen in T-12 the recognizer needs about 10 minutes for it in two
  languages; the classifier is not known. Then 15 minutes at real speed for the three costs. Not on
  GitHub's Macs: they have no recognizer.
- No microphone, no permission, no window: it reads files.
- A small tool beside `rig/probe/meet/`, and the downloads of section 4 with a yes.
- Before it: the architect reads this plan. After it: numbers in `docs/results/`, the critic, then the owner.

## 9. What is built already, whatever wins

Each option is a `VoiceDetector` (`crates/hyperme-core/src/meeting_voices.rs`): a piece of sound in; no,
perhaps, or yes out. The thread, the end at the first voice, and what happens when it fails are written
against a made-up one. The app does not turn it on. Turning it on is the detector, and one call
(`Recorder::with_voices`) where the app makes its recorder.
