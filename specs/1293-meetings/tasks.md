# Slices 0 and 1

The owner approved the spec on 24 December 2026. The T numbers are the [research](../../docs/research/2026-12-23-meetings-0-4.md)'s, section 4.8; T-11 and T-12 are new. Minutes are estimates.

## What needs the owner, in one place

**For slice 0: one sitting of about 20 minutes, and his Mac left alone for about 3 hours.** Before it, everything on the hosted Mac has run, and each step has been tried by a machine or by the coordinator.

| # | What he does | Why nobody else can | Minutes |
| --- | --- | --- | --- |
| O-1 | Allows the microphone and system sound to the test tool, when macOS asks; and the microphone to Chrome and Safari, if they do not have it, and whatever the coordinator's trial of 0.10 showed is needed to drive them | A first permission, on his own Mac | 2 |
| O-2 | With a scripted recording on, connects his Bluetooth headset, changes to the speakers and back, and turns it off | Real Bluetooth (P1) | 4 |
| O-3 | In Teams, Slack, FaceTime and WhatsApp, only those he uses: calls his own phone or a second device, mutes for 10 seconds, hangs up, and calls again at once. **The tool notes only which app uses the microphone or plays sound, and when. It records no sound** | His accounts (P7) | 3 for each, 12 at most |
| O-4 | Closes the lid for a minute and opens it | A real lid | 2 |
| O-5 | Unplugs the Mac, leaves it alone for the hour on battery, and plugs it back when he returns | A real battery | 1 |

He also says yes, beforehand, to each use of his microphone: O-2 (4 minutes, with him there), 0.8 (two hours) and 0.9 (10 minutes), the last two with nobody there. All that sound is deleted when its numbers are written. In 0.10 the Mac's input volume is at zero, checked before joining, so Meet gets no sound of the room.

**For slice 1: about 8 minutes, once, when 1d is ready.** Nothing in 1a, 1b or 1c needs him.

| # | What he does | Why | Minutes |
| --- | --- | --- | --- |
| O-6 | From his installed HyperMe, starts a meeting and allows system sound for the first time | P2 | 2 |
| O-7 | One real call of a few minutes, not of his work, with someone who has agreed, and its page read afterwards | P7 | 4 |
| O-8 | Looks at the card, the red sign and the page in pictures a machine made | P3 | 2 |

## Slice 0: measure before building

Throwaway tools. Numbers go to `docs/results/`. Invented speech with macOS voices. The tools have an identity of their own, so no permission of the owner's HyperMe is asked for, changed or reset, and his installed copy is not touched. Each tool ends by itself, and the witness checks it.

**On a hosted Mac, with nobody.** There a probe may write the permission records, as the first probe did ([results](../../docs/results/2026-12-09-rig-probe.md)); that never happens on a person's Mac (`rig/probe/guard.sh`).

| # | Task | Answers | Decides |
| --- | --- | --- | --- |
| 0.1 | T-10: allow system sound; look for Apple's recognizer and its two models; two virtual devices, one for each side | What a night run can prove | Where the rest of this table and slice 1's live checks run |
| 0.2 | The witness, and `CallSense`'s notices: a small app takes the microphone, plays sound and lets go; also Safari, Chrome and Firefox on a page of ours that opens, mutes and closes the microphone, with a second tab playing music | Can another program see our streams, a tap too? Do notices arrive? Does reading them ask for a permission? What does each browser do at a mute? | How AC-3, AC-6 and AC-9 prove an end; R-10 to R-14 |
| 0.3 | T-3: system sound allowed, refused, and with no answer for 90 s, while the same program has the microphone open | Does it harm the microphone? Is a refusal silence or an error? | App or helper (spec 6.1) |
| 0.4 | T-6: allowed by pressing macOS's own question, never by a written record (those carry no signature, so they would prove nothing), then a new build with the same signature, then with another | Does macOS ask again after an update? | What the card says after an update |
| 0.5 | T-8: the tool killed, and stopped without ending; output device gone; screen locked; another user's session | What is on disk, and does a stream survive | R-12, R-13, R-16 |
| 0.6 | T-11: the same clips from raw and from AAC at 32 kbps, in both languages | Words wrong, both ways | The file format (spec 6.4) |
| 0.7 | T-12: sound level in plain code against Apple's speech detector, on 40 clips each of speech, silence with keyboard, and music | Which one hears speech; its cost is measured in 0.8 | R-12, R-19 (spec 6.2) |

If 0.1 finds no recognizer there, 0.6 and 0.7 run on the owner's Mac from files, as T-1 did, with no permission and nobody present. If a permission cannot be set there, 0.3 and 0.4 move to his sitting (5 minutes more), and the coordinator is told before it is booked.

**On the owner's Mac, in the coordinator's turn, without him.**

| # | Task | Answers | Decides | The Mac is left alone for |
| --- | --- | --- | --- | --- |
| 0.8 | T-2: an hour with both sides and two recognizers, with 30 dictations of the test tool in it and the 30-second language reading while both run; on battery first, right after O-5; plugged in later, once he has plugged it back | Processor, memory, battery, key-down with and without | The hour's budget; app or helper | 2 hours and a bit |
| 0.9 | T-7 (after O-1): the other side through the laptop's speakers at three volumes, in an empty room by day. Someone speaking over it is mixed in afterwards, from a file | How often a line comes twice, and what the echo looks like | Slice 5, and the line on the page until then | 10 minutes |
| 0.10 | (After O-1; in a browser profile of its own, never his; if Safari cannot have one, Safari is left to 0.2.) Meet in Chrome and Safari with the project's test account: lobby, join, mute for 5 s and a minute, share, hang up, a second call at once, a second tab with music | What a real call page does, second by second | R-10, R-12, R-14 | 30 minutes |

**With him:** T-4 and the rest of T-5, by O-2 to O-4. Zoom: nobody has yet looked for a way to try it with no account and no terms to accept; if there is none, it joins O-3 (3 minutes more). An app nobody can try is left out of the call list and named.

**State, 24 December 2026:** 0.1 to 0.7 done, but for Safari in 0.2 (moved to 0.10) and another user's session in 0.5 (moved to slice 1c's live check). 0.8 to 0.10 and the owner's steps are left. Shorter versions of 0.8 and 0.9 are proposed in [the results](../../docs/results/2026-12-24-meetings-slice-0.md), "What is left"; this table stands until the owner accepts them.

**0.11** One page of results and the changes to the spec it asks for, read by the critic in a clean context.

**Done when** AC-1 holds: every row has its number, or says why it could not be had; the five choices are made by the rules already written; and any number that breaks a budget has gone to the owner. The paid part of who writes the notes is not here (spec, section 7).

## Slice 1: record by hand and read it

Four pull requests, in order, each with its failing test first. 1a needs only 0.2 and 0.10. The others wait for the whole of slice 0, which can change what is marked †.

| Pull request | What it does, in order | Proven by | Reviews |
| --- | --- | --- | --- |
| **1a. Knowing a call is on** (M) | The small call app and the witness in `rig/`; `CallSense` in core and its macOS side; the rig's clock if 1291 has not brought it; the idle check | AC-10, live at night | One critic; the architect, since it is a new trait that 1291 shares |
| **1b. Keeping and reading** (L, two parts) | First the writer, repair and limits out of `history.rs`, with dictation's own tests untouched and green. Then the tables, `erase` and the deletion; the fake system sound and the fake recognizer; Apple's reader †; the reading step | AC-16, AC-18, AC-20 | Two critics on the first part: it is dictation's code |
| **1c. Recording** (L) | `meeting.rs`, pure, with the table of R-12 and every sequence of AC-7; `Consent` and `Session`; the capture side with its deadline †; the hold; who hears speech †; the sign and the red icon; the dictation beside it. Its switch opens only in tests | AC-2 to AC-9, AC-14, AC-15, AC-35, AC-36 | Two critics, each asked to break it with sequences of events; design on the sign |
| **1d. By hand, whole** (L) | The card, the language and its bar, Copy message; the section and the page; keeping, small files †, delete; the line for macOS below 26 | AC-11 to AC-13, AC-17, AC-19 | One critic; design on the machine's pictures; the verifier on the whole of slice 1 |

**The owner's three steps come only after the verifier has passed slice 1** and each has been run by a machine as far as it goes. O-7 is an ordinary use of his own app with cleanup off, since slice 1 has none: nothing of it leaves the Mac and nobody but him reads it. Tests that a session reads follow section 11 of the spec and wait for AC-31.
