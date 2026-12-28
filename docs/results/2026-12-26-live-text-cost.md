# What live text costs, 26 December 2026

Spec [1293](../../specs/1293-meetings/spec.md), 6.2b and section 8: live text reads the two sound files of a call while they are recorded, with Apple's recognizer on the
Mac. The limit for a call with live text open is 15% of one core, once it has caught up, and 400 MB, HyperMe and Apple's service together.

**Result.** Once it has caught up, live text takes 7 to 8% of one core (worst minute 8.0%) and about 65 MB, within both limits; the app's own idle memory is not in that figure. Opened late it first reads what was said
before, as fast as it can: **about 2.6 to 2.8 cores for 6 seconds at minute 10, and for 33 seconds at minute 60.** That burst is over 15%, which is the limit for the steady state after it (coordinator, 26 December). Never opened, it costs nothing that shows: the call takes 0.3% of a core.

## Setup

| Item | Value |
| --- | --- |
| Date | 2026-12-26 |
| Machine | MacBookPro18,3 (M1 Pro, 10 cores, 16 GB), macOS 26.6.2, on mains power |
| Network | Not used |
| Code | bfe1524, release build of `crates/hyperme-platform/examples/live_text.rs`: HyperMe's own live text, file writer and store, not the whole app |
| Speech | An invented Spanish meeting (T4 of `spikes/meet-notes`), read by macOS voices, 45 minutes, begun again where the call is longer. Files only: no microphone, no window, nothing played |
| Other load | No builds. Load 1.8 to 5.8, up to 9.3 in the case with a third text |
| Samples | Every 5 seconds, from `ps` and `footprint`. One run of each case |

## CPU, as a share of one core

| Case | Catching up | CPU spent on it | After it: median | Worst 5 s | Worst minute |
| --- | --- | --- | --- | --- | --- |
| Never opened, 5 minutes | none | none | 0.2% | 0.4% | 0.3% |
| Opened at minute 10 | 5.7 s | 14.7 s | 7.8% | 9.3% | 8.0% |
| Opened at minute 10, while a third text is read | 7.3 s | 28.6 s, the third text's part included | 7.3% | 9.5% | 8.0% |
| Opened at minute 60 | 33.3 s | 94.1 s | 7.2% | 8.5% | 7.6% |

Of the 7 to 8%, about 2% is the program and the rest Apple's service. The figures after catching up begin 5 seconds later, and in the third case once the third text was read, which took
18.1 s for 45 minutes of sound.

## Memory

| Case | Program, without the sound it holds to record | Apple's service: median, worst | Together, worst |
| --- | --- | --- | --- |
| Never opened | under 1 MB more | 0 | under 1 MB |
| Opened at minute 10 | 3 to 5 MB | 47, 58 MB | 63 MB |
| Opened at minute 10, a third text | 4 to 6 MB | 53, 87 MB | 92 MB |
| Opened at minute 60 | 3 to 6 MB | 54, 60 MB | 66 MB |

The program keeps all the invented sound in memory (173 MB), which the app does not, so that is taken away. The app's own idle memory is not in these figures.

## The recording beside it

The slowest write of a tenth of a second of sound took 3 to 4 ms in three cases and **149 ms in one** (opened at minute 10). It happened once and the cause is not known.
The app would lose nothing for that: each stream has a queue of 2 seconds before the writer (`meeting_capture.rs`), which this program does not use.

## What this does not say

- **How long a word takes to show.** The program printed 0 to 100 ms at half and 200 ms at the 95th percentile, but it takes Apple's own time for the end of the words, which can run ahead
  of them. It is not proof of the 2 seconds of AC-30; [T-1](2026-12-23-two-recognizers.md) measured about 0.6 s another way.
- **A dictation begun beside live text.** That needs the microphone, with the owner there. A dictation begun while it catches up is the case to try.
- **A whole hour open.** Five to six minutes were measured in each case; slice 0 measured the hour (5.4 to 6.8%, 59 MB).
- English, a louder room, battery, or a Mac in use.
