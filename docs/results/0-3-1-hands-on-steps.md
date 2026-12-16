# 0.3.1: every hands-on step, in one place

Every step of 0.3.1 that a machine in CI cannot run, gathered from the frozen list
([plan](../plans/2026-12-09-v0-3-1.md)), the bodies, comments and reviews of the merged pull
requests, and the issues' comments. Before this file, those steps were scattered, and a machine
sent to run them on 10 December 2026 could not find those of #707, #722, #748, #634, #745 and #400.

How to read it:

- Steps are in run order: the setup of the test copy first (done on 11 December 2026), then everything a
  machine can do on "HyperMe Dev" in one pass, then the owner's pass, then the paid runs that wait
  for his yes.
- **Source** says where each step comes from. A step marked **written here** had no steps written
  by the change's author; it is written from the criterion and the code at `origin/master`
  `2d58c35`, not by the change's author.
- **Expected** quotes the words on screen. The last column gives where each quoted string is in
  the code at `2d58c35`. "—" means the step expects no string from the app (a number, a file, a
  window that closes).
- **Who**: MACHINE is a desktop-automation agent clicking in "HyperMe Dev" with the test Google
  account. It can click and type in the test copy's windows and its menu-bar menu, and read the
  test copy's own data. It cannot dictate, use a headset or the global dictation key, click a
  system dialog, sign in to Google, or touch the installed app. Anything else is OWNER, with the
  reason in three words. A step run in a terminal on his Mac (a build, a script, a measure) is
  OWNER too: the owner, or the coordinator in its slot on his yes.
- **Model calls**: steps marked "model calls" send words to the test copy's own model provider
  (the router's classifier and field model, a Chat answer or a Draft), on the test account's keys.
  No source gives their cost; the coordinator states the count before the pass, as the owner asked
  for any paid call (decision 4 of [how we test](../research/2026-12-10-how-we-test.md)).

- **Tags** (added for the hands-on runner, `scripts/hands-on.sh`, issue 857): each step's Who cell
  ends with one tag. `[mac: <id>]` is a MACHINE step, run on "HyperMe Dev" by the session that
  drives the desktop tools, with its block under "Runner blocks" at the end; `[m: <script>]` is a
  terminal step a script runs unattended on his Mac (spec 671's M); `[person: P1..P7]` is spec 671
  section 6's code for why only a person can do it. `[not automated: #<n>]` (#973, 13 December
  2026) is a step on the test copy or a test account that a machine could run but the tools
  cannot yet (a native dropdown, a timed switch, a sign-in a stand-in could replace): it is not a
  person's step, issue #<n> automates it, and the version gate's R-1 is red while one remains.
  Until then the owner runs it in his pass. The tags classify the steps; they change no
  step's meaning. `sh scripts/hands-on.sh plan docs/results/0-3-1-hands-on-steps.md` prints them.

Numbers and steps only: every subject, body and phrase below is invented.

## Totals

| Group | Steps |
| --- | --- |
| MACHINE, on "HyperMe Dev" | 7 (4 with model calls) |
| Setup of "HyperMe Dev" | done on 11 December 2026 on this signing identity (S-1 to S-10); not steps of this pass |
| OWNER: his pass | 21 person steps: O-1 to O-5, O-7 to O-15, O-23, O-28 to O-30, O-38, O-44, and M-13 |
| NOT AUTOMATED, in his pass until [issue 974](https://github.com/AndresHG/hyperme/issues/974) | 2 steps on the test copy or a test account, a P4 code until 13 December 2026 (audit, PR 972): O-21, O-22 |
| NOT AUTOMATED, by the owner's choice (spec 975 slices 5 and 6 cut, 16 December 2026) | 2 steps, in his pass: M-11 (the bubble click; #1013), O-20 (#970) |
| E2E on the stand-in Google connector (spec 975) | 10 steps: M-2, M-4, M-5, M-6 (slice 3), M-12, O-16 to O-19 (slice 4; O-16 and O-18 with PR 1003), O-46 (#990, PR 1012) |
| Paid runs, each on his yes | 2 runs (P-1, P-2) |
| Moved out or cut on 11 December 2026 | O-24 to O-27, O-31 to O-37, O-40 and O-41 (issue 925), O-42 and O-43 (issue 935), O-45 (issue 936); P-3, O-39 and O-6 cut. Ids are not reused |
| Already run | 2 (listed at the end) |

## The copies, the account and the test mail

- **"HyperMe Dev"** is the test copy as an application of its own (PR 844): built from `master`
  with `CARGO_INCREMENTAL=0 scripts/bundle-macos.sh --dev --dest "$TMPDIR/hyperme-dev"` and started
  with `open --env HYPERME_WALKTHROUGH=1 "$TMPDIR/hyperme-dev/HyperMe Dev.app"`. Its data, keychain
  items and permission rows are its own, and its menu says "Updates are off in a test copy". It
  ignores the dictation key unless started with `--env HYPERME_DEV_KEYS=1`, which PR 844 adds "only
  when the owner is away" (with it, both copies hear the same key); in the owner's pass below, it is
  added while his installed app is quit (written here).
- **The installed app** is used only in the owner's pass, and only once a build holding 0.3.1 is
  installed on his yes. Steps on it say so.
- **The test Google account**: the project's own free account (decision 1 of how we test),
  connected in "HyperMe Dev" by the owner at setup step S-9. Mail and Calendar on, drafts on.
- **The test mail** the test account must hold before the machine pass, each sent to it from
  another address and left in the inbox unanswered, so it is waiting for you:

  | Mail | Subject | Body (one line) | Used by |
  | --- | --- | --- | --- |
  | T-1 | Lunch on Thursday? | Are you free for lunch on Thursday at one? | M-11, O-16 to O-18 |
  | T-2 | Slides for the review | Could you send the slides before Friday? | M-12, O-18 |
  | T-3 | Room booking for the offsite | Can you book the large room for the offsite? | O-19 (only with a second test account, sent to that one) |

## Before the machine pass: the owner's setup of "HyperMe Dev"

Done once per signing identity: **done on 11 December 2026** on the identity the release is
built with (the machine pass of that day ran on a copy set up this way, with the test account's
keys and mail), so these are not steps of this pass. Needed again only for a new signing
identity. Owner, 11 December 2026, by button (asked "the sitting has 57 steps; I propose removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)". From PR 844's first-run steps (S-1 to S-8), plus the sign-in and the
mail, written here (S-9, S-10). His installed HyperMe keeps running throughout.

| Done once | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| S-1 | #841 (PR 844, step 1) | A checkout of `master` | Build with the command above | The last lines say `HyperMe Dev.app` and name the signing identity | OWNER: terminal on his Mac | `scripts/bundle-macos.sh:200`, `:294` |
| S-2 | #841 (PR 844, step 2) | S-1 | Start it with the `open --env HYPERME_WALKTHROUGH=1 …` command | A second menu-bar icon and the walkthrough appear; the walkthrough's title bar and every macOS dialog say **HyperMe Dev** | OWNER: starts a copy | `scripts/bundle-macos.sh:200` |
| S-3 | #841 (PR 844, step 3) | S-2 | Microphone step | macOS asks whether "HyperMe Dev" may use the microphone; the person clicks Allow | OWNER: system dialog | — |
| S-4 | #841 (PR 844, step 4) | S-3 | Accessibility step: System Settings > Privacy & Security > Accessibility | A new row **HyperMe Dev** appears beside **HyperMe**; turn on HyperMe Dev only and leave HyperMe as it is | OWNER: system settings | — |
| S-5 | #841 (PR 844, step 5) | S-4 | Input Monitoring step, the same in Privacy & Security > Input Monitoring | If macOS offers "Quit & Reopen", the dev app only quits (#750): start it again with S-2's command | OWNER: system settings | — |
| S-6 | #841 (PR 844, step 6) | S-5 | Keys step: type the test account's provider keys | They go to the keychain item `HyperMe Dev` / `HyperMe keys`; no keychain password prompt | OWNER: types keys | — |
| S-7 | #841 (PR 844, step 7) | S-6 | Check the owner's copy | His rows in Privacy & Security are still on, and one dictation in his HyperMe works as before | OWNER: his installed app | — |
| S-8 | #841 (PR 844, step 8) | S-7 | Quit the dev app from its menu-bar icon, or by its own pid; start it again with S-2's command (the restart is written here) | The menu says "Updates are off in a test copy" | OWNER: starts a copy | `app/src-tauri/src/update.rs:64` |
| S-9 | Test account (written here) | S-8 | In "HyperMe Dev", Settings → Connectors → Google: sign in with the test Google account, Mail and Calendar on, drafts on | The account shows as connected | OWNER: Google sign-in | — |
| S-10 | Test mail (written here) | S-9 | From another address, send T-1 and T-2 (and T-3 to a second test account, if one exists) | They appear in the test account's inbox | OWNER: outside the app | — |

## The machine pass, on "HyperMe Dev"

All on "HyperMe Dev" after S-1 to S-10, never on the installed app. The ask box is the one in the
quick sheet (click the bubble). Each step puts back what it changed before the next one.

Seven steps below stay here with their words, but are the owner's since 11 December 2026 (his
words in the coordinator's session, asked "pass M-2, M-4, M-5, M-6, M-11, M-12 and M-13 to your
short pass … ?": "Sí a las dos"): M-2, M-4, M-5, M-6, M-11, M-12 and M-13. Each says in one line
why a machine cannot run it. What a machine already saw of them, on `ae8c4e3`: the connector
page's four lines of M-2, M-4, M-5 and M-6 read as written, by the settings-file way (below,
"For the hands-on runner"); and M-11's first half, the Draft opening and parking on Hyper with
the mark lit. Both were seen by the coordinator, not recorded by the runner, whose table has the
steps "not run (cannot-drive)".

### The test copy itself

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-1 | #750, #841 (PR 844 step 8; PR 826 AC-2) | "HyperMe Dev" running | Open its menu-bar menu | The update line reads "Updates are off in a test copy" and is disabled; a click on it does nothing | MACHINE [mac: M-1] | `app/src-tauri/src/update.rs:64` |

### Mail and connectors (#745, written here)

PR 805 (#745) left "the built app" to a person; nobody wrote steps. From AC-1 to AC-5 and the
architect's answers on the issue (Ask before counts as off for a sync; a check tool alone off).

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-2 | #745 AC-2 (written here) | Test account connected | Settings → Connectors → Google → Tools: set `search_threads` to Off | The connector's page shows the line "Mail is not updating: search_threads is Off." with "Set it to Read under Tools." under it | MACHINE: E2E on the stand-in Google connector (spec 975 slice 3) [run: e2e::mail_tool_off_shows_its_line] | `crates/hyperme-core/src/sync.rs:135`, `:141`, `:148`; `app/web/src/settings/connectors/ConnectorPage.svelte:161` |
| M-3 | #745 AC-3 (written here) | `search_threads` Off (the settings-file way, below; or M-2 by hand) | Type in the ask box: "Hyper, what's on today?" | The day answer's mail line reads "Mail is not updating: check its tools in Settings", in place of a count | MACHINE [mac: M-3] | `app/src-tauri/src/pill.rs:634`, `:694` |
| M-4 | #745 AC-1, architect finding 1 (written here) | M-3; then set `search_threads` to Ask before | Look at the connector's page | "Mail is not updating: search_threads is set to Ask before." Then set `search_threads` back to Read: the line goes | MACHINE: E2E on the stand-in Google connector (spec 975 slice 3) [run: e2e::mail_tool_ask_before_shows_its_line] | `crates/hyperme-core/src/sync.rs:136`, `:141` |
| M-5 | #745 AC-5 (written here) | `search_threads` Read | Set `get_thread` to Off | "On a busy inbox, archived mail may stay in HyperMe: get_thread is Off." Then set `get_thread` back to Read: the line goes | MACHINE: E2E on the stand-in Google connector (spec 975 slice 3) [run: e2e::thread_read_off_shows_its_line] | `crates/hyperme-core/src/sync.rs:135`, `:143`, `:148` |
| M-6 | #745 AC-2 (written here) | Calendar on for the test account | Set `list_events` to Off | "Calendar is not updating: list_events is Off." Then set it back to Read: the line goes | MACHINE: E2E on the stand-in Google connector (spec 975 slice 3) [run: e2e::calendar_tool_off_shows_its_line] | `crates/hyperme-core/src/sync.rs:135`, `:142`, `:148` |

### Commands typed in the ask box (#748, #722, written here)

PR 763 (#748) left "the built app … with a real Linear sign-in and a real dictation" to the
coordinator, and PR 798 (#722) left the real `sheet_ask` command through Tauri; nobody wrote steps.
The ask box goes through the same router as a dictation (#748 AC-6), so these run typed.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-7 | #748 AC-1, AC-2 (written here) | No Linear account in "HyperMe Dev" | Type: "Hyper, create a ticket in Linear: the export button is grey" (model calls) | A card titled "Linear is not connected" with the line "Connect it in Settings → Connectors → Linear"; no preview card. Home → Today lists no new to-do about the export button | MACHINE [mac: M-7] | `crates/hyperme-core/src/commands/ticket.rs:127`, `:130`, `:131` |
| M-8 | #748 AC-1 (written here) | GitHub not connected in "HyperMe Dev" (skip if the test repository is connected) | Type: "Hyper, create a ticket in GitHub: the export button is grey" (model calls) | A card titled "GitHub is not connected" with "Connect it in Settings → Connectors → GitHub"; no new to-do | MACHINE [mac: M-8] | `crates/hyperme-core/src/commands/ticket.rs:127`, `:130`, `:131` |
| M-9 | #722 AC-1, AC-3 (written here) | Any | Type: "Hyper, what is a leap year?" (model calls) | No error card; the question goes to Chat. In Home → Chat the newest thread's question and title start with "what is a leap year" and not with "Hyper" | MACHINE [mac: M-9] | — |
| M-10 | #722 AC-2 (written here) | Any | Type: "HyperMe, add buy oat milk to my list" (model calls) | A to-do is made, not a Chat answer: Home → Today lists a new to-do about oat milk. Then delete that to-do | MACHINE [mac: M-10] | `crates/hyperme-core/src/commands/route.rs:37` |

### Drafts switched off for an account (#639, PR 822's steps 3 to 5)

PR 822's steps for a person, "on a test copy with a Google account connected and drafts on". Its
steps 1, 2, 4 and 6 need a Google sign-in (the drafts switch is in the sign-in sheet; step 4 needs a
second account). They ran in the owner's pass until spec 975 slice 4 and PR 1003; all four are now
E2E checks on the stand-in (O-16 to O-19). O-46 (#990) is the same sign-in with Drafts ticked
and the compose grant refused on Google's page.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-11 | #639 (PR 822, step 3) | Drafts on; T-1 waiting | "With drafts back on, open a Draft and click Hyper so it parks (mark lit). Then set `create_draft` to Off in the connector's tools." (model calls) | "The mark goes out, and clicking Hyper shows no Draft." Then set `create_draft` back | NOT AUTOMATED, by the owner's choice: he cut spec 975 slice 6 (the live bubble click, AC-24) on 16 December 2026. The first half (the parked Draft ends when `create_draft` goes Off, `/rig/marks` neither parked nor lit) runs as `e2e::create_draft_off_ends_a_parked_draft` (spec 975 slice 4); the bubble click after it is in his pass [not automated: #1013] | — |
| M-12 | #639 (PR 822, step 5) | Drafts on; T-2 waiting | "Press Draft, and while 'Writing a draft…' shows, switch the account off." (model calls) | "The state closes and no Draft appears later. If the thread read had not started, Gmail is not asked for it. If it had, the read finishes but nothing goes to the model." (A switch in the first few milliseconds, before the state shows, can leave the state up until Esc: #827.) Then switch the account back on | MACHINE: E2E on the stand-in, `get_thread` slowed to 4 s; the model was never asked for the draft (spec 975 slice 4) [run: e2e::account_off_while_writing_ends_the_draft] | — |

### Needs a dictation in "HyperMe Dev"'s History

The owner's step: he runs it after one of his own dictations into "HyperMe Dev" (O-7 to O-15 make
one when they run there, not on the installed app).

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-13 | #634 AC-1 (written here; PR 777 left the real timing in the app's web view unchecked) | One dictation in History | Home → History: correct a dictation, change one word, do not save; then the menu-bar menu → "Quit HyperMe" | A sheet asks "Save your correction before quitting?"; the copy does not quit until it is answered. Answer Discard: the copy quits, and the coordinator starts it again with S-2's command | OWNER: needs a dictation. A machine cannot: it needs a real dictation in the copy's History, and a machine cannot dictate [person: P1] | `app/web/src/home/History.svelte:635`; `app/src-tauri/src/main.rs:372` |

### Last: the copy's Restart

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-14 | #750 AC-3 (written here) | Any setting changed in Settings so that "Restart HyperMe" shows | Click "Restart HyperMe" | "HyperMe Dev" quits and does not start again (a test copy only quits); the installed app, if running, is untouched. The coordinator starts it again with S-2's command | MACHINE [mac: M-14] | `app/web/src/settings/Settings.svelte:97` |

## The owner's pass

Headset, voice, permissions, the installed app, two copies updating, and the terminal steps on his
Mac. Steps on "HyperMe Dev" that need the dictation key start it with `--env HYPERME_DEV_KEYS=1`
while his installed app is quit; a step on the installed app says so.

### The missing-permission card (#692 AC-4, PR 762's steps)

O-6 (a report of what O-2 to O-5 showed) is cut: O-2 and O-5 record what he saw. Owner, 11 December 2026, by button (asked "the sitting has 57 steps; I propose removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)".

From the comment on issue 692. Only the installed app shows the card: a test copy never does
(#692 AC-8), "HyperMe Dev" included.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-1 | #692 (step 1) | The installed app, on a build that contains PR 762 | "With HyperMe running, open System Settings → Privacy & Security → Input Monitoring and switch HyperMe off. Quit HyperMe (menu → Quit) and open it again." | — | OWNER: system settings [person: P2] | — |
| O-2 | #692 (step 2) | O-1 | Wait a few seconds after launch | A card on Hyper: "Hyper can't hear the dictation key" / "Input Monitoring is off for HyperMe." with **Fix** and **Later**. (If Accessibility is also off, it reads "HyperMe needs 2 permissions".) | OWNER: installed app [person: P2] | `app/src-tauri/src/permission_notice.rs:116`, `:123`, `:127`, `:138`; `app/web/src/pill/Card.svelte:96` |
| O-3 | #692 (step 3) | O-2 | Click **Fix** | Home opens at Settings → Setup check. Input Monitoring reads **Not allowed**; a grey box above the rows says "Switched it on already? …" with **Reopen HyperMe** | OWNER: installed app [person: P2] | `app/web/src/settings/Setup.svelte:28`, `:32`, `:41` |
| O-4 | #692 (step 4) | O-3 | Click **Open** on the Input Monitoring row; switch HyperMe **on** | System Settings opens on Input Monitoring | OWNER: system settings [person: P2] | `app/web/src/settings/Setup.svelte:41` |
| O-5 | #692 (step 5) | O-4 | Click **Reopen HyperMe** | After the restart: no card, Setup check reads Allowed, and holding the dictation key dictates as usual | OWNER: dictation key [person: P2] | `app/web/src/settings/Setup.svelte:32`, `:41` |

### Microphones with a Bluetooth headset (#723, PR 824's steps 1 to 9)

"Each step was run on the rig first." All need real hardware. On "HyperMe Dev" with the dictation
key, or on the installed app once it holds 0.3.1.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-7 | #723 AC-8 (step 1) | "MacBook on an external display with the lid closed, AirPods connected as the system's input, 'With Bluetooth headphones, listen with the Mac's microphone' on, no microphone picked" | "Hold the dictation key and say 'one two three four five' at a normal pace" | "All five words pasted. Settings → General then says 'Last dictation used' with the AirPods' name (no display microphone), or the display's microphone (Studio Display)." | OWNER: lid and headset [person: P1] | `app/web/src/settings/General.svelte:70` |
| O-8 | #723 AC-4 (step 2) | As O-7, with a Studio Display | Dictate twice | "The first word whole, the display still chosen on a second dictation, and 'Last dictation used Studio Display Microphone' (or whatever name macOS shows)". If it names the AirPods, the display does not report maker "Apple Inc." over USB. Optional: an Apple USB-C to 3.5 mm adapter or USB-C EarPods with the lid closed: if "Last dictation used" names the adapter, the rule is too broad (#828) | OWNER: real display [person: P1] | `app/web/src/settings/General.svelte:70` |
| O-9 | #723 AC-2 (step 3) | During O-7 and O-12 | Watch | If a dictation ends with "Mac mic silent · used AirPods": its later words pasted; the next dictation's pill says the same once more; the one after says "Pasted". Or, if O-7 ever shows the Mac's own microphone as last used with the lid closed, dictate again: the first dictation should still paste its later words (from the AirPods), and the next one should say AirPods. Then dictate a third time: it must start straight on the AirPods with its first word whole (if not, the headset's profile switch posts a device change that clears the deaf mark; #828) | OWNER: headset [person: P1] | `app/src-tauri/src/pill.rs:2046`; `app/src-tauri/src/pill.rs:66` |
| O-10 | #723 AC-11 (step 4) | Music playing on the AirPods, the switch off | Dictate once, wait 5 s | The music back at full quality after the stop | OWNER: headset [person: P1] | — |
| O-11 | #723 AC-5 (step 5) | Settings → General open, AirPods connected, switch on | Dictate; then turn the switch off and dictate | The line says the Mac's microphone, then changes to the AirPods without reopening the page | OWNER: headset [person: P1] | `app/web/src/settings/General.svelte:70` |
| O-12 | #723 AC-2 (step 6) | Lid open, AirPods as the system's input, switch on, no microphone picked | Dictate about ten times, a sentence each, with short pauses | Every dictation pasted with its first words whole, the pill saying "Pasted" (never "Mac mic silent · …"), and "Last dictation used" naming the Mac's microphone after every one. If it ever names the AirPods, note which dictation and the pause before it | OWNER: headset [person: P1] | `app/src-tauri/src/pill.rs:66`, `:2046`; `app/web/src/settings/General.svelte:70` |
| O-13 | #832, #723 (step 7) | As O-12; in System Settings → Sound → Input select the built-in microphone, drag its Input volume all the way left, select the AirPods again | Say "testing the silent microphone one two three"; dictate twice more | The words pasted (the first word or two may be lost), the pill "Mac mic silent · used <the AirPods' name>" for 4 s in place of "Pasted"; the same once more; then "Pasted", and "Last dictation used" the AirPods. (Expected, not confirmed: see PR 824 for what other results mean) | OWNER: system sound settings [person: P1] | `app/src-tauri/src/pill.rs:2029`, `:2046`, `:66` |
| O-14 | #832, #723 (step 8a, 8b) | Built-in input volume still 0. (a) Turn the AirPods off and on, open the quick sheet; (b) turn them off and on, ask Hyper a question by voice ("Hyper, how many days are in a leap year?") and leave its card open | (a) Say "testing the sheet one two three"; (b) click into a text field, say "testing the card one two three", then close the card within a minute | (a) The sheet stays open and the line under its ask box reads "Mac mic silent · used <the AirPods' name>"; (b) the card stays, the words are pasted, and on closing the card the pill reads "Mac mic silent · used <the AirPods' name>" for 4 s | OWNER: voice and headset [person: P1] | `app/src-tauri/src/pill.rs:2046` |
| O-15 | #723 (step 9) | After O-14, the built-in input volume back; AirPods off and on again | Dictate | The pill says "Pasted", and "Last dictation used" names the Mac's microphone again | OWNER: headset [person: P1] | `app/src-tauri/src/pill.rs:66`; `app/web/src/settings/General.svelte:70` |

### Drafts switched off by signing in again (#639, PR 822's steps 1, 2, 6 and 4)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-16 | #639 (step 1) | "HyperMe Dev", test account, drafts on, T-1 waiting | "Press Draft on a mail in Waiting. When the preview shows, open Settings → Connectors → Google and sign in again with 'Drafts' unchecked." | "The Draft panel closes and Hyper's mark is not lit." | MACHINE: E2E on the stand-in, signed in again through the rig browser without Drafts (spec 975 slice 4, AC-26). Failed on 13 December 2026 (issue 968: the Draft ended but its card stayed, as any connector save left it); the rule is also held by `hyperme_app::hyperme::mail_draft::issue639::issue968_ac1_the_ended_drafts_card_on_the_panel_closes` [run: e2e::signing_in_without_drafts_closes_the_draft] | — |
| O-17 | #639 (step 2) | O-16 | "Press Draft again." | "Turn on drafts for <account>" | MACHINE: E2E on the stand-in, signed in again through the rig browser without Drafts (spec 975 slice 4) [run: e2e::draft_with_drafts_off_asks_to_turn_them_on] | `crates/hyperme-core/src/mail/draft.rs:893` |
| O-18 | #639 (step 6) | Drafts back on; Google holds no "Always allow" for `create_draft` from this copy (HyperMe keeps no approval choice, spec 166 R-5: whether Gmail asks is Google's decision, so a saved "Always allow" means no card); T-1 or T-2 waiting | "Open a Draft and press Save so Gmail's approval card shows (Settings opens at Connectors with it). Switch drafts off in Settings, then approve the card." | "Draft not saved: Drafts are off for <account>: nothing was saved", and no new draft in Gmail's Drafts folder | MACHINE: E2E on the stand-in, Gmail asking for `create_draft` (spec 975 slice 4, AC-29; the card itself and Allow once saving once: AC-28, `e2e::save_asks_gmail_and_saves_once`). Not run on 13 December 2026: Save showed no card (issue 978: a card asked for while the Settings sheet was still loading reached no page) [run: e2e::drafts_off_before_approval_saves_nothing] | `app/src-tauri/src/mail_draft.rs:1136`, `:1196` |
| O-19 | #639 (PR 822, step 4) | A second test Google account connected in "HyperMe Dev" (a Google sign-in), with T-3 (skip if none) | "With two accounts, open a Draft on account B and switch drafts off for account A." (model calls) | "B's Draft stays." | MACHINE: E2E on the stand-in with two accounts (spec 975 slice 4) [run: e2e::drafts_off_for_one_account_keeps_the_other] | — |
| O-46 | [#990](https://github.com/AndresHG/hyperme/issues/990) AC-1, AC-2 (PR 1012) | A test Google account, Drafts on | "Sign in again with Drafts ticked, and leave 'Create drafts' unticked on Google's consent page; then open the account's page and press Draft on a thread." | "The account page shows 'Sign in again to let Hyper save drafts'; the Draft card reads 'Turn on drafts for <account>'; no draft is made in Gmail." | MACHINE: E2E on the stand-in, signed in through the rig browser with Google granting mail and calendar but not compose (`grant_only`) [run: e2e::a_sign_in_without_compose_reads_drafts_as_off] | `crates/hyperme-core/src/connector_setup.rs` (`granted`, `missing`) |

### An answer card left on Thinking (#707, written here)

PR 807: "On screen, a card that was left on Thinking after asking in Chat now closes. This needs a
person, or the test rig's replay once it can drive the Chat page and a voice question together."
Nobody wrote steps.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-20 | #707 AC-3 (written here) | "HyperMe Dev" with the dictation key, Home → Chat open | Ask Hyper by voice: "Hyper, how many days are in a leap year?"; while its card shows Thinking, type a question in Chat and send it | The card closes; it is not left on Thinking or Streaming. The Chat page's answer goes on | NOT AUTOMATED, by the owner's choice: he cut spec 975 slice 5 (a slow model answer for the stand-in, AC-31) on 16 December 2026; the fault it would check is #970 [not automated: #970] | — |

### Tickets and the full name, spoken and with a tracker connected (#748, #722, written here)

PR 763 left "the built app on the owner's Mac, with a real Linear sign-in and a real dictation", and
PR 798 left "that a real speech engine writes 'HyperMe' as one word"; nobody wrote steps. M-7, M-8
and M-10 cover the typed path with no tracker connected.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-21 | #748 AC-3, AC-5 (written here) | "HyperMe Dev" with the dictation key; the project's test Linear workspace signed in (Settings → Connectors → Linear), GitHub not connected | Say: "Hyper, create a ticket in Linear: the export button is grey"; press Esc at the preview. Then say "Hyper, create a ticket in GitHub: the export button is grey" | Linear: the preview card, and nothing is created until ↵ (Esc leaves nothing in Linear). GitHub: a card titled "GitHub is not connected", never a Linear ticket | NOT AUTOMATED (the owner's pass until #974): Linear sign-in, voice [not automated: #974] | `crates/hyperme-core/src/commands/ticket.rs:130` |
| O-22 | #748 AC-2 (written here) | As O-21, then sign the Linear account out so its sign-in is gone (the mark comes from the mirror sync, minutes after start, PR 763) | Say: "Hyper, create a ticket in Linear: the export button is grey" | A card titled "Linear needs you to sign in again" with "Sign in again in Settings → Connectors → Linear"; no to-do saved | NOT AUTOMATED (the owner's pass until #974): Linear sign-in, voice [not automated: #974] | `crates/hyperme-core/src/commands/ticket.rs:133`, `:134`, `:135` |
| O-23 | #722 AC-2, spoken half (written here) | "HyperMe Dev" with the dictation key, a text field focused | Say: "HyperMe, add buy oat milk to my list" | A to-do is made, not pasted; if the speech engine writes "Hyper me" as two words, the words are pasted as dictation (PR 798: "Hyper me" is not the name). Note which happened | OWNER: needs his voice [person: P1] | `crates/hyperme-core/src/commands/route.rs:37` |

### Key-down marks before and after the replay microphone (#702 AC-7): moved out of 0.3.1

O-24 to O-27 built two old commits (`e66f560` and `1b70573`) and compared their key-down in
turns with `scripts/keydown-turns.sh` on his Mac. The test-system plan forbids it: no build older
than T-1 runs on his Mac ([plan](../plans/2026-12-10-test-system.md)). They left 0.3.1 on the
owner's word of 11 December 2026 ("Sí a las dos") and are now
[issue 925](https://github.com/AndresHG/hyperme/issues/925), for a hosted runner, no milestone.
The ids O-24 to O-27 are not reused.

### The installed app after the test-copy changes (#788, PR 821's steps)

"Steps for a person after install."

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-28 | #788 (step 1) | The installed app updated to a build holding PR 821 | `ls -ld ~/Applications/HyperMe.app` | A folder (`drwx…`), not a link (`lrwx…`) | OWNER: his installed app [person: P4] | — |
| O-29 | #788 (step 2) | O-28 | Open HyperMe as usual; `ls -lt ~/Library/Application\ Support/HyperMe/ \| head` | Files there show today's time | OWNER: his installed app [person: P4] | — |
| O-30 | #788 (step 3) | O-29 | Open History and Settings | History shows past dictations, and Settings shows the keys as set | OWNER: his installed app [person: P4] | — |

### Two copies, one restarting or updating (#750 AC-5, PR 826's steps)

O-31 to O-37 (two copies of the 0.2.0 bundle, one updating) left 0.3.1 for a hosted runner, with
O-24 to O-27 in [issue 925](https://github.com/AndresHG/hyperme/issues/925): the 0.2.0 bundle is
a published build older than T-1, which the test-system plan keeps off his Mac. Owner, 11 December 2026, by button (asked "the sitting has 57 steps; I propose removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)".
M-1 and M-14 passed on `ae8c4e3` hold the test copy's half. O-38 stays: it is his installed app
after 0.3.1 is installed.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-38 | #750 (step 8) | 0.3.1 installed on his yes | Reopen the installed HyperMe from `~/Applications` | Its menu says **Check for updates…** and his History shows his dictations | OWNER: his installed app [person: P4] | `app/src-tauri/src/update.rs:49` |

### Today after a time-zone move west (#740, optional)

PR 825: "None needed for 1 beyond the store … If wanted, on a test copy." O-39 is cut: optional
at its source, and held by the store tests of issue 740 AC-1. Owner, 11 December 2026, by button (asked "the sitting has 57 steps; I propose removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)".

### Idle footprint and binary size (#641 AC-33, the free half; PR 829's steps 7 and 8)

Run A of AC-33 is done (below). The idle half of AC-33 is open; #839 found idle use rose on
`master`, so its numbers belong next to #839's. O-40 (idle footprint of PR 829's *before* and
*after* app builds) and O-41 (their binary sizes) left 0.3.1 for a hosted runner, with O-24 to
O-27 in [issue 925](https://github.com/AndresHG/hyperme/issues/925): both app builds are older
than T-1. Owner, 11 December 2026, by button (asked "two script steps start on your Mac app copies
older than today's isolation … move them to the GitHub Mac too?"): "Sí, al Mac de GitHub
(Recomendado)".

### The live Gmail server takes the recheck's arguments (#704 AC-6, #749 L-1 and L-2)

From the coordinator's notes for #749 (`749-live-checks.md`, outside the repository; PR 765 points
to it). Read-only: `search_threads` with the installed app's own grant, one Keychain read, no test
copy, never a revoke; counts, key names and yes/no only. About 10 calls, roughly 70 of the 5,000
daily requests. **Not runnable yet:** the `RECHECK=1` mode of
`crates/hyperme-providers/examples/google_live_check.rs` must be built first (an example mode, not
product code). So O-42 (build it) and O-43 (run it) left 0.3.1 for
[issue 935](https://github.com/AndresHG/hyperme/issues/935), no milestone. Owner, 11 December 2026, by button (asked "the sitting has 57 steps; I propose removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)".

L-3 to L-5 of the same note (the owner archives a marked test mail, the machine reruns the search;
the lighter read format) follow there; they are #749's, not on the frozen list's "needs a person".

### The budget report on his Mac (#754 AC-11, PR 837's steps 3 and 5)

"Step 3, once, in your slot, on the owner's yes (read-only, numbers only)." The `-shm` decision it
waited for is PR 840, merged. O-45 (installing the nightly as a launchd job on his Mac) left
0.3.1 for [issue 936](https://github.com/AndresHG/hyperme/issues/936), a nightly on a hosted
runner. Owner, 11 December 2026: "no quiero que sea una cosa que esté instalada siempre ahí,
ejecutándose".

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-44 | #754 AC-11 (PR 837, step 3) | PR 840 merged; the owner's yes | `CARGO_INCREMENTAL=0 cargo build --release -p hyperme-quality`, then `"$PWD/target/release/hyperme-quality" budgets --db "$HOME/Library/Application Support/HyperMe/history/history.sqlite3" --days 30 --utc-offset "$(date +%z)" --no-counts --out docs/results/<the day of the run>-budgets-30-days.md` | That one file and the same table on the terminal, no count; exit 1 is expected while the thresholds are the starting ones. Then a pull request sets the thresholds and adds AC-12's test | OWNER: his trace store [person: P4] | — |

### A connected Google account stays signed in (#119 AC-1, AC-2, written here)

A watch, not in the sitting (plan). Nobody wrote steps.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| W-1 | #119 AC-2 (written here) | His Google Cloud client | In the Google Cloud console, read the OAuth consent screen's publishing status | "In production" or "Testing", written in issue 119 | OWNER: his Cloud client [person: P4] | — |
| W-2 | #119 AC-1 (written here) | 14 days after the account was last connected | Look at Settings → Connectors → Google in the installed app, and at Mail | No sign-in asked for, and new mail still arrives | OWNER: his own account [person: P4] | — |

These two are a watch over two weeks, not counted in the 34 steps of the pass.

## Paid runs, each on his yes

P-3 (201 paid Chat questions for issue 400) is cut: the page test `home-chat-thread-past-200`
holds both of its criteria. Owner, 11 December 2026, by button (asked "the sitting has 57 steps; I propose removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)".

| # | Item (source) | Precondition | Run | Count and cost, as the source writes them | Who |
| --- | --- | --- | --- | --- | --- |
| P-1 | #641 AC-33, Run B (PR 829, steps 1 to 6 and 9) | An OpenAI key (if the owner has none, Run B is skipped and that is said in the results); *before* and *after* builds of PR 829's `hyperme-quality` command-line harness, not of the app. The rule "no build older than T-1 on his Mac" is about app builds; the owner allowed this harness run on 11 December 2026, by button: "Ejecútala: no es la app (Recomendado)" | Config copy with no keys: provider `openai`, model `gpt-6-luna`, `reasoning_effort = "low"`. Cleanup: `target/release/hyperme-quality run --set crates/hyperme-quality/sets/formatting --reuse-raw crates/hyperme-quality/sets/formatting/raw.json --pace-ms 2500 --config <copy> --network "<network>" --out <file>`, 5 rounds per build, alternating. Edits: `hyperme-quality edit --set crates/hyperme-quality/sets/edits --config <copy> --network "<network>" --out <file>` once per build. Pass: *after* no more than 5% over *before*, and under 800 ms with the 153 ms speech median added. Record to `docs/results/<date>-cleanup-stops.md` | "184 calls on OpenAI … roughly 2 US cents; ask with 'under 5 US cents'". Note: Run A made 24 calls where PR 829 planned 120: one round per build instead of five, on a set of 12 cases (issue 641) | OWNER: his key, paid [person: P5] |
| P-2 | #753 (PR 801) | His own samples and speech key | `cargo run --release -p hyperme-quality --features input-delay -- run --set samples --input-delay-ms 300` | "a paid call on his key, a few US cents, started only on his yes with the count (P5)"; the count is the number of his samples, not written in the source | OWNER: his key, paid [person: P5] |

## Already run

- **#641 AC-33, Run A** (the owner's Groq setup), 10 December 2026: run by the owner in his own
  terminal; numbers on [issue 641](https://github.com/AndresHG/hyperme/issues/641). Every real Groq
  answer ended whole under the new rule (24 calls, not 120: one round per build on 12 cases); timing at that
  sample size is noise. Not covered: Run B (P-1) and the idle half (O-40, O-41, now issue 925).
- **#577 AC-19** (idle memory and CPU with no Draft open), 10 December 2026, by the coordinator:
  measured and **not met** (numbers on [issue 839](https://github.com/AndresHG/hyperme/issues/839)).
  Both builds are inside the product budgets, but idle CPU rose from 0.01% to 0.2-0.3% and the
  footprint drifted; #839 tracks the cause. The 20 dictations AC-19 asks for before measuring were
  not done.

Nothing else on this list has been run.

## For the hands-on runner

The MACHINE steps above, in the runner's form: the words to expect are the table's, unchanged;
the checks are counts read from "HyperMe Dev"'s own stores, read-only, beside each step. Prices:
one model call is taken as 0.1 US cents, an estimate rounded up from Run A of #641 (24 cleanup
calls, under 1 US cent); the counts per step are estimates too (the router's classifier and field
model, a Chat answer or a Draft). `hands-on.sh plan` prints the total before a run asks for the
owner's yes. M-1 works in the menu-bar menu, where the owner's HyperMe has an icon and a "Quit HyperMe" of its
own: it runs only while his HyperMe is closed (`needs: installed-closed`) and otherwise reads "not
run (your-hyperme-open)".

M-2, M-4, M-5 and M-6 set a tool's mode with a native dropdown on the connector's page, and on
10 December 2026 the desktop tools could not work those dropdowns, in the background or with
full-screen control (issue 870, item 7). Since 11 December 2026 they are the owner's (above), and
have no block here. The settings-file way proves their lines, and sets M-3's precondition: stop
the copy (`hands-on.sh stop`), put the tool's name in the `off` list (or the `ask` list for M-4)
of the test account's `tools` in "HyperMe Dev"'s `config.toml`, `hands-on.sh start --resume`,
then read the connector's page; take the name out again and resume to see the line go. On
`ae8c4e3` the four lines read as written that way. It does not prove the dropdown, which is why
the owner sets it by hand. M-11 cannot use that way: the restart loses the parked Draft.

## Runner blocks

price: model-call 0.1

### M-1
window: the menu-bar menu of HyperMe Dev
needs: installed-closed
do: Open its menu-bar menu
expect: The update line reads "Updates are off in a test copy" and is disabled; a click on it does nothing

### M-3
window: the quick sheet (click the bubble)
do: With `search_threads` Off (the settings-file way above), type in the ask box: "Hyper, what's on today?"
expect: The day answer's mail line reads "Mail is not updating: check its tools in Settings", in place of a count

### M-7
window: the quick sheet (click the bubble), then Home → Today
do: With no Linear account in "HyperMe Dev", type: "Hyper, create a ticket in Linear: the export button is grey"
expect: A card titled "Linear is not connected" with the line "Connect it in Settings → Connectors → Linear"; no preview card
expect: Home → Today lists no new to-do about the export button
paid: 2 model-call
check: after | tasks | SELECT COUNT(*) FROM task WHERE lower(title) LIKE '%export button%' | +0

### M-8
window: the quick sheet (click the bubble), then Home → Today
do: With GitHub not connected in "HyperMe Dev" (skip if the test repository is connected), type: "Hyper, create a ticket in GitHub: the export button is grey"
expect: A card titled "GitHub is not connected" with "Connect it in Settings → Connectors → GitHub"; no new to-do
paid: 2 model-call
check: after | tasks | SELECT COUNT(*) FROM task WHERE lower(title) LIKE '%export button%' | +0

### M-9
window: the quick sheet (click the bubble), then Home → Chat
do: Type: "Hyper, what is a leap year?"
expect: No error card; the question goes to Chat
expect: In Home → Chat the newest thread's question and title start with "what is a leap year" and not with "Hyper"
paid: 2 model-call
check: after | history | SELECT COUNT(*) FROM chat_turns WHERE lower(question) LIKE 'what is a leap year%' | +1
check: after | history | SELECT COUNT(*) FROM chat_turns WHERE lower(question) LIKE 'hyper%' | +0

### M-10
window: the quick sheet (click the bubble), then Home → Today
do: Type: "HyperMe, add buy oat milk to my list"
expect: A to-do is made, not a Chat answer: Home → Today lists a new to-do about oat milk
paid: 2 model-call
check: after | tasks | SELECT COUNT(*) FROM task WHERE lower(title) LIKE '%oat milk%' AND status = 'open' | +1
check: after | history | SELECT COUNT(*) FROM chat_turns WHERE lower(question) LIKE '%oat milk%' | +0
restore: After `state M-10 after`, delete that to-do

### M-14
window: Home, Settings
do: Change any setting in Settings so that "Restart HyperMe" shows; click "Restart HyperMe"
expect: "HyperMe Dev" quits and does not start again (a test copy only quits); the installed app, if running, is untouched
check: after | app | running | = 0
restore: Start the copy again with `hands-on.sh start --resume`, and put the setting back
