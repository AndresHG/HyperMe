# Apple's detector for an empty call: its memory (#1384, #1560), 25 December 2026

**The problem.** The detector the owner prefers takes some 50 MB while it listens, and 2 minutes after two calls of three it had not given them back
([the counted run](../results/2026-12-25-who-hears-a-voice.md)). The limit is 10 MB, 10 seconds and 2 minutes after a call, and stays.

**The order proposed:** the trial first, outside the app (section 1). Only if the detector passes it is its memory worth solving, and then inside the app before a program (2 to 4).
Read by the architect on 25 December: the order is right, section 4 is not approved for code. What was found is answered here.

## 1. The trial needs nothing in the app

The first 10 calls close nothing: they only tell when the detector would have closed. HyperMe keeps the sound of a call for 30 days unless he sets less, one file for each side. So **the test tool can hear those files afterwards, on the
owner's Mac**, and write the same things: times, the side heard, yes or no. No code in the app, no memory, no process, and if the trial fails nothing more is built.

- **What it can't show:** the cost while a call is on (measured apart), and the live path: sound in pieces, holes, hang-up, sleep, a detector that falls behind. So once built, it first runs **in the app closing nothing** for a few calls, and its answers are compared with the tool's on the same files. How many is the owner's to say.
- Dictated parts are left out by their times: the file has silence there, and the live detector gets nothing. The first version keeps the raw sound, as the detector would get it. Once small files (AAC) are in, that is said beside the result.
- **Whether somebody spoke** is told by the meeting's own text, and **the owner confirms every call that the tool would have closed**: the text can miss the same voice, above all in the other language.
- One of the 10 has to be a start with nobody. HyperMe offers to delete an empty meeting (R-42), so he keeps that one. Other 5-minute stretches of the calls can be judged too, told apart from the 10.
- **It needs the owner's yes**, since it is a tool of ours over his recordings. Nothing leaves his Mac, and the repository gets totals only.

## 2. Is the memory kept, or only not given back yet?

Not known. The run that failed dropped the detector without telling it that the sound had ended; call 1 gave everything back all the same. The tool's new run, `tidy`, is five calls of a minute, each in its own autorelease pool, told
that the sound has ended and waited for. Calls 1 to 3 do nothing more. After call 3 it writes the memory by kind, calls `malloc_zone_pressure_relief`, and writes it again. Calls 4 and 5 ask for the relief at once.

**What decides, written before the run. The first row that fits wins** ("inside": both limits, in each of those calls; a load of 8 or more and it does not count; Apple's service is judged in `rounds`):

| Result | Then |
| --- | --- |
| Calls 1 to 3 inside | `rounds` (three calls of 5 minutes, the old limits), ending it properly. If it fails: `rounds` with the relief |
| 1 to 3 over, 4 and 5 inside | `rounds` with the relief |
| 4 or 5 over, but after call 3 within 10 MB of before once asked | Asked too early. The relief some seconds after the end, inside the 10-second limit, in `rounds` |
| `rounds` passes, either way | **No program** |
| Over after call 3 even when asked, or `rounds` fails with the relief at its best moment | Kept: section 4. The memory by kind says what |

`rounds` has no relief yet: it is added when this run says at which moment.

If ending it goes into the app: today the detectors are dropped before their yes is told (`meeting_voices.rs:155`), so a slow end could turn a heard voice into a failure. It has to tell first, and wait less than the recorder's 5 seconds.
The relief covers the whole app's memory: on the detector's thread, never during a dictation, and key-down at most 5 ms slower (spec, section 8).

## 3. What we already have

- **Apple's recognizer does not run during a call yet**: the first version reads afterwards, and the live text comes after his first call. There is no recognizer to ask at no new memory.
- **`SpeechDetector` is ruled out.** Beside the recognizer, as Apple asks, at its three levels, it gave no result on any clip, speech included ([slice 0](../results/2026-12-24-meetings-slice-0.md), T-12).
- **"No words" alone is not enough**: Spanish read as English was heard in 0 of 120 clips. Both languages on both sides would cost some 11% of a core and 90 to 100 MB, our estimate.
- Once the live text runs in every call, this is worth asking again.

## 4. If it has to be a program: HyperMe itself, started again

We sign and ship one program, `hyperme`. It would start a second copy of itself with one argument, handled as `main`'s first line. Nothing more to sign or install, and no size but the detector's own code.

| Question | Answer |
| --- | --- |
| **What it hears and says** | Both sides' sound through a pipe, from the app, which already has it. Back come no, perhaps or yes, with times. It never opens the microphone; no sound or text on disk, no network |
| **What macOS asks** | Nothing is expected. To be proven on a hosted Mac, then in the signed app with the owner there |
| **How it ends** | At the first voice or the end of the call the app ends it, by its own process id, and collects it. It also leaves by itself when the pipe closes **or** when its parent goes: another program started at the same moment may hold the pipe open |
| **The wrong program at that path** | An update may have replaced the app. An older one would not know the argument and would start for real, so the copy gets `HYPERME_REQUIRE_TEST_COPY`, which stops an installed one, and must first send its version. Anything else is a failure |
| **If it fails or hangs** | `Said::Failed`: nothing closes. Each answer has a time limit under 5 seconds. The recorder listens again every 10 seconds after a failure, so starts are limited for each meeting |
| **Where it goes** | A `VoiceDetector` **under** `VoiceThread`, which already has the thread, the queue and the failure. One copy for both sides |

**What it must pass:** the limits of the memory, over five calls; the app, the copy and Apple's service together under 15% of a core and 400 MB; the first answer within 3 seconds, its start included. No file of HyperMe's data, logs or crashes opened, no keychain, no window.
No copy left a second after the app is ended hard, with another child running. Sleep and wake in a call. The nightly budget check, the installer (`bundle-macos.sh`) and the test that forbids starting programs (`tool_starts_tests.rs`) know about it.

**Size L**, with changes to the spec (6.5, 12.1 and what passes between two processes on this Mac), and two reviews. Not taken: a small program or an XPC service of its own, each a second thing to sign and update.
