# 0.4.0: every hands-on step, in one place

What no machine has settled for 0.4.0: two steps of live text, the 20 minutes, a real sleep, and one check
that is written and was never run. The format, columns and tags are those of [0.3.1's steps file](0-3-1-hands-on-steps.md).

No step here has been seen by a machine as it is written, and why is in the step. No hosted Mac has Apple's
recognizer.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1293](https://github.com/AndresHG/HyperMe/issues/1293), AC-30: live text | The test call, recording for some minutes, with both sides having spoken; another app in front | "Open the meeting's page and press Show live text. Then click the red sign." | On the page, what was said from the start of the recording, each line under Me or Others, and then what is being said. On the sign, the last two lines of it. The app in front keeps the keyboard while the words change | not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). A machine sees the window with made-up words (`e2e::live_text_is_not_stored`), and Apple's words with no window (`examples/live_text.rs words`) [not automated: #1629] | `app/web/src/lib/pieces/LiveText.svelte`, `crates/hyperme-platform/src/meeting_live.rs` |
| N-2 | #1293, AC-14 and AC-30: a dictation while live text catches up | As N-1, with live text closed, the call as long as it can be (catching up took 6 seconds at 10 minutes and 33 at 60), and the other app ready beside it | "Press Show live text and, while it says Catching up with the call, dictate a sentence into another app." | The whole sentence is pasted, its first word included | not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). A machine dictates beside three busy programs, which only stand in for the recognizer's load [not automated: #1629] | `crates/hyperme-platform/src/meeting_live.rs`, `crates/hyperme-core/src/dictation.rs` |
| N-3 | [#1630](https://github.com/AndresHG/HyperMe/issues/1630), AC-36: 20 minutes keep the call's sound | The Mac's own speakers playing a quiet tone that a program counts; "Who writes the notes" Off | "Start a meeting, press Keep going at 10 and at 20 minutes, and Stop at 21." | The call's file has the whole tone: nothing over 100 ms missing, or the recording opened again within 2 seconds with its line in HyperMe's log. The total missing is shown | not automated yet, #1630: hosted Macs lose sound by themselves, so no hosted run can answer for a user's Mac [not automated: #1630] | `crates/hyperme-platform/src/meeting_capture.rs` |
| N-4 | #1630, AC-8: a real sleep | A meeting recording | "Put the Mac to sleep from the Apple menu, wake it after a minute, and dictate a sentence." | The meeting has ended by itself, what was recorded is kept, and nothing records again. Hyper is in its place, and the sentence is pasted | not automated yet, #1630: a hosted Mac refuses to sleep. A machine sees a real lock (`live::sleep_ends_a_meeting`), and the rule is a unit test (`meeting::tests::sleep_closes`) [not automated: #1630] | `crates/hyperme-core/src/meeting.rs` |
| N-5 | #1630, AC-15: the budgets with a meeting open, and of 20 minutes of recording | A hosted Mac | "Start `meeting_budgets` by hand." | Key-down and the release of the key stay within their budgets with a meeting open; memory and processor time within theirs | MACHINE: a live check started by hand, never run [run: live::meeting_budgets] | — |

## What was done

**None of the five steps was done.** The owner used the candidate for one day: two real calls in Google Meet in
Brave. In the first, "Transcribe?" did not come and **Start meeting** recorded the call; in the second it came.
Nothing was measured in them. The owner accepted 0.4.0 without these steps; the words are in the candidate's record.
