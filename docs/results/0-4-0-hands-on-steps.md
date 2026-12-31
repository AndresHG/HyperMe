# 0.4.0: every hands-on step, in one place

What no machine has settled for 0.4.0: two steps of live text, the 20 minutes, a real sleep, and one check
that only runs when started by hand. The format, columns and tags are those of [0.3.1's steps file](0-3-1-hands-on-steps.md).

No machine has seen N-1 to N-4 as they are written, and why is in the step. No hosted Mac has Apple's
recognizer.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1293](https://github.com/AndresHG/HyperMe/issues/1293), AC-30: live text | The test call, recording for some minutes, with both sides having spoken; another app in front | "Open the meeting's page and press Show live text. Then click the red sign." | On the page, what was said from the start of the recording, each line under Me or Others, and then what is being said. On the sign, the last two lines of it. The app in front keeps the keyboard while the words change | not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). A machine sees the window with made-up words (`e2e::live_text_is_not_stored`), and Apple's words with no window (`examples/live_text.rs words`) [not automated: #1629] | `app/web/src/lib/pieces/LiveText.svelte`, `crates/hyperme-platform/src/meeting_live.rs` |
| N-2 | #1293, AC-14 and AC-30: a dictation while live text catches up | As N-1, with live text closed, the call as long as it can be (catching up took 6 seconds at 10 minutes and 33 at 60), and the other app ready beside it | "Press Show live text and, while it says Catching up with the call, dictate a sentence into another app." | The whole sentence is pasted, its first word included | not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). A machine dictates beside three busy programs, which only stand in for the recognizer's load [not automated: #1629] | `crates/hyperme-platform/src/meeting_live.rs`, `crates/hyperme-core/src/dictation.rs` |
| N-3 | [#1630](https://github.com/AndresHG/HyperMe/issues/1630), AC-36: 20 minutes keep the call's sound | The Mac's own speakers playing a quiet tone that a program counts; "Who writes the notes" Off | "Start a meeting, press Keep going at 10 and at 20 minutes, and Stop at 21." | The call's file has the whole tone: nothing over 100 ms missing, or the recording opened again within 2 seconds with its line in HyperMe's log. The total missing is shown | not automated yet, #1630: hosted Macs lose sound by themselves, so no hosted run can answer for a user's Mac [not automated: #1630] | `crates/hyperme-platform/src/meeting_capture.rs` |
| N-4 | #1630, AC-8: a real sleep | A meeting recording | "Put the Mac to sleep from the Apple menu, wake it after a minute, and dictate a sentence." | The meeting has ended by itself, what was recorded is kept, and nothing records again. Hyper is in its place, and the sentence is pasted | not automated yet, #1630: a hosted Mac refuses to sleep. A machine sees a real lock (`live::sleep_ends_a_meeting`), and the rule is a unit test (`meeting::tests::sleep_closes`) [not automated: #1630] | `crates/hyperme-core/src/meeting.rs` |
| N-5 | #1630, AC-15: the budgets with a meeting open, and of 20 minutes of recording | A hosted Mac | "Start `meeting_budgets` by hand." | Key-down and the release of the key stay within their budgets with a meeting open; memory and processor time within theirs | MACHINE: a live check started by hand [run: live::meeting_budgets] | — |

## What was done

| Step | Result |
| --- | --- |
| N-1, N-2, N-4 | **Not done** |
| N-3 | Done once, on 31 December 2026, on the owner's Mac with the installed candidate. **NOT WHOLE: not a pass**, by the line set before it |
| N-5 | **RED**, [run once on a hosted Mac](https://github.com/AndresHG/HyperMe/actions/runs/53025168239) on 31 December 2026: one of its seven limits was missed |

N-3, by the reader agreed before the recording, and by a stricter one that also looks for torn sound. Both say NOT WHOLE:

| Measured | |
| --- | --- |
| The call's sound; the microphone's | 1,199.92 s; 1,199.94 s |
| Small breaks; torn stretches; times the recording was opened again; stretches of zeros on the microphone's side | 0; 0; 0; 0 |
| Against the clock | 0.013 s |
| Another sound hid the tone, so nothing can be said of that time | 2.1 s |

Why it is not a pass: the first "Still in the meeting?", at 10 minutes, was answered with **Keep going**. The second went
unanswered, so HyperMe ended the meeting by itself. The files stop at the question, 30 seconds before the end the
reader expects and 0.08 s short of 20 minutes. That cut is as specified (spec 1293, R-12 and R-13: what is recorded
after the question is held apart, and deleted if nobody answers). For the same reason the microphone's file is not the
0.2 s shorter that **Stop** would leave.

The coordinator's reading, which does not change the result: no lost sound was seen in the time recorded, and the run is
not repeated. Not checked by the reader: up to 0.15 s missing from the user's own side.

N-5, with one meeting of 20 minutes in which 10 dictations were made:

| Measured | Without a meeting | With one | Limit |
| --- | --- | --- | --- |
| Key-down to recording, median | 29.5 ms | 16.5 ms | 5 ms more |
| Key release to text, median | 159.5 ms | 155.5 ms | 800 ms |
| Memory at minute 20 | | 70,566 KiB | 409,600 KiB |
| Memory, from minute 5 to 20 | | 960 KiB more | 10,240 KiB more |
| **Memory 2 minutes after the meeting** | 59,238 KiB before it | **69,014 KiB: 9,776 more** | **5,120 KiB more** |
| Processor | 0.30% of a core before it | 4.48% inside, 0.25% after | 15% inside |

Most of that memory was there at minute 5, in all four of HyperMe's processes. The cause is not known.

Does each meeting add more? A second test, written for this question and not in the repository, [ran on a hosted
Mac](https://github.com/AndresHG/HyperMe/actions/runs/53035012779) with the same app: one start, as many minutes with no
meeting, then three meetings of 5 minutes, each stretch with 10 dictations and a reading 2 minutes after it. The rule was set
before it: at most 3 MB more after the third meeting than after the first. **It was 0.75 MB: within the rule.**

| Memory, in KiB | At the start | No meeting | Meeting 1 | Meeting 2 | Meeting 3 |
| --- | --- | --- | --- | --- | --- |
| All four processes | 58,550 | 60,950 | 65,862 | 66,454 | 66,630 |
| HyperMe's own | 25,810 | 25,906 | 30,482 | 30,690 | 30,466 |
| The page's | 19,586 | 21,202 | 21,570 | 21,954 | 22,354 |

HyperMe's own process keeps about 4.5 MB from the first meeting and no more after it. The page's grows by about 0.4 MB in each
stretch with a meeting, and is not shown to stop; whether that is the meetings or the dictations is not known. A first try of this test gave no answer:
its script left a question unanswered and the meetings ended early.

N-5 stays red. The owner accepted 0.4.0 with it as a known limit, in the candidate's record; the cause is
[#1677](https://github.com/AndresHG/HyperMe/issues/1677).

The owner also had two real calls in Google Meet in Brave with the candidate. In the first, "Transcribe?" did not come and
**Start meeting** recorded the call; in the second it came. Nothing was measured in them.
