# Meetings

## What it is

Transcribing a call on the user's Mac after a yes, and what comes out of it: text, a summary, decisions, open items and
the to-dos that wait to be accepted. It is the main part of 0.4. It also holds the piece that knows a call is on, which alerts share.

Not here: dictation's microphone and speech ([dictation-speech.md](dictation-speech.md)), the to-do list itself
([tasks-home.md](tasks-home.md)), the calendar and the trackers ([mail-calendar-connectors.md](mail-calendar-connectors.md)),
and a summary made by the user's own agent ([deep-runs-agents.md](deep-runs-agents.md)). Learning from meetings belongs to the knowledge base (0.6).

## Decisions

- "Transcribe?" every time; never a recording without a yes (owner, 27 November 2026).
- On the Mac first: Apple's recognizer; cleanup in the cloud (Groq by default), on this Mac, or off (owner, 26 November 2026).
- The twelve answers of 24 December 2026: sound kept 30 days, calls first, a small red sign, stops by itself at hang-up,
  the user's own to-dos wait apart, a section of its own, and the rest, in
  [spec 1293](../../specs/1293-meetings/spec.md), section 13. He approved the spec the same day.
- Four more the same day: the card waits 5 seconds of call sound; the text may go to his own services; HyperMe goes on and asks
  when it cannot see the end; an accepted to-do carries no link to its meeting until contexts exist (0.6).
- Until the others are heard, the sign says "I can't hear the others yet" ("Aún no oigo a los demás"; owner, 24 December 2026).

## Rules

- **The costly failure is recording without a yes, or going on after the call.** Anything that opens or closes a stream gets two
  independent reviews, and its proof comes from outside the app, not from our own state.
- Tests use invented speech. Real meetings follow section 11 of the spec: only on the owner's Mac, no provider but Anthropic, totals only in public.
- The sound never leaves the Mac, in any setting.
- Sound is marked gone first and deleted after, so nobody reads half of it. If its files stay, the page says so and the daily look tries again (1356).
- macOS does not say that system sound was refused (zeros, the same as silence), and not always that a side died: watch the frames that arrive.
  A refused microphone it does say, also after a No to its question: `What::Refused`, and the meeting ends with `Fault::StreamsRefused`.
- The app gives the recorder every reading of the call sensor (`meeting_loop::follow`, #1588): a hang-up has no other way in, so the rig's
  `call` and `hang-up` move the sensor and never the recorder. Google Meet in Brave keeps the microphone at a mute
  ([results](../results/2026-12-26-meet-in-brave.md)).
- "Transcribe?" by itself (R-46, without the calendar): `meeting_ask.rs` follows the calls of the listed apps at all times and says which one still needs its card; `Meeting` shows it last of all, when nothing is asked or recorded. Only Chrome and Brave ask by themselves. A recording that closes unanswered, or for another call, only marks that call as not asked yet, in any listed app: there is no second way to a card. A card with no place answers `NotNow` and tries again each second, for 2 minutes.
- Dictated words are found by when the device captured each block, not by when it came; with no such moment a second more is left out.
- A lock does not stop a recording and the frames go on: HyperMe closes it on macOS's lock notice (`presence.rs`).
- A reading is whole only when the recognizer took all the sound and ended by itself after it, within a time limit
  (`crates/hyperme-core/src/meeting_reader.rs`). The level of the sound cannot tell speech from keys, so a side with sound and no
  words fails the reading only when no side has any. What each side had is saved with the reading
  (`Meeting::sides`). When there is no reading to show, why is in `Meeting::not_read` and what that try found in `Meeting::tried`,
  never mixed with the sides of the text shown. A reading with no words never takes the place of one that has some: it fails, and
  the meeting goes back to the language of its text.
- A meeting closed after a crash with no sound on disk ends where it starts. Its length is not known, so it is never taken for a
  short one (`Meeting::is_short`).

## Open questions

- What slice 0 has left for the owner's Mac: key-down with a meeting open, the level of the echo, Meet in Safari, and his
  steps O-1, O-2 and O-4 ([results](../results/2026-12-24-meetings-slice-0.md), "What is left").
- Where no recognizer can run, HyperMe asks "Still in the meeting?" every 15 minutes: recommended, and it needs the owner's answer before slice 1c (spec 6.2).
- With cleanup on this Mac there may be no notes: the model tried cannot write them, and R-27 promises them. The owner's, after the paid part.
- Memory in the hour: at real speed the recognizers' part grows 7 MB from minute 5 to minute 60, and 22 in three hours. The recognizer is not started again during a meeting (night of 25 December 2026, [results](../results/2026-12-24-meetings-slice-0.md)); the rule itself is judged in slice 1, with capture and the window.
- Who writes the notes: a full choice, planned in the spec's section 7. Its free part is done. He said yes to the paid part on 24 December, up to USD 10, and starts it himself (7.1).
- Real meetings for the second reading (7.2): everybody on them has agreed, and none is of his day job. None is known yet; where they come from is the owner's.
- The words of the menu while an update waits: "The update waits until the meeting ends" is proposed ([#1489](https://github.com/AndresHG/hyperme/issues/1489)). The owner's.

## Budgets

Section 8 of the spec: nothing added at rest, a measured hour of a call, and key-down unchanged with a meeting open. From files, the call costs 5.4 to 6.8% of a core and a footprint of 52 MB at minute 5, 59 at the hour and 74 after three (what a process has in RAM counts Apple's model files too: never use `rss` for a budget); capture and window are still to be added.

## Links

- [Spec 1293](../../specs/1293-meetings/spec.md), issue [#1293](https://github.com/AndresHG/hyperme/issues/1293).
- [Research](../research/2026-12-23-meetings-0-4.md) and [test T-1](../results/2026-12-23-two-recognizers.md).
- `crates/hyperme-core/src/call_sense.rs`: which apps use the microphone and which play sound, and since when. One sensor for meetings and for
  alerts (spec 1291), each with its own rule on top. The plain part only; the macOS side is slice 1a-2. The app has one, and one clock for
  it, the recorder and the dictation beside a meeting (`app/src-tauri/src/call_sense.rs`): never make another.
- `crates/hyperme-core/src/meeting.rs`: when a recording may start and every way it ends. The only place that makes a `Consent`. It is given
  events and the time and says what to do; it opens nothing. Slice 1c-2 puts streams and cards on it.
- `crates/hyperme-core/src/meeting_store.rs` and `crates/hyperme-platform/src/meeting_store.rs`: what stays of a meeting, in the to-dos' database
  (migration 19; the open question of Stop and delete, `asked_delete`, is 20) with the sound beside it. A step saves only if the meeting has not changed since it began.
  A deletion writes the id in `meeting_gone` first; from then on the meeting is not read, shown or worked on, and a launch finishes what failed.
- `app/src-tauri/src/meetings.rs`, `app/web/src/home/Meetings.svelte` and `Meeting.svelte`: the section in Home and the page of one meeting.
  On for everybody with macOS 26 or later (`meetings::on`). On an older one nothing opens, starts or is deleted, and Settings says why.
- `crates/hyperme-core/src/meeting_access.rs`: who may read the text for the notes. By itself only the service of the notes; by a press also the
  other services that the user's tasks use, one button each (issue #1618). When the last of them says that the text is more than it takes in one
  request, the notes' step says so (`StepState::TooLong`) and it is not offered that text again. In parts: #1619.
  Notes whose second request failed (R-33) are `StepState::Unmended`: they show, say so and can be made again.
  Those do not take the place of the first ones if they are no better (`Saved::Kept`).
- `app/web/src/home/FromMeetings.svelte`: "From your meetings", the user's open items that wait, under the to-dos in Home. Each item is
  `lib/pieces/MeetingItem.svelte`, the same as on the meeting's page. In the quick panel they are one line (`panel_todo.rs`, `FROM_MEETINGS`).
- `app/src-tauri/src/meetings/wiring.rs`: joins the store, the steps and the recorder to the app. `capture` gives the real streams, and
  none before macOS 26, in a test or in a `rig` build: then every yes answers that recording is not ready. While the question of Stop and delete is open no step of that meeting
  begins and no request goes out (`StepsHost::waits`), also when its steps were already running.
  A Delete is written down (`to_delete_ms`) when it is pressed. While the recorder hangs it waits until the recorder closes the meeting or dies,
  and the meeting stays in sight; after a crash or a quit the next launch does it first. The page says when one failed, and
  Keep, or a press to read it or make its notes, takes back what is written and what is held together, or says that it could not.
  An open question is written down too (`asked_delete`), before the streams close, but they never wait for it more than a moment
  (`WRITTEN_WITHIN`): a write that is late ends by itself, and one whose question was answered meanwhile writes nothing. After a quit or a crash nothing of that meeting is read or
  sent, its page asks again, and only an answer lets its steps run: leaving that page is none. A press on Make notes answers it for what its button
  named, and the notes no longer make themselves. If the question could not be written down, the meeting waits while HyperMe runs and it is tried again at quit; after a
  crash before that, the next launch treats the meeting as any other that closed.
- `app/web/src/settings/Meetings.svelte` and `meetings_settings` in `meetings.rs` (#1502): the choices in Settings. Before macOS 26, one line that says why there are none. Who gets
  the text is asked of the card and of `who_may_read`, so the page says what a new meeting would do. A limit of the sound that would delete some
  now is saved only after a yes that names how many meetings (`meetings_keep_sound`). "On this Mac" is not offered until a long meeting has been
  measured on a local model; the page shows it only where the file has it. Cleaning the text and the size limit are not mentioned: they are not built.
- `crates/hyperme-core/src/meeting_sign.rs`: what the red sign shows, its buttons and its words. `app/src-tauri/src/meetings/sign.rs` draws it each
  second, with the menu-bar icon in red, and tells the recorder whether macOS says that they can be seen. The window is
  `MeetingSign.swift`, a panel that never takes the keyboard. The recorder refuses a yes until the sign can be seen. The recording goes on while the sign or the red icon shows,
  and stops after 5 seconds of answers that neither does, or 15 with no answer. Screens that sleep do not stop it; a lock does.
  While red it is just under the level of the menus, so above full-screen windows and slide shows; while macOS asks about the microphone it goes back beside Hyper.
  macOS does not say whether its question about the Mac's sound is open, so the sign may be over that one.
- A question of Stop and delete belongs to the place where it was asked, the sign or the page (`Place` in `meetings.rs`): closing Home does not answer one
  asked on the sign, and each meeting keeps its own. On the sign no press on it counts in its first 500 ms, since it comes up where Stop and delete was.
- The Mac and its screen are kept awake while anything is recorded (R-17): `Awake` in `meeting_loop.rs` holds `KeepAwake` (`power.rs`).
- An update waits for the meeting (R-17). `update.rs` decides, `updater.rs` installs and restarts as two steps, and each looks at
  `meetings::holds_update` just before: a card "Transcribe?", anything recorded, or a question of Stop and delete that is on a
  screen, or not written down yet, which the next launch would not know of. One left by the last run holds only while its page is open. `meetings::changed` tells the updater, so nothing is polled. Settings' own Restart does not wait.
- `app/src-tauri/src/meetings/ask.rs`: "Start meeting" in the menu and "Transcribe?" on the pill's panel. It alone gives a yes, once, for the card that was
  shown and as it was painted (`Asking` in `meeting_sign.rs`), and none in the card's first 500 ms; a card that leaves in any other way is a no. One that came by itself takes no key, and takes the place of nothing but an alert to join (`runtime::show_call_card`).
- Permissions: the microphone's state is asked of macOS before the card and after a start that was refused, and the alert of
  `permission_notice.rs` says so, with a button to its page. For the Mac's sound macOS says nothing, so the sign offers its page until the others are heard.
- **Not proven yet.** The sign, the card and the icon are built and their unit tests pass, but nothing has run their
  e2e checks (`a_whole_meeting`, `close_on_the_card_is_a_no`, `no_sign_no_recording`, `dictated_words_stay_out`), which need a hosted Mac.
  The sign over full-screen apps and Spaces, the focus and a stray ↵ need a live check on a Mac.
- `app/src-tauri/src/rig/meeting.rs`: whole meetings without a microphone, in `rig` builds with `meetings = true` in the scenario. Its routes
  (`/rig/meeting/...`) give the voices, the hang-up, "Start meeting", a sign that fails and the recognizer's faults, on `fake_capture.rs` and
  `fake_reader.rs`. **No route gives a yes**: the checks press the card's own button. They read the sign and the icon off the screen. The e2e
  checks are in `scripts/rig-e2e-lib.sh`, in the start `meetings`; a side that is lost and a disk that fills up (AC-36) have their own, `meetdisk`,
  which no hosted Mac has run yet. With `real_streams = true` as well (#1630) the streams are macOS's own, behind `OnlyHosted`,
  which opens nothing outside a GitHub-hosted Mac; the recognizer stays the made-up one, and the routes that move the streams are refused.
  `scripts/rig-live-meetings.sh` has the live checks on those streams: a tone for each side, and an outside witness for what is open.
- `crates/hyperme-platform/src/meeting_live.rs`: live text (spec, 6.2b), on the page (`LiveText.svelte`) and on the open sign. It follows the
  files that are being recorded, from their start, only while one of the two shows it, with a second kind of Apple's reading that also gives words that
  may still change (`AppleReader::live`). The recorder only leaves what it shows in a channel and waits for nothing. The words are in memory alone and
  go when the meeting closes; the text after the call is read from the sound as before, once these readings are gone. The made-up reader says its
  live words in another way (`FakeReader::live`), so an e2e finds any that was kept. What it costs is measured by hand, from files, with
  `examples/live_text.rs`. Its `words` check, also by hand and from files, is the only one with Apple's own words: opened late, it is
  green only if each side's opening shows on that side. It has not run yet. No machine sees them in the real window, nor a dictation while it catches up ([1629](https://github.com/AndresHG/HyperMe/issues/1629)).
- `crates/hyperme-platform/src/meeting_loop.rs`: the recorder's thread and its `Inbox`, where everybody gives it what happened. The order at launch
  is `meeting_files::launch`: it alone gives the files to record with, after closing what the last run left open.
- `crates/hyperme-platform/src/meeting_capture.rs` (macOS in `meeting_capture/macos.rs`): the real streams. One thread owns each stream and
  is the only one to call macOS about it; another keeps the 5-second deadline and empties the queues; the audio thread only fills them. A
  full queue ends the stream, so lost sound is always a gap. System sound counts as open from its first block, also when its start has not
  returned, and a stream that macOS does not stop counts until
  it has ended after all. A stream whose rate is 5% off for 6 seconds is lost; after three, one a minute is tried. The tap's
  device no longer has `TapAutoStart`, so what slice 0 measured of system sound has to be measured again. By hand, on a Mac:
  `cargo run --release -p hyperme-platform --example meeting_capture`, which opens nothing without its flag.
  macOS may stop giving the others' sound without saying so: after a break of more than 5 ms, only zeros. After half a second of them the capture opens
  that recording again by itself, within 2 s of the loss or a little more when it dies again at once (at most one every 2 s). One that lives but is quiet after a break is opened again too. The sign does not show it, and
  a loss under 1 s is not told on the page. While an earlier one has not closed the side is told as lost instead (but a torn one stays, and one in its place that gives only zeros waits a minute first), and with two of those none is opened. One whose
  sound comes torn, with zeros in every block, is opened again too, ever less often while it does not help: the rule and the known limits are in
  the spec, 6.5.
- `crates/hyperme-platform/src/meeting_capture/dictating.rs`: a dictation beside a meeting (R-22, R-23). `Beside` goes around the
  dictation's microphone and writes down when it records; `Heard` goes around its output and does not mute it while a meeting is recorded.
  Both are put in place in `runtime.rs` (`wire`) and only hand on with Meetings off. A key-down sets numbers and takes no lock; a dictation
  with no end is over 30 seconds after its longest. The capture hands on what was dictated as `What::Dictated`, which the recorder
  writes as silence and which says nothing of the microphone. "Or a call is on" (R-22) still needs the call sensor to say so when nothing is recorded.
- `app/web/src/home/player.svelte.ts`, `hold`: while the list says that a meeting is recorded, History plays nothing and says why.
