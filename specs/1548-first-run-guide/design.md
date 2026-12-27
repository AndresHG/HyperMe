# First-run guide: how it is built and tested

For [spec.md](spec.md). Paths are under `app/src-tauri/src/` unless they say otherwise. Everything here was read in the code of `59f7b43`, not run.

## 1. How it fits

`onboarding.rs` keeps the rules as pure functions, `walkthrough.rs` the window, `app/web/src/onboarding/` the pages. They grow; nothing runs beside them.

| Piece | Change | Requirement |
| --- | --- | --- |
| Guide state | `walkthrough-resume` becomes one small file: step, `open`, `closed` or `finished`, what was skipped, and which Allow the person has clicked (it must outlive "Quit & Reopen"). Unreadable, it counts as `closed`. The choice to go on without pasting is a setting in the config, since dictation reads it | R-12, R-22 |
| New or existing | Decided at the top of `setup` in `main.rs`, before the migrations and `runtime::start`, which writes the default config and opens the history. With no guide file: new only with no key in the keychain, no history file and no config file. Anything unreadable counts as existing. **The guide file is written there and then**, `open` for a new install, so a quit a second later changes nothing. An existing install gets none | R-23 |
| Holding cards | `pill::holds_rising` gets the guide as one more reason, read in `show_card_as`. Alerts of spec 1291 do not pass it (`!is_alert`), which is what R-4 wants. The hold is set before `tasks::start`. The mark on Hyper is recorded and not drawn while it lasts. At the end, `rise_held_when_free` raises the newest and leaves marks for the rest, as today. Care: `held.clear()`; and `mark_morning` runs before the card shows, so a held morning card must be marked only when it rises, and must not count in `morning_due`, which would keep alerts waiting up to a minute. `permission_notice` starts its watch when the hold is released, not only at launch | R-4 |
| No prompt by itself | It depends on the guide file, not on the guide being open. **With one** (`open`, `closed` or `finished`), only the preflight is read until the person clicks Allow, by `input_monitoring()`, `wire` and `permission_notice`; after it, the preflight or a key that really arrived (`watch_for_a_key`). `can_listen()` proves nothing and is no longer used here. Cards make no key tap (`card_keys/macos.rs`) while Accessibility is off and was not asked for: they take clicks, as today when that tap fails. **With none**, an existing install, all goes on as today | R-4, R-7 |
| Names by macOS | `permissions.rs` returns name, steps and settings link for the running version, read once. The pages, Setup check and `permission_notice.rs` use it | R-9 |
| No text key | "No key" becomes a state of the cleanup provider, made for `Ok(None)` only; a keychain error stays an error. `Cleanup` is `Fallback<Cleaner>`, whose main always exists, and `any::command_models` reads `cleanup.main()`: both interfaces change. With a spare that has a key, the spare is built as the main. `CleanupProvider` gets one method, "is there one", false here; the engine asks it where it asks for level `none` today, before warming the host at key-down. It travels with the providers, so `reload_providers` turns it on and off with no restart. A flag that a key was once saved makes the one card of a key that is gone | R-11 |
| What needs a text key | Commands, voice edits, Chat and mail drafts each ask first whether their own models can be built, spare included: for commands that is `any::command_models`, whose spare fills in when the Commands service has no key (#868), and whose classifier runs on the tidying service. No new model takes the classifier's place, since none was measured for it. What the Mac answers alone (`commands/day.rs`) comes before that question | R-13 |
| Starting dictation | `key_set` starts the engine when a speech key is saved and it is not running; today only `onboarding_try` does | R-11 |
| Copying by choice | The inserter's `copy` and "only copied" outcome, when the setting says so **and** the permission is missing. `Status::Copied` gets its own words. The app sends an event for a copy, as `DictationPasted` is for a paste. A voice edit does the same: the new text is copied | R-12, R-16 |
| Engine without listeners | With a guide file, `wire` makes no tap unless the preflight says yes, and `attach_listeners` adds them at the proof above. The listener gets a stop, which it lacks: a deaf tap that wakes up beside a second one would count a press twice | R-6, R-7 |
| Keys in our window | See section 1.1 | R-6 |
| Words into our page | A new `Target::Guide` in `sheet_panel.rs`, latched at key-down like the ask box. `KeyHolder` knows only the pill's panel, so the guide's window says when it is key at step 4. `DictationPasted` gets the target, so that step 5 does not count words that fell in our own window | R-6, R-16 |
| Changing the key | One function applies all three keys again: dictation, command and quick panel, with the overlap rule that runs only at launch today. The `Matcher` behind its `Arc<Mutex>` is replaced, and a held press is ended first. The chord registered with macOS lasts for the life of the process, so it gets a gate, not a removal. Settings uses the same function | R-8 |
| "A command ended well" | One event when a card in `Step::Done` is armed (`arm_command_card`). `voice_commands::ended` comes only after Undo's time | R-17 |
| A typed to-do | The list's own add, with the title as typed, and `put_off` by one hour | R-17 |
| The alert of step 8 | `alerts::view` over the to-do and one made-up moment, never stored. The card has no `OwnCard`, and its actions stop before `act_on_card` and Later, which would open Home or write | R-18 |
| What is free | Three fields in `default-providers.toml`: months the credit lasts, requests a day on the free plan, and the date it was read. The numbered steps are there too | R-14 |

### 1.1 Keys in our own window

A local `NSEvent` monitor for `flagsChanged`, key down and key up, in `hyperme-platform`. `bubble.rs` gives the pattern, not the code: its monitor is for the mouse and one panel. Each event becomes the `RawKey` that the tap makes, and goes through the tap's own code after that: skipping keys HyperMe posted, the
cards' grace after typing, marking a tap, the time of the press, the `Matcher` and the channel. That code moves to one function both call. The monitor runs on the main thread, not on one of its own, so it is measured apart (AC-19).

- **One source at a time.** The monitor exists only while the guide's window is open and there is no proof that the global key works. `attach_listeners` removes it first. So one press cannot count twice.
- **It passes every event on**, so typing in the page works. It keeps none.
- **Permit.** It starts only through `global_keys.rs`, with the same permit. A test copy on a person's Mac gets neither, because the installed HyperMe hears the same press.
- **Always ends.** The window losing the front, the guide closing or a lost key-up sends the release. The drawn key does the same with pointer up, cancel and leave.

### 1.2 Data and budgets

The first dictation goes to the speech service, as any other. Step 6 sends the text of step 5's dictation once to the text service just chosen, and says so. A key's test sends no sound; the typed to-do and the alert go nowhere; keys go to the keychain. Only a choice, a step and a name are written.

| Budget | Cost |
| --- | --- |
| Idle memory and CPU | None after the guide closes (AC-9, AC-28). While open: one web view and one check a second, as today |
| Key-down to recording | One look at who takes the words, at key-down, which exists today. Measured (AC-19) |
| Release to text | With no text key it is shorter: no model call |
| App size | Under 300 KB, no library |

### 1.3 When something fails

| What | What the person sees |
| --- | --- |
| No network at a key's test | "No connection. The key is still here." and Test again |
| Dictation fails in step 4 or 5 | Hyper's own error; the step stays; Skip is there |
| The credit has run out | The provider's refusal in plain words, and "Choose another" |
| A command is misheard | Its card says what it understood, with Undo; the step goes on waiting |
| The guide's page does not load | The menu bar still has Home and Settings; the log has the reason |

## 2. One source for what macOS says

Today a test copy cannot show a new person's first start: it starts with `HYPERME_NO_WALKTHROUGH=1`, `permission_notice::should_watch` is false in it, and scripted presses skip the `Matcher`. Checks would pass without testing anything.

So slice 0 adds one trait, `SystemAnswers`: the three permissions, the macOS version, and "ask for this one". It **replaces** the two fakes there are (`permission_notice::Permissions` and `walkthrough::macos_readings`). The app uses macOS's. A rig scenario gives its own and can change them while the app runs. The walkthrough, the notice, Setup check, the engine's start and the paste choice all read it. The rig's presses go
through the `Matcher` in the guide's scenarios. None of it is in a release build, held by `release_build.rs` as for the rest of the rig.

Slice 0 also adds to the rig, with made-up values only:

- keys that survive a restart, in the scenario's own folder: today they are in memory and empty at each start, so the guide would go back to the key step;
- providers that need a key, and stand-ins that check it and can refuse it: today the rig's need none, so "no text key" cannot happen;
- a relaunch made by the job: a test copy only quits;
- a scenario that says "new install": the rig writes its own `config.toml` before the app starts, so every run would count as an existing one. The checks must not get round it with `HYPERME_WALKTHROUGH`, which skips the rule under test;
- a check of whether a card's key tap brings up the Accessibility question.

## 3. The whole guide on a clean hosted Mac

GitHub's `macos-26`, free for public repositories ([billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions), read 9 December), thrown away after each run. `rig/probe/guard.sh` refuses anywhere else.

**Why it is clean.** A bundle started with `open` inherits none of the runner's permissions: the [probe of 9 December](../../docs/results/2026-12-09-rig-probe.md) saw the microphone "not asked", Accessibility refused and a tap that hears nothing. That is a new person's Mac.

**The fn probe (slice 0).** The rig's small test bundle, not HyperMe, with the monitor of 1.1 and a window in front. The job's shell, which may post events, holds fn with the gesture helper. Then again with the fixture app in front. Then the permissions are given one by one while it runs, to see which need a restart and whether a listener made earlier stays deaf. **The order is tried here:** closing macOS's question may itself write a refusal, so the job closes it, writes the permission, and reads it back.

**The run (AC-27).** The rig build as a bundle, with its driver and two stand-ins on the runner, one for speech and one for text. BlackHole is the microphone; the voice is synthetic. It uses macOS's own answers, never the rig's. `open` passes no environment, so the scenario, the keys switch and what the rig's guard reads go through `open --env`.

| Step | What the machine does | What it must see |
| --- | --- | --- |
| Start | `open` the bundle, no guide state, no keys | The welcome; no macOS prompt; macOS says no to all three permissions |
| 1 | A real drag with the gesture helper | Hyper outside the window |
| 2 | Clicks Allow | macOS's own question, by its window's name. Then the job closes the question and gives the permission, in the order slice 0 found, with a restart if it needs one |
| 3 | Pastes a made-up key and tests it | The stand-in got it; the log did not |
| 4 | Holds fn, plays the voice | The words in Ana's reply. **macOS still says no to Input Monitoring and Accessibility** |
| 5 | Clicks each Allow; the job writes each permission; relaunches if slice 0 said it must | Back on step 5; then fn with the fixture app in front pastes there, once |
| 6 | Pastes a second key | The next dictation reaches the text stand-in |
| 7 | Holds fn, plays "Hyper, remind me …" | One to-do, its reminder in an hour |
| 8, 9 | Answers the alert, "Start my day" | The store unchanged; the window and its web view gone |

It runs nightly with `live.yml`, not on each pull request; `e2e.yml` plays the many variants of AC-20 with the stand-in for macOS's answers. A night that is not green blocks the slice.

**What no machine does here,** and is left to one person (AC-29, code P2): clicking macOS's own questions, a finger on a real fn key, the first open of a browser download, and macOS 27.3, which the hosted Macs do not have.

## 4. Kinds of check

| Name | Runs |
| --- | --- |
| `e2e::` | The rig build in `e2e.yml`, driven through its page, with stand-ins |
| `live::` | `rig-live.sh` in `live.yml`: real keys, pointer and sound |
| `pages::` | The built pages alone |
| `[job: …]` | A step of CI |
| others | Unit tests of pure rules |
