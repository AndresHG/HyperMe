# 0.3.3: every hands-on step, in one place

0.3.3 ships the first part of the owner's feedback list, merged since v0.3.2
(`CHANGELOG.md`, 0.3.3). Candidate: 493a116 (PR 1144: the changelog section on master d98227c). It replaces b203b85, whose live run was red on the hidden panel's `live::panel_menu_keys` (fixed by #1149), and dd7bad9, whose E2E run was red on two hidden panel tests (#1154, fixed by #1155); it adds #1145 (#1075) and #1147 (#1146, found by the owner on b203b85). The live steps need a `live.yml` run with the soak (#1156).

How to read it: the format, columns and tags are those of
[0.3.1's steps file](0-3-1-hands-on-steps.md). Each step is run by a machine: an E2E test on the
rig's stand-ins (`scripts/rig-e2e-lib.sh`, run by `e2e.yml` on a hosted Mac), or a live check
with real key and mouse events on a hosted Mac (`scripts/rig-live.sh`, run by `live.yml`). No
step needs the owner, and none is paid.

What is real and what is a stand-in: every E2E step runs the real app (the release build with the
rig feature) on a hosted Mac, with the speech, cleanup, commands and Google services replaced by
local stand-ins that answer as the real ones do; the words checked are the app's own, on its own
pages. The live steps use real key presses and clicks on the real window server; their providers
are stand-ins too.

Hidden in 0.3.3, and so not here: the native quick panel (spec 1049, slices 0 to 3), which runs
only when the app starts with `HYPERME_NATIVE_PANEL=1` (`app/src-tauri/src/quick_panel.rs`,
`SWITCH`, `mac::enabled()`).

Shipped with no step here, and why:

- #1050, History's correction box that fits its text (PR 1066): page tests in WebKit
  (`history-correct-fits-text`, `history-correct-buttons-in-view`) and the approved images
  `history-correct-long` (light and dark); no E2E of the running app.
- #1093, #1098, #1099, #1116, the "⋯" menus (PRs 1096, 1102, 1131): page tests in WebKit
  (`home-today-menu-in-window`, `home-chat-more-menu-no-lone-separator`,
  `home-today-menu-beside-its-button`, `controls-menu-placed-before-it-shows`) and the approved
  image `controls-menu`; no E2E of the running app.
- #1130, calendar blocks always tinted (PR 1139): the approved calendar images and the page test
  `calendar-blocks-paint-one-colour`; the look did not change.
- #1057, a task title that starts with a domain, path or file name stays as said (PR 1076): unit
  tests; the path from a typed task to Today is step N-3's.
- AssemblyAI with a real key (#1051): a live check by a person, held by its own thread; step N-9
  is the stand-in half.

## Voice commands and dictation (stand-ins)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-1 | [#1021](https://github.com/AndresHG/hyperme/issues/1021), [#969](https://github.com/AndresHG/hyperme/issues/969) (PR 1022) | "HyperMe Dev", speech and commands on | "Dictate: 'Kyper, add buy oat milk to my list'." | A command, not a dictation: the task is added and the router's span is in the trace store; speech was asked for English and Spanish | MACHINE: E2E, a scripted dictation into the speech stand-in [run: e2e::a_near_form_of_the_name_routes] | `crates/hyperme-core/src/commands/route.rs` |
| N-2 | [#1025](https://github.com/AndresHG/hyperme/issues/1025) (PR 1026) | As N-1 | "Turn off 'I dictate in English and Spanish' in Settings → Speech to text, then dictate." | The switch is on Speech to text, `config.toml` gets the line, and the next dictation asks speech for no language list | MACHINE: E2E [run: e2e::the_languages_switch_reaches_the_next_dictation] | `app/web/src/settings/` (Speech to text) |
| N-3 | [#1027](https://github.com/AndresHG/hyperme/issues/1027) (PR 1031) | As N-1 | "Type in the quick sheet: 'Hyper, add a task: call the bank'." | Today has "Call the bank" | MACHINE: E2E, the commands stand-in answers with the tool call [run: e2e::a_typed_task_starts_with_a_capital] | `app/src-tauri/src/voice_commands.rs` |
| N-4 | As N-3 | As N-1 | "Type: 'Hyper, añade una tarea: llamar al banco'." | Today has "Llamar al banco" | MACHINE: E2E [run: e2e::a_spanish_typed_task_starts_with_a_capital] | As N-3 |
| N-5 | [#1036](https://github.com/AndresHG/hyperme/issues/1036) (PR 1039) | Cleanup on a provider that answers 429, a fallback set | "Dictate twice." | Both dictations are cleaned by the fallback; one request reached the limited model; the pill says "… cleans your text until it resets." | MACHINE: E2E, the cleanup stand-in answers 429 with `retry-after` [run: e2e::a_limit_is_cleaned_by_the_fallback] | `app/src-tauri/src/pill.rs` |
| N-6 | As N-5 | As N-5, no fallback | "Dictate." | The raw words are pasted and kept; the pill says "Pasted without cleanup. Open to add a fallback." | MACHINE: E2E [run: e2e::a_limit_without_fallback_says_so] | As N-5 |
| N-7 | [#971](https://github.com/AndresHG/hyperme/issues/971) (PR 1030) | As N-1 | "In the quick sheet's box ask '¿Qué es un año bisiesto?', then 'And how often is there one?'; then the reverse." | Each answer is asked in the language of its question, in the same thread | MACHINE: E2E, the Chat model's rules read from the stand-in [run: e2e::chat_answers_in_the_language_of_the_question] | `crates/hyperme-core/src/chat.rs` |
| N-9 | [#1043](https://github.com/AndresHG/hyperme/issues/1043) (PR 1046) | Speech set to AssemblyAI | "Dictate." | The dictation reaches History; the session asked for the dictionary as key terms ("Hyper" among them) and for language detection | MACHINE: E2E, the AssemblyAI stand-in [run: e2e::a_dictation_through_assemblyai_reaches_history] | `app/web/src/settings/` (Speech) |
| N-20 | [#1075](https://github.com/AndresHG/hyperme/issues/1075) (PR 1145) | A dictation with HyperMe's mute on | "Dictate, then open Report a problem." | The dictation's line says when the output was muted and given back and its kind and rate, never its name | MACHINE: E2E, the runner's virtual output [run: e2e::a_dictation_traces_the_output_mute] | `crates/hyperme-core/src/report.rs` |
| N-21 | [#1146](https://github.com/AndresHG/hyperme/issues/1146) (PR 1147; found by the owner on b203b85, sittings ledger 0.3.3) | Settings → Language model, a provider not in use | "Paste its key and press Save." | The page stays on that provider throughout and shows "Works · answered in … ms"; the provider becomes the one in use | MACHINE: E2E, a second stand-in provider [run: e2e::a_saved_key_keeps_its_works_line] | `app/web/src/settings/providers/ModelPage.svelte` |

## The commands model (stand-ins; spec 1037)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-11 | [#1037](https://github.com/AndresHG/hyperme/issues/1037) AC-6c (PR 1091) | Commands model Automatic | "Open Settings → Privacy, with and without the scored provider's key." | Privacy names the provider Automatic picked ("Voice commands · rig") | MACHINE: E2E [run: e2e::privacy_names_the_automatic_commands_provider] | `app/src-tauri/src/settings.rs` |
| N-12 | #1037 R-1 (PR 1097) | A scored commands model with its key | "Say: 'Hyper, pasa lo del seguro del coche al lunes'." | One request, to the commands model's host only; no classifier request | MACHINE: E2E [run: e2e::a_spoken_command_reaches_only_the_commands_host] | `crates/hyperme-core/src/commands/stages.rs` |
| N-13 | #1037 AC-13 (PR 1105) | As N-12 | "Open Settings → Advanced → Voice commands model and pick a model." | The row is there with Automatic first; the pick is saved | MACHINE: E2E [run: e2e::the_commands_model_is_set_under_advanced] | `app/web/src/settings/` (Advanced) |
| N-14 | #1037 (PR 1105) | The commands model's key cannot be read | "Say a command." | "Commands could not start"; its button opens Settings → Advanced | MACHINE: E2E [run: e2e::the_could_not_start_card_opens_advanced] | `app/src-tauri/src/pill.rs` |
| N-15 | #1037, card #1086 (PR 1105) | The commands model has no key | "Type: 'Hyper, add buy oat milk to my list'." | "Commands have no key" with Open Settings, which opens Settings → Voice commands at the key box | MACHINE: E2E [run: e2e::the_no_key_card_opens_the_key_box] | `app/src-tauri/src/pill.rs` |

## Home and Today (stand-ins)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-8 | [#1028](https://github.com/AndresHG/hyperme/issues/1028) (PR 1044) | A correction open in History | "Switch to another app, then click HyperMe in the Dock." | Home is in front with the correction still open | MACHINE: E2E, the reopen sent as the Dock sends it [run: e2e::a_dock_click_keeps_the_correction] | `app/src-tauri/src/home.rs` |
| N-10 | [#1029](https://github.com/AndresHG/hyperme/issues/1029) (PR 1033) | The stand-in Google account, GitHub and Linear mirrors | "Open Today." | The mail row reads "Sam Rivera · Lunch on Thursday?" with Mail, Reply and Draft; the mirrors show their tags | MACHINE: E2E [run: e2e::todays_rows_show_sender_subject_and_source] | `app/web/src/lib/pieces/TaskRow.svelte` |
| N-16 | [#1134](https://github.com/AndresHG/hyperme/issues/1134) (PR 1136) | Two stand-in Google accounts | "Start the app; switch drafts off for one account." | Hyper's mark lights for the new mail and the other account keeps its drafts | MACHINE: E2E, which waits for the mark first (PR 1135) [run: e2e::drafts_off_for_one_account_keeps_the_other] | `app/src-tauri/src/tasks/mod.rs` |

## Real key and mouse events (live checks, hosted Mac)

| # | Item (source) | Precondition | Action | Expected | Who | Where the text is |
| --- | --- | --- | --- | --- | --- | --- |
| N-17 | [#1028](https://github.com/AndresHG/hyperme/issues/1028) (PR 1044) | A correction open, another app in front | "Click HyperMe's Dock tile; ⌘Tab; click Home; minimise Home and click the Dock tile." | Home keeps the correction each time and comes back from the Dock when minimised | MACHINE: live check, real clicks [run: live::dock_click_keeps_home] | `app/src-tauri/src/home.rs` |
| N-18 | [#1061](https://github.com/AndresHG/hyperme/issues/1061) (PR 1068) | Home saved mostly off the display | "Open Home." | Home opens wholly on the display | MACHINE: live check [run: live::home_on_screen] | `crates/hyperme-core/src/geometry.rs` |
| N-19 | #1037 R-9 (PR 1101) | Automatic, commands model on a host of its own, command key set | "Press the dictation key, then the command key." | The dictation key does not warm the commands host; the command key does, before the command is sent | MACHINE: live check, real key events [run: live::command_key_warms_the_commands_host] | `app/src-tauri/src/voice_commands.rs` |
