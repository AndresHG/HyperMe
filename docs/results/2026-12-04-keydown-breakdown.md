# Key-down to recording, mark by mark (#441), 2026-12-04

- Machine: MacBookPro18,3, Apple M1 Pro, macOS 26.6.2, built-in microphone (48 kHz, 1 channel)
- Build: this branch, release with `custom-protocol,gate391`; test copies from `target/release`
  with the "HyperMe Dev" config, each stopped by its pid
- Method: the in-app synthetic taps of `scripts/gate-391.sh` (`HYPERME_PERF_TAPS=20`, one tap
  every 1.6 s, each held 100 ms and cancelled), marks in `HYPERME_PERF_LOG`. Percentiles as the
  gate script takes them (nearest rank: the 90th is the 18th of 20)
- Load: other sessions were building on the same Mac; load average 10 to 16 during runs 3 and 4, 13 to 27 during run 5
- Network: not involved. Numbers only

## The marks

All times are milliseconds from `press`, the moment a tap is sent on the channel the event tap
sends real presses on.

| Mark | Where |
| --- | --- |
| `mic start` | `CpalMicrophone::start` entered: the channel, the engine loop and the secure-input check are behind it |
| `mic play` | the device chosen and the stream ready, just before `play()` |
| `mic started` | `play()` returned (Core Audio's `AudioOutputUnitStart`) |
| `first sample` | the first callback's arrival less its length: the first audio actually captured |
| `first buffer` | the first callback's arrival (written at stop, never from the audio thread) |
| `sound played` | `NSSound` has taken the start sound |
| `recording` | the app's status task has the engine's Recording (the gate's measure) |
| `drawn recording` | the pill's first frame |

## Before: runs 1 and 2

Run 1 is the 0.1 bead (preview off); run 2 is Hyper in the native bubble, as gate 3 ran it.
Median / 90th / slowest of 20 taps.

| Mark | Run 1, bead | Run 2, Hyper |
| --- | --- | --- |
| `mic start` | 0.7 / 1.4 / 3.3 | 0.5 / 1.3 / 2.1 |
| `mic play` | 1.5 / 2.5 / 87.1 | 1.2 / 2.2 / 97.7 |
| `mic started` | 59.8 / 66.3 / 132.1 | 59.5 / 64.6 / 145.4 |
| `first sample` | 57.9 / 64.6 / 150.2 | 57.8 / 63.0 / 144.7 |
| `sound played` | 72.6 / 83.4 / 209.1 | 69.8 / 79.9 / 202.1 |
| **`recording`** | **73.6 / 85.0 / 211.2** | **70.6 / 81.4 / 208.3** |
| `drawn recording` | 96.9 / 113.0 / 250.0 | 83.8 / 97.1 / 237.7 |

Steps between marks, run 1 (run 2 the same within 2 ms):

| Step | Median / 90th / slowest |
| --- | --- |
| Press to the microphone's start (channel, engine, secure input) | 0.7 / 1.4 / 3.3 |
| Choosing the device (2 to 8 ms with a preference list; none here) | under 1 |
| `play()`: Core Audio starts the input device | 57.1 / 61.6 / 64.6 |
| The start sound, on the dictation's thread, before Recording | 13.4 / 20.0 / 77.0 |
| Recording to the status task | 1.1 / 2.1 / 2.6 |

What this says:

1. **The microphone's start is the cost.** `play()` takes 42 to 66 ms. It falls into two
   clusters, about 43 ms and about 60 ms, with nothing in the app to tell them apart. The
   first captured sample comes 1 to 2 ms before `play()` returns, so that return is an honest
   "recording" moment.
2. **The start sound was in the way.** The engine played "Tink" before sending Recording, and
   `NSSound` holds the calling thread for 13 ms at the median and up to 77 ms.
3. **The hotkey path costs under 1 ms**: channel hops, the engine loop, the secure-input check
   and the runtime lock.
4. **The first tap after launch** builds the stream (`mic play` 87 to 98 ms) and loads the sound.
   It is the slowest tap of every run and gate. It does not reach the gate's 90th percentile,
   which skips the two slowest of 20.

**Do the synthetic taps measure a real fn press?** Yes, from the channel on. `perf_taps` sends
`Event::KeyDown` on the same channel that the event-tap callback sends it on with `try_send`.
Everything after that is shared. The taps leave out the OS's delivery from the keyboard to the
event tap (HID, the window server, the session tap), which this method cannot time. The tap
callback now writes a `tap` mark so a real press can be timed from there on.

## The fix

- The engine sends Recording before the start sound (`dictation.rs`; test
  `recording_does_not_wait_for_the_start_sound`).
- That alone did not move the mark (run 3: `recording` still 1 ms after `sound played`). The
  status task, woken by the engine's send, waits in the engine worker's LIFO slot, which other
  tokio workers cannot steal, until `NSSound` lets the worker go. So `SystemSounds::play` now
  hands each sound to one long-lived thread and returns at once. That is what the `Sounds`
  trait already promised ("plays a sound without blocking"). Test:
  `handing_off_never_waits_for_the_player`. The thread waits in `recv`, so idle CPU stays at zero.

## After: run 4

0.1 bead, 16 taps (the copy started slowly under load, so 4 taps fell after its stop).

| Mark | Median / 90th / slowest |
| --- | --- |
| `mic start` | 0.2 / 0.3 / 0.3 |
| `mic started` | 43.7 / 117.1 / 156.1 |
| `first sample` | 42.7 / 132.4 / 154.3 |
| **`recording`** | **44.6 / 118.7 / 158.0** |
| `drawn recording` | 74.8 / 173.0 / 184.2 |

`mic started` to `recording` is now 1.0 / 1.9 / 3.7 ms (it was 14.9 / 22.0 / 79.1). The
median is under 50 ms. The 90th percentile is not: of 16 taps, 13 started the device in 42 to
47 ms, and the slow three were the first tap (stream build) and two device starts of 100 and
156 ms. One of those also waited 109 ms before `play()`, in the device lookup, under the
heavy load of that minute.

## After: run 5, Hyper, under heavier load

Hyper in the native bubble, 20 taps, load average 13 to 27 (other sessions' builds peaking).

| Mark | Median / 90th / slowest |
| --- | --- |
| `mic start` | 0.3 / 0.6 / 5.0 |
| `play()` itself (`mic play` to `mic started`) | 72.9 / 124.6 / 208.9 |
| `first sample` | 74.0 / 186.5 / 202.0 |
| **`recording`** | **81.5 / 176.0 / 236.1** |
| `drawn recording` | 108.8 / 240.5 / 276.7 |

Recording still follows `play()` by 3.9 / 9.8 / 24.9 ms. Under that load the start sound is
taken 26 ms after the microphone, at the median, and up to 158 ms. Before the fix all of that
sat in front of Recording. What is left is Core Audio starting the device. Under load it takes
73 ms at the median and over 120 ms at the 90th percentile, against 42 to 60 ms on a quieter
Mac. That fits gate 3's spike.

## The occasional 160 ms 90th percentile (gate 3)

Gate 3's Hyper run had at least three taps at 159 ms or more. Neither run 2 (Hyper, 20 taps,
2nd slowest 83 ms) nor run 1 repeated it. From the breakdown, a tap that slow can only come
from:

- a slow device start: 100 to 156 ms in run 4, up to 209 ms in run 5, and up to 121 ms in a
  probe that ran alone on 27 November (`2026-11-26-mic-start-latency.md`). It is Core Audio's,
  and it grows with the load on the Mac;
- the start sound holding the thread: up to 77 ms in runs 1 and 2. With the sound off the
  dictation's thread, that part is gone.

Gate 3's own marks are gone, so which of the two it was cannot be said. The new marks will say
next time.

## Thread priority probe

`crates/hyperme-platform/examples/mic_start_qos.rs`, 30 starts each, 1.5 s apart:

| Thread QoS | `play()` returns | First sample |
| --- | --- | --- |
| Default | 54.0 / 63.7 / 64.9 | 53.2 / 62.3 / 63.6 |
| User-interactive | 46.3 / 95.5 / 173.5 | 45.8 / 88.5 / 166.4 |

The median moves by 8 ms and the tail gets worse. Raising priority is not a fix, so it is not
in this change.

## Can 50 ms be reached without keeping the microphone on?

Not reliably. What is left between the press and the first captured sample is Core Audio
starting the input device: about 42 ms on a good start and about 60 ms on a bad one, with a
tail past 100 ms. Apple's documentation offers no way to start capture faster from a stopped
device. `AVAudioEngine.prepare()` only preallocates resources, which the built stream already
has; `cpal` builds and initialises the audio unit once and only starts and pauses it. A started
unit means an I/O cycle comes in the near future, at no fixed delay. The only ways under 50 ms
at the 90th percentile keep input running, which lights the microphone indicator. That is the
owner's decision.

Options for the owner (none of them is in this change):

1. **Accept the device start.** About 43 to 60 ms on a quiet Mac, more under load. Recording
   now follows the first captured sample by 1 to 4 ms, and the indicator is off while idle.
2. **Keep input running briefly after a dictation.** For a few seconds after each one, the next
   dictation starts in about 1 ms. The indicator stays lit for those seconds. Idle stays dark.
3. **Keep input running while HyperMe runs.** About 1 ms every time. The indicator is always
   lit, the microphone is always in use, and it costs battery. The owner ruled this out
   earlier (option B, 26 November 2026).
4. **Build the stream at launch** (only once the microphone permission is granted), so the
   first dictation after launch saves its 90 to 100 ms build. It does not change the median or
   the 90th percentile. It would need a check that building alone neither lights the indicator
   nor asks for permission.

## The owner's decision (4 December 2026)

Relayed by the 0.2 coordinator, the owner's words:

- On the budget: "Accept ~45 ms (Recommended)", on the option that read: the microphone light
  stays off whenever you're not dictating; a busy Mac sometimes takes 60 to 120 ms. That is
  option 1. Input is never kept running, and the budget line in `CLAUDE.md` stays as it is.
- On the first dictation: "Yes, prepare at launch (Recommended)", only if it's proven not to
  light the microphone indicator or prompt. That is option 4. It comes as a separate change
  stacked on this one.

## Prepare at launch: run 6

The stream is built at launch, on a short-lived thread, only when macOS reports the microphone
permission as granted (`AVCaptureDevice authorizationStatusForMediaType:`, a read that never
prompts). It is left paused: building initialises the audio unit (`playing: false` in `cpal`
0.18) and only `play()` starts it.

One test copy (Hyper in the native bubble, 20 taps from 10 s after the runtime started, about
50 s, stopped by its pid), load average 24. Alongside, for the same minute, each stopped by its
pid:

- A read-only watcher of Core Audio's per-process `kAudioProcessPropertyIsRunningInput` (the
  state the microphone indicator follows), every 250 ms. It opened no device.
- `log stream` on `com.apple.TCC`. Only the test copy's own requests are counted below.

| Check | Result |
| --- | --- |
| The test copy running input from launch to the first tap (about 20 s, the stream prepared) | never (0 of 78 samples) |
| The test copy running input during the taps | yes, as expected |
| Microphone requests from the test copy | 2, both `preflight=yes` (a status read), both allowed; no prompt |
| Prompts from the test copy (any permission) | 0 |
| `mic play` (the stream build before `play()`), slowest of the taps | 2.0 ms; the first tap 0.5 ms (87 to 98 ms before, 112 ms in run 5) |

Pass: building the stream lights no indicator and brings up no prompt, and the first dictation
no longer pays for the build. Median / 90th / slowest of the 18 complete taps, at load 24. Of
the 20 taps, the 20th was never sent: the copy was stopped at 50 s, and its slow start under
load put the first tap about 20 s after launch. The 12th was sent while the engine was still
ending the 11th (that tap's stop wrote its marks about 0.8 s late), so it started nothing:

| Mark | Median / 90th / slowest |
| --- | --- |
| `mic play` | 0.4 / 0.8 / 2.0 |
| `mic started` | 49.8 / 56.9 / 94.3 |
| **`recording`** | **54.2 / 69.5 / 111.2** |

On a Mac where the permission was never given, the status reads "not determined", so no
device is touched at launch and the first dictation's start brings up macOS's prompt as before
(test `without_permission_prepare_opens_nothing`). That state could not be run here without
resetting the owner's permissions.

## Prepare at launch: idle footprint (run 7)

One test copy of this branch (4cb69b4, release with `custom-protocol,gate391`, the "HyperMe Dev"
config), no taps and no microphone use beyond the stream prepared at launch. After 20 s, the
physical footprint (`footprint`, as `scripts/gate-391.sh` reads it) of the copy and the three
WebKit helpers that started with it was sampled every 10 s for 60 s. The copy was then stopped
by its pid. Load average was 75 to 131 from other sessions' builds; memory free 30%.

| Process | Footprint, 6 samples |
| --- | --- |
| HyperMe (the copy), AVFoundation linked and the stream prepared | 20 to 21 MB |
| WebKit GPU | 3.2 MB |
| WebKit Networking | 3.8 MB |
| WebKit WebContent | 4.0 MB |
| Total | 31 to 32 MB |

Against gate 3 the same day (`2026-12-04-hyper-gate-3.md`, 96f279b, without prepare), whose
copy read 26.0 MB (0.1 bead, idle) and 24.0 MB (Hyper): the app's own footprint shows no growth
from linking AVFoundation and holding a prepared, never-started input stream. The helpers are
not comparable: this copy never showed the pill or took a tap, so its web page did little, while
gate 3 measured after its taps. The idle budget (under 100 MB) holds either way. A same-commit
"without" would need a second copy built without prepare; it was not run.
