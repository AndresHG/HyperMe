# 0.3.1: the owner's short pass

The sitting of 0.3.1 for the owner: 36 steps, 27 on the release candidate before it is published
and 9 on his own HyperMe once 0.3.1 is installed, plus a watch of 2 steps over two weeks. One line
each, what to do and what to see. The full words to expect, the preconditions and the code lines
are in [the steps file](0-3-1-hands-on-steps.md), under the same id.

**The owner's decision** (11 December 2026, by button, asked "the sitting has 57 steps; I propose
removing 21 and leaving 36 …"): "Sí, recorta los 21 (Recomendado)". Out of the sitting:

- S-1 to S-10, the setup of "HyperMe Dev": done on 11 December 2026 on the release's signing
  identity; needed again only for a new one.
- O-31 to O-37 (two copies of the 0.2.0 bundle, one updating): to a hosted runner,
  [issue 925](https://github.com/AndresHG/hyperme/issues/925), with O-24 to O-27. A published
  build older than T-1 never runs on his Mac.
- O-42 and O-43 (the live Gmail recheck): [issue 935](https://github.com/AndresHG/hyperme/issues/935),
  its `RECHECK=1` mode is written first.
- Cut: P-3 (the page test `home-chat-thread-past-200` holds it), O-39 (optional at its source,
  held by the store tests of issue 740 AC-1), O-6 (O-2 and O-5 record what he saw).

O-40 and O-41 (idle and size of PR 829's old app builds) went to issue 925 and O-45 (the budget
nightly on his Mac) to [issue 936](https://github.com/AndresHG/hyperme/issues/936), on his answers
of the same day: no script step of 0.3.1 runs on his Mac.

## What a machine already proved, and what is left to him

On `ae8c4e3` ([the table](2026-12-11-hands-on-0.3.1.md)), M-1, M-3, M-7, M-8, M-9, M-10 and M-14
passed on "HyperMe Dev", with screenshots and store counts. The coordinator also saw, with no
runner record (the table has them "not run (cannot-drive)"): the connector page's four lines of
M-2, M-4, M-5 and M-6, set by the settings file, and M-11's first half (the Draft parks on Hyper,
the mark lit). He still does all of those, since the dropdown and the parked Draft are only his
to check.

Every step below is a real check only he can do (spec 671 section 6): the native dropdowns and a
timed switch, Google and Linear sign-ins, the headset and the lid, his voice, permissions on his
installed app, and runs on his own stores or keys on his yes.

## Counts

| Part | Group | Where | Steps |
| --- | --- | --- | --- |
| Before publishing | 1. Connectors | the dev copy's Settings → Connectors → Google | 10 |
| | 2. Microphones with a headset | the dev copy with the dictation key, System Settings → Sound | 9 |
| | 3. Voice: Chat, tickets, the full name, History | the dev copy with the dictation key: the quick sheet, Home | 5 |
| | 4. His trace store | a terminal | 1 |
| | 5. Paid runs, on his yes | a terminal | 2 |
| | **Subtotal** | | **27** |
| After 0.3.1 is installed | 6. His installed app | his HyperMe, System Settings, a terminal | 9 |
| | **The sitting** | | **36** |
| Not in the sitting | 7. The watch | the Google Cloud console; his HyperMe in two weeks | 2 |

# Part one: the release candidate, before publishing (27)

## 1. Connectors in the dev copy's Settings (10)

Home → Settings → Connectors → Google, on the test account. Each step puts back what it changed.

| Step | Do | See |
| --- | --- | --- |
| M-2 | Set `search_threads` to Off with its dropdown | "Mail is not updating: search_threads is Off." / "Set it to Read under Tools." |
| M-4 | Set `search_threads` to Ask before; then back to Read | "Mail is not updating: search_threads is set to Ask before."; the line goes |
| M-5 | Set `get_thread` to Off; then back to Read | "On a busy inbox, archived mail may stay in HyperMe: get_thread is Off."; the line goes |
| M-6 | Set `list_events` to Off; then back to Read | "Calendar is not updating: list_events is Off."; the line goes |
| M-11 | (one model call) Open a Draft on T-1, click Hyper so it parks (mark lit); set `create_draft` to Off; then back | The mark goes out; clicking Hyper shows no Draft |
| M-12 | (one model call) Press Draft on T-2; while "Writing a draft…" shows (under two seconds), switch the account off; then on | The state closes and no Draft appears later |
| O-16 | Press Draft on T-1; at the preview, sign in again with Drafts unchecked | The Draft panel closes; Hyper's mark is not lit |
| O-17 | Press Draft again | "Turn on drafts for <account>" |
| O-18 | Drafts back on, Gmail's approvals set to ask: open a Draft, Save, switch drafts off, approve the card | "Draft not saved: Drafts are off for <account>: nothing was saved"; nothing in Gmail's Drafts |
| O-19 | With a second test account (skip if none): open a Draft on B, switch drafts off for A | B's Draft stays |

## 2. Microphones with a headset (9)

"HyperMe Dev" started with the dictation key while his HyperMe is quit. AirPods, the lid, a
Studio Display if he has one.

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

## 3. Voice: Chat, tickets, the full name, History (5)

"HyperMe Dev" with the dictation key, his HyperMe still quit.

| Step | Do | See |
| --- | --- | --- |
| O-20 | Home → Chat open: ask Hyper by voice; while its card shows Thinking, send a question in Chat | The card closes; Chat's answer goes on |
| O-21 | Test Linear workspace signed in, GitHub not: say a Linear ticket, Esc at the preview; then say a GitHub ticket | Linear: the preview, nothing created; GitHub: "GitHub is not connected" |
| O-22 | Sign the Linear account out; say the Linear ticket again | "Linear needs you to sign in again"; no to-do |
| O-23 | A text field focused: say "HyperMe, add buy oat milk to my list" | A to-do, or the words pasted if the engine heard "Hyper me"; note which |
| M-13 | After a dictation of his in the copy: Home → History, correct a word, do not save; menu → Quit HyperMe | "Save your correction before quitting?"; it waits; Discard quits |

## 4. His trace store, in a terminal (1)

| Step | Do | See |
| --- | --- | --- |
| O-44 | On his yes: build `hyperme-quality`, run `budgets` on his last 30 days | One numbers file and the same table; exit 1 expected |

## 5. Paid runs, each on his yes (2)

| Step | Do | See |
| --- | --- | --- |
| P-1 | Run B of issue 641 AC-33 on an OpenAI key, before and after builds | *After* within 5% of *before*, under 800 ms with speech; "roughly 2 US cents" |
| P-2 | The quality harness on his samples with a 300 ms input delay | A few US cents; the count is his number of samples |

# Part two: his own HyperMe, once 0.3.1 is installed (9)

## 6. His installed app (9)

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

# Not in the sitting

## 7. A watch over two weeks (2)

| Step | Do | See |
| --- | --- | --- |
| W-1 | Read the OAuth consent screen's publishing status in the Google Cloud console | "In production" or "Testing", written on issue 119 |
| W-2 | Fourteen days after connecting: Settings → Connectors → Google, and Mail | No sign-in asked for; new mail arrives |
