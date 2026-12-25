# Who hears a voice: the plan of the choice, 25 December 2026

**What is chosen if the simplest passes.** If the careful level (plain code, no model, nothing to
download) keeps every limit of section 6, it is what we recommend. Its price is known beforehand: music
or typing keeps the recording open, which is not what R-53 says today. So the owner chooses, with that
trade in front of him, between it and the best detector that also passed.

**The plan, as it was before the run.** It was [run on 25 December](../results/2026-12-25-who-hears-a-voice.md), and what follows is not changed
by its result, nor by the owner's preference for Apple's classifier, stated after it. Issue
[1384](https://github.com/AndresHG/HyperMe/issues/1384), spec
[1293](../../specs/1293-meetings/spec.md) (R-53, 6.5, 12.1), a full choice by
[how we decide](../HOW_WE_DECIDE.md). The architect read the first version on 25 December 2026 and asked
for changes before any run; this is the plan with them. Sources were read the same day. **Theirs** marks a
number from the maker of the thing it praises; **unverified**, one that no primary source gave.

## 1. What is chosen, and what hurts

The owner wants a notice after 2 minutes, and the end after 5, when nobody is heard in a recording.
Something has to say "somebody spoke", on either side, once. Then it is let go for the whole meeting.

What matters, in this order (proposed; the first two come from the issue):

1. **No missed voice.** A real meeting of people who speak softly, or far from the microphone, would be
   closed. The cost is a call lost.
2. **Quiet is quiet.** A detector that takes the noise of a room for a voice ends the rule every time,
   and he never gets what he asked for.
3. **Music and keys are not a voice.** A mistake here only means the old behaviour: it is recorded
   until Stop or the 2-hour question.
4. **Weight**: least new code, no new runtime, little processor time and memory.

It gets 16 kHz mono sound in pieces of about 100 ms, on a thread of its own.

**Proposed: calls only at first.** A room is where a far, soft voice is most likely, and there is no other
side to be heard instead. R-53 as approved holds in rooms too, so this is the owner's to accept.

## 2. What we know already

From [slice 0](../results/2026-12-24-meetings-slice-0.md) (T-12), 40 clips of 10 seconds of each kind:

- **A fixed level fails** at each line tried: it takes keys and music for a voice, or misses soft speech.
- **Apple's `SpeechDetector` gave nothing**, speech included.
- **Apple's recognizer passed**: 3 words or more at a confidence of 0.6 heard all the speech and took 4
  of 200 clips of music for it. But Spanish read as English was heard in 0 of 120, so it has to
  read in both languages. Two sides in one language cost about 5% of a core and 45 to 50 MB.
- **Not known:** speech softer than about -42 dB, a voice far from the microphone, a voice under noise,
  hiss, a real song with a singer.

## 3. The options

| Option | Licence and upkeep | Weight | Round |
| --- | --- | --- | --- |
| **Nothing** (today) | - | 0 | A row of the table: no meeting is ever closed |
| **The careful level**, plain code | Ours | About 0; works everywhere | **First.** Not the level of T-12: it learns the noise floor of each side, and the meeting closes only if both sides stayed near theirs for all five minutes. Any clear sound counts as "somebody", so it leans to the harmless mistake |
| **[`earshot`](https://github.com/pykeio/earshot) 1.2.2** | MIT or Apache-2.0. In practice one author; 273 stars; changed 24 December 2026 | Pure Rust, no dependencies. 56 KB to download; about 5 KiB for each detector and 58 KiB in the program (theirs). Takes 256 samples at 16 kHz | **First.** The smallest real detector, and works on Linux and Windows. Version 2.0.0 is not tried: it needs Rust 1.95 (ours is 1.90) and has an [open report](https://github.com/pykeio/earshot/issues/9) of white noise taken for a voice |
| **Apple's sound classifier** ([SoundAnalysis](https://developer.apple.com/documentation/soundanalysis), version 1) | In macOS 12 and later | No download. Processor time, memory and 16 kHz unverified. A window is ½ to 15 s | **First.** It tells speech from music and singing, among [over 300 kinds](https://developer.apple.com/videos/play/wwdc2021/10036/). Needs a small piece of Swift, or the crate `objc2-sound-analysis`. macOS only |
| **Apple's recognizer**, until its first phrase | In macOS 26; we ship a reader for it | Two languages on two sides: 4 at once, some 11% of a core and 90 to 100 MB (our estimate from T-12). Its language models must be on the Mac | **Second, only if none of the first three passes**: it is the dearest to run. Needs confidence, [quicker answers](https://developer.apple.com/documentation/speech/speechtranscriber/reportingoption) and two languages, which our reader does not ask for |
| **[Silero](https://github.com/snakers4/silero-vad)** | MIT; 10,984 stars; active | On a Mac it needs no runtime of ours: there is a [Core ML version](https://huggingface.co/FluidInference/silero-vad-coreml) (MIT, about 1 MB, changed in June 2026), converted by another party. Elsewhere, ONNX Runtime or `tract` | **Second, with the recognizer.** The same job as `earshot`, with a model to ship, a piece of Swift or Core ML bindings, and another way on Linux and Windows |
| **[Apple's `SpeechDetector`](https://developer.apple.com/documentation/speech/speechdetector)** | In macOS 26 | - | **Out.** Apple's page says it works only together with a transcriber, and it gave us nothing |
| **The microphone's own voice detection** ([Core Audio](https://developer.apple.com/documentation/coreaudio/kaudiodevicepropertyvoiceactivitydetectionenable)) | In macOS | - | **Out.** It belongs to an input device, so it covers the microphone only: it says nothing of the others' side |
| **WebRTC's detector** (`webrtc-vad` 0.4.0 on libfvad) | MIT and BSD-3. The crate's last version is of 2019 | Small, but needs a C compiler | **Out.** The same weight as `earshot`, unkept, and worse at speech against noise by [Silero's own comparison](https://github.com/snakers4/silero-vad/wiki/Quality-Metrics) (a rival) and `earshot`'s |
| **[TEN VAD](https://github.com/TEN-framework/ten-vad)** | Apache-2.0 with added conditions on its use | - | **Out**: not a licence we allow |
| **RNNoise** (`nnnoiseless` 0.5.2) | BSD-3 | Small | **Out**: made for 48 kHz, and it removes noise |

`earshot`'s table (theirs) scores it 0.93 to 0.94, Silero 0.94 to 0.95 and WebRTC 0.65 to 0.74, where 1
is perfect and 0.5 is chance. Their speech is not soft speech in a meeting, so it decides nothing here.

## 4. The sound

Never a meeting of the owner's or of anybody he knows. The far voices in English come from AMI, meetings
that were recorded to be published for research. Two sets: the first **tunes** each option's line; the
second **judges**, once, with the lines fixed. **No speaker, text, song or random number is in both.**

| Kind | To judge | To tune | Made how |
| --- | --- | --- | --- |
| Speech, normal | 40 clips | 20 | Half the Mac's own voices (`say`), half real people: in English, AMI's close microphones |
| Speech, **soft** | 60 | 30 | Real people only, turned down, over the hiss of a microphone. English: AMI's close microphones |
| Speech, **far** | 60 | 30 | English: the table microphones of AMI, as recorded. Spanish: real people put through a made-up room (echo of 0.4 to 0.8 s, speaker at 3 to 5 m), at the level AMI's have |
| Speech over noise | 40 | 20 | The normal ones with keys, a murmur or a fan |
| Keys | 40 | 20 | The maker of T-12 (`rig/probe/meet/speech.py`) |
| Music | 40 | 20 | Half made up as in T-12; half real songs, with a singer in most |
| Room, hiss, pure zeros | 40 | 20 | Made up |

- Every kind of speech is half Spanish and half English.
- **Short turns.** Clips last 10 seconds. In half of those with speech somebody says one thing of 1 to 2
  seconds, as "sí, te oigo", and the rest is the room.
- **Call sound.** Half the clips of each kind go through a call codec at a low rate (Opus, 16 kbps) and
  back, as the others' side arrives. The Mac's `afconvert` lists Opus for CAF files (`afconvert -hf`); at 16
  kbps it is not tried. If it refuses, the tool that does it is one more thing to ask for.
- **Its own room first.** Each clip begins with 5 more seconds of the same room with nobody speaking, joined
  with no jump, so that the level does not learn its floor from the voice. A voice counts as heard only by a
  "yes" after its first word; a "yes" in those 5 seconds is shown apart.
- **Speakers**, counted in the public indexes. None is in both sets.

| | To judge | To tune |
| --- | --- | --- |
| English: 4 AMI meetings of 4 people, **one from each of 4 different series** (a to d of one series are mostly the same people). Normal and soft from the close microphones, far from the table ones | 12 people | 4 |
| Spanish: the 13 men of OpenSLR 61 and the 6 people of its weather messages, 3 Argentinian women and 3 people from Spain | 10 men and 2 women; the 3 from Spain besides, shown apart | 3 men and 1 woman |

  **12 and 4 hold in Spanish even if the two sets share people.** The three Argentinians of the weather
  messages are in the index of women, so they are none of the 13 men: 16 different people for certain. Whether
  the 3 from Spain are others is not said, so no count rests on them.

**The levels, fixed before any sound is made** (mean level of the piece; 0 dB is the loudest a file holds):

| What | Level | Why this one |
| --- | --- | --- |
| Normal voice | -42 to -20 dB | As in T-12, so that the two can be compared |
| Soft voice | -45 to -55 dB | Begins where T-12 stopped |
| Hiss under the soft voice | -65 dB for half of the clips, -60 dB for the other half, to tune and to judge | The low part and the middle of T-12's rooms (-68 to -55 dB). It leaves 10 to 20 dB, and 5 to 15 dB, under the voice: soft, but a person would hear it. With -65 dB alone the careful level, which needs 6 to 12 dB, would be treated kindly. The two halves are shown apart |
| Room under the normal voice, the made-up far one and the music | -60 dB | The middle of T-12's rooms |
| Quiet clips and quiet starts | A third each: hiss at -65, room at -60, room at -55 dB. Pure zeros are clips of their own | The low, the middle and the loudest of T-12's rooms |
| Voice over noise | The voice at -40 dB; the murmur, the fan or the keys at -45 dB | A voice near the softest of the normal ones, and noise 5 dB under it: hard, and still understood |

These are choices, not measurements of his room: the level of a real one is still to be measured (slice 0, 0.9).

Then **30 starts of 5 minutes** to judge, since that is what the rule sees: 10 quiet with short turns, soft in
5 and far in 5, some 10 seconds in all, and in 3 of them the first words come in the first second, with no room
before; 10 of only room and hiss; 10 with keys and now and then a cough or a door. And 14 to tune: 10 quiet, 2
with speech, 2 with keys. A detector that is wrong in 1 clip of 40 is wrong nearly every other time in 5
minutes of 30 such clips, and the clips alone would hide it.

**To download, none of it done:**

| What | Source | Size | Licence |
| --- | --- | --- | --- |
| `earshot` 1.2.2 | crates.io | 56 KB | MIT or Apache-2.0 |
| Spanish voices, `es_ar_male.zip` and `es_weather_messages.zip` | [OpenSLR 61](https://www.openslr.org/61/) | 526 and 32.4 MiB | CC BY-SA 4.0 |
| English voices: 4 [AMI](https://groups.inf.ed.ac.uk/ami/corpus/) meetings, 3 to judge and 1 to tune; of each, one table microphone and the mix of the close ones; and its notes of who speaks when | [AMI](https://groups.inf.ed.ac.uk/ami/download/) | 288.5 MB (ES2004a, IS1009a and TS3003a to judge, ES2011a to tune) and 22.9 MB | CC BY 4.0 |
| 10 songs, most with a singer | Named below | 50.6 MB | CC BY |

In all, 948 MB. Every file with its address, size and fingerprint: [`sources.json`](../../spikes/who-hears/sources.json).

**The 10 songs**, all on Wikimedia Commons, which gives the fingerprint of each. The first 7 judge, the last 3 tune. Nobody
has listened to them: "sung" is what their pages say, or that a version without the voice exists (the first).

| Song | Author | Style | Sung | Size | Licence |
| --- | --- | --- | --- | --- | --- |
| [My Favorite Regret](https://commons.wikimedia.org/wiki/File:Josh_Woodward_-_07_-_My_Favorite_Regret.ogg) | Josh Woodward | acoustic pop | yes, English | 5.0 MB | CC BY 4.0 |
| [Diavolska shterka](https://commons.wikimedia.org/wiki/File:Balkandji_-_Diavolska_shterka.ogg) | Balkandji | folk metal | yes, Bulgarian | 5.4 MB | CC BY 2.0 |
| [Teresica hermana](https://commons.wikimedia.org/wiki/File:Mateo_Flecha_--_Teresica_hermana.opus) | Mateo Flecha, by Collegium Vocale Bydgoszcz | choir | yes, Spanish | 2.3 MB | CC BY 3.0 |
| [Ellens dritter Gesang](https://commons.wikimedia.org/wiki/File:Franz_Schubert_-_Ellens_dritter_Gesang.oga) | Schubert, by D. Fayne and U. Streibel | classical, one voice and piano | yes | 11.8 MB | CC BY 3.0 |
| [People Posture Play Pretend](https://commons.wikimedia.org/wiki/File:People_Posture_Play_Pretend_%28feat._ANRI%29_-_official_audio.ogg) | Jamie Paige | electronic pop | yes, English | 6.0 MB | CC BY 3.0 |
| [Don't You Know](https://commons.wikimedia.org/wiki/File:John_Hoopie_-_Don%27t_You_Know.ogg) | John Hoopie | rock | yes, English | 1.5 MB | CC BY 3.0 |
| [Hard Boiled](https://commons.wikimedia.org/wiki/File:Hard_Boiled_%28ISRC_USUAN1700076%29.mp3) | Kevin MacLeod | jazz | no | 5.8 MB | CC BY 3.0 |
| [Got Your Copy Right Here](https://commons.wikimedia.org/wiki/File:Gotyourcopy.ogg) | Andrew Gray | voice and piano | yes, English | 2.8 MB | CC BY 3.0 |
| [Just Give It Time](https://commons.wikimedia.org/wiki/File:Pierce_Murphy_-_02_-_Just_Give_It_Time.ogg) | Pierce Murphy | soul and blues | believed so | 4.3 MB | CC BY 4.0 |
| [Blueshift](https://commons.wikimedia.org/wiki/File:Airglow_-_04_-_Blueshift.ogg) | Airglow | synth-pop | no | 5.5 MB | CC BY 4.0 |

The sound stays out of the repository; only the numbers come in. Left out: OpenSLR 83 (its two
Midlands files hold 5 people), MUSAN (10.3 GiB, too big) and
[ESC-50](https://github.com/karolpiczak/ESC-50) (its licence forbids commercial use).

## 5. What is measured

For each option, on the same files in mixed order:

- clips and starts with a "yes", by kind, language, codec or not, short turn or not, real or made-up;
- how long after the first word it says so (median and the worst);
- **how long it takes to load**, two numbers: the first load in a new process, and a second one in the same
  process (median and the worst of 10 each). The Mac is not restarted for it: the first load after a restart is
  noted when he next restarts, and judges nothing;
- in a run at real speed with two sides for 5 minutes: processor time and memory (footprint, Apple's
  service included), and memory 10 seconds after it is let go;
- **a failure counts as a voice missed**, and is also shown in a column of its own;
- new lines of ours, new crates, size added to the app.

## 6. The rule, written before the run

**What is a "yes".** Each option has six lines to try and no more. No other knob is touched.

| Option | It says yes when | The six lines |
| --- | --- | --- |
| Careful level | In any 2 seconds, pieces of 100 ms add up to `T` that are `M` dB or more over that side's floor. The floor is the level under which the quietest tenth of its pieces lie, from the start until now, and never less than -75 dB, so zeros are not a floor | `M` 6, 9 or 12 dB; `T` 0.2 or 0.4 s |
| `earshot` | In any second, frames of 16 ms with a score of `S` or more add up to `T` | `S` 0.3, 0.5 or 0.7; `T` 0.16 or 0.32 s |
| Classifier | One window of `W` gives a confidence of `C` or more to any label of a person speaking. The labels are written down from Apple's list before the tuning; singing is not one | `C` 0.2, 0.4 or 0.6; `W` 1 or 3 s |
| Recognizer (second round) | One final text of `N` words or more, in either language, with a mean confidence of `C` or more | `N` 1, 2 or 3; `C` 0.4 or 0.6 |
| Silero (second round) | As `earshot` | As `earshot`, with `T` in its own blocks: 1 or 2 |

**How the tuning picks one**, in this order:

1. Every line that says yes to pure zeros, or to more than 1 of the 10 quiet tuning starts, is dropped. **If no
   line is left, the option is out.**
2. The most speech heard, clips and starts together.
3. The fewest yeses on keys and music.
4. If they are still equal, the line that says yes more easily, since a missed voice costs more.

The judging set is not opened before all lines are written down.

**Limits. One broken and the option is out:**

1. **Soft and far: none missed**, 60 of 60 each. Normal and over noise: at least 39 of 40 each.
2. **All 10** starts with speech keep the meeting.
3. Pure zeros are never a voice, and at least 9 of the 10 starts with only room and hiss close. If
   not, the rule would never run for him.
4. **The first load in a new process** takes 3 seconds at the worst of its 10. Sound waits for it meanwhile, and there is room for about 5 seconds of a call.
5. It stays inside the budget of a call (15% of a core, 400 MB, spec section 8), held against the detector alone and not on
   top of what a call already costs, and gives the memory back: 10 seconds after it is let go, at most 10 MB more than
   before it was loaded.

**Among those left:** the fewest yeses in the 80 clips of keys and music. Whatever is **within 4 clips of
the best** is a tie with it, and in a tie the first of this list wins: careful level, `earshot`,
classifier (second round: Silero, recognizer). It goes from least to most to carry.

**If the careful level passes the limits, the owner chooses**, whatever its yeses on keys and music: between
it, which we recommend, and the best of the others that passed. If he takes it, R-53 has to say "if nobody
has been heard" as "if nothing has been heard over the noise of the room".

**If none of the three is left:** the second round, same files, same rule. If that fails too, the rule stays
off and he is told. No line is moved to let one through, and no two options are mixed.

**The last gate is his own calls.** Before it may close anything, the winner runs on his first calls and
only writes down what it would have done: when a voice was heard and on which side, and when it would have
shown the notice or closed. Times only, no sound and no words. The reading after each call tells who was
right: if it has words, not dictated, before the moment it would have closed, that was a missed voice. It is
turned on after **10 calls with no missed voice that the reading found**, one of them at least a start with
nobody that it would have closed. A voice so soft that the reading misses it too is not seen here. **One missed
voice and it stays off**, and the choice is opened again. **These 10 calls hold back the release of 0.4**, since
R-53 does (spec 12.1). This writing down is not built yet.

## 7. Bias, and what the numbers can say

- **60 of 60 says less than it seems.** It still allows up to 5% missed (one-sided, 95%), and 39 of 40 up to 11%.
  The clips of one person are not independent: with 12 people and none missed, up to 22% of **people** could still
  be ones it does not hear, in each language. The claim is so: "none missed in 60 clips", with how many people they were, and
  never "it hears everybody".
- **Speech turned down is not whispering**, a made-up room is not a real one, and AMI's people, all our
  real English, are mostly not native speakers. In Spanish only 3 of the 16 certain people are women. Far Spanish is the weakest number of all. That is why the last gate is his own calls.
- **The quiet is easy for the careful level**: a steady made-up noise, where a real room creaks and hums. If it is wrong
  there, a meeting stays open, which is the harmless mistake, and his ten calls show it.
- **The first idea was `earshot`.** Against it: one author, and numbers of their own. The best case for the
  level: nothing to trust but plain code, and its mistakes are the harmless ones. The best case for the
  classifier: nothing to download, and it knows music. The best case for the recognizer: it passed already.
- **T-12 leans to the recognizer**: its 0.6 was chosen after seeing results. Here it is a line like any
  other, fixed on the tuning set.
- **The order for ties was chosen by us**, and favours less to carry. It is written here so that it cannot move.

## 8. What the run needs

- **The Mac, about 30 minutes in one go, after the build** (estimate). Some 5.7 hours of sound (480 clips
  and 44 starts), read from files: a few minutes for the level and `earshot`, not known for the classifier.
  Then 15 minutes at real speed for the three costs. A second round adds some 25 minutes. Not on GitHub's
  Macs: they have no recognizer, and the cost has to be his Mac's.
- No microphone, no permission, no window.
- The tool, [`spikes/who-hears`](../../spikes/who-hears/README.md) ([run on 25 December](../results/2026-12-25-who-hears-a-voice.md)), and the downloads of section 4 with a yes.
- After it: numbers in `docs/results/`, the critic, then the owner.

## 9. What is built already, whatever wins

Each option is a `VoiceDetector` (`crates/hyperme-core/src/meeting_voices.rs`): a piece of sound in; no,
perhaps, or yes out. The thread, the end at the first voice, and what happens when it fails are written
against a made-up one. The app does not turn it on, and may not before the owner answers OPEN 3 and OPEN 5
(spec 6.2). Live text (spec 12.1, step 7) will be another `Voices`, built over `MeetingReader`.

**The end waits for the answers.** A voice that begins just before the 5 minutes is told after them. So each
piece gets an answer, the meeting does not close until all the sound of before the 5 minutes has been
answered as "no", and 5 seconds with no answer is a detector that failed, which closes nothing. A
detector may say "no" only of what it has decided; the rest is "perhaps". What that means for each:

| Option | When it can say "no" | An empty call closes |
| --- | --- | --- |
| Careful level, `earshot` | At once. "Perhaps" from the first piece over its line until it adds up or its 2 seconds or 1 second pass | On time |
| Classifier | When a window is whole: the one that is being filled is always "perhaps" | 1 or 3 seconds late |
| Silero | In blocks of 32 or 256 ms | On time |
| Recognizer | When its text is settled, which took up to 63 seconds (T-12). Whether silence settles at all is not known | Up to 2 minutes late, the most that a "perhaps" is waited for. Its notice would then say "I'll stop in 1 minute" for longer than a minute |

**The winner needs a test of its own**: of sound that it has not decided it says "perhaps", and never "no". The
made-up detector cannot prove that, and a wrong "no" just before the 5 minutes closes a real meeting.

**Left to decide with the winner**, from the review of that code:

- **A detector that always fails** is tried again every 10 seconds for the whole meeting: about 1,000 warnings
  in 3 hours, and a model loaded each time. How often, and when to give up, is decided with its measured cost.
- **"Keep going" on the notice, with a recognizer** (`Hearing::Words`), does not move the question that
  comes 20 minutes after the yes. It touches live text only, not a detector of voices.
- **The microphone let go and taken again within 2 seconds** (a change of headset): that sound is in the file,
  but the detector never gets it. A voice said only then is not heard.
