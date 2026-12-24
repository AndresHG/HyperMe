# 0.3.4: every hands-on step, in one place

Candidate: b365cf8 (PR 1286), released as 0.3.4 on 23 December 2026. It replaced 9fe7ec2, whose live
run was red. The ten steps a machine runs passed on it
([record](candidates/b365cf84870cfbb9ea00f7a9d3c8ec356c414391.md)); the owner approved the scope on
22 December, as the coordinator relayed it.

0.3.4 ships what was merged since v0.3.3 (`CHANGELOG.md`, 0.3.4). Of its 12 steps, a machine runs
ten and the owner two, in one sitting.

How to read it: the format, columns and tags are those of
[0.3.1's steps file](0-3-1-hands-on-steps.md). A step tagged `[run: …]` is run by a machine: an
E2E test on the rig's stand-ins (`scripts/rig-e2e-lib.sh`, run by `e2e.yml` on a hosted Mac), or a
live check with real key and mouse events on a hosted Mac (`scripts/rig-live.sh`, run by
`live.yml`). A step tagged `[person: …]` is the owner's, with the code of spec 671, section 6.

What is real and what is a stand-in: every E2E and live step runs the real app (the release build
with the rig feature) on a hosted Mac. Speech, cleanup, GitHub and Linear are local stand-ins that
answer as the real ones do. The live steps use real clicks, keys and scrolling. The owner's two
steps use his own copy, microphone and keys.

**The live steps and the hidden panel.** The live job also checks the native quick panel, which
0.3.4 ships switched off, and N-7 to N-9 pass only if the job's whole report does. So any check of
`rig/live-checks.txt` that is red or not measured on both tries fails all three steps, even when
their own checks are ok. Ok on one of the two tries is enough, except for soak, idle and budgets:
the second try never runs them, so in a run with the soak one bad result of theirs fails the steps.

Excused are `live::panel_follows_drag`, by name in `rig/awaiting-checks.txt`, for as long as it
reports red; and soak, idle and budgets, in a run started without the soak. An entry in the
quarantine does not help: the job can turn green, but these steps still fail while that check is
red or not measured ([the theme file](../themes/platform-build-tests.md), "The live job"). Beyond
that, only the owner's own exception for each failed step, in the candidate's record, gets past the
gate.

On 23 December, before the candidate, run 51296234749, on PR 1272's branch at 346e0f6 (with PR
1198, without PR 1263; both are on `master` now), ended green on its two tries together, without
the soak. The checks of N-7 to N-9 were ok on its first try, and the Dock's (#1244), red or mixed
in the four runs before, on both. It is not the candidate, so no step has passed. Two faults each
turned a try of it red, and can again:

- `live::panel_mail_row_hover`, with `live::panel_menu_keys` not measured behind it: in this check's
  own start of the app, the panel does not open on a click on Hyper. It comes and goes: red on both
  tries of 51259004857 and 51283284923, and on the first of 51296234749. The cause is not known
  (#1221, open).
- N-8's own check: red on the second try of 51296234749. On a fast flick up, the row in view can
  jump about 30 pt and come back. It is a known issue, and 0.3.4 ships with it (#1273; the
  coordinator's decision, which the owner can veto).

Hidden in 0.3.4, and so not here: the native quick panel (spec 1049, slices 0 to 5 and their fixes
#1142, #1163, #1212 and #1213), which runs only when the app starts with `HYPERME_NATIVE_PANEL=1`.

Shipped with no step here, and why:

- #1183, chats deleted at launch (PR 1184), and #1185, the first cleanup at launch (PR 1231; no
  released version had it with the choices Settings offers): tests on real stores,
  and on the data folder of every released version
  (`chats::a_launch_keeps_threads_older_than_the_default_days`,
  `chats::the_first_cleanup_at_launch_expires_threads_before_the_size_limit`,
  `upgrade_fixtures::fixtures_keep_their_rows_whatever_the_date`). Seeing it by hand needs a chat
  more than 30 days old. No E2E of the running app.
- #1190 and #1194, motion (PRs 1195 and 1196): page tests in WebKit that read the running
  animations (`motion-switch-on-tokens`, `motion-onboarding-on-tokens`,
  `motion-reduce-stops-everything`, `pill-voice-rate`). No E2E of the running app; how it feels is
  part of N-11.
- #1250, the freeze at the end of a dictation (PR 1260): never reproduced, since two
  threads must meet within one turn of the main thread. A source check holds the cause
  (`nothing_waits_for_the_main_thread_under_the_runtimes_lock`), and
  `an_older_status_never_replaces_a_newer_one_on_the_menu` the order of the menu's text. What the
  change could break, Retry in the menu, is N-12.
- #1161, links in Chat (PR 1227): the page test `home-chat-links`. The E2E test
  that covers it clicks the link in the hidden panel, not in Home.
- #1224, the timing of a dictation's first sample (PR 1230) and its follow-up
  (PR 1263): local traces only; nothing on screen changes. The follow-up brought two E2E tests and
  a live check of its own.

## Dictation and Today (stand-ins)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1179](https://github.com/AndresHG/hyperme/issues/1179) (PR 1180) | "HyperMe Dev", cleanup on | "Dictate about 60 words or more, in two topics." | The text is in two paragraphs, with the same words | MACHINE: E2E; the cleanup stand-in returns one block of 63 words [run: e2e::a_long_dictation_is_pasted_in_paragraphs] | `crates/hyperme-core/src/tone.rs` |
| N-2 | [#1167](https://github.com/AndresHG/hyperme/issues/1167) (PR 1169) | A to-do from a GitHub issue and one from a Linear issue | "In Home's Today, point at each row and press Open." | Each opens its own issue's page; a to-do of your own has no Open | MACHINE: E2E; the rig records the address in place of opening the browser [run: e2e::todays_issue_rows_open_their_page] | `app/web/src/home/` (Today) |
| N-3 | [#1138](https://github.com/AndresHG/hyperme/issues/1138) (PR 1170) | A to-do from a GitHub issue that is already closed on GitHub | "Tick the to-do." | It is done, and there is no offer to close the issue | MACHINE: E2E, ticked in the hidden native panel; Home's Today uses the same command (`tasks_act`), and no test ticks it there [run: e2e::panel_closed_issue_offers_nothing] | `app/src-tauri/src/tasks/commands.rs` |
| N-4 | [#1233](https://github.com/AndresHG/hyperme/issues/1233) AC-2, AC-3 (PR 1248) | A short maximum length (30 s on the rig), Hyper hidden | "Hold the key past the limit." | The pill counts from 0:10 to 0:01 at one width, then the dictation ends as done | MACHINE: E2E [run: e2e::a_dictation_at_its_limit_counts_down] | `app/web/src/pill/Pill.svelte` |
| N-5 | As N-4 | As N-4 | "The same, hands-free." | The same, in the hands-free pill | MACHINE: E2E [run: e2e::a_hands_free_dictation_counts_down] | As N-4 |
| N-6 | #1233 AC-7 (PR 1248) | A `config.toml` with the limit as 0.3.3 and earlier wrote it (120) | "Start the app." | The limit is 300 | MACHINE: E2E [run: e2e::an_old_length_limit_is_raised] | `crates/hyperme-core/src/config/length.rs` |
| N-12 | [#1250](https://github.com/AndresHG/hyperme/issues/1250) (PR 1260) | History on; speech answers when the dictation starts and fails at its end | "Dictate a sentence, with speech failing once it is said. When the pill offers Retry, open the menu-bar menu. Bring speech back, choose Retry last dictation, and open the menu again when the words arrive." | The first time, the menu's top line says why speech failed and Retry last dictation can be chosen. After the retry the words are pasted or copied, the top line reads Ready and Retry last dictation is greyed out | MACHINE: E2E, with the hidden native panel on; a real click opens the menu, and its lines are read and Retry is chosen through accessibility, not with a click. The top line is checked to start with "Speech:". That the pill offers Retry is not checked, and that the dictation is done is read from History's store, not from the pasted words (#1261, PR 1264) [run: e2e::a_failed_dictation_offers_retry_in_the_menu] | `app/src-tauri/src/main.rs` (`tray`), `app/src-tauri/src/runtime.rs` (`show_statuses`), `crates/hyperme-core/src/dictation.rs` |

## Real key and mouse events (live checks, hosted Mac)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-7 | #1233 AC-3 (PR 1248) | Hyper on screen, a short maximum length | "Hold the key past the limit." | Hyper's own pill counts the last seconds and keeps its size | MACHINE: live check, from captures of its window [run: live::bubble_countdown] | `Hyper.swift` |
| N-8 | [#1191](https://github.com/AndresHG/hyperme/issues/1191) (PR 1198) | 1,000 dictations in History | "Flick down, then up, fast." | No row overlaps or goes blank, and the list keeps its place (known: a small jump that comes back, #1273) | MACHINE: live check, real scroll events [run: live::history_flick_keeps_place] | `app/web/src/home/HistoryList.svelte` |
| N-9 | As N-8 | The Calendar page | "Flick over the hours." | The hours follow the scroll and settle on a whole hour | MACHINE: live check, real scroll events [run: live::calendar_flick_settles] | `app/web/src/home/CalendarGrid.svelte` |

## The owner's sitting

Two steps, on the installed candidate, once every step above has passed. N-10 is two dictations on
his own speech and cleanup keys.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-10 | #1233 AC-4 to AC-6 (PR 1248) | Settings → General: "Start and stop sounds" and "Mute audio while dictating" on, and "Show advanced", which is off each time Settings opens. Then, without closing Settings, Advanced: type 40 in "Maximum length (s)", press Return, and press "Restart HyperMe" at the prompt "Saved. Restart HyperMe to use the new settings." (without the restart the old limit stays; if the prompt is gone, quit HyperMe and open it again). The speakers, not a headset. Every music or video app and tab closed: a paused one can count as playing | "Talk for 40 seconds without stopping, with nothing playing. Do it again with music playing. Listen to both in History. Then turn Show advanced on again, set Maximum length (s) back to 300, press Return and press Restart HyperMe. Put back either sound switch you had off." | At 30 seconds the countdown starts at 0:10, and at the end the dictation stops by itself. With nothing playing, one extra soft sound comes with 0:10, and History's audio has your voice without it. With music, it goes quiet while you talk, stays quiet at 0:10 with no extra sound, and comes back when the dictation ends; History's audio has no music after its first quarter second. In both, no word near second 30 is missing or cut. The usual start and stop sounds play both times | A real speaker into a real microphone, and whether the sound is soft enough [person: P1] | `crates/hyperme-platform/src/sounds.rs` |
| N-11 | #1191 and [#1190](https://github.com/AndresHG/hyperme/issues/1190) (PRs 1198 and 1195) | Home open, with a long History | "Flick through History and over the Calendar, then turn a switch in Settings off and on." | It feels smooth. A small jump that comes back at once, on a fast flick up in History, is known (#1273) | Taste; N-8 and N-9 have already looked for jumps [person: P3] | `app/web/src/home/` |
