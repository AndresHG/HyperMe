# Slices 0 and 1

**The order to the first real call is in the [spec, 12.1](spec.md).** It goes before the orders written below, which stay as the list of pull requests and what proves each one.

The owner approved the spec on 24 December 2026. The T numbers are the [research](../../docs/research/2026-12-23-meetings-0-4.md)'s, section 4.8; T-11 and T-12 are new. Minutes are estimates.

## What needs the owner, in one place

**For slice 0: one sitting of about 11 minutes, 12 with O-5, and his Mac left alone for about 3 hours.** Before it, everything on the hosted Mac has run, and each step has been tried by a machine or by the coordinator.

| # | What he does | Why nobody else can | Minutes |
| --- | --- | --- | --- |
| O-1 | Allows the microphone and system sound to the test tool, when macOS asks; and the microphone to Chrome, if it does not have it | A first permission, on his own Mac | 2 |
| O-2 | With a scripted recording on, connects his Bluetooth headset, changes to the speakers and back, and turns it off | Real Bluetooth (P1) | 4 |
| O-3 | One short Google Meet call, in Chrome, which is where he opens it, with a second device of his: joins, talks, says nothing for 10 seconds, mutes for 10 seconds, hangs up, and joins again at once. `watch.py` shows each step. **The tool notes only which app uses the microphone or plays sound, and when. It records no sound** | His accounts (P7) | 3 |
| O-4 | Closes the lid for a minute and opens it | A real lid | 2 |
| O-5 | Unplugs the Mac, leaves it alone for the hour on battery, and plugs it back when he returns | A real battery | 1 |

He also says yes, beforehand, to each use of his microphone: O-2 (4 minutes, with him there), 0.8 (two hours) and 0.9 (10 minutes), the last two with nobody there. All that sound is deleted when its numbers are written. In 0.10 the Mac's microphone is muted and its volume at zero, checked before Chrome opens and twice a second until it closes. If somebody undoes it, Meet can get up to about a second of the room before Chrome is killed; nobody else is in that call.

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
| 0.10 | (After O-1; in a browser profile of its own, never his.) Meet in Chrome with the project's test account, nobody else in the call, made by a program (`spikes/localmeet/meet_chrome.py`): lobby, join, mute for 5 s and a minute, share, hang up, a second call at once, a second tab that plays. The Mac's microphone is muted meanwhile, which may change what Meet does at its own mute, so O-3 decides R-14. Safari cannot be driven: its automatic windows start signed out and need a setting of the owner's changed. It stays not tried (R-10) | What a real call page does, second by second | R-10, R-12, R-14 | 6 minutes, after somebody has signed the test account in |

**With him:** T-4 and the rest of T-5, by O-2 to O-4. The owner calls only with Google Meet (24 December 2026), so the other call apps are not tried: they stay on the call list, known by id only, and the spec says so (R-10).

**State, 24 December 2026:** 0.1 to 0.7 done, but for Safari in 0.2 (not tried, since he calls in Chrome) and another user's session in 0.5 (moved to slice 1c's live check). 0.8 to 0.10 and the owner's steps are left. Shorter versions of 0.8 and 0.9 are proposed in [the results](../../docs/results/2026-12-24-meetings-slice-0.md), "What is left"; this table stands until the owner accepts them.

**0.11** One page of results and the changes to the spec it asks for, read by the critic in a clean context.

**Done when** AC-1 holds: every row has its number, or says why it could not be had; the five choices are made by the rules already written; and any number that breaks a budget has gone to the owner. The paid part of who writes the notes is not here (spec, section 7).

## Slice 1: record by hand and read it

Four pull requests, in order, each with its failing test first. 1a needs only 0.2, 0.10 and O-3, and of it only 1a-3 waits for the last two. The others wait for the whole of slice 0, which can change what is marked †.

| Pull request | What it does, in order | Proven by | Reviews |
| --- | --- | --- | --- |
| **1a. Knowing a call is on** (M) | The small call app and the witness in `rig/`; `CallSense` in core and its macOS side; the rig's clock if 1291 has not brought it; the idle check | AC-10, live at night | One critic; the architect, since it is a new trait that 1291 shares |
| **1b. Keeping and reading** (L, two parts) | First the writer, repair and limits out of `history.rs`, with dictation's own tests untouched and green. Then the tables, `erase` and the deletion; the fake system sound and the fake recognizer; Apple's reader †; the reading step | AC-16, AC-18, AC-20 | Two critics on the first part: it is dictation's code |
| **1c. Recording** (L) | `meeting.rs`, pure, with the table of R-12 and every sequence of AC-7; `Consent` and `Session`; the capture side with its deadline †; the hold; who hears speech †; the sign and the red icon; the dictation beside it. Its switch opens only in tests | AC-2 to AC-9, AC-14, AC-15, AC-35, AC-36 | Two critics, each asked to break it with sequences of events; design on the sign |
| **1d. By hand, whole** (L) | The card, the language and its bar, Copy message; the section and the page; keeping, small files †, delete; the line for macOS below 26 | AC-11 to AC-13, AC-17, AC-19 | One critic; design on the machine's pictures; the verifier on the whole of slice 1 |

### The pull requests, one by one

Written on 24 December 2026, after 0.1 to 0.7. It cuts the four rows above into smaller pull requests; what each row proves does not change. "Waits for" names only what is still missing. A pull request marked **today** opens no stream, is called by nothing in the app and shows nothing; so it need not wait for 0.10 or for 1b, as the table above and the spec's section 12 ask of the rows they belong to.

| # | Pull request, and its files | Tests first | Machine check, and the rig piece it needs | Waits for |
| --- | --- | --- | --- | --- |
| **1a-1** (M) **today** | **Who uses the microphone, the plain part.** New `hyperme-core/src/call_sense.rs`: what the platform reads for each process (`ProcessUse`: pid, bundle id, microphone, sound); `Senses`, which turns readings into one line for each app, leaves HyperMe out, joins an app's helpers to it, and says what changed and since when; the call list; the trait `CallSense` | AC-10, `call_sense::tests::*`: a helper counts as its app; HyperMe never counts; an app off the list is still named; a process that disappears has let go; the same reading twice says nothing; an unreadable state is told apart from "nobody" | None: nothing on screen and nobody calls it | Nothing. Only Chrome's and Firefox's helpers were measured. Every other app on the call list (Safari, FaceTime, Teams, Slack, WhatsApp, Zoom, Edge, Arc) is known by its own id only: a helper nobody has seen stays an app apart, never guessed from its name |
| **1a-2** (M) **draft, [1446](https://github.com/AndresHG/HyperMe/pull/1446)** | **The same on macOS.** New `hyperme-platform/src/call_sense.rs` over Core Audio's process objects: reads both states again on `pdv#` and `pir?` and when the list of processes changes; the 2-second reading only while a meeting asks for it; no timer otherwise | AC-10: the reading by hand is the same as the one by notice (against a fake of the property calls) | `live::call_is_noticed`, `live::call_sense_at_rest`. First the **small call app** (`rig/fixture`: takes and lets go of the microphone and plays a tone, on command) the **open-stream witness** (`rig/witness`, from 0.2's tool), and a **scripted `CallSense`** (`rig` builds only), since the small call app is not on the call list and 1291's AC-32 needs a scripted call too. The live check at rest also has an app that starts and stops sound quickly, and the time from key-down to recording meanwhile. **To look at with a headset:** if another app's notice is read first, "Call ended" may come up to 2 s early, and unanswered it ends a real call | A Mac's turn from the CI session |
| **1a-3** (S) | The missing lines of the table of helpers, each with the reading that proves it | AC-10, one case for each app | `live::call_is_noticed` for the browsers | **0.10 and O-3**, for Meet in Chrome. The other apps are known by id only, not tried (R-10); Safari comes after, with a way to tell its process from any other app's web page |
| **1b-1** (M) | **The sound file, out of `history.rs`.** `hyperme-platform/src/wav_file.rs`: header, append, repair, with the rate as a parameter. Dictation calls it and nothing it does changes | Dictation's own tests, untouched and green; one new for 16 kHz; one that cuts a file at every place of the last write | `e2e`'s dictation and history tests, as they are | Nothing. **It touches dictation's code, so it is not one of today's:** two critics |
| **1b-2** (L) | **The store.** `trait MeetingStore` in `hyperme-core/src/meeting_store.rs`; `hyperme-platform/src/meeting_store.rs` on the to-dos' database: section 5's tables, the steps, revision numbers, `erase`, deletion, `secure_delete`, the file written anew after each deletion and the journal emptied | AC-17 and AC-18: `readings_and_fixes`, `erase_reaches_every_reading`, `nothing_left` and `no_order_leaves_forgotten_words` (look for the words in the raw bytes of the file and its journal) | `upgrade-fixtures.yml` for the new migration | Nothing from slice 0. The number of its migration is agreed with 1291 and the knowledge base when it merges |
| **1b-3** (M) | **The fakes.** Fake system sound and fake recognizer, `rig` builds only; the routes that script them | Each fake against its own script | They are the rig piece | 1b-1 |
| **1b-4** (L) | **Reading after the call.** `trait MeetingReader` (written in 2-5: sound in pieces, timed text out, `settled` or not); the Swift piece on `SpeechAnalyzer`, built only for macOS 26 and up; the reading step. **It has a time limit of its own** and stops when it is dropped: one that hangs would block every meeting left to read | AC-16, AC-20 with the fake | `e2e::meeting_is_read_after`, `e2e::meeting_sound_never_leaves`, `e2e::meeting_words_not_in_traces`; the real recognizer from files on the owner's Mac, unattended | 1b-2, 1b-3. The format is settled (0.6) |
| **1b-5** (M) | **The sound is deleted when its time is over** (#1356, blocks 0.4): when the notes are ready, after 7 days or after 30; at launch and once a day. Never a meeting that is open or was not read; the text, notes and to-dos stay | #1356's own AC-1 to AC-3, AC-17's 30 days | `e2e::old_meeting_sound_goes_and_a_failure_is_said` | 1b-4 |
| **1c-1** (L) **today** | **The rules of a meeting, the plain part.** New `hyperme-core/src/meeting.rs`: the states, the table of R-12, binding, the hold, `Consent`. It takes events and the time, and answers with what to do and when to be called next. It has no stream, thread, clock or file of its own | AC-2: every order of up to six of the named events, tried by code: capture is asked for only after an unused yes. AC-7: `closing_table`, a named test for each row of the table and each case the criterion names. AC-8: `sleep_closes`. The hold: every end but two deletes it (R-13) | None yet: the e2e tests of AC-6 to AC-9 come with 1c-2b, on this code | Nothing: where a measure is missing it takes the careful default, below |
| **1c-2a** (L) | **The sign, the red icon and the two plain cards**, "Transcribe?" and "Call ended", on fake streams. No stream lands before them. **The Mac is left:** log out and another user's session in front, which nothing tells today; sleep, lock and quit exist | AC-4, AC-5, AC-8 with the fakes | `e2e::no_sign_no_recording`, `live::recording_sign_is_always_there`, `live::meeting_card_takes_no_stray_return`; pictures for the design pass | 1b-3, 1c-1 |
| **1c-1b** (S) | **The start with nobody** and a recognizer that fails, in the plain rules | AC-37's times, with no app: a notice that is not a hold, a recognizer that fails and comes back, a new reason to close | `meeting::tests::a_start_with_nobody` | The critic's yes on R-53; 1c-1. Its "Keep going" waits for OPEN 3 |
| **1c-2b** (L) | **The streams.** `trait MeetingCapture`; the macOS side with its deadline of 5 s on its own thread; the files and the hold on disk; closing uses the `Session` up (R-1), which the plain part cannot do; an `Open` still waiting behind a `Close` is refused; a fault or a lock of a meeting that has closed is dropped, not given to the next one; what was heard is told before what is still pending | AC-2, AC-6, AC-8, AC-9, AC-36 | `e2e::meeting_needs_a_yes`, `e2e::words_after_hang_up_are_gone`, `e2e::killed_inside_the_hold`, `e2e::meeting_survives_a_crash`, `e2e::a_late_start_is_closed`, `e2e::meeting_side_lost`, `e2e::meeting_disk_full`, `e2e::meeting_closes_by_itself` (its hang-up part), `e2e::second_call_in_the_same_browser`; with real streams and the **fake recognizer**, since a hosted Mac has none: `live::sleep_ends_a_meeting` (with another user's session, which 0.5 left), `live::nothing_recorded_before_yes`, `live::stops_after_hang_up`, `live::killed_while_recording`, `live::each_side_in_its_own_file`. First, **the rig's clock** if 1291 has not brought it | **0.8** (in the app or in a helper), **O-2** (what a headset does to the streams), 1a, 1b, 1c-2a |
| **1c-3** (M) | **Who hears speech.** Both recognizers during the call, the other language when the chosen one hears nothing. What is pending, heard or failed is told to the rules before the tick of that moment, or they close on what they do not know | AC-7's silence rows and AC-37, with the fake | `e2e::meeting_closes_by_itself`, its silence part; slice 1c's first check with real songs, on the owner's Mac from files | The night run is done: the recognizer is not started again (25 December 2026, [the results](../../docs/results/2026-12-24-meetings-slice-0.md)). **0.8** (its cost), 1c-1b, and **the owner's answers to the three open points** (6.2) |
| **1c-4** (M) | **Dictation beside it, the budgets, and an update that waits** | AC-8, AC-14, AC-15 | `live::dictation_inside_a_meeting`, `live::meeting_budgets`, `e2e::dictated_words_stay_out`, `e2e::update_waits_for_a_meeting` | **0.8** for the budgets; 1c-2b |
| **1d** (L) | As in the table above, in two: the card's language, reminder and message; then the section, the page, keeping and deleting | AC-11 to AC-13, AC-17, AC-19 | As the criteria name them | 1c; then O-6 to O-8 |

**Order:** 1a-1 and 1c-1 today, 1c-1 on top of 1a-1 because it reads what 1a-1 says; 1b-2 next, on its own; then 1b-1, 1a-2 and 1b-3 as Macs and critics are free; 1b-4; 1c-2a, which needs no stream; 1a-3 and 1c-2b when slice 0 is whole; 1c-3, 1c-4, 1d. Nothing of slice 1 waits for the notes comparison: that is slice 2.

**The careful defaults of 1c-1**, each a value in one place, so that a measure changes a line and not the design:

| What is not known yet | What the code does until then |
| --- | --- |
| Whether an app shows a mute apart from a hang-up (R-14; 0.10, O-3) | No app does: the card always asks |
| Where nothing can hear speech (6.2, R-53, 6.5) | Today's rules know neither the first 5 minutes nor a recognizer that fails: 1c-1b adds both before any app code uses them |
| Whether a held stretch is long enough after a headset change (O-2) | 2 seconds, as R-14 says |

### How the rules are read where the spec leaves room

From the architect's pass of 24 December 2026. Each is the more careful reading, and each has its test in 1c-1.

1. **The state counts, not the notice.** "Does the bound app hold the microphone?" is asked at every reading, the first one included. An app that hung up before the yes puts the hold at the yes.
2. **Two times for each app**, microphone and sound, each with "I did not see it start", for the first reading and after a time when nothing could be read. An app whose start was not seen never counts as another call that began after the yes. What a blind time may hide is asked about through the bound app (4), and a meeting bound to none asks every 10 minutes anyway.
3. **The last 2 seconds (R-13)** go back to the last reading that saw the microphone in use, unless the notice came from that app's own process. The piece moves into the hold, so that "Keep going" can join it.
4. **Back within 2 seconds (R-14)** is measured between readings that saw it in use. When in doubt, it asks: also when nothing could be read for longer than that, whether the app is there or not. So one failed check every 2 seconds would bring a card, and the macOS side (1a-2) reads again at once before it says that it cannot. Readings that stop coming count as not being able to read.
5. **Ten minutes past the end (R-15)** count from the start of the hold, not from the click, but from 30 seconds before the click at most: a hold found late began long ago. An end found later never deletes what a click kept. The 2-hour row stays at fixed hours from the yes.
6. **Several rows at once:** one hold, one card, and the earliest end, never put off. First Stop, or the Mac being left; then another call; the end of the hold; the release; the rows that ask. A release while "Still in the meeting?" is up changes the card, and a click meant for the old one does nothing. "Keep going" answers every row that was due. R-53's 5 minutes are the one exception: a hold that is open then decides by its own 30 seconds.
7. **Time comes first:** what was due by now happens before the event that arrives now. A click at 30.0 seconds is late.
8. **Another call:** a gap in its sound of up to 3 seconds does not start its 5 seconds again (Firefox: 2.4), and the cut goes back to its first moment, also inside a part that "Keep going" had joined. When nothing could be read in between, its first moment and its seconds stand, but for what a click kept, and for 10 minutes at most, since a real meeting may lie in between; and it closes the meeting only once a reading shows it still there. One that is over when readings come back is forgotten, and a new one starts at its own moment. A blocked program that is told late that the other call stopped, and not how long it lasted, still closes: of the two mistakes, that one records nobody without a yes. An app that took the microphone before the yes, and was told after it, can be this meeting's call but never another one.
9. **In a room** only the rows that ask are fewer. Another listed call still closes it, and a sensor that cannot read asks nothing there. A recognizer that is down does ask (6.5).
10. **Pending text** holds back a silence row only if it is for sound of those 10 or 15 minutes, and 2 minutes at most. Speech that arrives with the card up does not take it away.
11. **Binding later** ends with the first "Keep going". Of two apps at once, the earlier is bound and the other is another call. An app that started just before the yes and is told after it changes the binding only of a meeting that is still bound to none.

Time is a count that goes on while the Mac sleeps, given by who calls; the wall clock can step back.

**The owner's three steps come only after the verifier has passed slice 1** and each has been run by a machine as far as it goes. O-7 is an ordinary use of his own app with cleanup off, since slice 1 has none: nothing of it leaves the Mac and nobody but him reads it. Tests that a session reads follow section 11 of the spec and wait for AC-31.

## Slice 2: notes, his to-dos and tickets

Started on 24 December 2026, before slice 1 is whole, with what needs no Mac, no microphone and no page. Nothing here is offered to anyone before the study has its result and the owner has chosen the default (spec, section 7).

| # | Pull request, and its files | Tests first | Waits for |
| --- | --- | --- | --- |
| **2-1** (L) **draft, [1350](https://github.com/AndresHG/HyperMe/pull/1350)** | **From the text to checked notes.** New `hyperme-core/src/meeting_notes.rs`: the request (the measured prompt, the turns inside `Fence`, no tools), the reading of the answer, the checks of R-32 to R-34, the second try, and which new items are ones he already accepted or removed (R-37). It takes any `LanguageModel`; the tests give it one that answers from a script | AC-22's last part, AC-23, AC-24, AC-25's "notes made again", in `meeting_notes::tests` | 1b-2, for `Turn` |
| **2-1b** (M) **draft, [1445](https://github.com/AndresHG/HyperMe/pull/1445)** | **The strict form.** `llm::Output` gets an answer held to a JSON schema, in the three clients, as the study asks for it. Cleanup's request stays as it is, byte for byte | A test per client of what is sent; cleanup's own tests, untouched. Two critics: it is the code dictation's cleanup uses | 2-1 |
| **2-1c** (S) **draft, [1450](https://github.com/AndresHG/HyperMe/pull/1450)** | **The notes ask for the form.** `meeting_notes` sends its two schemas with `Output::Json` where the model can hold to one, and plain text where it cannot. **Only an answer that ended with `End::Stop` is read:** today one with no ending at all passes too, as a chat server that answers 200 with only an error would give | A test per ending (stopped, refused, none), of the first request and of the second; what is sent, with and without the form | 2-1b, 2-3 |
| **2-2** (M) **draft, [1351](https://github.com/AndresHG/HyperMe/pull/1351)** | **Keeping them.** `MeetingStore` gets: the people of a meeting (`PersonId`), how many lines were left out, save the notes, the items of a meeting, the ones that wait, accept, edit, remove and its undo, make one mine | AC-25 on the store: accepted and removed ones stay as they were, `erase` and deletion reach the new rows, and `erase` takes every sentence of the summary, and the title the notes gave, since either may hold words of a turn it does not name. An item he made his counts as answered | 2-1 |
| **2-3** (M) **draft, [1382](https://github.com/AndresHG/HyperMe/pull/1382)** | **Who may read.** One plain rule for R-27 to R-29: the meeting, the setting and the press in, one service or nobody out. `Task::MeetingNotes`, which takes cleanup's model when it has none of its own | AC-21, its "goes only where chosen" part, for every combination | 2-1. It merges before anything in the app calls 2-1 |
| **2-4** (M) | **Cleaning the text** of a meeting | AC-21 | Its own test of the cleaning prompt, with its own yes (section 7) |
| **2-5** (M) **draft, [1449](https://github.com/AndresHG/HyperMe/pull/1449)** | **The steps in order**, one again alone, and at the next launch. Before a local model is offered for the notes: measure a long meeting on it, since a request ends at 10 minutes | AC-21 | 1b-4, 2-2, 2-3 |
| **2-6** (L) | **What he sees:** the notes on the page, the group on To do, the ticket preview, correcting a turn | AC-22 to AC-26, AC-34 | 1d, 2-5; the design pass |
| **2-7** (M) | **The private copy** | AC-31 | 2-5 |

**What 2-1 decides where the spec leaves room** (each with its test). The architect's pass of 24 December said CHANGE FIRST, with 12 points; this is how it stands after them.

1. **A quote** is found whole inside one turn, by its folded words. One word counts only as a whole turn at the time given ("Vale."). If several turns have it, the one at that time, else the nearest; if both sides said it and the time is of neither, it counts as not found. The nearest "no" before it in its sentence shows with it, but is not kept with it: "no te preocupes" before two tasks would make them one.
2. **Asked once more** in the same talk: only a new quote and its time come back, and it counts only if half its words, and at least two, were in the first one, so that an invented line cannot take other real words. If the second request fails, what was checked stays. What is left out is counted, so the page never says "nothing was found" when something was dropped.
3. **Raw words beside:** the numbers and negations of the raw words and of the cleaned ones, in order, are not the same list. Not when the user wrote the turn himself.
4. **Whose:** *me*, or the user's whole name, which the request tells the model, only if some turns are marked Me; or a name that was said, is the user's own and no guest's. The model is not told who was invited. A name counts only if it was said, with its capital ("I will" is not Will); then it is a guest when it fits exactly one. "The team", "they" and everything else is unknown. Code cannot tell "I'll send it", said by them, from his own task, so the page shows who said the quote.
5. **The day** shows when our reading of the words and the model agree, or when we cannot read them and they name the model's day ("el día 13", "Friday the 23rd") and no other. Else the words show alone. Either one by itself gave days nobody said: "a las 10" as the day of the meeting, "cuando pueda" as next week. Asking both to agree and nothing else would have lost 28 of the 46 days in the trial's answers, nearly all of them right. Counted from the day of the meeting (`commands/dates.rs`).
6. **The summary's sentences** name the times of the turns they rest on; one with no real turn is left out. That shows a source was named, not that the sentence is true.
7. **The same item** is what R-37 says, and where both quotes stand in the turn as it is read now, they must also overlap there: "mando el informe a Ana" and "mando el contrato a Ana" are two tasks. One answered item stands for one new item, the most alike first.
8. **Whole meeting in one request.** Parts come with the model that needs them, if the study chooses one. Groq's free plan does not take an hour whole, so 2-5 does not run the starting default on a long meeting before parts exist.

**The form differs from the measured one** in three things the spec asks for: the sources of the summary, the date as said, and a title (R-48). The coordinator agreed on 24 December, and the paid comparison uses this form (spec, 7.1).

**What 2-3 decides where the spec leaves room** (24 December 2026, after a design review of the first draft). One plain function, `who_may_read(meeting's start, config of now)`, answers with one of three: this service reads by itself; this service reads only if he presses the button that names it; or nobody can, since no server on this Mac is chosen.

1. **On this Mac comes first.** A meeting recorded with On this Mac, or read while the setting is On this Mac, is never read by an outside service, pressed or not (AC-21).
2. **Then the stricter of the two settings counts**, the one of when it was recorded and the one of now. R-29 says that a later change never sends an older meeting; the other way round, a meeting recorded with Cloud whose notes still wait when he turns cleanup off is not sent either, until he presses. One recorded with Off may be read by the press (R-28).
3. **By itself, only the service the card named.** The store keeps the setting and that service's provider and address. If he changes either before the notes are made, the new service needs the press, one on this Mac too, since it may send the text on. Another model of the same service at the same address does not.
4. **On this Mac is read from the address, as the client that connects reads it**, so what stands before an `@` is a name and not the host: `http://localhost:x@example.com` goes to example.com and never counts. What the address cannot tell is a server on this Mac that sends the text on, as some do with models that run in their maker's cloud. The page that offers this setting says so (2-6).
5. **The model** is `[models.meeting_notes]`, and without it cleanup's own provider, model, address and level, not the default of the other tasks: R-27 says that cleanup's provider writes the notes. A section with a level alone sets the level of cleanup's model. Cleanup's fallback is never used: it is another service, and he did not see its name.
6. **A press is for one run and for what the button named.** The button holds the service and the model. At the press the rule is asked again with the settings of that moment, and if the answer is another one nothing is sent and the page shows the new button. The page shows the host when the address is not the catalogue's own. A pressed run that a crash cut ends as failed, with the button again, never as one to go on with by itself (2-5, 2-6).
7. **No setting means Off**, until the card and Copy message name who reads (R-5, R-20). 2-6 brings the setting and its default, Cloud. A stored word nobody knows is an error, never Cloud.
8. **Only the notes.** Cleaning the text gets its line with 2-4. A press of Make notes does not clean.
9. **The meeting's switch counts too** (R-55). `who_may_read` also takes whether the step runs by itself, and without it every answer that sends waits for the press. The page asks without it to get the button, and with it to know if the switch may be turned on.

For the runner (2-5): it starts only steps that run by themselves, of closed meetings, in order, and asks the rule each time; when the service may no longer read by itself it turns the step off in the store, so that putting the setting back sends nothing old. A press never calls `wait`: it begins the run at once.

For 2-5, before any text goes to a server on this Mac: the HTTP client must not use a proxy from the environment for those addresses. ([1407](https://github.com/AndresHG/HyperMe/issues/1407), in review as [1443](https://github.com/AndresHG/HyperMe/pull/1443): no real model is given to the steps before it is in.) It already follows no redirects (`chat.rs`); a test keeps it so for the notes. For 2-5 and 2-6: the page sends the meeting's id with the press, a second press while a run goes on starts nothing, and a refused press may find a service that reads by itself or none on this Mac, so the page has a state for each. For the knowledge base (0.6): "stays on the Mac" is every recorded setting but Cloud, and neither a press nor a later setting changes it.
