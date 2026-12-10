# 0.3.1: every hands-on step, in one place

Every step of 0.3.1 that a machine in CI cannot run, gathered from the frozen list
([plan](../plans/2026-12-09-v0-3-1.md)), the bodies, comments and reviews of the merged pull
requests, and the issues' comments. Before this file, those steps were scattered, and a machine
sent to run them on 10 December 2026 could not find those of #707, #722, #748, #634, #745 and #400.

How to read it:

- Steps are in run order: the owner's short setup of the test copy first, then everything a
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
  section 6's code for why only a person can do it. The tags classify the steps; they change no
  step's meaning. `sh scripts/hands-on.sh plan docs/results/0-3-1-hands-on-steps.md` prints them.

Numbers and steps only: every subject, body and phrase below is invented.

## Totals

| Group | Steps |
| --- | --- |
| MACHINE, on "HyperMe Dev" | 14 (6 with model calls) |
| OWNER: setup of "HyperMe Dev" | 10 |
| OWNER: his pass | 45 |
| Paid runs, each on his yes | 3 runs |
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

Once per signing identity. From PR 844's first-run steps (S-1 to S-8), plus the sign-in and the
mail, written here (S-9, S-10). His installed HyperMe keeps running throughout.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| S-1 | #841 (PR 844, step 1) | A checkout of `master` | Build with the command above | The last lines say `HyperMe Dev.app` and name the signing identity | OWNER: terminal on his Mac [m: scripts/bundle-macos.sh] | `scripts/bundle-macos.sh:200`, `:294` |
| S-2 | #841 (PR 844, step 2) | S-1 | Start it with the `open --env HYPERME_WALKTHROUGH=1 …` command | A second menu-bar icon and the walkthrough appear; the walkthrough's title bar and every macOS dialog say **HyperMe Dev** | OWNER: starts a copy [person: P2] | `scripts/bundle-macos.sh:200` |
| S-3 | #841 (PR 844, step 3) | S-2 | Microphone step | macOS asks whether "HyperMe Dev" may use the microphone; the person clicks Allow | OWNER: system dialog [person: P2] | — |
| S-4 | #841 (PR 844, step 4) | S-3 | Accessibility step: System Settings > Privacy & Security > Accessibility | A new row **HyperMe Dev** appears beside **HyperMe**; turn on HyperMe Dev only and leave HyperMe as it is | OWNER: system settings [person: P2] | — |
| S-5 | #841 (PR 844, step 5) | S-4 | Input Monitoring step, the same in Privacy & Security > Input Monitoring | If macOS offers "Quit & Reopen", the dev app only quits (#750): start it again with S-2's command | OWNER: system settings [person: P2] | — |
| S-6 | #841 (PR 844, step 6) | S-5 | Keys step: type the test account's provider keys | They go to the keychain item `HyperMe Dev` / `HyperMe keys`; no keychain password prompt | OWNER: types keys [person: P2] | — |
| S-7 | #841 (PR 844, step 7) | S-6 | Check the owner's copy | His rows in Privacy & Security are still on, and one dictation in his HyperMe works as before | OWNER: his installed app [person: P2] | — |
| S-8 | #841 (PR 844, step 8) | S-7 | Quit the dev app from its menu-bar icon, or by its own pid; start it again with S-2's command (the restart is written here) | The menu says "Updates are off in a test copy" | OWNER: starts a copy [person: P2] | `app/src-tauri/src/update.rs:64` |
| S-9 | Test account (written here) | S-8 | In "HyperMe Dev", Settings → Connectors → Google: sign in with the test Google account, Mail and Calendar on, drafts on | The account shows as connected | OWNER: Google sign-in [person: P4] | — |
| S-10 | Test mail (written here) | S-9 | From another address, send T-1 and T-2 (and T-3 to a second test account, if one exists) | They appear in the test account's inbox | OWNER: outside the app [person: P4] | — |

## The machine pass, on "HyperMe Dev"

All on "HyperMe Dev" after S-1 to S-10, never on the installed app. The ask box is the one in the
quick sheet (click the bubble). Each step puts back what it changed before the next one.

### The test copy itself

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-1 | #750, #841 (PR 844 step 8; PR 826 AC-2) | "HyperMe Dev" running | Open its menu-bar menu | The update line reads "Updates are off in a test copy" and is disabled; a click on it does nothing | MACHINE [mac: M-1] | `app/src-tauri/src/update.rs:64` |

### Mail and connectors (#745, written here)

PR 805 (#745) left "the built app" to a person; nobody wrote steps. From AC-1 to AC-5 and the
architect's answers on the issue (Ask before counts as off for a sync; a check tool alone off).

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-2 | #745 AC-2 (written here) | Test account connected | Settings → Connectors → Google → Tools: set `search_threads` to Off | The connector's page shows the line "Mail is not updating: search_threads is Off." with "Set it to Read under Tools." under it | MACHINE [mac: M-2] | `crates/hyperme-core/src/sync.rs:135`, `:141`, `:148`; `app/web/src/settings/connectors/ConnectorPage.svelte:161` |
| M-3 | #745 AC-3 (written here) | M-2 (`search_threads` Off) | Type in the ask box: "Hyper, what's on today?" | The day answer's mail line reads "Mail is not updating: check its tools in Settings", in place of a count | MACHINE [mac: M-3] | `app/src-tauri/src/pill.rs:634`, `:694` |
| M-4 | #745 AC-1, architect finding 1 (written here) | M-3; then set `search_threads` to Ask before | Look at the connector's page | "Mail is not updating: search_threads is set to Ask before." Then set `search_threads` back to Read: the line goes | MACHINE [mac: M-4] | `crates/hyperme-core/src/sync.rs:136`, `:141` |
| M-5 | #745 AC-5 (written here) | `search_threads` Read | Set `get_thread` to Off | "On a busy inbox, archived mail may stay in HyperMe: get_thread is Off." Then set `get_thread` back to Read: the line goes | MACHINE [mac: M-5] | `crates/hyperme-core/src/sync.rs:135`, `:143`, `:148` |
| M-6 | #745 AC-2 (written here) | Calendar on for the test account | Set `list_events` to Off | "Calendar is not updating: list_events is Off." Then set it back to Read: the line goes | MACHINE [mac: M-6] | `crates/hyperme-core/src/sync.rs:135`, `:142`, `:148` |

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
second account) and are in the owner's pass (O-16 to O-19).

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-11 | #639 (PR 822, step 3) | Drafts on; T-1 waiting | "With drafts back on, open a Draft and click Hyper so it parks (mark lit). Then set `create_draft` to Off in the connector's tools." (model calls) | "The mark goes out, and clicking Hyper shows no Draft." Then set `create_draft` back | MACHINE [mac: M-11] | — |
| M-12 | #639 (PR 822, step 5) | Drafts on; T-2 waiting | "Press Draft, and while 'Writing a draft…' shows, switch the account off." (model calls) | "The state closes and no Draft appears later. If the thread read had not started, Gmail is not asked for it. If it had, the read finishes but nothing goes to the model." (A switch in the first few milliseconds, before the state shows, can leave the state up until Esc: #827.) Then switch the account back on | MACHINE [mac: M-12] | — |

### Needs a dictation in "HyperMe Dev"'s History

If History is empty, run this after the owner's pass, once a step of it has dictated into "HyperMe Dev"
(O-7 to O-15 do when they run there, not on the installed app).

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-13 | #634 AC-1 (written here; PR 777 left the real timing in the app's web view unchecked) | One dictation in History | Home → History: correct a dictation, change one word, do not save; then the menu-bar menu → "Quit HyperMe" | A sheet asks "Save your correction before quitting?"; the copy does not quit until it is answered. Answer Discard: the copy quits, and the coordinator starts it again with S-2's command | MACHINE [mac: M-13] | `app/web/src/home/History.svelte:635`; `app/src-tauri/src/main.rs:372` |

### Last: the copy's Restart

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| M-14 | #750 AC-3 (written here) | Any setting changed in Settings so that "Restart HyperMe" shows | Click "Restart HyperMe" | "HyperMe Dev" quits and does not start again (a test copy only quits); the installed app, if running, is untouched. The coordinator starts it again with S-2's command | MACHINE [mac: M-14] | `app/web/src/settings/Settings.svelte:97` |

## The owner's pass

Headset, voice, permissions, the installed app, two copies updating, and the terminal steps on his
Mac. Steps on "HyperMe Dev" that need the dictation key start it with `--env HYPERME_DEV_KEYS=1`
while his installed app is quit; a step on the installed app says so.

### The missing-permission card (#692 AC-4, PR 762's steps)

From the comment on issue 692. Only the installed app shows the card: a test copy never does
(#692 AC-8), "HyperMe Dev" included.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-1 | #692 (step 1) | The installed app, on a build that contains PR 762 | "With HyperMe running, open System Settings → Privacy & Security → Input Monitoring and switch HyperMe off. Quit HyperMe (menu → Quit) and open it again." | — | OWNER: system settings [person: P2] | — |
| O-2 | #692 (step 2) | O-1 | Wait a few seconds after launch | A card on Hyper: "Hyper can't hear the dictation key" / "Input Monitoring is off for HyperMe." with **Fix** and **Later**. (If Accessibility is also off, it reads "HyperMe needs 2 permissions".) | OWNER: installed app [person: P2] | `app/src-tauri/src/permission_notice.rs:116`, `:123`, `:127`, `:138`; `app/web/src/pill/Card.svelte:96` |
| O-3 | #692 (step 3) | O-2 | Click **Fix** | Home opens at Settings → Setup check. Input Monitoring reads **Not allowed**; a grey box above the rows says "Switched it on already? …" with **Reopen HyperMe** | OWNER: installed app [person: P2] | `app/web/src/settings/Setup.svelte:28`, `:32`, `:41` |
| O-4 | #692 (step 4) | O-3 | Click **Open** on the Input Monitoring row; switch HyperMe **on** | System Settings opens on Input Monitoring | OWNER: system settings [person: P2] | `app/web/src/settings/Setup.svelte:41` |
| O-5 | #692 (step 5) | O-4 | Click **Reopen HyperMe** | After the restart: no card, Setup check reads Allowed, and holding the dictation key dictates as usual | OWNER: dictation key [person: P2] | `app/web/src/settings/Setup.svelte:32`, `:41` |
| O-6 | #692 (step 6) | O-5 | Report | Did the card show at O-2 (yes/no), and did it leave by itself after O-4 without the reopen (yes/no: either is acceptable) | OWNER: his report [person: P2] | — |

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
| O-16 | #639 (step 1) | "HyperMe Dev", test account, drafts on, T-1 waiting | "Press Draft on a mail in Waiting. When the preview shows, open Settings → Connectors → Google and sign in again with 'Drafts' unchecked." | "The Draft panel closes and Hyper's mark is not lit." | OWNER: Google sign-in [person: P4] | — |
| O-17 | #639 (step 2) | O-16 | "Press Draft again." | "Turn on drafts for <account>" | OWNER: follows a sign-in [person: P4] | `crates/hyperme-core/src/mail/draft.rs:893` |
| O-18 | #639 (step 6) | Drafts back on; Gmail's approvals set to ask; T-1 or T-2 waiting | "Open a Draft and press Save so Gmail's approval card shows. Switch drafts off in Settings, then approve the card." | "Draft not saved: Drafts are off for <account>: nothing was saved", and no new draft in Gmail's Drafts folder | OWNER: Google sign-in [person: P4] | `app/src-tauri/src/mail_draft.rs:1136`, `:1196` |
| O-19 | #639 (PR 822, step 4) | A second test Google account connected in "HyperMe Dev" (a Google sign-in), with T-3 (skip if none) | "With two accounts, open a Draft on account B and switch drafts off for account A." (model calls) | "B's Draft stays." | OWNER: Google sign-in [person: P4] | — |

### An answer card left on Thinking (#707, written here)

PR 807: "On screen, a card that was left on Thinking after asking in Chat now closes. This needs a
person, or the test rig's replay once it can drive the Chat page and a voice question together."
Nobody wrote steps.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-20 | #707 AC-3 (written here) | "HyperMe Dev" with the dictation key, Home → Chat open | Ask Hyper by voice: "Hyper, how many days are in a leap year?"; while its card shows Thinking, type a question in Chat and send it | The card closes; it is not left on Thinking or Streaming. The Chat page's answer goes on | OWNER: voice question [person: P1] | — |

### Tickets and the full name, spoken and with a tracker connected (#748, #722, written here)

PR 763 left "the built app on the owner's Mac, with a real Linear sign-in and a real dictation", and
PR 798 left "that a real speech engine writes 'HyperMe' as one word"; nobody wrote steps. M-7, M-8
and M-10 cover the typed path with no tracker connected.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-21 | #748 AC-3, AC-5 (written here) | "HyperMe Dev" with the dictation key; the project's test Linear workspace signed in (Settings → Connectors → Linear), GitHub not connected | Say: "Hyper, create a ticket in Linear: the export button is grey"; press Esc at the preview. Then say "Hyper, create a ticket in GitHub: the export button is grey" | Linear: the preview card, and nothing is created until ↵ (Esc leaves nothing in Linear). GitHub: a card titled "GitHub is not connected", never a Linear ticket | OWNER: Linear sign-in, voice [person: P4] | `crates/hyperme-core/src/commands/ticket.rs:130` |
| O-22 | #748 AC-2 (written here) | As O-21, then sign the Linear account out so its sign-in is gone (the mark comes from the mirror sync, minutes after start, PR 763) | Say: "Hyper, create a ticket in Linear: the export button is grey" | A card titled "Linear needs you to sign in again" with "Sign in again in Settings → Connectors → Linear"; no to-do saved | OWNER: Linear sign-in, voice [person: P4] | `crates/hyperme-core/src/commands/ticket.rs:133`, `:134`, `:135` |
| O-23 | #722 AC-2, spoken half (written here) | "HyperMe Dev" with the dictation key, a text field focused | Say: "HyperMe, add buy oat milk to my list" | A to-do is made, not pasted; if the speech engine writes "Hyper me" as two words, the words are pasted as dictation (PR 798: "Hyper me" is not the name). Note which happened | OWNER: needs his voice [person: P1] | `crates/hyperme-core/src/commands/route.rs:37` |

### Key-down marks before and after the replay microphone (#702 AC-7)

From the comment on issue 702 (posted 10 December 2026), which supersedes the earlier hand-over.
Needs: the Microphone permission for the terminal that runs it, the built-in microphone as the
input with no Bluetooth headset connected, and the display on. His installed HyperMe keeps running.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-24 | #702 (step 1) | A checkout of `master` | `git worktree add /tmp/kd-before e66f560`, `git worktree add /tmp/kd-after 1b70573`, then in each `CARGO_INCREMENTAL=0 cargo build --release -p hyperme-app --features custom-protocol` | Two builds (several minutes and a few GB each) | OWNER: terminal on his Mac [m: scripts/keydown-turns.sh] | — |
| O-25 | #702 (step 2) | O-24 | `sh scripts/keydown-turns.sh --admit /tmp/kd-before/target/release/hyperme` and the same for `kd-after` | Each line prints the path it would launch; `refused` if a build is missing or not a test copy. Launches nothing | OWNER: terminal on his Mac [m: scripts/keydown-turns.sh] | `scripts/keydown-turns.sh:102` |
| O-26 | #702 (step 3) | O-25 | `sh scripts/keydown-turns.sh --rounds 3 --taps 20 --out docs/results/<date>-keydown-turns.md /tmp/kd-before/target/release/hyperme /tmp/kd-after/target/release/hyperme` (about 5 min) | 6 runs of about 49 s; the pill flashes at each of the 120 taps. The last line is `AC-7 (within 5 ms): passed`, `failed`, or `not measured` (as the issue's comment writes it; the script prints `AC-7: not measured (…)`); exit status 0 only when passed | OWNER: real key presses [m: scripts/keydown-turns.sh] | `scripts/keydown-turns.sh:167`, `:171`, `:175` |
| O-27 | #702 (step 4) | O-26 | `git worktree remove --force /tmp/kd-before && git worktree remove --force /tmp/kd-after` | If "HyperMe Dev" had a connector set up, check for a stray connector server | OWNER: terminal on his Mac [m: scripts/keydown-turns.sh] | — |

### The installed app after the test-copy changes (#788, PR 821's steps)

"Steps for a person after install."

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-28 | #788 (step 1) | The installed app updated to a build holding PR 821 | `ls -ld ~/Applications/HyperMe.app` | A folder (`drwx…`), not a link (`lrwx…`) | OWNER: his installed app [person: P4] | — |
| O-29 | #788 (step 2) | O-28 | Open HyperMe as usual; `ls -lt ~/Library/Application\ Support/HyperMe/ \| head` | Files there show today's time | OWNER: his installed app [person: P4] | — |
| O-30 | #788 (step 3) | O-29 | Open History and Settings | History shows past dictations, and Settings shows the keys as set | OWNER: his installed app [person: P4] | — |

### Two copies, one restarting or updating (#750 AC-5, PR 826's steps)

"Needs the owner present; the coordinator schedules it." Never with the installed copy running.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-31 | #750 (step 1) | — | Quit the installed HyperMe from its own menu (**Quit HyperMe**) | `pgrep -f "Applications/HyperMe.app"` prints nothing | OWNER: his installed app [person: P4] | `app/src-tauri/src/main.rs:372` |
| O-32 | #750 (step 2) | The 0.2.0 release bundle | `A=$(mktemp -d); B=$(mktemp -d); ditto HyperMe.app "$A/HyperMe.app"; ditto HyperMe.app "$B/HyperMe.app"` | Two copies | OWNER: two copies [person: P4] | — |
| O-33 | #750 (step 3) | O-32 | In another terminal: `log stream --style compact --predicate 'process == "launchservicesd" OR process == "hyperme"' > "$A/../ls.log"` | — | OWNER: two copies [person: P4] | — |
| O-34 | #750 (step 4) | O-33 | `open -n "$B/HyperMe.app"`, then `open -n "$A/HyperMe.app"`; note both pids (`pgrep -fl HyperMe.app`) | Both running | OWNER: two copies [person: P4] | — |
| O-35 | #750 (step 5) | O-34 | In A's menu, **Check for updates…**, then **Install HyperMe 0.3.0 and restart**; watch B with `while ps -p <B pid> >/dev/null; do sleep 1; done; date` | Note whether and when B ends (during the install, the restart, or A's new start), and keep the log lines of that second | OWNER: real update [person: P4] | the 0.2.0 bundle's menu; on `master` the same lines are `app/src-tauri/src/update.rs:49`, `:55` |
| O-36 | #750 (step 6) | O-35 | The same with a build of `master` in place of 0.2.0 | A's line reads "Updates are off in a test copy"; Settings > Restart quits A only; B keeps running | OWNER: two copies [person: P4] | `app/src-tauri/src/update.rs:64` |
| O-37 | #750 (step 7) | O-36 | Stop B (and A if running) by pid; `rm -rf "$A" "$B"` | — | OWNER: two copies [person: P4] | — |
| O-38 | #750 (step 8) | O-37 | Reopen the installed HyperMe from `~/Applications` | Its menu says **Check for updates…** and his History shows his dictations | OWNER: his installed app [person: P4] | `app/src-tauri/src/update.rs:49` |

### Today after a time-zone move west (#740, optional)

PR 825: "None needed for 1 beyond the store … If wanted, on a test copy."

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-39 | #740 AC-1 (PR 825, optional) | "HyperMe Dev" | "Add a to-do with no date by voice, quit, set the Mac's time zone a day west (e.g. from UTC+13 to UTC-10) so the local date goes back, reopen" | "The to-do is in Today's last group." Set the zone back | OWNER: changes Mac clock [person: P2] | — |

### Idle footprint and binary size (#641 AC-33, the free half; PR 829's steps 7 and 8)

Run A of AC-33 is done (below). The idle half of AC-33 is open; #839 found idle use rose on
`master`, so its numbers belong next to #839's.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-40 | #641 AC-33 (PR 829, step 7) | The *before* and *after* app builds of PR 829, each in a temporary folder | "Start each app build from a temporary folder: never `~/Applications/HyperMe.app`, and never quit anything by name. Leave it idle for 60 s, then measure 100 s with `footprint <pid>` and `top -pid <pid>`. Stop it by its pid." | Footprint and CPU per build; Hyper's window is 96 pt and on screen | OWNER: quiet Mac needed [m: scripts/measure-idle.sh] | — |
| O-41 | #641 AC-33 (PR 829, step 8) | O-40 | Record each build's release `hyperme` binary, in bytes | Two sizes, written to `docs/results/<date>-cleanup-stops.md` | OWNER: terminal on his Mac [m: scripts/measure-idle.sh] | — |

### The live Gmail server takes the recheck's arguments (#704 AC-6, #749 L-1 and L-2)

From the coordinator's notes for #749 (`749-live-checks.md`, outside the repository; PR 765 points
to it). Read-only: `search_threads` with the installed app's own grant, one Keychain read, no test
copy, never a revoke; counts, key names and yes/no only. About 10 calls, roughly 70 of the 5,000
daily requests. **Not runnable yet:** the `RECHECK=1` mode of
`crates/hyperme-providers/examples/google_live_check.rs` must be built first (an example mode, not
product code).

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-42 | #749 (note step 1) | A branch with the `RECHECK=1` mode | `cargo build -p hyperme-providers --example google_live_check` (`CARGO_INCREMENTAL=0`) | Builds | OWNER: his real account [person: P4] | — |
| O-43 | #704 AC-6, #749 L-1, L-2 (note step 2) | O-42 | `APP_ACCOUNT=google:<label> RECHECK=1 STEP=1,2 cargo run -p hyperme-providers --example google_live_check` | Pass: L-1 shows `threads` or an empty object, no `nextPageToken` on a small inbox, and no error for `THREAD_VIEW_IDS_ONLY` with `pageSize` 50 (this settles #704 AC-6); L-2 with `includeTrash` lists at least as many threads as without it | OWNER: his real account [person: P4] | — |

L-3 to L-5 of the same note (the owner archives a marked test mail, the machine reruns the search;
the lighter read format) follow there; they are #749's, not on the frozen list's "needs a person".

### The budget report on his Mac (#754 AC-11, PR 837's steps 3 and 5)

"Step 3, once, in your slot, on the owner's yes (read-only, numbers only)." The `-shm` decision it
waited for is PR 840, merged.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| O-44 | #754 AC-11 (PR 837, step 3) | PR 840 merged; the owner's yes | `CARGO_INCREMENTAL=0 cargo build --release -p hyperme-quality`, then `"$PWD/target/release/hyperme-quality" budgets --db "$HOME/Library/Application Support/HyperMe/history/history.sqlite3" --days 30 --utc-offset "$(date +%z)" --no-counts --out docs/results/<the day of the run>-budgets-30-days.md` | That one file and the same table on the terminal, no count; exit 1 is expected while the thresholds are the starting ones. Then a pull request sets the thresholds and adds AC-12's test | OWNER: his trace store [person: P4] | — |
| O-45 | #754 (PR 837, step 5) | O-44 merged | Install the nightly as `docs/BUDGETS.md` says: copy the release tool and three scripts to `~/Library/Application Support/HyperMe Dev/tools/`, add a launchd job at 03:30; each morning run `budget-nightly.sh --check` | — | OWNER: his Mac's launchd [m: scripts/budget-nightly.sh] | — |

### A connected Google account stays signed in (#119 AC-1, AC-2, written here)

A watch, not in the sitting (plan). Nobody wrote steps.

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| W-1 | #119 AC-2 (written here) | His Google Cloud client | In the Google Cloud console, read the OAuth consent screen's publishing status | "In production" or "Testing", written in issue 119 | OWNER: his Cloud client [person: P4] | — |
| W-2 | #119 AC-1 (written here) | 14 days after the account was last connected | Look at Settings → Connectors → Google in the installed app, and at Mail | No sign-in asked for, and new mail still arrives | OWNER: his own account [person: P4] | — |

These two are a watch over two weeks, not counted in the 45 steps of the pass.

## Paid runs, each on his yes

| # | Item (source) | Precondition | Run | Count and cost, as the source writes them | Who |
| --- | --- | --- | --- | --- | --- |
| P-1 | #641 AC-33, Run B (PR 829, steps 1 to 6 and 9) | An OpenAI key (if the owner has none, Run B is skipped and that is said in the results); *before* and *after* builds of PR 829 | Config copy with no keys: provider `openai`, model `gpt-6-luna`, `reasoning_effort = "low"`. Cleanup: `target/release/hyperme-quality run --set crates/hyperme-quality/sets/formatting --reuse-raw crates/hyperme-quality/sets/formatting/raw.json --pace-ms 2500 --config <copy> --network "<network>" --out <file>`, 5 rounds per build, alternating. Edits: `hyperme-quality edit --set crates/hyperme-quality/sets/edits --config <copy> --network "<network>" --out <file>` once per build. Pass: *after* no more than 5% over *before*, and under 800 ms with the 153 ms speech median added. Record to `docs/results/<date>-cleanup-stops.md` | "184 calls on OpenAI … roughly 2 US cents; ask with 'under 5 US cents'". Note: Run A made 24 calls where PR 829 planned 120: one round per build instead of five, on a set of 12 cases (issue 641) | OWNER: his key, paid [person: P5] |
| P-2 | #753 (PR 801) | His own samples and speech key | `cargo run --release -p hyperme-quality --features input-delay -- run --set samples --input-delay-ms 300` | "a paid call on his key, a few US cents, started only on his yes with the count (P5)"; the count is the number of his samples, not written in the source | OWNER: his key, paid [person: P5] |
| P-3 | #400 AC-1, AC-2 (written here; PR 771 left the real `chat_thread` command unchecked) | "HyperMe Dev" with more than 200 Chat threads, made by asking 201 questions in Chat | On an answer card naming the oldest thread, press ⌘O: the old thread opens, selected in the Chats list (AC-1). Then delete a thread and open a card naming it: the newest opens (AC-2) | 201 Chat answers on the test copy's keys; no source gives a cost. The page test `home-chat-thread-past-200` already holds both criteria on a fake store of 250 threads | MACHINE after the questions; paid [person: P5] |

## Already run

- **#641 AC-33, Run A** (the owner's Groq setup), 10 December 2026: run by the owner in his own
  terminal; numbers on [issue 641](https://github.com/AndresHG/hyperme/issues/641). Every real Groq
  answer ended whole under the new rule (24 calls, not 120: one round per build on 12 cases); timing at that
  sample size is noise. Not covered: Run B (P-1) and the idle half (O-40, O-41).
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
owner's yes. M-13 shows History, which can hold dictated text, so it is private: never captured,
proved by its checks and the driving session's reading only. M-1 and M-13 work in the menu-bar menu,
where the owner's HyperMe has an icon and a "Quit HyperMe" of its own: they run only while his
HyperMe is closed (`needs: installed-closed`) and otherwise read "not run (your-hyperme-open)".

M-2 to M-6 set a tool's mode with a native dropdown on the connector's page, and on 10 December
2026 the desktop tools could not work those dropdowns, in the background or with full-screen
control (issue 870, item 7). Until that changes, the driving session records each of them
`not-run --reason cannot-drive`: not failed, and not passed. They are run instead this way, with
the same words to expect: stop the copy (`hands-on.sh stop`), put the tool's name in the `off`
list (or the `ask` list for M-4) of the test account's `tools` in "HyperMe Dev"'s `config.toml`,
`hands-on.sh start --resume`, then read and capture the connector's page as the block says; take
the name out again and resume to see the line go. That way proves the page's lines; the dropdown
itself is then left to a page test or a person, and the table says which.

## Runner blocks

price: model-call 0.1

### M-1
window: the menu-bar menu of HyperMe Dev
needs: installed-closed
do: Open its menu-bar menu
expect: The update line reads "Updates are off in a test copy" and is disabled; a click on it does nothing

### M-2
window: Home, Settings → Connectors → Google → Tools
do: With the test account connected, set `search_threads` to Off
expect: The connector's page shows the line "Mail is not updating: search_threads is Off." with "Set it to Read under Tools." under it

### M-3
window: the quick sheet (click the bubble)
do: With `search_threads` still Off (M-2), type in the ask box: "Hyper, what's on today?"
expect: The day answer's mail line reads "Mail is not updating: check its tools in Settings", in place of a count

### M-4
window: Home, Settings → Connectors → Google → Tools
do: After M-3, set `search_threads` to Ask before, and look at the connector's page; then set `search_threads` back to Read
expect: "Mail is not updating: search_threads is set to Ask before."
expect: Set back to Read, the line goes

### M-5
window: Home, Settings → Connectors → Google → Tools
do: With `search_threads` on Read, set `get_thread` to Off
do: Then set `get_thread` back to Read
expect: "On a busy inbox, archived mail may stay in HyperMe: get_thread is Off."
expect: Set back to Read, the line goes

### M-6
window: Home, Settings → Connectors → Google → Tools
do: With Calendar on for the test account, set `list_events` to Off
do: Then set it back to Read
expect: "Calendar is not updating: list_events is Off."
expect: Set back to Read, the line goes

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

### M-11
window: Home → Waiting and the Draft beside Hyper, then Settings → Connectors → Google → Tools
needs: mail-synced
do: With drafts on and T-1 waiting: open a Draft and click Hyper so it parks (mark lit). Then set `create_draft` to Off in the connector's tools
expect: The mark goes out, and clicking Hyper shows no Draft
paid: 1 model-call
check: before | tasks | SELECT COUNT(*) FROM mail_meta WHERE to_answer = 1 AND subject = 'Lunch on Thursday?' | >= 1
restore: Set `create_draft` back

### M-12
window: Home → Waiting, then Settings → Connectors → Google
needs: mail-synced
do: With drafts on and T-2 waiting: press Draft, and while "Writing a draft…" shows, switch the account off
expect: The state closes and no Draft appears later. If the thread read had not started, Gmail is not asked for it. If it had, the read finishes but nothing goes to the model
expect: (A switch in the first few milliseconds, before the state shows, can leave the state up until Esc: #827.)
paid: 1 model-call
check: before | tasks | SELECT COUNT(*) FROM mail_meta WHERE to_answer = 1 AND subject = 'Slides for the review' | >= 1
restore: Switch the account back on

### M-13
window: Home → History, then the menu-bar menu
needs: installed-closed
private: yes
do: Home → History: correct a dictation, change one word, do not save; then the menu-bar menu → "Quit HyperMe"
expect: A sheet asks "Save your correction before quitting?"; the copy does not quit until it is answered
expect: Answer Discard: the copy quits
check: before | history | SELECT COUNT(*) FROM dictations WHERE state = 'done' | >= 1
check: after | app | running | = 0
restore: Start the copy again with `hands-on.sh start --resume`

### M-14
window: Home, Settings
do: Change any setting in Settings so that "Restart HyperMe" shows; click "Restart HyperMe"
expect: "HyperMe Dev" quits and does not start again (a test copy only quits); the installed app, if running, is untouched
check: after | app | running | = 0
restore: Start the copy again with `hands-on.sh start --resume`, and put the setting back
