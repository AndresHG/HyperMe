# First-run guide: "One morning"

- **Status:** draft, 27 December 2026. Only the owner approves it. No code is written.
- **Issue:** [#1548](https://github.com/AndresHG/hyperme/issues/1548). **Size:** L. **Version:** not decided; the owner is being asked.
- **Drawing:** [the prototype](../../docs/ux/first-run-guide.html), direction B. **How it is built and tested:** [design.md](design.md).
- **How facts are marked:** *code* was read on master (`59f7b43`), not run; *page* was read on 27 December 2026 on the maker's own
  site, unless another date is given; *not checked* is what it says.

## 1. In plain words

The owner played two prototypes and chose B on 27 December 2026: "el prototipo me gusta más el B, pero me encantan ambos". It has one real
dictation and no dictionary step. **Direction A is kept as the alternative**, with its source, in [docs/ux/first-run-guide/](../../docs/ux/first-run-guide/README.md).

One window tells a small morning. Each permission and key is asked for at the moment it is needed.

| # | Step | What the person does | macOS asks | Seconds, estimated |
| --- | --- | --- | --- | --- |
| 1 | Meet Hyper | Drags Hyper out of the window, onto the desktop | nothing | 25 |
| 2 | Microphone | Clicks Allow, says a few words | Microphone | 10 |
| 3 | Speech key | Opens the page, copies a key, pastes it | nothing | 120 |
| 4 | Answer Ana | Holds fn, talks, sees the words in the reply | **nothing** | 35 |
| 5 | In every app | Allows two things, dictates in a real app | Input Monitoring, then Accessibility | 50 |
| 6 | Text key | A second key, to tidy the words and understand requests | nothing | 90 |
| 7 | Ask Hyper | "Hyper, remind me to water the plants in an hour" | nothing | 25 |
| 8 | Hyper speaks first | Watches the clock move on, answers Hyper | nothing | 20 |
| 9 | The end | "Start my day" | nothing | 15 |

About 2 minutes of story and 4 minutes 30 seconds of permissions and keys. These are estimates: nobody has been timed. **The first dictation works after one
permission and one sign-up**; today it takes three permissions and two sign-ups.

**The costly failure:** somebody who installs HyperMe leaves before the first dictation works. Two more: a guide that asks without saying why, and one that gets a
person to give up macOS's own protection without understanding it.

## 2. What happens today

| # | Fault | Evidence |
| --- | --- | --- |
| 1 | Two keys before the first word, and no way past | `onboarding.rs`, `can_continue`; `any.rs`, `resolve` fails with no cleanup key (code) |
| 2 | Three permissions before the first word | same; and `runtime.rs`, `wire` starts nothing if the key listener cannot start (code) |
| 3 | On macOS 27.3 the paste permission is in another place, behind several warnings | [#1550](https://github.com/AndresHG/hyperme/issues/1550), by reading; *not checked* on a Mac |
| 4 | No other key offered, for a keyboard without fn | `Try.svelte` (code) |
| 5 | A refused microphone keeps saying "Listening…" | `Microphone.svelte` has no refused state (code) |
| 6 | The morning card and a macOS prompt rise over the welcome | [#855](https://github.com/AndresHG/hyperme/issues/855) |
| 7 | Stopping never comes back to Keys or Try; Relaunch may leave two copies | `walkthrough.rs` (code); [#1470](https://github.com/AndresHG/hyperme/issues/1470) |
| 8 | Nothing shows commands, to-dos or alerts | the five steps of `onboarding.rs` (code) |

The first macOS warning, before the app opens, is not in this spec: only Apple's paid programme removes it.

## 3. The four questions this spec settles

### 3.1 Which permission, and in what order

| Permission | Asked in step | Needed for | Without it |
| --- | --- | --- | --- |
| Microphone | 2 | Hearing | No dictation. The guide says so and goes on with examples |
| Input Monitoring | 5, first | fn while **another** app is in front | The dictation key works only inside the guide. The quick panel's microphone still works |
| Accessibility (27.3: another name) | 5, second | Pasting into another app, reading the text before the cursor, keys on cards | Hyper copies and the person presses ⌘V (R-12) |

Microphone comes first because nothing can be shown without it. The other two are about other apps, so they wait until the person has seen
a dictation work and is about to use one. Input Monitoring goes before Accessibility because there is no way round it, and there is one for pasting.

### 3.2 Does fn reach our own window before the permission?

**Expected yes, and not proven.** Apple describes two monitors: the
[local one](https://developer.apple.com/documentation/appkit/nsevent/addlocalmonitorforevents(matching:handler:)) gets events "the system posts to this app", and its page asks for no
permission; the [global one](https://developer.apple.com/documentation/appkit/nsevent/addglobalmonitorforevents(matching:handler:)) gets those of other apps, and there Apple asks for
Accessibility (page). HyperMe already uses the local one, for the mouse (`bubble.rs`, code).

- **How a machine proves it:** slice 0 (design, section 3). On a hosted Mac, a bundle with no permission shows a window, a helper holds fn, and the bundle reports what arrived. macOS must answer "no" to Input
  Monitoring before and after, and with another app in front nothing may arrive.
- **What it cannot prove:** the helper's fn is a posted event, not a finger on a keyboard. That is one step for a person (AC-29).
- **If it is no, step 4 still works:** the drawn fn key can be held with the mouse or the trackpad. It is there in any case, for keyboards without fn. So nothing in this spec waits for the answer.

### 3.3 What somebody without any key can do

| Without | Works, for real | Shown as an example, and marked |
| --- | --- | --- |
| Any key | Moving Hyper; the microphone's level; step 7 by typing: the to-do is added with its reminder; step 8; Home, the list, its alerts, and what the Mac answers alone ("what's on today?" typed) | Step 4 and the dictation of step 5 |
| The text key | All of the above, and dictation everywhere, word for word, "um" included | Nothing: step 7 is typed |

So a person can see Hyper, move it, write a to-do and be reminded of it without signing up for anything. What they cannot do is dictate, and dictation is what they came for: question Q-1.

**The free options, read again on the makers' pages on 27 December 2026**

| Service | Free today | Card | What else the guide must say |
| --- | --- | --- | --- |
| **Speechmatics** (recommended, speech) | [$100 of credit](https://www.speechmatics.com/pricing), for 12 months; about 250 hours at the $0.40 of our model | "No card required" | When the credit ends, access [pauses](https://www.speechmatics.com/pricing) until a card is added. Two sessions at once. No training on your voice unless you turn it on |
| **Groq** (recommended, text) | [Free plan](https://console.groq.com/docs/rate-limits): 100 requests a day and 10 a minute for our model | The [billing page](https://console.groq.com/docs/billing-faqs) asks for one only to upgrade; it does not say outright that the free plan needs none | "About 100 dictations a day". Commands and Chat share it. It may change |
| AssemblyAI (speech) | [$50 of credit](https://www.assemblyai.com/pricing), for 12 months | "No credit card required" | "Free users [cannot opt out](https://www.assemblyai.com/docs/data-controls) of the model improvement program" |
| Gemini (text) | A free tier on some models | not read | Google's [terms](https://aistudio.google.com/docs/terms) ask for the paid service in apps offered in the EEA, the UK and Switzerland. Not called free |
| OpenRouter (text) | [50 requests a day](https://openrouter.ai/docs/api-reference/limits), only on models marked free, none of ours | not stated | Not called free |
| OpenAI (both jobs, one key) | No: [prepaid, from $5](https://help.openai.com/en/articles/8264644) | Yes | The only single key that does both jobs today |
| Anthropic (text) | No (read 25 December) | Yes | |

- Groq's page shows its free table first and the paid one second (1,000 requests a minute). The sentence above both speaks of the paid plan, which misled us on 25 December. The free numbers match what refused our own free key on 17 December.
- Correction: on 25 December we wrote that AssemblyAI's credit does not expire. Its pricing page says 12 months.
- **One sign-up for both jobs, free, would be Groq**, which also turns speech into text (100 requests and two hours of sound a day). HyperMe cannot use it today: it takes a whole [file](https://console.groq.com/docs/speech-to-text) after
  the key is released, not live sound, and nobody has measured what that costs in time and errors. Changing the recommended pair is the owner's open decision and needs the full table (`docs/HOW_WE_DECIDE.md`).

### 3.4 Skip, stop and come back

| The person | Then |
| --- | --- |
| Skips a permission or a key | The next steps say what is missing, in place, with a button to it. After fixing it they are back where they were |
| Skips a story step | The next step |
| Closes the window | The place is kept. The menu bar has "Go on with the guide" |
| Quits, restarts, or macOS says "Quit & Reopen", with the guide open | It opens by itself at the same step, also when a dictation has already worked |
| Closed the window by hand | It never opens by itself again. Home and the menu bar offer it |
| Has finished | "Show the guide" in the menu bar and in Settings → Setup check |

## 4. Requirements

### The window and its order

- R-1. HyperMe shall show the nine steps of section 1, in that order, in one window that replaces the walkthrough's. Words, layout and motion are the prototype's, except:
  - step 3 only tests the key: the prototype's "Hyper heard this", which would keep and send the voice of step 2, is left out;
  - in step 4 the drawn fn key works with the pointer too;
  - step 5 has macOS 27.3's words and what each permission allows;
  - steps 7 and 8: the reminder is an hour from now, so their words and hours change; step 7 can be typed;
  - in step 9 the three sayings are text to read, not buttons that play an invented answer;
  - there is no dictionary step.
- R-2. Hyper shall be the real one, at its real size, placed over the window at step 1. A drag shall be the app's own drag, and "Move it for me" shall take it to its usual place. Only a place the person chose is saved.
- R-3. Moves of Hyper shall be the app's own (spec 1276). One that is not in the app when a slice is built shall be left out, not drawn in its place. With Reduce Motion, spec 1276's still versions and no moving clock: the hour changes at once.
- R-4. While the guide has never been finished nor closed, the morning card, the missing-permission card and the cards of failed jobs and connectors shall wait, and nothing shall make macOS ask for a permission before the person clicks its Allow. That last rule goes on after the guide is closed, for every install that has met it. Alerts about a to-do or a meeting **do rise**: a new person has only those they asked
  for. So do the cards of what they ask for now. What waited is released when the guide ends, or when its window has not been in front for 10 minutes. Opened again later, the guide holds back nothing.

### Permissions

- R-5. When macOS says the microphone is refused, the step shall say so, open the right page of System Settings, and go on by itself once allowed.
- R-6. Step 4 shall need no permission beyond the microphone. While HyperMe has no proof that the global key works (R-7), fn or the chosen key held in the guide's window shall start and end a dictation, and so shall holding the drawn key. Its words shall go into Ana's reply, touch no clipboard and reach no other app. If the
  guide has closed meanwhile, they are kept in History only, if it is on.
- R-7. Input Monitoring shall count as given only when macOS's own check says so or a key has really arrived. That a listener could be created is not proof: it may be deaf (#692). Then the global key shall start without a restart where macOS lets it. When a yes has not arrived 5 seconds after the person comes back from System Settings, the step shall
  offer Relaunch, which waits for the old copy to end and comes back to the same step. One press shall never start two dictations.
- R-8. When 10 seconds pass in step 4 with no key, the step shall point at the drawn key, name macOS's Globe setting and offer Right Option. The new key shall work at the next press. All of HyperMe's keys shall be decided again together: Right Option turns off the quick panel's ⌥Space, and the step says so.
- R-9. The names and steps of each permission shall be those of the macOS that is running, from one place in the code, also in Setup check and in the missing-permission card.
- R-10. Each permission shall have one sentence with what it allows an app to do, and one with everything HyperMe does with it. For pasting: it pastes, reads the text before the cursor and the text you select, looks at that field for up to a minute to notice your corrections, and takes Enter and Esc while a card asks. On macOS 27.3 or later the step shall
  also say, before asking, that macOS will show several warnings. Which button is the main one there is question Q-2.

### Keys

- R-11. Dictation shall need the speech key only, and shall start as soon as one is saved, in the guide or in Settings. With no text key, words shall be pasted as heard, with no error and no call to a text service. If a spare text service has a key, it does the job. A text key that arrives is used from the next dictation. A saved key that fails,
  or a keychain that cannot be read, keeps today's error. When a text key that was there is gone, one card says so, once.
- R-12. When the person chooses "Go on without it", the choice shall be kept: each dictation is left on the clipboard and Hyper says "Copied. Press ⌘V"; the guide and the missing-permission card shall not come back for it; Setup check keeps the way to allow it. If the
  permission is given later, by any road, pasting starts.
- R-13. A voice command, a voice edit, Chat and a mail draft shall each look at the services that can do **that** task, its spare included. When none has a key, they shall say so, with a button to add it, and not paste the command as text nor show a provider's error. What needs no model, such as "what's on today?", shall go on working. A voice command also needs the tidying service, which sorts it from a dictation: with a key for commands and none for tidying, the sentence names the tidying one.
- R-14. The key steps shall say, in this order: HyperMe is open source and runs on your own accounts, so you choose who does the work; the one we like; what is free, until when, and what happens then; that a key is a code from their site. Step 3 shall also say that there are two sign-ups in all, one now and one later. Then the button to the maker's page, the numbered steps,
  paste, and a test. For Groq: about how many dictations a day, and that commands and Chat share them. "Free to start" shall be written only for Speechmatics and Groq. Every amount, limit and step shall come from the provider catalogue.
- R-14a. After its test, step 6 shall send the words of step 5 to the text service once and show them tidied; the step says so. With no such words, it shows a marked example and sends nothing.
- R-15. A key that fails its test shall stay in the field with the reason in plain words: not accepted, no network, or no credit left. AssemblyAI's training condition shall show wherever it is offered. A second text service is one optional line, never a step.

### The story

- R-16. Step 5's dictation shall go through the app's own road, in an app the person chooses; "Open Notes" helps. A dictation pasted or copied counts. "Nothing appeared" shows what to check.
- R-17. Step 7 shall run the app's own command, on the real list, with its own card and Undo. Any command that ends well counts. With no speech or no service for commands, the same step shall show a field for the title only, with "in an hour" fixed beside it. Nothing typed there is read as a command. What becomes of the reminder is question Q-3.
- R-18. Step 8 shall show the app's own alert for that to-do, built by the code that builds the real one, while the window says that the clock was moved on an hour. Its buttons and keys shall answer the guide and nothing else: the real reminder still comes at its time. With no to-do, it uses one marked as an example.
- R-19. Step 9 shall say what is still missing, if anything, and show three things to say, only those that work with what the person has given. "Start my day" shall close the guide, with nothing else opened.
- R-20. An example shall always be marked "Example" and shall say that nothing was heard or added.

### Leaving and coming back

- R-21. Every step but the last shall have Skip. No step shall wait for a success.
- R-22. The step, what was skipped, the choices, and whether the guide is open, closed or finished shall be kept when they change. While it is open, every start of HyperMe shall come back to that step, or to the first earlier one that no longer holds and was not skipped, whether or not a dictation has worked.
- R-23. Whether an install is new shall be decided once, at its first start, before HyperMe writes any file of its own: it is new only when there is no saved key, no history and no config. In any doubt it is an existing one, and it never gets the guide by itself, whatever is missing: the missing-permission card and Setup check do that.
- R-24. When the guide closes, its window, web view, microphone, key monitor and timers shall be gone.

## 5. Slices

Each is one pull request, or a few, useful alone. Slices 1 to 3 improve today's walkthrough and do not wait for the new window.

| Slice | What | Closes |
| --- | --- | --- |
| 0 | The probe of section 3.2, and what the rig lacks (design section 2). No change for the user | |
| 1 | In today's walkthrough: nothing rises over it, every step remembered, Relaunch waits, microphone refused (R-4, R-5, R-22, R-23, R-24) | [#855](https://github.com/AndresHG/hyperme/issues/855), [#1470](https://github.com/AndresHG/hyperme/issues/1470) |
| 2 | One key is enough: today's Keys screen gets "Later" for the second (R-11, R-13). Then, apart, today's Permissions screen gets "Go on without it" (R-12) | |
| 3 | Permission names and sentences by macOS, on today's Permissions screen (R-9, R-10) | part of [#1550](https://github.com/AndresHG/hyperme/issues/1550) |
| 4 | Today's Try screen becomes step 4 with Ana's reply and the drawn key, and the order becomes Microphone, Keys, Try, Permissions; changing the key without a restart (R-6, R-7, R-8). Live dictation path: two reviews | |
| 5 | The new window and the other steps, with the clean-Mac run | [#1548](https://github.com/AndresHG/hyperme/issues/1548) |
| 6 | Only with a yes to Q-1: the first dictation on the Mac itself, measured first | |

## 6. Prior art and reuse

**Weight:** middle. No model, provider or default changes. Slice 6 would be a full choice, with its own note.

**In this repository**, all used and none copied: the walkthrough's window, key fields and tests; the native Hyper and its drag; the local event monitor of `bubble.rs`; the key `Matcher`; the inserter that already puts words into our own fields (`ask_box.rs`); the command card and Undo; "Remind me later" (`put_off.rs`) and
the alert's own view (`alerts/view.rs`); the "only copied" outcome; the rig, its stand-ins and its gesture helper.

| How to show it | For | Against |
| --- | --- | --- |
| **Our window, new pages (chosen)** | Exists, tested, can wait for a real dictation | Its pages are ours to keep |
| Today's five screens, better text | Cheapest | He asked for an experience, not a form |
| Direction A, no window | Hyper itself is the guide; the design gate preferred it | Asks for Input Monitoring before the first dictation. The owner chose B |
| [driver.js](https://github.com/nilbuild/driver.js) 1.14.0, MIT (page, 25 December) | Well kept, small | Points at parts of a web page. Hyper, its cards and System Settings are not in one |
| [Shepherd.js](https://github.com/shipshapecode/shepherd), [Intro.js](https://github.com/usablica/intro.js) (page, 25 December) | Well kept | AGPL or paid: outside our licences |

**What others do** (page, 25 December): [Wispr Flow](https://docs.wisprflow.ai/articles/3152211871-setup-guide) signs you in, asks for permissions, has you practise, and comes back to the first unfinished page. [VoiceInk](https://tryvoiceink.com/docs/installation) lets the key wait ("Set It
Up Later"). [Handy](https://handy.computer/docs) needs no account: it downloads a model. None of these was run by us.

**How long** (page, 25 December). The evidence is thin. [Chameleon](https://www.chameleon.io/benchmark-report), which sells tours, sees over half lost beyond five steps. [NN/g](https://www.nngroup.com/articles/mobile-tutorials/), 70 people: a tutorial did not raise success. [Superhuman](https://review.firstround.com/superhuman-onboarding-playbook/): practising the few core
actions raised their use. So the first real result comes at step 4, and everything after it can be skipped.

## 7. Not in this spec

The install page and a text for a person's own agent; Apple's Developer ID; opening at login (the owner: "No, después"); the dictionary step; a sign-in to Google, GitHub or Linear inside the guide; a change of the recommended services; meetings, mail and agents; counting who leaves (no telemetry); Windows and Linux; the logo and Hyper's look.

## 8. Acceptance criteria

A check that does not exist yet is written first, failing. Design section 4 says what each kind of check runs.

**Slice 0**

- AC-1 (R-6): on a hosted Mac, a bundle that macOS gives no permission receives fn down and up in its own window, and none with another app in front; macOS answers "not allowed" before and after. Whatever the answer, it is written down. [record: docs/results/<date>-fn-in-our-own-window.md]
- AC-2 (R-7): the same run says, for each permission given while the bundle runs, whether it reaches it without a restart, and whether a listener made before was created but deaf. [record: docs/results/<date>-fn-in-our-own-window.md]

**Slice 1**

- AC-3 (R-4): on a workday after 06:00 with the guide open, a morning card and a missing-permission card due: none rises and no key is held; a to-do's alert due does rise, without waiting for the held morning card. The guide closed, or behind another app for 10 minutes, the newest rises and the other leaves its mark, and a morning card still held has not been counted as shown. Opened again from the menu, nothing is held. [check: e2e::guide_holds_what_rises_by_itself]
- AC-4 (R-4): with no permission, in the build that listens to keys, neither the first start nor a second one with a speech key saved and the guide open at Permissions shows a macOS prompt; nor does a start after the guide was closed by hand, nor a to-do's alert rising before Accessibility was asked for. [job: Start it and check it from outside]
- AC-5 (R-5): with the microphone refused the step says so within 2 s, and goes on by itself once allowed. [check: e2e::guide_microphone_refused]
- AC-6 (R-22): killed on each step, the app comes back to it, also when a dictation has worked before; with a permission taken away meanwhile, to that permission's step, unless it was skipped. [check: e2e::guide_comes_back_to_each_step, onboarding::first_step_that_no_longer_holds]
- AC-7 (R-7): Relaunch, with an old copy that takes 5 s to end, never has two copies running. [check: walkthrough::relaunch_waits_for_the_old_copy]
- AC-8 (R-23): an empty data folder gets the guide, also when the first start was quit before anything was done. Closed by hand, the guide does not open at the next start, and Home and the menu offer it. After an update, an install with a permission or a key gone gets no guide, also with History and usage stats off, and with a history that cannot open. [check: e2e::guide_opens_only_when_it_should, onboarding::in_doubt_it_is_an_existing_install]
- AC-9 (R-24): 10 s after closing, its window, web view, microphone, monitor and timers are gone. [check: e2e::guide_leaves_nothing_running]

**Slice 2**

- AC-10 (R-11): with the speech key only, saved in the guide or in Settings, a dictation is pasted as heard, the text stand-in is neither called nor warmed, and no error shows. A key added is used by the next dictation, with no restart; a spare service with a key is used. A saved key that is refused, and a keychain that cannot be read, show today's error. A key that is gone is told once. [check: e2e::dictation_without_a_text_key, any::a_missing_key_is_not_an_error_but_a_locked_keychain_is]
- AC-11 (R-13): with no key for its own service, a command, a voice edit, a Chat question and a mail draft each show the sentence and its button; nothing is pasted and no text request leaves. Chat with a key of its own works while tidying has none, and the reverse. A command whose own service has no key works on its spare, as today; with a key for commands only, the sentence names the tidying one. "What's on today?" is answered with no text key. [check: e2e::what_needs_a_text_key_says_so]
- AC-12 (R-12): after "Go on without it", ten dictations are each on the clipboard with "Copied. Press ⌘V", no permission card rises, and a restart opens no guide. The permission given later, the next one is pasted. [check: e2e::dictation_copied_by_choice]

**Slice 3**

- AC-13 (R-9): for macOS 14.2, 27.2 and 27.3 the guide, Setup check and the missing-permission card use the same name and that version's steps. [check: permissions::names_by_macos_version, pages::guide-permissions-27-3]
- AC-14 (R-10): every use of the permission in the code is in the sentence shown; on 27.3 the warning comes before the button. What macOS 27.3 really shows, and where our link lands, is looked at once with a published build. [check: pages::guide-permissions-27-3] [needs a person: P2] [record: docs/results/<date>-macos-27-3-permissions.md]

**Slice 4**

- AC-15 (R-6): with no Input Monitoring and no Accessibility, a dictation held with the key, and one held with the pointer on the drawn key, each put their words in Ana's reply. The clipboard and the app behind are untouched. [check: e2e::first_dictation_in_our_window, live::guide_fn_without_permission]
- AC-16 (R-6): the pointer leaving the drawn key, the window losing the front, Esc or the guide closing, each while held, leaves no dictation running; words that arrive after the guide closed are in History and not on the clipboard. [check: e2e::guide_hold_always_ends]
- AC-17 (R-7): with Accessibility given and Input Monitoring not, fn still works in the guide's window and the step does not say "On". Input Monitoring given then, one press in another app makes exactly one dictation; the same with the guide's window in front. [check: live::guide_one_press_one_dictation, onboarding::a_tap_is_not_a_permission]
- AC-18 (R-8): the help shows at 10 s and not at 9. Right Option works at the next press, also when changed in Settings, and with a dictation running at the change; Right Option with Space then opens no quick panel, and back on fn ⌥Space opens it again. [check: e2e::guide_changes_the_key, hotkey::a_key_changed_while_held_is_let_go]
- AC-19 (budgets): key-down to recording and key release to text stay within their budgets and within the noise of the run before, from the global key and, measured apart, from the guide's own window. [record: docs/results/<date>-guide-key-path.md] [needs his Mac: M]

**Slice 5**

- AC-20 (R-1, R-19, R-20, R-21): the guide is played from the first step to the last with everything given; with nothing given; and with each one of the microphone, the two keys and the two permissions missing. Each run reaches the end, every example is marked, the last step names what is missing and shows no saying that would not work, and "Start my day" leaves no window open. [check: e2e::guide_played_to_the_end]
- AC-21 (R-2): a real drag takes Hyper out and its place is there after a restart; "Move it for me" saves none. [check: live::guide_hyper_dragged_out]
- AC-22 (R-14, R-14a, R-15): the key steps show the two sign-ups, what happens when the credit ends, and that commands and Chat share Groq's number; "free" shows only for Speechmatics and Groq; AssemblyAI shows its training condition; a number changed in the catalogue changes on the page. A refused key, no network and no credit each show their words and keep the key in the field. The speech stand-in gets no sound in step 3, and the text one gets step 5's words once. No key is in a log. [check: e2e::guide_keys]
- AC-23 (R-16): a dictation in another app counts, pasted or copied; one that fails, or that goes into the guide's own window, does not. "Nothing appeared" names the permission or key at fault. [check: live::guide_dictates_in_another_app, e2e::guide_nothing_appeared]
- AC-24 (R-17): the sentence of step 7, in English and in Spanish, adds one to-do called "Water the plants" (its Spanish words in Spanish) with a reminder an hour from now, also at 23:30; Undo takes it back. The title typed with no key gives the same to-do and nothing leaves the Mac. [check: e2e::guide_asks_for_a_reminder]
- AC-25 (R-18): the alert of step 8 has the words of the real one; every button and key of it changes no to-do and no moment and opens no window; the real one still rises at its hour, also with the guide left open. [check: e2e::guide_alert_writes_nothing]
- AC-26 (R-1, R-3): each step and state, light and dark, matches its approved image; with Reduce Motion nothing moves. [job: Compare every page image (spec 671, AC-22)] [check: pages::guide-reduce-motion]
- AC-27 (all): **the whole guide on a clean hosted Mac**, as design section 3 says, from no permission to a dictation pasted in another app. [check: live::guide_on_a_clean_mac]
- AC-28 (R-24, budgets): the app grows by under 300 KB, and after the guide idles as without it. [record: docs/results/<date>-first-run-guide-idle.md] [needs his Mac: M]
- AC-29 (all): a person who has never used HyperMe goes from the download to the first dictation without help, with a real keyboard and macOS's real questions. Where they stopped and how long it took are written down. [needs a person: P2] [record: docs/results/<date>-first-new-person.md]

Slice 6 gets its own criteria if it is wanted.

## 9. Three months later this failed. Why?

| Why | What holds it |
| --- | --- |
| People left at the Speechmatics sign-up, before anything worked | The likeliest one: our test reader did. Skip leads to real things to do (3.3); AC-29 shows where a real person stops; Q-1 is the real answer |
| fn did nothing in step 4 | The drawn key works with the pointer; the help comes at 10 s; Right Option (R-6, R-8) |
| fn opened the emoji picker as well | macOS does that when its Globe setting says so, today too. The help names the setting. Watched in AC-29 |
| Allowing a permission did nothing until a restart | R-7, AC-2, AC-17: the guide notices, or offers Relaunch and comes back |
| Somebody accepted macOS 27.3's warnings without reading them, because a guide told them to | R-10, R-12, Q-2 |
| Raw words looked like bad quality | Step 5 shows the "um" on purpose, and step 6 takes it away. Slice 2 checks first that Speechmatics gives the "um" back, in both languages; if it does not, step 6 uses its marked example |
| Groq's 100 a day ran out | Dictation goes on without tidying, as today; the step says the number |
| A maker changed its page, its credit or its limit | All of it is in the catalogue, with the date it was read, and is checked at each release |
| The reminder an hour later surprised them | Step 8 says that the real one comes in an hour; Undo is on the card (Q-3) |
| The tests passed because the test copy skips what a real one does | The permission source and AC-27: a bundle that starts with no permission |

## 10. Decisions

**For the owner**

| # | Question | When it happens | Recommended |
| --- | --- | --- | --- |
| Q-1 | May the very first dictation be written by the Mac itself, before any sign-up? | Step 4 would come before step 3: they hold fn, answer Ana, and the words appear; then the guide asks for the key "to do it better, and in every app" | **Yes, as slice 6, once meetings are in the app.** It uses Apple's recogniser, which meetings bring. macOS 26 or later only; others go as today. Our test: 15.2% of words wrong in Spanish and 14.6% in English ([results](../../docs/results/2026-11-26-local-meetings.md)). Apple may first download the language, and does not tell the language by itself. It amends "no local models for dictation in version 1", for this one dictation |
| Q-2 | On macOS 27.3, which is the main button of step 5: allow pasting, or go on with ⌘V? | A new person on the newest macOS, just after answering Ana. Allowing means several macOS warnings | **⌘V is the main one there**, and allowing it stays beside it and in Setup check. On earlier versions, allowing is the main one |
| Q-3 | Is what they ask for in step 7 real? | Installed at 16:00, they say "remind me to water the plants in an hour". The guide shows how it will look, and at 17:00 Hyper really says it | **Yes.** Hyper keeping its word an hour later is the best moment of the day. Undo takes it back |

**Taken by default; the owner may change them**

| # | Decision | Why |
| --- | --- | --- |
| D-1 | "Remind me … in an hour" in place of the prototype's "today at 11" | 11:00 has passed for most people who install it |
| D-2 | The guide closes and opens nothing; Home is in the menu | It is what B shows. It replaces the default of 25 December, that Home opens |
| D-3 | Going on with one key, and without pasting, is allowed | Both are in the B he chose |
| D-4 | No guide by itself for people who already use HyperMe | They can open it |
| D-5 | No library | Section 6 |
| D-6 | A spare text service with a key is used when the main one has none | It is there to be used |
| D-7 | To-do and meeting alerts rise over the guide | The person asked for them, and step 8 promises one |

## 11. Design review

Both gates read the draft of 27 December in clean contexts, as general agents following `.claude/agents/`. **Architect: CHANGE FIRST, 14 findings. Critic: FIX FIRST, 11 findings.** All were accepted.

| Found by | What was wrong | Answer |
| --- | --- | --- |
| Both | A listener that could be created was taken for a permission; fn would have died in the guide too | R-7, AC-2, AC-17; design 1.1 |
| Both | To-do alerts do not pass the hold, and a guide left open silenced the reminder it promised | R-4, D-7, AC-3, AC-25 |
| Both | "Is there a text key" is one question per task, and some requests need none | R-13, AC-11 |
| Both | A spare service with a key and no main one | R-11, D-6 |
| Critic | Two readings of whether the guide comes back after the restart of step 5 | Section 3.4, R-22, AC-6 |
| Critic | An existing user with History off looked new | R-23, AC-8 |
| Critic | The prototype sends the voice of step 2 and the words of step 5, unsaid | R-1, R-14a, AC-22 |
| Critic | The explanation of the paste permission left out three uses | R-10, AC-14 |
| Critic | A text key that disappears; a typed to-do nobody had defined; words that arrive after closing | R-11, R-17, R-6 |
| Critic | Slices that could not be accepted when they merged; requirements with no check | Section 5; AC-14, AC-20, AC-22, AC-23 |
| Architect | Right Option clashes with ⌥Space | R-8, AC-18 |
| Architect | The rig forgets keys at a restart, needs none, and does not relaunch | Design 2 |
| Architect | Closing macOS's question may write a refusal | Design 3; slice 0 tries the order |
| Architect | AC-4 passed without testing | AC-4 |
| Architect | How the engine learns that there is no key; a speech key added in Settings starts nothing | Design 1; R-11, AC-10 |
| Architect | The monitor, `Target::Guide`, `SystemAnswers` and step 8's buttons | Design 1, 1.1 and 2 |

**Second pass, the same day.** Both read the answers: 20 of the 25 closed at once, and what stayed open or was new is answered here. Architect: CHANGE FIRST, three `must` and two `should`. Critic: FIX FIRST, four and two small ones.

| Found by | What was wrong | Answer |
| --- | --- | --- |
| Both | HyperMe writes its config and opens its history before the guide decides, so every new Mac looked like an old one | R-23, AC-8; design 1, "New or existing" |
| Both | After closing the guide by hand, the next start could bring up macOS's question | R-4, AC-4; design 1, "No prompt by itself" |
| Architect | The rig writes a config too, so its checks would never see the guide open by itself | Design 2 |
| Architect | A card's own key tap might bring up the Accessibility question; a held morning card delayed alerts by a minute | Design 1; AC-3, AC-4 |
| Critic | Commands that work today on the spare would have stopped | R-13, AC-11 |
| Critic | In slice 4 Ana came before the speech key | Section 5 |
| Critic | The missing-permission watch, and History turned off | Design 1; R-6 |

These last answers were not sent for a third pass. Each slice gets its own reviews before it is merged.
