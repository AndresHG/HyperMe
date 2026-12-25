# Apple's detector for an empty call: its memory (#1384, #1560), 25 December 2026

**The problem.** The detector the owner prefers takes some 50 MB while it listens, and 2 minutes after two calls of three it had not given them back
([the counted run](../results/2026-12-25-who-hears-a-voice.md)). The limit is 10 MB and stays. Status: a design, for the architect to read. No code of the app before that.

**When it listens.** From the start of a call to the first voice of either side, which is seconds in most calls. Only an empty call takes the full 5 minutes (R-53).
Whichever way below, the first 10 calls only write down times, the side heard, and yes or no.

## 1. First: is it kept, or only not given back yet?

Not known. The run that failed dropped the detector without telling it that the sound had ended. The same code gave everything back once, 24 seconds after call 1.
So the test tool gets a run, `tidy`: five calls of a minute, everything made and let go inside its own autorelease pool, in the order of Apple's header (end the sound, wait for
the last answers, take the requests out). It writes the footprint and what the code still holds, 10 seconds and 2 minutes after each call. Then it calls
`malloc_zone_pressure_relief`, which asks the allocator to return what is free, and writes both again.

**What decides, written before the run** (limit: 10 MB more than before the first call; a load of 8 or more and it does not count):

| After calls 1 to 5 | Then |
| --- | --- |
| Inside at 10 seconds and at 2 minutes, all five | Ending it properly may be enough. `rounds` (three calls of 5 minutes, the old limits) has to confirm it, and runs without the relief. **No new program** |
| Over, but inside after the relief, all five | The same, with the relief called as the detector ends, and `rounds` changed to do so. Its cost in time is measured, since it covers the whole app's memory |
| Over even so, in any of the five | Section 3 |

The relief after one call may help the next. If only calls 2 to 5 pass at 2 minutes, `rounds` settles it. The first voice makes the real listening shorter than these.

## 2. What we already have

- **Apple's recognizer does not run during a call yet.** The first version records and reads afterwards; the live text (step 7) comes after his first call. So today there is no recognizer to ask at no new memory.
- **`SpeechDetector` is ruled out**: tried beside the recognizer, as Apple asks, at its three levels and with its results asked for, it gave none on any clip, speech included
  ([slice 0](../results/2026-12-24-meetings-slice-0.md), T-12). Why is not known.
- **The recognizer's "no words" is not enough alone**: Spanish read as English was heard in 0 of 120 clips. It needs both languages on both sides, four at once: some 11% of a core and 90 to 100 MB, our estimate.
- **Once the live text runs in every call**, its words can end the listening too, and the detector may no longer be needed. To look at again then, not a reason to wait.

## 3. If it has to be a program: HyperMe itself, started again

**Which one.** We sign and ship one program, `hyperme`. It starts a second copy of itself with one argument, and `main` looks at that argument before anything else: before the logs, the
settings, the database, the keychain and the window code. That copy does nothing but listen. Nothing more to sign, install or update, and no size but the detector's own code.

| Question | Answer |
| --- | --- |
| **What it hears** | The two sides' sound, 16 kHz, which the app already has, through a pipe. It never opens the microphone or the system sound: capture stays in the app (spec, 6.1) |
| **What it says** | For each piece: no, perhaps since, or yes until, as `VoiceDetector` already does. No sound, no text |
| **On disk and network** | Nothing. It opens no file of ours and no log; a fault is told to the app, which writes it. It starts with an empty environment |
| **How it ends** | At the first voice, at the end of the call or on a failure, the app closes the pipe, and ends that copy by its own process id if it is still there after a second. If the app quits or crashes, macOS closes the pipe: the copy reads the end and leaves. A thread of its own reads the pipe, so a detector that hangs does not keep it alive |
| **If it fails or is slow** | `Said::Failed`, as with any detector: R-53 ends for that meeting and nothing closes. It is not started again in that call |
| **What macOS asks** | Nothing is expected, since it uses no microphone and no window. To be proven before it is built in: a run on a hosted Mac, and then the signed app with the owner there |
| **What he could see** | A second "hyperme" in Activity Monitor while it listens. No icon in the Dock |
| **Where it goes in the code** | Behind `Voices`, in place of `VoiceThread`. The recorder and the rules do not change, and Linux and Windows can have another detector there |

**The dangers.** An argument handled too late would start a second HyperMe, with its keys and its database: the test starts the real binary and requires that no file is opened and no window made. A copy left
behind: a test ends the app hard and requires that the copy goes within a second. The scripts that look for `hyperme` by its path (the budget's nightly check, the installer) must take the older or the parent.

**What it must pass:** the app 2 minutes after a call within 10 MB of before, over five calls; the copy and the app together at most 15% of a core and 400 MB while it listens; the first answer in the 3 seconds
of the plan, its start included. The copy maps the whole binary (52.6 MB on disk), so its own footprint is measured, not taken from the tool's.

**What it costs:** a small protocol over the pipe, the start and the end of a process, and the tests above: size L with the detector. The spec's 6.5 and 12.1 change, and its privacy table says that the sound passes between two processes of HyperMe on this Mac.

**Not taken:** a small program of its own beside `hyperme` (a second thing to sign and to update, for less memory in the copy: only if the copy is too heavy), and an XPC service (macOS starts and ends it well, but it needs a bundle, a signature and a Swift or Objective-C side of its own).
