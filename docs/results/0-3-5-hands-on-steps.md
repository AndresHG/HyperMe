# 0.3.5: every hands-on step, in one place

The candidate is 272bcbd2ffa276c89b3a18c5fa27ff5ef97a3be5. 0.3.5 ships what was merged since v0.3.4
(`CHANGELOG.md`, 0.3.5). Of its 37 steps, a machine runs 35 and the owner two. N-4, a stop that was red
on purpose until the owner had done N-6, and N-35, the panel's memory and CPU, left on 25 December 2026:
why is written before the owner's sitting.

How to read it: the format, columns and tags are those of
[0.3.1's steps file](0-3-1-hands-on-steps.md). A step tagged `[run: …]` is run by a machine: an E2E
test on the rig's stand-ins (`scripts/rig-e2e-lib.sh`, run by `e2e.yml` on a hosted Mac), a live
check with real key and mouse events on a hosted Mac (`scripts/rig-live.sh`, run by `live.yml`), or a
test by its name. A step tagged `[person: …]` is the owner's, with the code of spec 671, section 6.

What is real and what is a stand-in: every E2E and live step except N-39 runs the real app (the release build
with the rig feature) on a hosted Mac. Speech, cleanup, Gmail, GitHub and Linear are local stand-ins
that answer as the real ones do. The owner's two steps use the owner's own copy.

**The live steps stand or fall together.** They pass only if the live job's whole report does, so any
check of `rig/live-checks.txt` that is red or not measured on both tries fails all of them. Ok on one
of the two tries is enough, except for soak, idle and budgets, which the second try never runs.

Shipped with no step here, and why:

- #1301's other ways of starting a tool: `every_start_goes_through_the_one_place` reads the sources.
- #1271, #1251, #1163 and #1176, faults of the panel that need two things within milliseconds: unit tests
  force them, and `live::panel_closes_and_opens_again`, `live::panel_draft_follows_hyper` and
  `e2e::panel_letter_after_return` show that the app holds together. The live job must be green on
  the first two anyway.
- The checks and the rig themselves (#1221, #1241, #1279, #810, #1277, #1331) and
  what CI runs when (PRs 1242, 1253 and 1423): nothing a person sees.
- #1360, only listed open-weight models through OpenRouter in the project's own runs: the app never
  calls that code.
- #1477, macOS 14.2 as the stated minimum: `scripts/macos-minimum.sh` reads the built program in the App
  start job, and before the DMG in a release. Nobody tried HyperMe on a Mac older than 14.2, so what
  macOS says there (AC-2) is not checked.
- #1481's other cases have no check of the running app, and nothing was tried on a real network.
  Tests with stand-ins cover a network back within ten seconds (`a_stall_that_ends_loses_no_audio`,
  `a_stalled_send_is_a_drop_and_a_slow_one_is_not`; the second also covers the fallback provider
  answering) and a slow network, AC-4 (`a_slow_network_does_not_delay_the_release`). A network that
  comes back later than that, while the key is still held, has no test in this version.
- #1390's AC-4 and AC-5, a second paste or a voice edit within the 2 seconds: unit tests
  (`pastes_of_two_inserters_restore_the_users_clipboard`,
  `a_restore_due_during_the_copy_is_no_selection`,
  `an_edit_right_after_a_paste_keeps_the_users_clipboard`). No check of the running app.

- #1567, what Settings > Privacy says a command and a question send: a page test reads the words
  (`app/ui-tests/pages.spec.mjs`, AC-4). It is text only; what HyperMe sends did not change.
- #1493, ⌥Space also types a space into the app in front: not fixed, a known issue in `CHANGELOG.md`.
- #1412, an app busy for more than 2 seconds can still miss a dictation: a limit that `CHANGELOG.md`
  states; with history on, the words are in History.

## What stopped the release, as it was written before the sitting

N-1, N-2, N-3 and N-5 were faults of the native panel, open when it was merged switched off (#1232).
Each row is red by itself until its test passes on the candidate, so an exception for one never
lifts another. Each is a criterion that failed, not an accepted limit: whether one may stay in 0.3.5
is the owner's decision, in the owner's own words in the candidate's record. #1330 fixes the four
and turns the panel on. N-1's fault was also looked for in the motion recording of the code that
will ship: with Reduce motion the hop shows in all 16 takes (run 51696597885, 94e95fc).

**N-6 is open, and 0.3.5 is not released before the owner has done it** (the coordinator,
25 December 2026). The first hop had two halves, and the design gate said of its recording from
GitHub's virtual Mac: "flash: yes, as a blink". The hop is now one step (#1441, in #1330), and the
gate passed its recording (run 51737203521). Two things no machine has seen: a real drag to the other
side on a real Mac, and a 120 Hz screen, whose frame by frame recording is for 0.4 (#1506). If the
owner sees a blink or a leftover, whether it holds 0.3.5 is the owner's decision.

`version-gate.sh` does not stop for a person's step by itself. So N-4 names a test that does not
exist, on purpose, because the gate is red for a name it cannot find. The row is removed only when
the owner's answer to N-6 is written in N-6's row, the list has been read once more against
`CHANGELOG.md`, and, if the owner asked for a change, it is in and the owner has done N-6 again.

**N-35 is open too** (the coordinator, 25 December 2026): the panel's memory and CPU hold the release,
not the merge of #1330. GitHub's numbers are enough, with one reading by the coordinator on the
owner's Mac beside them. No machine line can turn this row green: the ledger reads `ci.yml`, not a
run started by hand, and an `[m]` step is a script on the owner's Mac. So the row keeps
`[not automated: #1458]`, which is red, until the coordinator takes it out, as with N-4. That needs
all three, on the candidate's own commit (a new candidate needs new numbers):

- `panel-idle.yml` is green, and its numbers and the run's link are in
  `docs/results/<date>-quick-panel-native-memory.md`. If the script is not on the candidate, the run
  may be of a branch that adds only the script to it. It measures a rig build, not the released app:
  Hyper alone, the web panel and the native panel all come from that one build.
- `idle-check.yml` against 0.3.4 is green, on normal builds: the record's `idle-compare` line. Its
  memory difference is also read against 1 MB, because a noisy run can be green above that.
- The coordinator's reading on the owner's Mac is in the same file, and does not disagree with the
  hosted numbers in a way that matters.

If a number is over its limit, the row stays and 0.3.5 is not released until the coordinator has seen
it. When the row goes, one line here names the three results.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1243](https://github.com/AndresHG/hyperme/issues/1243), its criterion on the hop (spec 1049, AC-11) | Native panel on, Reduce motion on, the panel open | "Drag Hyper until the panel changes side." | The panel fades across in 100 ms. In #1232's code it was gone and then simply there in 10 of 16 recordings, 220 to 388 ms after the command (run 51628691030, on a probe branch) | MACHINE: the test that keeps the fix, and the motion recording, run 51696597885 [run: testAReducedHopIsOneStep] | — |
| N-2 | [#1239](https://github.com/AndresHG/hyperme/issues/1239) (spec 1049, AC-5) | Native panel on, the panel open, also at a very tall and a very wide size | "Drag Hyper across the screen and let go." | When the panel's side has less room than 360 by 400 pt and the other side has enough, the panel changes side. In #1232's code it can shrink to a few points and end partly outside the usable area | MACHINE: a geometry test [run: panel_very_tall_or_very_wide_hops_when_its_side_is_unusable] | — |
| N-3 | [#1235](https://github.com/AndresHG/hyperme/issues/1235), only its point on a fast drag after a hop (spec 1049, AC-5) | Native panel on, the panel open | "Throw Hyper across the screen and straight back in under half a second." | The panel stays inside its margin. In #1232's code it can slip past it when its side has no room at all, and stays there until Hyper moves after the 400 ms hold, or is let go | MACHINE: simulated drags [run: panel_thrown_to_the_edge_and_back_stays_inside] | — |
| N-5 | As N-2 | As N-2, on a real screen | "Drag Hyper to where the panel's side is too small to use." | The panel changes side | MACHINE: live check, real mouse events [run: live::panel_hops_when_unusable] | — |

## The quick panel

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-7 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330), AC-16 | Hyper's place as 0.3.4 saves it, and no panel size | "Start HyperMe and click Hyper." | Hyper is where it was, and the native panel opens at 420 by 520 | MACHINE: E2E; the click goes through the bubble's own handler [run: e2e::panel_after_an_update_from_0_3_4] | — |
| N-8 | As N-7, the way back | The app installed | "Quit HyperMe and run `open --env HYPERME_NATIVE_PANEL=0 -a HyperMe`. Then quit it and open it as usual." | The old panel opens, still after HyperMe opens itself again. Opened as usual, it is the native one | MACHINE: E2E, on the copy installed on the runner [run: e2e::the_old_panel_opens_on_the_installed_app] | `CHANGELOG.md` |
| N-9 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330) | To-dos and mail that wait | "Click Hyper, then the Chat tab, then To do." | Three tabs; To do lists its rows in order, and a to-do written meanwhile is there | MACHINE: E2E; the tabs are switched by the panel's own event, not by a click [run: e2e::panel_tabs_show_the_seed] | — |
| N-10 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330), AC-6 | The panel open | "Drag Hyper across the screen for 10 seconds." | The panel stays at its distance from Hyper, changes side once and stays inside the screen | MACHINE: live check, real mouse and key events [run: live::panel_follows_drag] | — |
| N-11 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330), 5.3 | The panel open over another app | "Drag the panel's corner. Close it and open it again. Double-click the corner." | It changes size with its corner at Hyper still, opens again at that size, and the double-click brings back 420 by 520. The app in front keeps the keyboard | MACHINE: live check, real mouse and key events [run: live::panel_resizes_from_the_grip] | — |
| N-12 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330), R-40 | A size of your own | "Quit HyperMe, start it, and click Hyper." | The panel opens at your size | MACHINE: E2E; the size is saved by the corner's own event, not by a drag (N-11 has the real one) [run: e2e::panel_opens_at_the_remembered_size] | — |
| N-13 | [#1256](https://github.com/AndresHG/hyperme/issues/1256) (PR 1330) | The panel opened by ⌥Space, after a drag of Hyper, with Hyper hidden, over a Draft, and over that Draft once it came back | "Click outside the panel." | It closes each time | MACHINE: live check, real mouse and key events; the plain click on Hyper is `live::panel_click_outside`, in the same job [run: live::panel_click_outside_every_way] | — |
| N-14 | [#1329](https://github.com/AndresHG/hyperme/issues/1329) (PR 1330) | The panel open | "Click the microphone in the ask box, speak, and click it again." | The words land in the box and wait for ↵; the microphone stays in its place | MACHINE: E2E, two real clicks; speech is a stand-in [run: e2e::panel_microphone_dictates] | — |
| N-15 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330), AC-12 | The panel open; a mail row under the pointer | "Look at the panel and at the grown row." | They match their approved images | MACHINE: live check, from captures of the window [run: live::panel_look] | — |
| N-30 | As N-7, AC-7 | Three dictations, the newest one failed | "In Dictations, click one. Press Retry on the failed one. Double-click one." | The click copies it and says "Copied"; the retried one gets its words; the double-click opens it in History | MACHINE: E2E, through the panel's own events, not real clicks [run: e2e::panel_dictation_actions] | — |
| N-31 | As N-7, AC-8 | An overdue to-do | "Tick it, press ⌘Z, and tick it again." | It is done, open again, then done and folded into "1 done" | MACHINE: E2E, through the panel's own events [run: e2e::panel_tick_and_undo] | — |
| N-32 | As N-7, AC-8 | A mail that waits for a reply | "Select the mail with ↓ and choose Reply." | The row shows Reply, Draft and ⋯; Reply opens that mail in Gmail, and nothing is sent or written | MACHINE: E2E; the rig records the address in place of opening the browser [run: e2e::panel_mail_row_actions] | — |
| N-33 | As N-7, AC-10 | The panel open on To do | "Type a question in the ask box and press ↵." | The panel goes to Chat and the answer appears there as it is written | MACHINE: E2E; the model is a stand-in [run: e2e::panel_ask_reaches_chat] | — |
| N-34 | As N-7, AC-10b | Hyper hidden while idle | "Press ⌥Space, then press it again." | The panel opens with the cursor in the box and Hyper stays hidden; the second press closes it | MACHINE: E2E, through the shortcut's own handler [run: e2e::panel_shortcut_hyper_hidden] | — |

## Dictation, History and Commands

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-16 | [#1266](https://github.com/AndresHG/hyperme/issues/1266) (PR 1313) | Hyper hidden, just after a start, the app's main thread held for 2 s | "Dictate a sentence." | It is pasted, not only copied | MACHINE: E2E [run: e2e::the_first_dictation_pastes_while_the_app_is_busy] | — |
| N-17 | [#1390](https://github.com/AndresHG/hyperme/issues/1390) AC-1, AC-2 (PR 1391) | Something copied before; the app in front busy for 1.2 s when the paste comes | "Dictate a sentence." | The sentence is in the app, and what was copied before is back afterwards | MACHINE: live check; the rig starts the dictation, and HyperMe pastes with its real ⌘V [run: live::busy_app_gets_the_dictation] | — |
| N-18 | #1390 AC-3 (PR 1391) | Something copied before | "Copy something else right after the dictation." | What you copied stays on the clipboard | MACHINE: live check; the rig starts the dictation, and a program makes the copy [run: live::a_copy_after_a_dictation_is_kept] | — |
| N-19 | #1390 AC-6 (PR 1391) | Something copied before | "Quit HyperMe right after a dictation." | What was copied before is back | MACHINE: live check; the rig starts the dictation, and another program asks HyperMe to quit [run: live::quitting_puts_the_clipboard_back] | — |
| N-20 | [#1273](https://github.com/AndresHG/hyperme/issues/1273) (PR 1304) | 1,000 dictations in History | "Flick down, then up, fast." | No row jumps, overlaps or goes blank | MACHINE: live check, real mouse and key events (trackpad) [run: live::history_flick_keeps_place] | — |
| N-21 | As N-20 | As N-20 | "Flick up to the start of the list." | It ends on the newest dictation, with nothing moving after it | MACHINE: live check, real mouse and key events (trackpad) [run: live::history_flick_reaches_top] | — |
| N-22 | [#1333](https://github.com/AndresHG/hyperme/issues/1333) (PR 1353) | History turned off, 120 failed dictations | "Open History, delete the newest, and scroll to the end." | The first page says "Scroll for more"; the deleted row goes and the next page loads without a scroll; the oldest is listed at the end | MACHINE: E2E [run: e2e::history_off_loads_in_pages] | `app/web/src/home/History.svelte` |
| N-23 | [#1345](https://github.com/AndresHG/hyperme/issues/1345) (PR 1346) | A to-do with no due time | "Type a command that gives it one, then press Undo on the Commands page." | The due time is gone | MACHINE: E2E; the command is typed and Undo is pressed on the real page [run: e2e::the_commands_page_undoes_a_first_due_time] | — |
| N-36 | [#1481](https://github.com/AndresHG/hyperme/issues/1481) AC-1, AC-2 (PR 1484) | Hyper hidden; the network stuck from the start of the dictation | "Hold the key for 16 seconds and let go. When the network is back, press Retry." | The recording ends when you let go, the dictation fails as a lost connection with all its sound, and Retry ends as done | MACHINE: E2E; speech is a stand-in that stops reading. Retry is asked through the app's own command, not a click, and its words are not compared. The test allows 3 seconds and the longest length is 18 seconds, so the exact moment of the release is proved by a unit test (`a_release_stops_the_microphone_while_a_send_hangs`) [run: e2e::a_stalled_dictation_ends_at_the_release] | — |
| N-37 | #1481 AC-1 (PR 1484) | As N-36, with a longest length of 18 seconds | "Hold the key past the longest length." | The recording ends at the longest length, with all its sound kept | MACHINE: E2E, as N-36 [run: e2e::a_stalled_dictation_ends_at_its_limit] | — |
| N-38 | #1481 AC-1, AC-2 (PR 1484) | As N-36 | "Press Esc while you still hold the key." | The dictation is gone within 3 seconds and nothing is kept | MACHINE: E2E, through the pill's own cancel command, not a real key [run: e2e::esc_ends_a_stalled_dictation] | — |
| N-39 | [#1559](https://github.com/AndresHG/hyperme/issues/1559) (PR 1564) | HyperMe's own key filter on, as when a card is open, run without the app | "Press Esc, and click or type at once." | macOS passes on the click and the key whole, and no mouse button stays pressed | MACHINE: live check, with clicks and keys sent by a program, not a real mouse [run: live::closing_keys_lose_no_click] | — |

## Links, folders and restarts (#1301, checked for #1318, PR 1320)

The first four run the command behind the button, not the button.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-24 | [#1318](https://github.com/AndresHG/hyperme/issues/1318) AC-1 | — | "Open a web link." | It opens in the default browser | MACHINE: E2E [run: e2e::a_link_opens_in_the_browser] | — |
| N-25 | #1318 AC-2 | — | "Settings: Show in Finder." | Finder shows the folder | MACHINE: E2E [run: e2e::show_in_finder_opens_the_folder] | — |
| N-26 | #1318 AC-3 | — | "Save a problem report." | The file is where the save panel says, whole | MACHINE: E2E [run: e2e::a_saved_report_is_where_the_panel_says] | — |
| N-27 | #1318 AC-4 | The app installed | "Relaunch HyperMe." | It quits and opens again, once | MACHINE: E2E, on the copy installed on the runner [run: e2e::relaunch_opens_hyperme_again] | — |
| N-28 | #1318 AC-4, AC-5 | The candidate installed, and the same build stamped 99.0.0 on offer, signed with a key made for the run | "Menu: Check for updates…, then Install." | 99.0.0 is installed and opens again, once | MACHINE: E2E, on the copy installed on the runner; the real key is used only on release day. Install in 0.3.4 itself is not pressed; the update test (the gate's R-5) installs over 0.3.4 with its own small updater [run: e2e::the_install_button_updates_and_opens_hyperme_again] | — |

N-4 and N-35 left on 25 December 2026, on the coordinator's word.

- **N-4:** N-6 is answered below. The list was read again against `CHANGELOG.md`; that added the lines on
  #1567, #1493 and #1412 above. The owner asked for no change.
- **N-35:** its three results are in
  [2026-12-25-quick-panel-native-memory.md](2026-12-25-quick-panel-native-memory.md). `panel-idle.yml` is
  red on two limits, which the owner accepted for 0.3.5 because the memory does not pile up (#1590).
  `idle-check.yml` against 0.3.4 is green. On the owner's Mac the app's own process read 37 MB with the
  panel never opened, open, and 30 s after it closed.

## The owner's sitting

Two steps, done on 25 December 2026 on the installed candidate, N-6 first. The coordinator read the
panel's memory and CPU in the same sitting. By then the live run of the candidate (51827039566) had
passed. The end-to-end tests had passed on the same content, in #1423's own run (51812159034 on
b929cde, whose files are the candidate's), but the candidate's own run of them (51826916706) had not
finished: 0.3.5 is not released until it is green.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-6 | [#1441](https://github.com/AndresHG/hyperme/issues/1441): the hop, and [#1243](https://github.com/AndresHG/hyperme/issues/1243): the shadow (spec 1049, 5.2) | On the Mac's own screen, not an external one; Reduce motion off, the quick panel open, N-5 passed | "Drag Hyper slowly across the whole screen until the panel changes side, then back, a few times. Then make the panel as tall as it goes, by dragging its corner farthest from Hyper, and drag Hyper slowly up and down the screen." | The panel is on its new side at once and fades in, in about a tenth of a second. Its shadow comes back a moment later, as after opening. The tall panel gets shorter as its side runs out of room, then changes side and may be taller there: that is meant. Say if you see a blink, a faint leftover on the old side, or a shadow that comes too late. In about half of the recordings on GitHub's virtual Mac one faint frame, about 17 ms, showed on the old side | Taste; N-5 has already checked that the panel changes side [person: P3] | The owner's answer, 25 December 2026: "Todo se ve bien" (one answer to one question that covered N-6 and N-29) |
| N-29 | [#1049](https://github.com/AndresHG/hyperme/issues/1049) (spec 1049, PR 1330), AC-17 | N-6 done | "Use the quick panel as you do every day: open it, change tab, rest the pointer on a mail row, change its size, close it." | It opens and closes softly, the row grows under the pointer, and nothing feels slow or jumps | Taste; the steps above check that each works [person: P3] | The owner's answer, 25 December 2026: "Todo se ve bien" (one answer to one question that covered N-6 and N-29) |
