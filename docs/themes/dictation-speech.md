# Dictation and speech

## What it is

Hold a key, speak, release: cleaned text is pasted where the cursor is. This theme holds the live
dictation path (key, microphone, speech provider, cleanup, paste), the personal dictionary, tone
and formatting, dictation history and its ground-truth samples, and the layer of speech and model
providers every other theme calls. The hotkey and paste code take input from other apps, so
changes there get two critics ([CLAUDE.md](../../CLAUDE.md), "The build path").

Not here: what happens after "Hyper, …" is heard ([commands-router.md](commands-router.md)), and
how Hyper shows that it is listening ([hyper-panel-look.md](hyper-panel-look.md)).

## Decisions

- When a microphone HyperMe chose in place of a Bluetooth headset gives only digital silence,
  the dictation moves to the next microphone and the user is told (the owner, 10 December 2026,
  by button: "Saltar y avisarme"; [#832](https://github.com/AndresHG/hyperme/issues/832)).
- A dictation may last 5 minutes, and its last 10 seconds are counted down in the pill with one
  soft sound (the owner, 22 December 2026, by button: "5 minutos y aviso antes";
  [#1233](https://github.com/AndresHG/hyperme/issues/1233)). It was 2 minutes with no warning. The
  sound is one pure tone that the engine takes out of the audio it sends and keeps
  (`core::audio::Notch`); with the output muted it plays only when nothing else does. A USB
  headset that is one device for microphone and output always reads as in use, so its countdown is
  silent while muting is on.
- Esc after the key is released can be undone for 3 s, the way Wispr Flow does it (the owner,
  25 December 2026; [#1486](https://github.com/AndresHG/hyperme/issues/1486)): spec 25, R-6. The
  cancelled dictation stays in History, as in Wispr Flow (the owner, 25 December 2026, by button,
  asked whether one cancelled with Esc and not undone is kept there: "Sí, guárdalo";
  [#1539](https://github.com/AndresHG/hyperme/issues/1539)); with History off it is deleted when
  Undo is over. It has a slot of its own in the engine, so the menu's Retry never pastes it, and
  Undo pastes only into the app it was dictated into, else it copies. In History it is a `failed`
  row of `kind` 'cancelled', the first to go under the size limit, though not in its first minute. The engine ends the offer
  3.5 s after the cancel, half a second after the pill, for a click on its last moment. While the pill
  offers it, what comes by itself waits ([#1583](https://github.com/AndresHG/HyperMe/issues/1583)): the
  alerts of to-dos and meetings in `alert_conditions`, the other cards that rise in `holds_rising`, a
  finished draft in `on_ready`, an earlier command's card in `arm_command_card`; after a click
  on Undo, until the dictation given back has ended.
- When the network is stuck for more than 10 s during a dictation, the recording goes on until the
  key is released, and then the pill says "Connection lost" with Retry, all the sound kept, even if
  the network came back meanwhile: he is never cut off in the middle of a sentence. Default and
  veto (the coordinator, 25 December 2026;
  [#1481](https://github.com/AndresHG/HyperMe/issues/1481)).
- A long dictation waits a little longer for its cleaned text instead of being pasted raw (the
  owner, 22 December 2026, by button: "Esperar un poco más";
  [#1234](https://github.com/AndresHG/hyperme/issues/1234)): spec 25, R-12.
- Cloud speech and language models first; no local models for dictation in version 1 (owner,
  24 November 2026, [CLAUDE.md](../../CLAUDE.md)).
- Spanish and English, one language per dictation, detected automatically; mixed sentences are
  not a requirement (owner, 24 November 2026, [RESEARCH.md](../RESEARCH.md), section 2). Both
  are tested at public release; other languages work, labelled untested (26 November 2026,
  [PRD](../PRD.md) Q-10).
- Speechmatics expects English and Spanish by default (`language_hints: ["en","es"]`, main and
  fallback), with a switch in Settings › Speech to text, "I dictate in English and Spanish", to
  turn it off (the owner on card [#1020](https://github.com/AndresHG/hyperme/issues/1020),
  option E, 17 December 2026; [#1025](https://github.com/AndresHG/hyperme/issues/1025)). The same
  card kept today's model after a paid run on generated clips
  ([results](../results/2026-12-17-speech-vocab-run.md)): a word list on Enhanced helped Spanish
  but its Spanish and English pack lost most English.
- One key; "Hyper" in the first words routes to commands (owner, 26 and 27 November 2026, PRD Q-3).
- History keeps audio and text on the Mac, 30 days or unlimited, so a dropped connection never
  loses a dictation (owner, 26 November 2026).
- What is deleted from History leaves its file and its write-ahead log about a second later, on a thread
  and a connection of its own (`deleted_words.rs`, `EmptiesLog`), so a dictation does not wait for it;
  while the file is in use it tries again, and it runs once at each start. A new function of
  `history.rs` or `history/` that takes words away uses `take_away` or calls `words_went`, or they
  stay in the log. Costs: [28 December 2026](../results/2026-12-28-history-log.md). History has no
  rebuild, so the limit of [#1438](https://github.com/AndresHG/HyperMe/issues/1438) holds for it too.
- Speechmatics stays the speech provider (30 November 2026,
  [research](../research/2026-11-30-speech-providers.md)); long dictations are still open.
- AssemblyAI (streaming, with the word list) becomes a speech provider the user can select; the
  default stays Speechmatics (owner, 17 December 2026,
  [research](../research/2026-12-17-speech-and-cleanup-providers.md)). It needs a paid AssemblyAI
  account, with training on customer audio switched off. Built in
  [#1043](https://github.com/AndresHG/hyperme/issues/1043): its v3 streaming API on the EU host,
  `assemblyai-stt-3-7-realtime` with language detection and no language list; the dictionary goes
  to it as key terms (`Dictionary::speech_terms`: the name first, then the most used, at most 100
  terms of up to 50 characters, within 4 KB of query). The answer comes at `Termination`, never
  earlier, so no late turn is lost. Settings shows one line on what AssemblyAI may do with the
  audio, with a link to its data controls; the wording is a default on card
  [#1045](https://github.com/AndresHG/hyperme/issues/1045).
- Every provider on its own API, a default model for tasks with per-task overrides (owner,
  6 December 2026, [spec 560](../../specs/560-provider-layer/spec.md)). Model names live in
  config, never in code.
- A change to a provider file (`scripts/provider-files.txt`) needs a real provider check before
  the next release (R-4): `scripts/provider-check.sh --run --yes-cost <cents>`, on the owner's
  yes, in his terminal, with the dev copy's keys (T-3 PR 3, #900).
- 0.1.0 shipped dictation on 3 December 2026; its open live checks moved to 0.2.
- With a Bluetooth headset as the system's default input and no microphone picked, a dictation
  records from the Mac's own microphone (owner, 8 December 2026, "The Mac's microphone",
  [#645](https://github.com/AndresHG/hyperme/issues/645)). A switch in Settings → General controls
  it: on (the default) means the Mac's microphone; turning it off gives the headset back. The
  measured start, 8 December 2026: a Bluetooth headset about 0.85 s late, the same after a pause of
  3 s, 30 s or 90 s; the built-in microphone 0.09 s
  ([results](../results/2026-12-08-headset-start.md)). With no usable built-in microphone (none
  listed, or the lid closed) the headset is used, so a dictation is never silent. Built in
  [PR 720](https://github.com/AndresHG/hyperme/pull/720), merged 8 December 2026 for 0.3.0.
- Shown to the owner by the General Coordinator on 8 December 2026 as default-and-veto; he has
  raised no objection so far:
  - the switch's words, "With Bluetooth headphones, listen with the Mac's microphone";
  - its hint, "Bluetooth headphones start their microphone almost a second late and switch your
    audio to call quality.";
  - the fallback is said in Settings only, with no pop-up: the Microphone row of
    Settings → General shows "Last dictation used …".
- Who runs the microphone work: 0.3.0 was published on 9 December 2026 from 1ad7d11, and the 0.2
  coordinator's session, which ran the measuring tool (#716 step 1) and wrote the audio code until
  then, is closed. From now on the one coordinator starts a thread for it.
- A test rig runs every step before the owner does: spec 671 approved in full, 8 December
  2026 (Q-1 to Q-3 all "A", his words in [section 12](../../specs/671-test-rig/spec.md)). Slice 0
  (the `mic-start` tool) and slice 1 (the input seam and the replay microphone) are merged; the
  rest waits for the one-coordinator structure ([platform-build-tests.md](platform-build-tests.md)).
- Slice 1's deferred pieces ([#702](https://github.com/AndresHG/hyperme/issues/702)): the
  replay clip's room is now quiet made-up noise that never repeats, so `clips::repeats` places
  every 10 ms of delivered audio on the air's timeline, finds where one stretch gives way to the
  next to the sample, and sees air that arrives twice or out of order, quiet or inside a word.
  Its floor (in the doc of `repeats`): without a resampler, within 2 ms, and a piece under
  10 ms between two stretches (a stale buffer, one of two swapped) is not seen; through a resampler, a
  repeat within about 30 ms of a word's edge may be missed or undercounted by up to 30 ms, and
  at 44.1 kHz none inside a word is seen (the device models run at 16 and 48 kHz). Sweeps over
  join positions hold it. The replay model
  gained `listed_after_gone` (a lost device lingers in the list, as on a Mac) and `stays_ready`
  (zero for the measured headset: pauses of 3, 30 and 90 s made no difference). The engine-level
  test (`hyperme-quality` `tests/replay.rs`, module `mic`) holds that the speech session gets
  exactly the samples the policy delivers. Key-down before and after slice 1 on his Mac (AC-7)
  is `scripts/keydown-turns.sh`, run by the coordinator in the sitting.

- Long dictations are laid out in paragraphs after the model (issue
  [#1179](https://github.com/AndresHG/hyperme/issues/1179), owner's feedback 8, 41 and 55): the
  cleanup models almost never break a long text themselves, and a stronger prompt rule did not move
  the default model. `AppStyle::finish` splits a prose line of 60 or more words at sentence ends,
  before a turn word or a question once a paragraph has 30 words, at the next sentence once it has
  60, never leaving fewer than 25 words after a break; never in code editors or terminals, never a
  list item, only whitespace. Against the 90 references the owner approved on 21 December 2026,
  break F1 went from 0.04 to 0.71 on the default model, punctuation unchanged
  ([results](../results/2026-12-21-cleanup-paragraphs.md)). Chat apps get it too: default and veto.

## Rules

- The recording loop never waits for the speech provider
  ([#1481](https://github.com/AndresHG/HyperMe/issues/1481)): one future opens the session and
  sends the audio, and the loop only hands it over, so a stalled or slow network never holds back
  the key release, Esc or the longest length. A send that moves nothing for 10 s
  (`core::fallback::send_within`) is a dropped connection, for every provider: the recording goes
  on until the release, and then the fallback answers or the dictation fails with Retry. The wait
  after the release always ends: sending has 75 s and the length recorded, finishing 45 s and it.
  A Retry sends all its sound from the start, so it has 75 s and twice the length for that
  ([#1511](https://github.com/AndresHG/HyperMe/issues/1511)).
- Sound and keys wait in one queue and are taken in their order
  ([#1485](https://github.com/AndresHG/HyperMe/issues/1485)). It holds twice the longest length a user
  can set, and sound never takes its last places, so a key always gets in. The longest length and a
  failed session stop the microphone as soon as the loop runs and end the recording only when nothing
  waits. The
  level meter gets a copy from the engine and never stands between the microphone and the queue.
- A tap is judged by when the key went up, not by when the engine's loop reads it (spec 25, R-5),
  and the double-tap window counts from there. The release comes as `KeyUpAt`, with macOS's stamp on
  it, as the press's `PressedAt`. A stamp 5 s old or more is on another clock and is not believed: the
  press then counts from the engine's start, and the release from when the listener read it.
  A second press stamped inside the window but read after the tap ended starts a new recording, which
  is hands-free from there. What was said before it was read is lost. One stamped after the window but
  taken with the late release goes back to a hold, so letting go ends it.
- The choice of microphone is one pure function, `hyperme_core::microphones::choose` (next to
  `pick`); the platform answers its questions through the `Inputs` trait. A start decides from
  the cached kind of each input and never asks the system for one (spec 671); kinds are learnt at
  launch, when the system's inputs change, and after a stop. The one system read a start makes
  for #645 is the lid's state, and only with a Bluetooth default and the switch on: about 12 µs
  (an IOKit registry read, measured on an M-series Mac, 8 December 2026).
- In place of a Bluetooth default, the order is the Mac's own microphone (lid open), then a
  display's microphone (an Apple-made USB input), then the headset
  ([#723](https://github.com/AndresHG/hyperme/issues/723)). The chooser's result carries the
  device. The lid read (`power::lid`) has three answers, and "unknown" (a property present but
  empty, or an unreadable registry) counts as closed. A redirected microphone that gives only
  digital zeros for 300 ms hears nothing: the dictation moves to the next choice at once, and it
  is skipped until the system's inputs or the lid read change. A microphone the user picked by
  name is never listened to for silence. The dictation's closing pill tells the move once ("Mac
  mic silent · used <name>"), and once more on the first later dictation that skips it (the
  owner, 10 December 2026, "Saltar y avisarme", on
  [#832](https://github.com/AndresHG/hyperme/issues/832); wording and frequency default and
  veto). A rescue
  never lands on the closed lid's microphone while another input is listed.
- Kinds are learnt by one job at a time: launch, a stop and every system notification ask the
  same job for a pass. The system's watcher returns at once on Core Audio's own thread (#723).
- The microphone the last dictation used is a `LastUsed` the capture reports to, apart from the
  settings it reads; a change sends `home://refresh` with the target `microphone`, so an open
  Settings page shows it (#723).
- The status loop (`runtime::show_statuses`) hands each status's work on the panel to
  `status_panel::one_status`: the latch of the dictation's target, `close_panel`, the keys a kept
  sheet or card lets go, and the sheet's line and phase. It reaches the app only through
  `StatusApp`, and what it changes lives in `StatusPanel` (the target, the box's microphone, the
  last microphone, the card's waiting message) inside the app's state, so a test drives the
  loop's own handling of a status ([#838](https://github.com/AndresHG/hyperme/issues/838), T-11).
  New state the loop sets for a status goes into `StatusPanel`, and new effects through the trait.

- The microphone start is measured with `hyperme-quality mic-start` (spec 671, slice 0):
  numbers only, no audio kept, and no device names in the numbers file. `--as-dictation`
  measures what a dictation would choose. The full run takes about 16 minutes;
  `--only headset` about 13 (35 starts: 20 after 3 s pauses, 10 after 30 s, 5 after 90 s;
  dry run on the 0.3.0 build, 8 December 2026). A live run with the owner's headset needs his go, music
  playing and the slot. The one prompt expected is the running session's own approval of the
  command, not a macOS microphone prompt; tell the coordinator before the run so it can alert him.
- A change to the hotkey, capture, paste or the engine gets two independent critics and merges
  only when both say MERGE.
- The user's clipboard comes back 2 s after the ⌘V (`RESTORE_AFTER`), not 0.5 s: a busy app reads it
  late (once, 552 ms was seen), after the clipboard had changed ([#1390](https://github.com/AndresHG/hyperme/issues/1390)).
  Every paste goes through `paste::macos::inserter()`, which shares what is still to be put back:
  an inserter of its own would take a dictation for the user's clipboard. Once HyperMe is ending
  (`put_back_now`) it pastes and copies nothing more; a dictation still being written is in History as
  failed, with Retry, at the next start ([#1498](https://github.com/AndresHG/hyperme/issues/1498)). A trace's "pasted" says
  only that the ⌘V was sent.
- For the moment of a paste the words are on the clipboard for this Mac only (`Reach::ThisMac`,
  macOS's own `CurrentHostOnly`), so that Universal Clipboard does not offer a dictation to the user's
  iPhone. Words left there for the user (Copy, "Copied, not pasted") and their own clipboard put back
  are ordinary copies: with contents for one Mac only, another project saw a paste on the iPhone
  wait 18 s and come back empty. Not tried with HyperMe on two devices yet
  ([#1467](https://github.com/AndresHG/hyperme/issues/1467)).
- What the user had copied goes back with every type that has data, and for this Mac only if it
  carries `org.nspasteboard.ConcealedType`, the mark password managers set (kept without data too).
  An app that keeps a copy on this Mac without that mark, such as a private window in Chrome, cannot
  be told apart: macOS does not say
  ([#1473](https://github.com/AndresHG/hyperme/issues/1473)).
- An app on Chromium 155 or 156 (Electron 45 too) can read a paste and drop it. How to tell that
  from a fault of ours: [#1466](https://github.com/AndresHG/hyperme/issues/1466).
- Clips and transcripts of real speech never enter the repository; the harness's sets are
  synthetic or stay on the owner's Mac.
- A permission the dictation key needs is read once at launch and never on the key-down path
  ([#692](https://github.com/AndresHG/hyperme/issues/692), `app/src-tauri/src/permission_notice.rs`).
  Input Monitoring at launch is macOS's own preflight answer, not "a tap can be created": with a
  stale entry from an old signer a tap is created and no key ever arrives. While something is
  missing, one card on Hyper names it, Setup check shows the same truth, and the reading repeats
  every 2 s until it is back; a key seen by a probe tap (started only then) also counts as back.
  The walkthrough keeps its looser check, which must turn green after a grant made while it runs.
- Provider layer (spec 560): whether a request forces a tool call is the client's answer
  (`LanguageModel::forces_call`), never a match on the protocol in a task (R-4,
  [#636](https://github.com/AndresHG/hyperme/issues/636)). An answer a content filter stopped on
  stage 3's required call is an invalid answer, refused after one retry and never handed to the
  fallback; elsewhere it fails naming the provider and model (R-1d). A command's network error
  says "could not reach the commands host". 0.2.0 and 0.3.0 said "the tasks host"; the coordinator
  decided the change of words on 10 December 2026 as a default, open to the owner's veto, because
  it names what failed. Removing `[models.commands]` stops
  at the first blank line or commented header after its last setting.
- Prompt caching (spec 922, R-46): only a tool loop asks for it, and only on Anthropic, where it
  must be asked for: `cache_control` on the system text in every round, and on the whole prompt in
  every round but the last. OpenAI, Groq and Gemini cache by themselves, so they are sent nothing.
  Cleanup, a command's stages and mail offer one round each and never ask: a write costs more and
  nothing would read it. `Event::Usage` counts the whole prompt as `input` on every protocol, with
  `cached` and `cache_written` as parts of it; only the agent's cost stop reads those two, at the
  catalogue's cache prices (R-47).
- A paid run on the owner's key needs his yes
  ([platform-build-tests.md](platform-build-tests.md), "Rules").
- Cleanup pastes text only from an answer that reached its end
  ([#641](https://github.com/AndresHG/hyperme/issues/641)). An answer cut by the length limit,
  a content filter or a refusal is a cleanup error on every protocol, and so is a chat
  completions stream that closes with neither a finish reason nor `[DONE]`, so the raw
  transcript is pasted and a voice edit keeps the selection. Reasoning the model returns is passed back only on
  multi-turn requests (`Request::pass_back_reasoning`, set by Chat); cleanup, edits and the
  classifier never ask for it. On Anthropic Messages, any cleanup reasoning word sends no
  thinking field unless the model lists "off"; a fallback model with no levels sends no reasoning.
  A finish reason the client does not know counts as a stop before the end: a local server that
  ends a whole answer with a non-standard reason makes every dictation paste raw text, and the
  error names the reason.

- A provider's rate limit or quota (issue #1036): a 429 is `ErrorKind::Limited`. The model host
  (`ChatHost`, shared by cleanup, the classifier and the tasks on the same provider and endpoint)
  keeps, per model, the wall-clock time its `retry-after` names (seconds, at most one hour; none,
  zero, a date or junk sets no wait), and until then fails a request for that model at once,
  with no request. So the cleanup fallback answers with no wasted round trip, key-down warms the
  fallback instead of the limited main provider, and with no fallback the raw text is pasted at
  once. A settings change builds new hosts and forgets the wait (one more 429 at most). The trace
  records `cleanup_limited`; a limit spell (from the first limited dictation until the main
  provider cleans one) brings one notice, "<provider> limit reached", in place of the R-28
  "keeps failing" notice, which no longer counts limited cleanups. Chat, mail and voice edits on
  the limited model fail at once with the limit's words, as they have no fallback of their own
  (spec 381 R-28) or use cleanup's.
- A request to a server on this Mac never goes through a proxy of the environment (#1407): `direct_on_this_mac`
  in `chat.rs`, for cleanup and tasks, the list of models and the connectors. Signing in to a connector still uses it.
- No code waits for the main thread while it holds the runtime's lock (`runtime::lock`), because
  the main thread takes that lock too: Tauri's menu setters and window getters post to it and
  wait with no timeout. Take a handle out under the lock, let the lock go, then call. The menu's
  status line goes through `runtime::set_status`, which never leaves an older text over a newer
  one. A source check in `main.rs` holds this
  ([#1250](https://github.com/AndresHG/hyperme/issues/1250)).
- A paste asks the main thread whether a panel of HyperMe's has the keyboard only when one can: every
  field that takes the keyboard counts a claim (`KeyClaims`, `pill.rs`), and the main thread settles
  the claims once nobody holds the keyboard and no panel is key. Settled, the paste goes at once, so
  a busy app never turns it into "Copied"; not settled, it asks and waits 250 ms, and no answer
  means only copied, so words never land in HyperMe itself. A claim that Swift holds back until a
  drag of Hyper ends counts as key. A new way to make a panel key must go through
  `update_key_holder`, check on the main thread that no paste is running, and count as key while it
  waits
  ([#1266](https://github.com/AndresHG/hyperme/issues/1266), after
  [#561](https://github.com/AndresHG/hyperme/issues/561)).

## Open questions

- The Bluetooth redirect (#645, closed by PR 720) was checked live in the owner's 0.3.0
  sitting, 8 to 9 December 2026 ([#716](https://github.com/AndresHG/hyperme/issues/716)):
  - Step 1 (AC-8) passed: 35 of 35 starts recorded from the Mac's microphone, none from the
    headset; median first sound 78, 93 and 99 ms after pauses of 3, 30 and 90 s
    ([results](../results/2026-12-08-headset-start-after-fix.md)).
  - Step 2, on the installed 0.3.0: the first word was there in 3 of 3 dictations, the reminder
    command ran, and the music did not dip.
  - The re-check of the final build (1ad7d11, 9 December 2026, run by the 0.3 coordinator with the
    owner) passed both checks left in [#486](https://github.com/AndresHG/hyperme/issues/486), now
    closed: no HyperMe microphone indicator at launch with the headset as input, and after the
    headset went in its case and reconnected, a dictation with its first word.
  - That speech sometimes mishears the name "Hyper", so a command is pasted as text, is known.
    No issue: it is tracked in the
    [owner's feedback list](README.md#the-owners-feedback-list).
  - The owner's feedback of 9 December 2026: words from his personal dictionary and proper nouns
    ("Linear", "Hyper") still come out wrong. Tracked in the same feedback list, started
    on 17 December 2026.
  **Unverified:** the lid read has never run with the lid really closed, and whether a closed
  lid's microphone still lists is unknown; the silence check (#723) leaves such a microphone
  within the dictation either way. Also unverified: that a Studio Display's microphone reports
  transport USB with maker "Apple Inc.", and whether macOS keeps a headset in call quality while
  a stream on it is built but paused (the rig holds that none plays between dictations). Steps
  for a person are in the pull request for #723. Key-down to recording in each case, on the
  rig's modelled costs: [results](../results/2026-12-10-bluetooth-cases-keydown.md).
  A Mac with only a headset still loses about 0.85 s at the start. Follow-ups:
  [#723](https://github.com/AndresHG/hyperme/issues/723) (0.3.1); slice 1's deferred pieces,
  including key-down timing before and after on his Mac:
  [#702](https://github.com/AndresHG/hyperme/issues/702) (0.3.1).
  **Unverified:** that Wispr Flow offers the same redirect. Never state it as fact.
- How Hyper says a permission is off after an update, and in what words: default and veto card
  [#760](https://github.com/AndresHG/hyperme/issues/760) (a card at launch, Fix opens Setup check).
  **Unverified:** the real state after a signer change and a real grant; they wait for the
  owner's sitting at the end of 0.3.1. Also unverified: whether a probe tap sees keys after a
  grant made while HyperMe runs, or only after a reopen (the card says to reopen).
- Key-down to recording is over budget ([#441](https://github.com/AndresHG/hyperme/issues/441)). Until #1224 the log measured the first 20 ms
  frame, about 21 ms after the first captured sample that spec 25 AC-2 names. The owner chose on
  22 December 2026 to log the first sample and set the target from real use; the coordinator set
  the count that day at 100 dictations, about two weeks, from the next release on
  ([research](../research/2026-12-22-mic-start.md)). The one figure to quote, and to set the target on, is
  key press to first sample, on the Mac's uptime clock, from macOS's stamp on the key event (the
  coordinator, same day). Twenty taps sent inside the app on an idle microphone that day: 57 ms at
  the median and 110 ms at the 90th, 54.5 and 76 ms without the four taps under load
  ([results](../results/2026-12-22-mic-first-sample.md)). The slowest tenth of dictations misses
  800 ms ([#631](https://github.com/AndresHG/hyperme/issues/631)).
- Cleaning text in pieces while the user speaks ([#220](https://github.com/AndresHG/hyperme/issues/220),
  [research](../research/2026-12-01-streaming-cleanup.md)).
- Long dictations on Speechmatics, and Enhanced with the dictionary
  ([research](../research/2026-11-30-speech-providers.md)).
- Which speech provider and cleanup model (theme A, thread 2;
  [research](../research/2026-12-17-speech-and-cleanup-providers.md),
  [results](../results/2026-12-17-speech-and-cleanup-providers.md), 17 December 2026; second
  round the same evening: three full tables, paired intervals, two judges; updated 18 December
  with 157 clips, Groq's 120b and Qwen on his 47 real dictations, and his corrections taken from
  Wispr Flow kept out of speech numbers).
  - Speech: decided (see Decisions): AssemblyAI selectable, Speechmatics the default.
  - Cleanup (18 December, for the owner to decide): Qwen for quality, or `gpt-oss-20b` for time.
    On his real dictations `qwen3.8-27b` beats 20b on the blind judge (+0.3 to +0.8, 42
    dictations, one pass), mostly on sentences; edits against his gold and faithfulness are ties.
    The agreed cleanup rule does not decide it. Against the 800 ms budget, on the same 42,
    Speechmatics + 20b is 770 ms at p90 and + Qwen 860 ms; on average the two are a tie, and on the
    57 clips the order was reversed. Qwen is a Groq preview model. Groq plan: stay
    free while one Groq model only cleans (busiest day 86 against about 90: a thin margin). The catalogue's Groq price is out of date
    ([#1032](https://github.com/AndresHG/hyperme/issues/1032)).
  - Ground truth taken from Wispr Flow (transcript plus a heavy cleanup) stays out of speech
    word-error and names scores.
- The dictionary as words the speech service is given in advance: Speechmatics' real-time
  `melia-1` refuses `additional_vocab` ("Realtime rejects additional_vocab", its custom
  dictionary page, read 17 December 2026; refused the same way on 25 November). Only its
  single-language models take a word list, and the first session with a new list may start up
  to 15 s late. On card [#1020](https://github.com/AndresHG/hyperme/issues/1020) the owner kept
  today's model (17 December 2026); the AssemblyAI benchmark of theme A measures which service
  takes a word list with automatic language detection. The session open sends no word list, held
  by a test (`start_recognition_sends_no_word_list`, #1021).
- AssemblyAI's release-to-text time: the benchmark's 205 ms median answered before
  `Termination`; HyperMe waits for it, and that wait is not measured yet. Read it from the trace
  store on an install with AssemblyAI chosen ([#1053](https://github.com/AndresHG/hyperme/issues/1053)).
- AssemblyAI follow-ups from [#1043](https://github.com/AndresHG/hyperme/issues/1043): an HTTP 429
  at the handshake (too many new sessions this minute) reads as Other, not Busy: the audio is kept
  and Retry offered, only the wording is off ([#1052](https://github.com/AndresHG/hyperme/issues/1052)); credit
  running out mid-session is not tested yet, with the release-to-text time above
  ([#1053](https://github.com/AndresHG/hyperme/issues/1053)). The live check on the owner's key
  waits on him ([#1051](https://github.com/AndresHG/hyperme/issues/1051)).
- The cleanup deadline of a long dictation (250 ms more per 100 words, 3.25 s at most;
  [#1233](https://github.com/AndresHG/hyperme/issues/1233)) rests on a line drawn from 527
  dictations of at most about 330 words (309 ms + 1.6 ms a word). Not proven for longer ones:
  check the trace numbers of real long dictations before calling it right.
- Sound very quiet for a few seconds after a dictation, with a Bluetooth headset
  ([#1075](https://github.com/AndresHG/hyperme/issues/1075)): not reproduced on 0.3.2 on
  20 December 2026, with the headset's conversation feature already off and HyperMe's mute on or
  off. Three causes stay open: HyperMe's mute given back late on a Bluetooth output, the
  headset's own microphone in use (lid closed or the Mac's microphone unavailable), or the
  headset's adaptive sound. Each dictation's trace now holds the mute and the restore
  (`output_mute`, `output_restore`: whether each worked, the output's kind and sample rate, never
  its name), and Report a problem shows them on the dictation's line, so the next report tells
  the causes apart. A sample rate of 16 or 24 kHz on a Bluetooth output means its microphone was
  in use.
- Provider follow-ups: a model per task ([#620](https://github.com/AndresHG/hyperme/issues/620)),
  self-hosted providers ([#261](https://github.com/AndresHG/hyperme/issues/261)).

## Budgets

| Measure | Target | Measured by |
| --- | --- | --- |
| Key-down to recording | under 50 ms (to be restated from real use of `first_sample_ms`, owner, 22 December 2026; 100 dictations) | key press to first sample: the trace store's `press_wait_us` and `first_sample_ago_us`, with the microphone's kind (`input`), and `timing.tsv`'s `first_sample_ms` (#1224); `scripts/gate-391.sh`; the idle-gap run `scripts/mic-first-sample.sh` |
| Key release to cleaned text | under 800 ms | the trace store; `crates/hyperme-quality` |

Idle memory and CPU are in [platform-build-tests.md](platform-build-tests.md).

## Links

- Specs: [671 test rig](../../specs/671-test-rig/spec.md),
  [25 dictation core](../../specs/25-dictation-core/spec.md),
  [93 dictionary](../../specs/93-personal-dictionary/spec.md),
  [96 provider settings](../../specs/96-provider-settings/spec.md),
  [182 trace store](../../specs/182-trace-store/spec.md),
  [267 ground truth](../../specs/267-ground-truth-samples/spec.md),
  [560 provider layer](../../specs/560-provider-layer/spec.md).
- Other open issues: tone per app [#252](https://github.com/AndresHG/hyperme/issues/252), formatting on Groq [#253](https://github.com/AndresHG/hyperme/issues/253), dictionary
  checks [#214](https://github.com/AndresHG/hyperme/issues/214), feedback on a dictation [#295](https://github.com/AndresHG/hyperme/issues/295), sharing samples [#288](https://github.com/AndresHG/hyperme/issues/288),
  engine threads [#485](https://github.com/AndresHG/hyperme/issues/485) and [#481](https://github.com/AndresHG/hyperme/issues/481).
- Results: `docs/results/`, the files on speed tests, mic start, dictionary and cleanup;
  the headset start: [2026-12-08-headset-start.md](../results/2026-12-08-headset-start.md).
- Research: cleanup on eight OpenRouter models, on the 42 real dictations of the A2 benchmark
  ([#1074 note](../research/2026-12-19-openrouter-models.md), 19 December 2026). gpt-oss-120b
  on Cerebras scored 3.10 against 2.62 for today's 20b, at 533 / 719 ms total p50 / p90. The
  slower models with higher scores pass 800 ms.
