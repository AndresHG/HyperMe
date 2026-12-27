# 0.4.0: every hands-on step, in one place

Begun with the two steps of live text; the others are added before the sitting. The format, columns and
tags are those of [0.3.1's steps file](0-3-1-hands-on-steps.md).

Neither step has been seen by a machine as it is written, and why is in the step. No hosted Mac has Apple's
recognizer.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1293](https://github.com/AndresHG/HyperMe/issues/1293), AC-30: live text | The test call, recording for some minutes, with both sides having spoken; another app in front | "Open the meeting's page and press Show live text. Then click the red sign." | On the page, what was said from the start of the recording, each line under Me or Others, and then what is being said. On the sign, the last two lines of it. The app in front keeps the keyboard while the words change | not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). A machine sees the window with made-up words (`e2e::live_text_is_not_stored`), and Apple's words with no window (`examples/live_text.rs words`) [not automated: #1629] | `app/web/src/lib/pieces/LiveText.svelte`, `crates/hyperme-platform/src/meeting_live.rs` |
| N-2 | #1293, AC-14 and AC-30: a dictation while live text catches up | As N-1, with live text closed, the call as long as it can be (catching up took 6 seconds at 10 minutes and 33 at 60), and the other app ready beside it | "Press Show live text and, while it says Catching up with the call, dictate a sentence into another app." | The whole sentence is pasted, its first word included | not automated yet, [1629](https://github.com/AndresHG/HyperMe/issues/1629). A machine dictates beside three busy programs, which only stand in for the recognizer's load [not automated: #1629] | `crates/hyperme-platform/src/meeting_live.rs`, `crates/hyperme-core/src/dictation.rs` |
