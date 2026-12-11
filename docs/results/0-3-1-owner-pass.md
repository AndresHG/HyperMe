# 0.3.1: the owner's short pass (draft)

Every `[person]` step of [the steps file](0-3-1-hands-on-steps.md), 59 in all, in one sitting,
grouped by where it happens and in the order to do them. One line each: what to do, then what to
see. The words to expect, the preconditions and the code lines are in the steps file, under the
same id; this page only orders them. The 59 are 9 setup steps, 45 O and M steps of his pass, 3 paid runs and the 2 of the watch. The
steps file's "his pass: 48" also counts the three `[m]` steps O-40, O-41 and O-45. The `[m]` steps
(S-1, O-40, O-41, O-45) are not his: a script
runs them on his Mac in the coordinator's slot. Drafted for the coordinator, who asks the owner
about every step marked **candidate to cut** before the sitting; nothing here is cut yet.

## Real checks, and what a machine already proved

**What a machine already proved**, on `ae8c4e3` ([the table](2026-12-11-hands-on-0.3.1.md)):

- M-1, M-3, M-7, M-8, M-9, M-10 and M-14 passed on "HyperMe Dev", with screenshots and store
  counts.
- M-2, M-4, M-5 and M-6: the connector page's four lines read as written, set by the settings
  file, not the dropdown. Seen by the coordinator on `ae8c4e3`, not recorded by the runner (the
  table has them "not run (cannot-drive)"). What is left for him is the native dropdown itself.
- M-11: its first half was seen by the coordinator, not recorded by the runner (the Draft opens
  and parks on Hyper, the mark lit). What is left for him is setting `create_draft` to Off and
  seeing the mark go out.
- P-3: the page test `home-chat-thread-past-200` holds both of its criteria on a stand-in store
  of 250 threads.
- O-39: the store tests of issue 740 AC-1 (`issue740_ac1_…` in `hyperme-core` and
  `hyperme-platform`) hold the rule; the step is marked optional at its source (PR 825).
- O-36: its "Settings > Restart quits the copy only" half is M-14, passed. M-1 proves "Updates are
  off in a test copy".

**Real checks only he can do** (spec 671 section 6): the headset and the lid (O-7 to O-15), his
voice (M-13, O-20, O-23), permissions on the installed app (O-1 to O-6), Google and Linear
sign-ins (O-16 to O-19, O-21, O-22), the native dropdowns and a timed switch (M-2, M-4, M-5, M-6,
M-11, M-12), the installed app after it updates (O-28 to O-30, O-38), and the runs that read his
own accounts or cost money on his yes (O-42 to O-44, P-1 to P-3).

## Counts

| # | Group | Where | Steps | Candidates to cut |
| --- | --- | --- | --- | --- |
| 1 | First run of "HyperMe Dev" | the dev copy's walkthrough, System Settings | 9 | 9 (done on 11 December) |
| 2 | Connectors in the dev copy's Settings | Home → Settings → Connectors → Google | 10 | 2 |
| 3 | Two copies, one updating | a terminal, the copies' menus | 7 | 7 |
| 4 | Microphones with a headset | the dev copy with the dictation key, System Settings → Sound | 9 | 0 |
| 5 | Voice: Chat, tickets, the full name, History | the dev copy with the dictation key: the quick sheet, Home | 6 | 1 |
| 6 | The installed app after it updates | his HyperMe, System Settings, a terminal | 10 | 1 |
| 7 | His accounts and stores, in a terminal | a terminal on his Mac | 3 | 2 (not runnable yet) |
| 8 | Paid runs, each on his yes | a terminal; the dev copy's Chat | 3 | 1 |
| 9 | A watch, not in the sitting | the Google Cloud console; his HyperMe in two weeks | 2 | 0 |
| | **Total** | | **59** | **23** |

Without the watch, the sitting itself (groups 1 to 8) is 57 steps, or 34 if all 23
candidates are cut.

## 1. First run of "HyperMe Dev" (9)

Once per signing identity. **Candidates to cut, all nine:** the machine pass of 11 December ran
on a copy already set up this way (M-7 to M-10 used its keys, and M-11's Draft opened on the test
account's mail), so they are needed again only if the copy's signing identity changes.

| Step | Do | See |
| --- | --- | --- |
| S-2 | Start "HyperMe Dev" with the walkthrough | A second menu-bar icon; every title and dialog says **HyperMe Dev** |
| S-3 | Microphone step: Allow | macOS asked for "HyperMe Dev" |
| S-4 | Accessibility: turn on HyperMe Dev only | A row **HyperMe Dev** beside **HyperMe**; his own row untouched |
| S-5 | Input Monitoring, the same | On "Quit & Reopen", the copy only quits; start it again |
| S-6 | Type the test account's provider keys | No keychain password prompt |
| S-7 | Check his own copy | His rows still on; one dictation in his HyperMe works |
| S-8 | Quit the copy from its menu, start it again | "Updates are off in a test copy" |
| S-9 | Settings → Connectors → Google: sign in with the test account, Mail, Calendar and drafts on | Connected |
| S-10 | From another address, send T-1 and T-2 (T-3 to a second test account, if any) | They arrive in the test inbox |

## 2. Connectors in the dev copy's Settings (10)

Home → Settings → Connectors → Google, on the test account. Each step puts back what it changed.

| Step | Do | See |
| --- | --- | --- |
| M-2 | Set `search_threads` to Off with its dropdown | "Mail is not updating: search_threads is Off." / "Set it to Read under Tools." |
| M-4 | Set `search_threads` to Ask before; then back to Read | "Mail is not updating: search_threads is set to Ask before."; the line goes |
| M-5 | Set `get_thread` to Off; then back to Read | "On a busy inbox, archived mail may stay in HyperMe: get_thread is Off."; the line goes. **Candidate to cut:** its line read correct by the settings file, and its dropdown is the same control M-2 works |
| M-6 | Set `list_events` to Off; then back to Read | "Calendar is not updating: list_events is Off."; the line goes. **Candidate to cut:** as M-5 |
| M-11 | Open a Draft on T-1, click Hyper so it parks (mark lit); set `create_draft` to Off; then back | The mark goes out; clicking Hyper shows no Draft |
| M-12 | Press Draft on T-2; while "Writing a draft…" shows (under two seconds), switch the account off; then on | The state closes and no Draft appears later |
| O-16 | Press Draft on T-1; at the preview, sign in again with Drafts unchecked | The Draft panel closes; Hyper's mark is not lit |
| O-17 | Press Draft again | "Turn on drafts for <account>" |
| O-18 | Drafts back on, Gmail's approvals set to ask: open a Draft, Save, switch drafts off, approve the card | "Draft not saved: Drafts are off for <account>: nothing was saved"; nothing in Gmail's Drafts |
| O-19 | With a second test account (skip if none): open a Draft on B, switch drafts off for A | B's Draft stays |

## 3. Two copies, one updating (7)

A terminal and the copies' own menus, with his HyperMe quit from its own menu.
**Candidates to cut, all seven**, for the coordinator to ask: O-32 to O-35 run the 0.2.0 release
bundle, a published build older than T-1, which the test-system plan keeps off his Mac (the rule
that moved O-24 to O-27 out); and O-36's own half is M-1 and M-14, passed on `ae8c4e3`, save "B
keeps running" with two copies at once. O-31 and O-37 only set up and clean up for them.

| Step | Do | See |
| --- | --- | --- |
| O-31 | Quit his HyperMe from its menu | `pgrep -f "Applications/HyperMe.app"` prints nothing |
| O-32 | Copy the 0.2.0 bundle into two temporary folders, A and B | Two copies |
| O-33 | In another terminal, start the `log stream` of the steps file | — |
| O-34 | Open B, then A; note both pids | Both running |
| O-35 | In A: Check for updates…, Install HyperMe 0.3.0 and restart; watch B's pid | Whether and when B ends, with that second's log lines |
| O-36 | The same with a build of `master` | A reads "Updates are off in a test copy"; Settings > Restart quits A only; B keeps running |
| O-37 | Stop B and A by pid; remove both folders | — |

## 4. Microphones with a headset (9)

"HyperMe Dev" started with the dictation key while his HyperMe is quit (or his HyperMe once it
holds 0.3.1). AirPods, the lid, a Studio Display if he has one.

| Step | Do | See |
| --- | --- | --- |
| O-7 | Lid closed, external display, AirPods as input, the Bluetooth switch on: say "one two three four five" | All five words; "Last dictation used" names the AirPods or the display's microphone |
| O-8 | As O-7 with a Studio Display: dictate twice | The first word whole; "Last dictation used Studio Display Microphone" |
| O-9 | Watch during O-7 and O-12 | If "Mac mic silent · used AirPods": later words pasted, once more, then "Pasted" |
| O-10 | Music on the AirPods, the switch off: dictate, wait 5 s | The music back at full quality |
| O-11 | Settings → General open, switch on: dictate; switch off, dictate | The line says the Mac's microphone, then the AirPods, without reopening |
| O-12 | Lid open, AirPods as input, switch on: dictate about ten sentences | Every one "Pasted", first words whole, the Mac's microphone each time |
| O-13 | Built-in input volume to zero, AirPods selected: dictate three times | "Mac mic silent · used <AirPods>" twice, then "Pasted"; the AirPods named |
| O-14 | Volume still zero: (a) say a line into the quick sheet; (b) ask Hyper by voice, then dictate with its card open, close it | (a) "Mac mic silent · used <AirPods>" under the ask box; (b) the card stays, words pasted, the note on close |
| O-15 | Volume back, AirPods off and on: dictate | "Pasted"; the Mac's microphone named again |

## 5. Voice: Chat, tickets, the full name, History (6)

"HyperMe Dev" with the dictation key, his HyperMe still quit.

| Step | Do | See |
| --- | --- | --- |
| O-20 | Home → Chat open: ask Hyper by voice; while its card shows Thinking, send a question in Chat | The card closes; Chat's answer goes on |
| O-21 | Test Linear workspace signed in, GitHub not: say a Linear ticket, Esc at the preview; then say a GitHub ticket | Linear: the preview, nothing created; GitHub: "GitHub is not connected" |
| O-22 | Sign the Linear account out; say the Linear ticket again | "Linear needs you to sign in again"; no to-do |
| O-23 | A text field focused: say "HyperMe, add buy oat milk to my list" | A to-do, or the words pasted if the engine heard "Hyper me"; note which |
| M-13 | After a dictation of his in the copy: Home → History, correct a word, do not save; menu → Quit HyperMe | "Save your correction before quitting?"; it waits; Discard quits |
| O-39 | Add an undated to-do by voice, quit, move the Mac's time zone a day west, reopen; put the zone back | The to-do in Today's last group. **Candidate to cut:** optional at its source, and held by the store tests of issue 740 |

## 6. The installed app after it updates (10)

His own HyperMe, once a build holding 0.3.1 is installed on his yes.

| Step | Do | See |
| --- | --- | --- |
| O-38 | Reopen his HyperMe from `~/Applications` | "Check for updates…"; his History is there |
| O-28 | `ls -ld ~/Applications/HyperMe.app` | A folder, not a link |
| O-29 | Open HyperMe; list its Application Support folder | Today's times |
| O-30 | Open History and Settings | Past dictations; the keys set |
| O-1 | System Settings → Input Monitoring: HyperMe off; quit HyperMe and open it again | — |
| O-2 | Wait a few seconds | "Hyper can't hear the dictation key" / "Input Monitoring is off for HyperMe." with Fix and Later |
| O-3 | Click Fix | Setup check: Input Monitoring "Not allowed", the grey box with Reopen HyperMe |
| O-4 | Open, switch HyperMe on | System Settings on Input Monitoring |
| O-5 | Click Reopen HyperMe | No card, Allowed, dictation works |
| O-6 | Report: did the card show at O-2, and did it leave by itself after O-4 | Two yes-or-no answers. **Candidate to cut:** O-2 and O-5 already record what he saw; only "left by itself" is new, and either answer passes |

## 7. His accounts and stores, in a terminal (3)

| Step | Do | See |
| --- | --- | --- |
| O-42 | Build the live Gmail check's `RECHECK=1` mode | It builds. **Candidate to cut from this sitting:** the mode does not exist yet; it must be written first |
| O-43 | Run it on his account, steps 1 and 2 | No `nextPageToken`, no error for `THREAD_VIEW_IDS_ONLY` with `pageSize` 50; trash lists at least as many. **Candidate to cut from this sitting:** as O-42 |
| O-44 | On his yes: build `hyperme-quality`, run `budgets` on his last 30 days | One numbers file and the same table; exit 1 expected |

## 8. Paid runs, each on his yes (3)

| Step | Do | See |
| --- | --- | --- |
| P-1 | Run B of issue 641 AC-33 on an OpenAI key, before and after builds | *After* within 5% of *before*, under 800 ms with speech; "roughly 2 US cents" |
| P-2 | The quality harness on his samples with a 300 ms input delay | A few US cents; the count is his number of samples |
| P-3 | 201 Chat questions in the dev copy, then ⌘O on a card naming the oldest thread; delete one and open its card | The old thread opens, selected; then the newest. **Candidate to cut:** the page test `home-chat-thread-past-200` holds both criteria, and 201 paid answers cost more than the check is worth |

## 9. A watch, not in the sitting (2)

| Step | Do | See |
| --- | --- | --- |
| W-1 | Read the OAuth consent screen's publishing status in the Google Cloud console | "In production" or "Testing", written on issue 119 |
| W-2 | Fourteen days after connecting: Settings → Connectors → Google, and Mail | No sign-in asked for; new mail arrives |
