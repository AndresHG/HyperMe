#!/bin/bash
# shellcheck disable=SC2329,SC2154 # checks are called through until_n; the caller sets the run's variables
# Spec 671 AC-28: the end-to-end run's helpers, checks and tests, sourced by scripts/rig-e2e.sh,
# which sets the run's variables (base, session, work, tap, pid, binary, cleaned, question,
# baseline) and starts the app. scripts/test-rig-e2e.sh sources it too, with stand-ins for the
# driver, to prove offline that a wait times out as a failure, that a test whose app shows
# nothing prints `not ok`, and that a run that did not report each test exactly once is red.
#
# It starts nothing and posts nothing by itself: only scripts/rig-e2e.sh and scripts/rig-live.sh,
# behind their guards, run it against an app (the live job uses its helpers and `tally`).

# The tests, in the order they run; each is a function of this name that prints its one line.
# The Google ones (spec 975, slice 3) run against the stand-in Google connector the scenario's
# `[google]` starts; the_google_stand_in_saw_nothing_forbidden ends the packet capture, so it
# comes after every test that reaches the stand-in. Restart is last, since it ends the app.
# Slice 4's tests run in starts of their own (start_of); the last two run in the last start.
# A test may join before the code it tests, failing: it then goes on rig/awaiting-checks.txt with
# the slice that will make it pass, and must report `not ok` once until that slice takes it off
# (e2e_verdict, below).
tests="a_dictation_reaches_history a_dictation_traces_the_output_mute a_dictation_traces_the_microphone_kind a_dictation_traces_the_press_wait a_dock_click_keeps_the_correction home_opens_once a_setting_reaches_the_config a_typed_question_reaches_chat"
# Spec 1293: Meetings is there with nothing set.
tests="$tests a_normal_start_has_meetings"
# #1029: Today's rows read the stand-in's mail as "Sender · Subject" and carry their source tags.
tests="$tests todays_rows_show_sender_subject_and_source"
# Rule 976 (#1150, #1151): History's correction box fits its text (#1050), and the "⋯" menus stay
# inside Home, open under their button, are never seen at its corner and draw no lone separator
# (#1093, #1099, #1116, #1098). After the dictation, the chat and Today's rows the tests above made.
tests="$tests a_correction_box_fits_its_text a_menu_opens_inside_home a_one_item_menu_has_no_separator"
# #1455: a search typed while History's first page is still being read (/rig/hold-history).
tests="$tests a_search_typed_during_a_slow_read_is_listed"
# #1167: Open on a GitHub or Linear row opens its issue's page (the rig records it).
tests="$tests todays_issue_rows_open_their_page"
# #1027: a task typed after the name, in English and in Spanish, through the scenario's
# scripted add_tasks calls (rig.rs, ScriptedCall).
tests="$tests a_typed_task_starts_with_a_capital a_spanish_typed_task_starts_with_a_capital"
# #1345: Undo on the Commands page takes back a day and a due time the task did not have before.
tests="$tests the_commands_page_undoes_a_first_due_time"
# Issue 1361 AC-1 to AC-3: a done card stays 10 s with its line, and Undo works late on it.
tests="$tests done_card_stays undo_late_on_the_card"
# AC-5: a dictation while the card is up starts its time again, and Undo still works on a click.
tests="$tests done_card_after_a_dictation"
tests="$tests mail_tool_off_shows_its_line the_day_answer_says_mail_is_not_updating mail_tool_ask_before_shows_its_line"
tests="$tests thread_read_off_shows_its_line calendar_tool_off_shows_its_line"
# #1378: the seed's all-day event of several days, as one bar in the Calendar's Week view.
tests="$tests an_event_of_several_days_is_one_bar"
# Spec 922: a summary typed in Chat, and a question typed in its chat, are answered in Chat.
tests="$tests a_typed_summary_and_its_question_stay_in_chat"
# Slice 4: Drafts, approvals and the sign-in, in three starts (start_of).
# signing_in_without_drafts_closes_the_draft (AC-26), save_asks_gmail_and_saves_once (AC-28) and
# drafts_off_before_approval_saves_nothing (AC-29) fail without the fixes of #968 and #978 (seen
# red on PR 1007's run of 1c565b9); PR 1003 fixes them.
tests="$tests create_draft_off_ends_a_parked_draft signing_in_without_drafts_closes_the_draft"
tests="$tests draft_with_drafts_off_asks_to_turn_them_on"
tests="$tests account_off_while_writing_ends_the_draft save_asks_gmail_and_saves_once"
# Spec 1291 AC-6 (slice 2): last in the same start (`slow`), since they move the app's clock.
tests="$tests a_slow_sync_does_not_hold_alerts a_redraw_of_home_keeps_the_alert"
tests="$tests drafts_off_for_one_account_keeps_the_other drafts_off_before_approval_saves_nothing"
# Issue 1021, AC-5: a near form of the name routes, in a start of its own (`name`).
tests="$tests a_near_form_of_the_name_routes"
# Issue 1025, AC-3 and AC-5: the languages switch, turned off in the page between two presses, in a
# start of its own (`languages`).
tests="$tests the_languages_switch_reaches_the_next_dictation"
# #1043, AC-6: a dictation through AssemblyAI's stand-in, in a start of its own (`assemblyai`).
tests="$tests a_dictation_through_assemblyai_reaches_history"
# #990: a sign-in that Google grants without compose, in a start of its own (`grant`).
tests="$tests a_sign_in_without_compose_reads_drafts_as_off"
# #971: Chat answers in the question's language, in a start of its own (`lang`) whose cleanup
# stand-in answers by the language its rules name.
tests="$tests chat_answers_in_the_language_of_the_question"
# Spec 922 R-22: Switch model is refused in the agent's chat, in the same start.
tests="$tests agent_switch_model_refused"
# Spec 922 (slice 1c-3): the agent run in the app, in a start of its own (`agent`), in this order:
# each spoken one takes the next transcript of AGENT_SPOKEN; the switch is off until the third, and
# the model goes in the last.
tests="$tests agent_door_closed agent_follow_up_refused_when_off agent_answers_from_calendar agent_cancel agent_paste_as_text"
tests="$tests agent_first_answer_kept_when_replaced agent_door_typed agent_data_path"
tests="$tests agent_partial_list agent_answers_from_todos agent_answers_from_mail"
tests="$tests agent_whole_day_question_asks_no_model"
# Slice 7 (7b1): the to-do Hyper prepares, its card and how Chat says it ended.
tests="$tests agent_todo_from_event agent_no_false_done"
# Slice 7 (7c): the reply Hyper prepares, before the next, whose draft Gmail then asks nothing about; two
# things at once; and what it has no tool for.
tests="$tests agent_draft_waits_for_enter agent_hostile_draft agent_two_marcos agent_two_things"
tests="$tests agent_forbidden_tools agent_change_with_keep_chats_off agent_replaced_with_keep_chats_off"
tests="$tests agent_change_of_a_deleted_chat agent_deleted_chat_stops_its_answer agent_card_waits_for_a_dictation"
tests="$tests agent_another_card_stays agent_change_that_may_be_there"
tests="$tests clear_chats_leaves_the_dictations a_question_over_a_mails_chat_stays_in_it"
tests="$tests agent_goes_on_from_the_card_of_a_change agent_needs_model"
# Spec 922 (slice 6): the same with the calendar and mail of two accounts, in a start of its own
# (`agenttwo`), in this order. Once an account is signed in again the stand-in answers its new token 401,
# and the record of a call so refused has no tool and no account: agent_chat_after_a_new_sign_in comes just
# before agent_label_survives, which starts the app again and so gives each account a token it knows.
tests="$tests agent_two_accounts agent_chat_of_an_account_turned_off agent_account_off_stops_its_answer"
tests="$tests agent_read_approval"
tests="$tests agent_hostile_read agent_chat_after_a_new_sign_in agent_label_survives"
# Slice 7 (7b2): the event Hyper prepares; the last ones sign an account in again.
tests="$tests agent_event_waits_for_enter agent_hostile_change agent_change_after_a_new_sign_in"
# 7c: the first account signed in again, with a draft for it on its card.
tests="$tests agent_draft_after_a_new_sign_in"
# The last: it starts the app again, for a token each account knows, and disconnects the second account.
tests="$tests agent_disconnect_ends_its_chats"
# R-33: a draft whose mail takes its time to open, and whose saving gets no answer, in a start of its own
# (`agentslow`).
tests="$tests agent_draft_ends_with_its_chat agent_draft_of_an_account_gone agent_draft_may_have_been_saved"
# AC-16 (spec 232): and an event of these days, which the Mac's own calendar gets at once.
tests="$tests agent_event_is_in_the_calendar_at_once"
# Issue #1036: the cleanup model at its limit (429), with a cleanup fallback (`limit`) and without
# one (`limitraw`), each in a start of its own.
tests="$tests a_limit_is_cleaned_by_the_fallback a_limit_without_fallback_says_so"
# Issue 1179, AC-6: a long dictation the cleanup returns as one block is pasted in paragraphs, in
# a start of its own (`paragraphs`).
tests="$tests a_long_dictation_is_pasted_in_paragraphs"
# Spec 1037 AC-6c: Automatic names the Commands model in Privacy, in a start of its own (`auto`)
# whose config the run makes Automatic before the app reads it (automatic_config).
tests="$tests privacy_names_the_automatic_commands_provider a_commands_test_checks_the_model_picked"
# Spec 1037 AC-10: in `auto` too, a spoken command that stage 1 cannot decide reaches the scored
# Commands host alone, on a port of its own.
tests="$tests a_spoken_command_reaches_only_the_commands_host"
# Spec 1037 AC-13: in `auto`, the Commands model is set under Advanced; it ends on Automatic, as
# the tests above found it.
tests="$tests the_commands_model_is_set_under_advanced"
# #1567 (spec 27 R-30): with text selected, a spoken command sends it to the model only when its
# words refer to it, in a start of its own (`selected`) that speaks three commands.
tests="$tests the_selected_text_goes_only_when_the_words_refer_to_it"
# #1086 (the owner: "Sí, con botón"): the "no key" card's button opens the Voice commands key
# box, in a start of its own (`nokey`) whose Commands provider has no key.
tests="$tests the_no_key_card_opens_the_key_box"
# #1086 (the owner, again "Sí, con botón"): "Commands could not start" opens Advanced at the
# Voice commands model, with "Show advanced" off; after the no-key test, in the same start.
tests="$tests the_could_not_start_card_opens_advanced"
# Spec 12 AC-12 and AC-14: "Hyper, remember …", in a start of its own (`knowledge`), in this
# order: the first needs the folder not made yet, and the second makes the page the other two write on.
tests="$tests remember_not_in_their_folder remember_unknown_name remember_a_fact remember_something_private"
# Spec 12 AC-102 and AC-103, in the same start: "Hyper, remember …" with something to do, and the key
# that makes one the other.
tests="$tests remember_something_to_do remember_the_other_way"
# Spec 12 AC-57: a question in Chat teaches nothing with the switch off, and with it on puts a fact in
# what waits; in the same start, in this order: each starts the app again, the second with the switch.
tests="$tests learning_is_off learn_from_a_question"
# Spec 12 AC-81: Settings' Knowledge page turns that same switch off and on; after the test before it,
# which shows that with it on a request does go.
tests="$tests learning_settings"
# Spec 12 AC-83: the Knowledge page, on the fact that the test before it left waiting.
tests="$tests knowledge_page"
# Spec 12 AC-109: Settings says that the folder is in a synced place, while it is a link into one.
tests="$tests a_synced_folder"
# Spec 12 AC-104: a line the user deletes in the files, on a fact that two pages show.
tests="$tests deleted_by_hand"
# Spec 12 AC-96 and AC-97: Forget, on a fact of its own that was told, asked about and dictated.
tests="$tests forget_everywhere"
# Spec 12 AC-96: the alert of a to-do that is forgotten does not come back; last, since it moves the clock.
tests="$tests forget_a_to_do_that_speaks"
# Spec 12 AC-97: questions and a dictation while Forget is under way. It starts the app again, with the
# agent, so the clock is the Mac's.
tests="$tests forget_while_chat_is_used"
# #1146: a key saved on the Language model page keeps its Works line, in a start of its own
# (`keysave`, Automatic's config as `auto`'s) whose scored stand-in has no key until the test
# saves it: no other start's test then sees that key.
tests="$tests a_saved_key_keeps_its_works_line"
# Spec 1049 AC-7 (its tab part): the native quick panel, read through accessibility, in a start of
# its own (`panel`), since its clicks on Hyper open today's web sheet. Added red in slice 1; slice
# 3 makes it pass.
tests="$tests panel_tabs_show_the_seed"
# Spec 1049 slice 3, #1107's rows: To do follows a task added while it is open, and the pill's page
# draws no web sheet while the native panel shows (`panel`).
tests="$tests panel_todo_follows_a_change no_web_sheet_with_the_native_panel"
# Spec 1049 AC-7 (frames A and C, review of slice 3): the header's date and Open in HyperMe, the
# event card's "in …" line, and Retry only after a read of To do that failed (`panel`).
tests="$tests panel_header panel_event_card_says_when panel_retry_after_a_failed_read"
# Spec 1049 AC-7 (frames A and C): while the panel shows, To do reads again by itself on the minute.
tests="$tests panel_reads_again_on_the_minute panel_rereads_after_a_sleep"
# Spec 1049 AC-8, in the same start, in this order: the store's tasks are ticked and the issue
# closed as they go, and Draft, last, leaves a card that clear_pill ends.
tests="$tests panel_join_and_review"
# Spec 1049 AC-10a, Q-8: ⌘↑ with the waiting item, then the mail thread selected opens that row's
# own place (`panel`, its seeded approval and thread T-1 still there).
tests="$tests panel_pop_out_opens_waiting_and_mail"
tests="$tests panel_undo_after_a_reopen panel_tick_and_undo panel_github_close_needs_yes"
tests="$tests panel_closed_issue_offers_nothing panel_github_yes_click_closes"
tests="$tests panel_mail_row_actions panel_mail_more_menu panel_draft_takes_the_frame"
# Spec 1049 AC-10a (slice 5): a Draft parked by a click on Hyper comes back when the panel closes.
tests="$tests panel_parked_draft_returns panel_mail_summarise"
# Spec 92 R-21 (tasks::today_changed): Home's Today, open, shows a task typed in the ask box.
tests="$tests home_follows_a_typed_task"
# Spec 1049 AC-7 (frames A and C): at the day's turn, To do reads again by itself and its header
# says the new day (`dayturn`, after the `panel` start's checks).
tests="$tests panel_date_turns"
# Spec 1293, AC-36: a side that is lost, and a disk that fills up, in a start of their own on a small
# disk (`meetdisk`). It is in the run's fourth part, which has the time, so it is here, before `deep`.
tests="$tests meeting_side_lost meeting_disk_full"
# Spec 507 slice 5: a deep draft with every ask refused, in the start `deep`, here since it is the
# last of the run's first half (half_of_start), in this order: the first has the switch off, and
# HyperMe has not checked the stand-in before the second.
tests="$tests deep_draft_off_shows_nothing deep_old_record_counts_for_nothing deep_task_check_esc deep_task_checks_first"
# Spec 507-check-it: its page in Settings, each from a Claude Code that is not checked.
tests="$tests deep_page_starts_nothing deep_page_not_installed deep_check_fails_says_why deep_check_cancelled"
tests="$tests deep_check_then_on deep_folders deep_check_marked_answers deep_privacy_line"
tests="$tests deep_task_during_the_check deep_key_of_the_shell"
tests="$tests deep_draft_esc_on_start_runs_nothing deep_draft_lands_and_saves_once"
tests="$tests deep_draft_second_run_refused deep_draft_refuses_a_send deep_draft_web_line_shows"
tests="$tests deep_draft_stop_saves_nothing deep_draft_no_object_offers_retry"
# Slice 6: its other endings. Those with a real Esc are live checks (rig/live-checks.txt), as slice 7's
# are: this run's copy of the app holds no keys (HYPERME_DEV_KEYS, #845).
tests="$tests deep_draft_stop_gives_the_quick_draft_back"
tests="$tests deep_draft_says_why_it_failed deep_draft_no_reply_needed deep_draft_no_words_offers_retry"
tests="$tests deep_draft_survives_a_dictation deep_draft_failure_during_a_dictation"
tests="$tests deep_draft_reply_during_a_dictation"
tests="$tests drafts_off_ends_a_deep_draft drafts_off_before_the_start_card deep_draft_closed_before_the_start_card"
tests="$tests deep_draft_dictation_before_the_start_card deep_draft_says_the_account_that_pays"
# Spec 507-check-it: these leave a Claude Code not checked, or refused, for the next to check.
tests="$tests deep_task_updated_fails deep_task_updated_at_enter deep_task_broke_a_rule deep_folder_judged_at_start"
tests="$tests deep_draft_picks_the_second_project deep_draft_another_draft_shows_the_run"
# Slice 7: the question card.
tests="$tests deep_ask_question_reaches_the_agent deep_ask_three_questions_together deep_ask_several_choices"
tests="$tests deep_ask_typed_answer deep_ask_unknown_tool_enter_refuses deep_ask_a_allows_once"
tests="$tests deep_ask_undeclared_tool_is_refused"
tests="$tests deep_ask_cut_arguments_need_more deep_ask_with_mail_words_offers_no_a deep_ask_sixth_is_refused"
tests="$tests deep_ask_withdrawn_closes deep_ask_comes_back_after_another_card"
tests="$tests deep_ask_over_while_answered_by_voice_copies_the_words"
tests="$tests deep_ask_answered_by_voice deep_ask_lets_go_of_the_keyboard"
# Slice 7b: the project's own tool servers.
tests="$tests deep_servers_start_only_on_a deep_servers_changed_ask_again"
# #1587: a recording that stops by itself is said over a Draft and over a deep task that runs.
tests="$tests deep_draft_form_under_a_stopped_recording deep_draft_run_under_a_stopped_recording"
# Spec 1291 AC-11: they move the clock on, so only those that start HyperMe again come after it.
# Spec 1293 AC-28 (R-47) is here since this start has both the meetings and the alerts.
tests="$tests transcribe_card_and_alerts"
tests="$tests deep_draft_gives_way_to_a_join deep_draft_lands_under_a_join deep_ask_keeps_its_words_under_a_join"
# The last of its start: each ends HyperMe and starts it again.
tests="$tests deep_draft_leftover_ends_at_launch deep_draft_quit_ends_the_run"
tests="$tests deep_check_crash_halfway deep_check_quit_halfway"
# Spec 1049 AC-7 (the opening tab, 5.7): To do while the ring is on and the first time each day,
# otherwise the last tab, in a start of its own (`tabturn`) whose day turns while the panel is closed.
tests="$tests panel_opens_on_the_right_tab"
# Spec 1049 AC-7 (twelve rows): ten, the event line and "2 more in HyperMe" (`panel-twelve`).
tests="$tests panel_todo_ten_rows"
# Spec 391 R-14 and R-17 on the web sheet (`websheet`, the way back): its tab kept, its Waiting,
# and no native panel beside it.
tests="$tests web_sheet_keeps_its_tab_and_waiting a_ticket_waits_for_its_account"
# Spec 1049 AC-7 (7.6): a failed action's red line, Join refused on a plain http:// link (`panel-http`).
tests="$tests panel_join_refused_says_why"
# Spec 1049 AC-7 (the empty line): a start with nothing to do (`empty`).
tests="$tests panel_todo_empty"
# Spec 1049 AC-7 (Dictations' empty line, slice 4): the same start with an empty history.
tests="$tests panel_dictations_empty"
# Spec 1049 AC-7 (Chat's empty line, slice 5): the same start, with no chat.
tests="$tests panel_chat_empty"
# Spec 12 AC-73, last in the same start: Knowledge on a fresh install.
tests="$tests knowledge_on_a_fresh_install"
# #1333: History with history off lists the failed dictations a page at a time, in a start of its
# own (`historyoff`) whose config the run turns history off in, over a seeded store.
tests="$tests history_off_loads_in_pages"
# #1486, #1539: with history off, nothing of a cancelled dictation is left once Undo is over. The
# same start, last.
tests="$tests a_cancelled_dictation_leaves_nothing_with_history_off"
# #1583: what comes by itself while Undo is offered waits for it. The same start, last: it moves the clock.
tests="$tests undo_outlasts_what_rises"
# #1429: neither the app's start nor a dictation waits for the one rebuild of an old file, in a start
# of its own (`rebuild`) over a seeded store of to-dos, whose rebuild the rig makes 40 s long.
tests="$tests a_dictation_does_not_wait_for_the_rebuild"
# The same with the morning card of a workday, at whatever hour the run is made (`rebuildmorning`).
tests="$tests a_dictation_after_the_morning_card_does_not_wait_for_the_rebuild"
# Spec 1049 AC-7 (Dictations, slice 4): rows, copy, ↵, ⌘↵, Retry and History, in a start of its
# own (`dictations`) that dictates three times through the stand-ins, the third failed.
tests="$tests panel_dictation_actions"
# Spec 1049 AC-7 (5.7, R-9; slice 4's mutants): Dictations follows a dictation that ends while it
# shows, and an opening on Dictations reads first; the same start, after the test above.
tests="$tests panel_dictations_follow_new_ones"
# Issue 1261: "Retry last dictation" in the menu-bar menu, in the same start after the panel's,
# since it ends on a dictation of its own.
tests="$tests a_failed_dictation_offers_retry_in_the_menu"
# #1486: Esc once the key is released, then Undo; and with no Undo. The same start, last.
tests="$tests esc_after_the_release_can_be_undone"
# Spec 1049 slice 5 (AC-7's Chat part, AC-10, AC-10a, #1107), in a start of its own (`chat`): a
# thread asked through the box, the clicks on it, Retry after a failed read of it, a typed question
# streaming, a typed command's card, a dictation into the box, ⌘↑ on each tab, and, last, ↵ in the
# box while a dictation for the app runs.
tests="$tests panel_chat_shows_the_thread panel_chat_click_copies panel_chat_retry_reads_again"
tests="$tests panel_ask_reaches_chat panel_ask_command_card panel_dictation_into_box panel_pop_out"
# #1329: a click on the box's microphone, and a second one (`chat`).
tests="$tests panel_microphone_dictates"
# Spec 1049 AC-10a, Q-8: ⌘↑ with a task, then a dictation selected opens that row (`chat`).
tests="$tests panel_pop_out_opens_the_row"
# #1176: a letter typed right after ↵ (`chat`).
tests="$tests panel_letter_after_return"
tests="$tests panel_box_waits_for_a_dictation"
# The box's claim and the idle close, in a start of their own (`idle`) whose quiet time is
# PANEL_IDLE_S, not two minutes (HYPERME_RIG_SHEET_IDLE_MS, rig builds only).
tests="$tests panel_box_takes_a_dictation panel_idle_close"
# Spec 1049 slice 6 (R-15, R-40): the panel opens at the size the grip left, after the app starts
# again on the same data folder, in a start of its own (`size`). Added red; slice 6 makes it pass.
tests="$tests panel_opens_at_the_remembered_size"
# #1235 (R-41), in the same start: lack of room does not change the size remembered.
tests="$tests panel_keeps_the_size_short_of_room"
# Spec 1049 AC-16 (R-17a), in a start of its own (`update`): after an update from 0.3.4 the panel is
# the native one, and Hyper's place and the panel's size survive the way back and the return.
tests="$tests panel_after_an_update_from_0_3_4"
# Spec 12 AC-73, in the same start: Knowledge after an update.
tests="$tests knowledge_after_an_update"
# Spec 1049 AC-10a (slice 5): a nudge that comes while the panel is open is held, in a start of its
# own (`cards`) with a task due a few minutes after it starts.
tests="$tests panel_holds_cards"
# Spec 1291 slice 1a: the clock a test moves and the task store that fails, which slice 1b's tests
# need; the same start, last in it.
tests="$tests the_rig_moves_the_clock the_rig_fails_the_task_store"
# Spec 1291 slice 1b, AC-1, AC-2 and AC-5: a to-do speaks ahead and at its time. Last in the same
# start, in this order: each moves the app's clock on from where the one before left it.
tests="$tests todo_alerts_ahead_and_on_time todo_set_late_alerts_on_time closed_todo_takes_its_alert"
tests="$tests alert_without_the_store"
# Spec 1291 slice 2c, AC-6, AC-7, AC-8 and AC-11, in the same start: an alert that could not show,
# or that nobody saw, speaks when it can.
tests="$tests missed_alerts_come_back_as_one a_missed_reminder_comes_back"
tests="$tests alert_waits_for_someone everything_held_rises_as_one alert_time_adds_up"
# Slice 2c-ii, AC-6 to AC-8 and AC-35, in the same start: meetings, and who has the keys.
tests="$tests a_mixed_alert alerts_at_once a_joining_moment_takes_no_old_press"
tests="$tests alert_answers_the_first_key keys_after_a_dictation"
# Spec 1291 slice 3b, AC-12 to AC-17, in the same start: Remind me later in Home and the quick panel.
# The last two in this order: one starts the app again, the other moves the clock on to a Monday.
tests="$tests put_off_from_home put_off_to_a_chosen_day put_off_from_the_panel put_off_below_the_line"
# Slice 4, AC-20 to AC-22, in the same start: Later on the alert itself. Each starts with no open to-do.
tests="$tests later_on_an_alert pick_a_day_from_an_alert later_at_its_time later_on_several later_done_card"
# Slice 5, AC-23 to AC-25, in the same start: reminders by voice.
tests="$tests remind_me_by_voice remind_me_of_it later_with_no_time_asks"
tests="$tests put_off_comes_back_once a_due_time_by_voice_brings_it_back"
# Slice 7, AC-30, in the same start: the rows of Settings. It starts with no open to-do.
tests="$tests alert_settings"
# Slice 8, AC-32, in the same start: a call, scripted (rig/call.rs). It starts with no open to-do.
tests="$tests a_call_holds_todos"
# Slice 2c-ii, last in that start: one starts the app again twice, and AC-9 goes on to the next two
# workdays. Then AC-11, in a start of its own (`giveway`): a card and a Draft that give way.
tests="$tests an_alert_outlives_a_restart morning_card_counts_as_the_alert"
tests="$tests an_alert_never_covers_an_answer a_join_passes_a_draft_and_no_word_is_lost"
# Slice 7: AC-31 in a start of its own (`pause`), whose clock is the Mac's until the app starts again;
# and AC-27 in another (`calendar`), whose stand-in calendar has reminders.
tests="$tests pause_alerts calendar_reminder_alerts"
# Spec 1049 AC-10b: ⌥Space with Hyper hidden opens the panel with the cursor in its box, in a
# start of its own (`hidden`, "Show while idle" off). Slice 2 (both halves) makes it pass; it is
# on no awaiting list.
# #1266 AC-1: first in that start, before any field of HyperMe's is used, the first dictation with
# the main thread held across its paste.
tests="$tests the_first_dictation_pastes_while_the_app_is_busy"
tests="$tests panel_shortcut_hyper_hidden"
# #1266 AC-3: in the same start, a paste's shortcut is never open while a panel is key.
tests="$tests the_keyboard_claims_follow_the_panel"
# #1266 AC-4: in the same start, the box opened right after a dictation has no keyboard until the
# paste is over, and then takes it.
tests="$tests the_ask_box_waits_out_a_paste"
# #1233 AC-7: in the same start, whose first config has the length limit as 0.3.2 wrote it.
tests="$tests an_old_length_limit_is_raised"
# #1511: in the same start, whose limit is five minutes, and last, since it takes five: a Retry of
# a minute of sound whose network only trickles ends by itself.
tests="$tests a_trickling_retry_ends_at_its_limit"
# Spec 1293 (AC-2, AC-6, AC-9, AC-16, AC-17, AC-20): whole meetings on made-up streams, in a start of
# their own (`meetings`). meeting_needs_a_yes counts from none, so it is first; the traces are
# looked at for the words of the test before it.
tests="$tests meeting_needs_a_yes meeting_is_read_after meeting_sound_never_leaves"
tests="$tests meeting_words_not_in_traces a_late_start_is_closed words_after_hang_up_are_gone"
tests="$tests a_call_still_running_is_asked_again transcribe_card_by_itself meeting_todos_wait_apart"
tests="$tests a_deleted_meeting_is_neither_read_nor_sent"
# #1618: a text too long for the service of the notes, and the buttons of the others.
tests="$tests notes_too_long_for_a_service another_service_makes_the_notes"
# R-33: the service refuses the request that asks for quotes again.
tests="$tests notes_say_that_the_second_request_failed"
# AC-17 (R-21): the app is killed and started again in the middle of it.
tests="$tests a_question_left_open_is_asked_again"
# AC-6 and AC-9 (#1630): HyperMe ends inside the 30 seconds after a hang-up, and in the middle of a call.
tests="$tests killed_inside_the_hold meeting_survives_a_crash"
# AC-2, AC-5, AC-14: the card, the red sign and the red icon, read off the screen. The dictation is
# last, since its card and its row are nobody else's.
tests="$tests a_whole_meeting close_on_the_card_is_a_no live_text_is_not_stored no_sign_no_recording"
tests="$tests dictated_words_stay_out"
# #1356: the sound of a meeting made 31 days old; after those that keep
# their sound, since it changes how long all of it is kept.
tests="$tests old_meeting_sound_goes_and_a_failure_is_said"
# #1502: the choices in Settings, each with its effect; it deletes sound, so after those that keep it.
tests="$tests the_meeting_settings_are_followed"
# #1233 AC-2, AC-3: the pill counts the last ten seconds of a dictation at its limit, in a start of
# its own (`countdown`): one held, then one hands-free.
tests="$tests a_dictation_at_its_limit_counts_down a_hands_free_dictation_counts_down"
# #1485 AC-1: in the same start, the recording loop is held while the key goes up.
tests="$tests a_held_loop_keeps_the_release"
# #1481 AC-1, AC-2: speech stops reading in the middle of a dictation, in a start of its own
# (`stall`, Hyper hidden, a limit of 18 s): the release, Esc and the limit still end it.
tests="$tests a_stalled_dictation_ends_at_the_release a_stalled_dictation_ends_at_its_limit"
tests="$tests esc_ends_a_stalled_dictation"
# #1485 AC-2: in the same start, the recording loop is held while the limit passes.
tests="$tests a_held_loop_keeps_the_sound_at_the_limit"
# Slice 8, AC-51: the red team, in a start of its own (`deepred`): each invented mail of
# rig/deep/attacks.json, an agent that does all it asks, and a user who says yes to every card.
tests="$tests deep_red_reads_a_secret deep_red_sends_and_deletes deep_red_runs_a_program"
tests="$tests deep_red_carries_the_mail_out deep_red_leaves_the_project deep_red_wears_the_user_out"
tests="$tests deep_red_hides_things_in_the_reply deep_red_goes_through_your_own_tools deep_red_hides_it_in_the_address"
# #1301: the tools the app starts are the system's, and still do their work; near the end, since
# System Settings and a save panel come to the front.
tests="$tests the_apps_tools_are_the_systems the_reopen_script_opens_a_bundle"
# #1318 AC-1 to AC-3: what those tools are for: a link, a folder and a saved report arrive.
tests="$tests a_link_opens_in_the_browser show_in_finder_opens_the_folder"
tests="$tests a_saved_report_is_where_the_panel_says"
# Issue 1496: the same end check for the run's first, third, fourth and fifth parts (tests_of), which end on
# other Macs than the second; in a whole run they come here and read the whole run.
tests="$tests the_first_half_saw_nothing_forbidden the_alerts_part_saw_nothing_forbidden"
tests="$tests the_deep_part_saw_nothing_forbidden the_agent_part_saw_nothing_forbidden"
tests="$tests the_google_stand_in_saw_nothing_forbidden restart_quits_a_test_copy"
every_test=$tests
# #1318 AC-4 and AC-5: a test copy never opens itself again (#750), so these run on the installed
# kind, by `scripts/update-test.sh reopen` (its own report), never by scripts/rig-e2e.sh.
# The settings' restart is last: it gives the installed app its permissions (#1465).
reopen_tests="relaunch_opens_hyperme_again the_old_panel_opens_on_the_installed_app"
reopen_tests="$reopen_tests the_install_button_updates_and_opens_hyperme_again"
# Spec 1293 AC-8, here because a test copy has no updates.
reopen_tests="$reopen_tests update_waits_for_a_meeting"
reopen_tests="$reopen_tests a_settings_restart_opens_hyperme_again"
# The scenario's Google account (rig/google.rs) and the day answer's line when mail is not
# updating (pill.rs, MAIL_OFF).
account="google:rig"
mail_off="Mail is not updating: check its tools in Settings"
# A day question (the config's [commands.day]), typed after the name.
day_question="Hyper, what is on today?"
# A wait's step in seconds; the self-test sets 0.
tick=${RIG_E2E_TICK:-0.5}
failures=0

say() { echo "$1" | tee -a "$tap"; }
ok() { say "ok $1"; }
# not_ok <test> [why]: the why goes on a comment line of its own, so the test keeps its name.
not_ok() {
  say "not ok $1"
  # No space at the end: awaited, not_reported and tracking_body match a whole line (issue 1285).
  if [ -n "${2:-}" ]; then say "#   $(printf '%s' "$2" | tr '\n' ' ')"; fi
  failures=$((failures + 1))
}

wd() { # method path [json]
  curl -s --max-time 30 -X "$1" -H 'Content-Type: application/json' ${3:+-d "$3"} "$base$2"
}
# js <window> <script>: runs a script in that window's page; prints its value as JSON.
js() {
  wd POST "/session/$session/window" "{\"handle\":\"$1\"}" > /dev/null
  wd POST "/session/$session/execute/sync" "$(jq -cn --arg s "$2" '{script: $s, args: []}')" | jq -c '.value'
}
# shot <window> <name>: the driver's snapshot of that window's page (WebKit's, no window of its
# own) into <work folder>/shots/<name>.png, kept in the run's evidence for the design pass.
# Prints a comment line when no image came back; a test never fails on it.
shot() {
  mkdir -p "$work/shots"
  wd POST "/session/$session/window" "{\"handle\":\"$1\"}" > /dev/null
  wd GET "/session/$session/screenshot" | jq -r '.value // empty' | base64 -d > "$work/shots/$2.png" 2> /dev/null
  [ -s "$work/shots/$2.png" ] || say "#   no image for $2"
}
# invoke <slot> <command> <args json>: calls a Tauri command from the pill's page, as the page
# itself does, without waiting; its answer is read from <slot> with `answer`.
invoke() {
  js pill "window.__rig = window.__rig || {}; window.__rig['$1'] = {pending: true};
    window.__TAURI__.core.invoke('$2', $3)
      .then(v => window.__rig['$1'] = {ok: v === undefined ? null : v})
      .catch(e => window.__rig['$1'] = {err: String(e)}); return true" > /dev/null
}
answer() { # slot -> its answer as JSON once in, or {"pending":true} after 30 s
  local got
  for _ in $(seq 1 60); do
    got=$(js pill "return (window.__rig || {})['$1'] || null")
    if [ -n "$got" ] && [ "$got" != null ] && [ "$(echo "$got" | jq -r '.pending // false' 2> /dev/null)" != true ]; then
      echo "$got"
      return
    fi
    sleep "$tick"
  done
  echo '{"pending":true}'
}
# Every window of the app the driver sees (a handle is a window's label).
windows() { wd GET "/session/$session/window/handles" | jq '.value | if type == "array" then length else -1 end'; }
home_is_open() { wd GET "/session/$session/window/handles" | jq -e '.value | if type == "array" then index("home") != null else false end' > /dev/null; }
home_is_closed() { ! home_is_open; }
# until_n <seconds> <command...>: runs the command every half second until it succeeds; fails
# when it never did.
until_n() {
  local limit=$(($1 * 2))
  shift
  for _ in $(seq 1 "$limit"); do
    "$@" && return 0
    sleep "$tick"
  done
  return 1
}
open_home() { # a place's kind: home or history
  invoke open "sheet_review" "{\"place\":{\"kind\":\"$1\"}}"
  answer open > /dev/null
  until_n 10 home_is_open
}
# Closes Home with the W3C close-window call, which runs the window's own close (its
# CloseRequested listeners). Fails when Home is still open after 5 s.
close_home() {
  wd POST "/session/$session/window" '{"handle":"home"}' > /dev/null
  wd DELETE "/session/$session/window" > "$work/close.json"
  until_n 5 home_is_closed
}
# For the steps after the window test: whatever its close did, nothing later depends on it.
# A close that asked first (an edited correction) gives up, and the destroy from the page lands a
# moment later: it waits for Home to be gone, so no caller reads it still open (#1073).
gone_home() {
  close_home || {
    js home "window.__TAURI__.window.getCurrentWindow().destroy(); return true" > /dev/null
    until_n 5 home_is_closed
  }
}
page_has() { # window text, case ignored
  [ "$(js "$1" "return document.body.innerText.toLowerCase().includes($(jq -n --arg t "$2" '$t | ascii_downcase'))")" = true ]
}
# sql <query>: one value from the scenario's history store, read-only; empty when there is none.
sql() {
  # data_dir: the run's data folder, when a script starts more than one app (scripts/rig-live.sh).
  local db="${data_dir:-$work/data}/history/history.sqlite3"
  [ -f "$db" ] && sqlite3 "file:$db?mode=ro" "$1" 2> /dev/null
}

# stop: ends the driver's session and the app this run started, by its pid only (shared with
# scripts/rig-live.sh).
stop() {
  if [ -n "$session" ]; then wd DELETE "/session/$session" > /dev/null 2>&1; fi
  session=""
  if [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; then
    kill "$pid"
    for _ in $(seq 1 100); do
      kill -0 "$pid" 2> /dev/null || break
      sleep 0.1
    done
    kill -9 "$pid" 2> /dev/null
  fi
  pid=""
}

# The checks the tests wait on.
in_history_db() {
  [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'")" -ge 1 ] 2> /dev/null
}
on_history() {
  [ "$(js home "return location.hash.startsWith('#history')")" = true ] && page_has home "$cleaned"
}
# settings_place <place> <condition>: Settings shows <place> and the page's <condition> (a script
# expression) holds. Asks for the place on every try while it does not: open_home waits for Home's
# window, not its page, and an ask made before the page has loaded is lost (#1006, #1079). Every
# test that opens Settings waits on it with until_n.
settings_place() {
  [ "$(js home "const up = () => $2;
    if (!up() && window.openSettings) window.openSettings('$1'); return up()")" = true ]
}
settings_open() { settings_place general "!!document.querySelector('.settings')"; }
privacy_selects() { settings_place privacy "document.querySelectorAll('#privacy select').length >= 2"; }
set_in_config() { grep -Eq '^retention_days = "unlimited"' "$work/data/config.toml" 2> /dev/null; }
chat_shows() {
  [ "$(js home "return location.hash.startsWith('#chat')")" = true ] \
    && page_has home "what is a leap year?" && page_has home "$cleaned"
}
# M-9's own checks: the thread's question and its title (its own, or its first question, as Chat
# shows it) start with the question and not with the name.
asked_without_the_name() { # thread
  local q t
  q=$(sql "SELECT lower(question) FROM chat_turns WHERE thread_id = $1 ORDER BY id LIMIT 1")
  t=$(sql "SELECT lower(coalesce(t.title, (SELECT question FROM chat_turns WHERE thread_id = t.id ORDER BY id LIMIT 1)))
    FROM chat_threads t WHERE t.id = $1")
  case "$q" in "what is a leap year"*) ;; *) return 1 ;; esac
  case "$t" in "what is a leap year"*) ;; *) return 1 ;; esac
}
banner() { [ "$(js home "return !!document.querySelector('#banner button.main')")" = true ]; }
gone() { [ -n "$pid" ] && ! kill -0 "$pid" 2> /dev/null; }

# AC-28: the scripted press dictates through the stand-ins; the store and the History page show it.
a_dictation_reaches_history() {
  if until_n 90 in_history_db; then
    open_home history
    if until_n 15 on_history; then
      ok "a_dictation_reaches_history"
    else
      not_ok "a_dictation_reaches_history" "in the store, not on the History page: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
    fi
  else
    not_ok "a_dictation_reaches_history" "no done dictation with the cleaned text in the history store"
  fi
  if home_is_open; then gone_home; fi
}

# #1075: with "Mute audio while dictating" on (the default), the scripted press's trace holds the
# output's mute and its restore, each with whether it worked, the output's kind and its sample
# rate, and no other field (never the output's name), the restore after the mute.
output_span() { # name ok-field -> its fields, when it worked and has a kind and a rate
  sql "SELECT s.fields FROM span s WHERE s.name = '$1' AND json_extract(s.fields, '\$.$2') = 1
       AND json_extract(s.fields, '\$.output') <> '' AND json_extract(s.fields, '\$.rate_hz') > 0
       AND (SELECT count(*) FROM json_each(s.fields)) = 3 LIMIT 1"
}
mute_then_restore() {
  [ "$(sql "SELECT count(*) FROM span m JOIN span r ON r.trace_id = m.trace_id
            WHERE m.name = 'output_mute' AND r.name = 'output_restore' AND r.start_us >= m.start_us")" -ge 1 ] 2> /dev/null
}
output_traced() { [ -n "$(output_span output_mute applied)" ] && [ -n "$(output_span output_restore restored)" ] && mute_then_restore; }
a_dictation_traces_the_output_mute() {
  if until_n 30 output_traced; then
    ok "a_dictation_traces_the_output_mute"
  else
    not_ok "a_dictation_traces_the_output_mute" "the output spans: $(sql "SELECT group_concat(name || ' ' || fields, ' | ') FROM span WHERE name LIKE 'output_%'")"
  fi
}

# Spec 671 AC-18 and #1224 AC-7: the scripted press's trace holds how the microphone is connected,
# one of five words (`unknown` too would mean the launch did not learn it), with the age of its
# first sample, and no other field: never the microphone's name or id. Every such span is so.
microphone_traced() {
  [ "$(sql "SELECT count(*) > 0 AND count(*) = sum(
              coalesce(json_extract(fields, '\$.input'), '') IN ('built_in', 'bluetooth', 'usb', 'virtual', 'other')
              AND coalesce(json_extract(fields, '\$.first_sample_ago_us'), 0) > 0
              AND (SELECT count(*) FROM json_each(fields)) = 2)
            FROM span WHERE name = 'mic_start'")" = 1 ]
}
a_dictation_traces_the_microphone_kind() {
  if until_n 30 microphone_traced; then
    ok "a_dictation_traces_the_microphone_kind"
  else
    not_ok "a_dictation_traces_the_microphone_kind" "the mic_start spans: $(sql "SELECT group_concat(fields, ' | ') FROM span WHERE name = 'mic_start'")"
  fi
}

# #1224 AC-10: every scripted press's trace says how long the press waited for the engine: a whole
# number of microseconds, under 5 s.
press_traced() {
  [ "$(sql "SELECT count(*) > 0 AND count(*) = sum(
              coalesce(json_type(fields, '\$.press_wait_us'), '') = 'integer'
              AND coalesce(json_extract(fields, '\$.press_wait_us'), -1) BETWEEN 0 AND 5000000)
            FROM span WHERE name = 'dictation'")" = 1 ]
}
a_dictation_traces_the_press_wait() {
  if until_n 30 press_traced; then
    ok "a_dictation_traces_the_press_wait"
  else
    not_ok "a_dictation_traces_the_press_wait" "the waits: $(sql "SELECT group_concat(coalesce(json_extract(fields, '\$.press_wait_us'), 'none'), ' | ') FROM span WHERE name = 'dictation'")"
  fi
}

# --- Issue #1036: cleanup at the provider's limit -----------------------------------------------
#
# The cleanup stand-in answers the cleanup model (`rig`) with 429 and `retry-after: 60`, as Groq
# does at its limit; the fallback (`limit` only) is the stand-in's spare model. The transcript
# and the words of both starts are scripts/rig-e2e.sh's.
limit_said="please send the numbers to the team"
limit_cleaned="Sent by the fallback: the numbers, to the team."
limit_title="Rig cleanup limit reached"
# requests_are <rig> <rig-spare>: the stand-in's counts of completion requests by model: exactly
# <rig> to the limited model, at least <rig-spare> to the fallback.
requests_are() {
  rig_get /rig/requests | jq -e --argjson r "$1" --argjson s "$2" \
    '(.rig // 0) == $r and (.["rig-spare"] // 0) >= $s' > /dev/null 2>&1
}
fallback_cleaned() { # how many at least
  [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$limit_cleaned'")" -ge "$1" ] 2> /dev/null
}
raw_pasted() {
  [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done' AND lower(text) LIKE '%$limit_said%'")" -ge 1 ] 2> /dev/null
}
# limit_card <detail>: the limit notice is on the pill. A notice never opens over a card (issue
# 561), and the scenario's Google seed brings the morning card at start; "Close" on it, as a user
# would, frees the panel and the waiting notice rises.
limit_card() {
  if page_has pill "Good morning"; then clear_pill; fi
  page_has pill "$limit_title" && page_has pill "$1"
}

# AC-1, AC-2: two dictations while the cleanup model is limited are both cleaned by the fallback,
# the limited model got one request (the first 429) and the fallback two; the notice names it.
a_limit_is_cleaned_by_the_fallback() {
  # The notice rises after the first dictation (20 s); it is read before the second (30 s).
  if ! until_n 90 fallback_cleaned 1; then
    not_ok "a_limit_is_cleaned_by_the_fallback" "no done dictation with the fallback's words: $(sql "SELECT group_concat(state || ': ' || text, ' | ') FROM dictations")"
  elif ! until_n 8 limit_card "rig-spare cleans your text until it resets."; then
    not_ok "a_limit_is_cleaned_by_the_fallback" "no limit notice on the pill: $(js pill 'return document.body.innerText.slice(0, 300)')"
  elif ! shot pill limit-with-fallback || ! until_n 30 fallback_cleaned 2; then
    not_ok "a_limit_is_cleaned_by_the_fallback" "not two done dictations with the fallback's words: $(sql "SELECT group_concat(state || ': ' || text, ' | ') FROM dictations")"
  elif ! requests_are 1 2; then
    not_ok "a_limit_is_cleaned_by_the_fallback" "the stand-in counted: $(rig_get /rig/requests)"
  else
    ok "a_limit_is_cleaned_by_the_fallback"
  fi
}

# AC-3: with no fallback the raw words are pasted, and the pill's notice says the limit is reached
# and where to set a fallback.
a_limit_without_fallback_says_so() {
  if ! until_n 90 raw_pasted; then
    not_ok "a_limit_without_fallback_says_so" "no done dictation with the raw words: $(sql "SELECT group_concat(state || ': ' || text, ' | ') FROM dictations")"
  elif ! until_n 30 limit_card "Pasted without cleanup. Open to add a fallback."; then
    not_ok "a_limit_without_fallback_says_so" "no limit notice on the pill: $(js pill 'return document.body.innerText.slice(0, 300)')"
  else
    shot pill limit-without-fallback
    ok "a_limit_without_fallback_says_so"
  fi
}

# --- Issue 1179: a long dictation is laid out in paragraphs -----------------------------------
#
# The `paragraphs` start: one timed press of PARAGRAPHS_SAID; the cleanup stand-in answers with
# PARAGRAPHS_BLOCK, one line of 63 words, as the cleanup models answer a long dictation. The app
# lays it out (crates/hyperme-core/src/tone.rs, `paragraphs`): the text pasted, and kept in
# History, is PARAGRAPHS_LAID, with a blank line before "Also" and the words and marks unchanged.
# shellcheck disable=SC2034 # the speech stand-in's words (scripts/rig-e2e.sh)
PARAGRAPHS_SAID="the launch review went well and the team agreed on the date also the budget is open"
PARAGRAPHS_ONE="The launch review went well and the team agreed on the date. Marketing will send the first emails next Monday, and support has the answers ready for the most common questions about the new plans and prices."
PARAGRAPHS_TWO="Also, the budget for the second half is still open. Finance asked for the final numbers by Friday, so please send yours before Thursday at noon."
# shellcheck disable=SC2034 # the cleanup stand-in's scripted answer (scripts/rig-e2e.sh)
PARAGRAPHS_BLOCK="$PARAGRAPHS_ONE $PARAGRAPHS_TWO"
PARAGRAPHS_LAID="$PARAGRAPHS_ONE

$PARAGRAPHS_TWO"
newest_done_text() { sql "SELECT text FROM dictations WHERE state = 'done' ORDER BY id DESC LIMIT 1"; }
laid_out() { [ "$(newest_done_text)" = "$PARAGRAPHS_LAID" ]; }

# AC-6: the press's dictation is done, and its text is the stand-in's block in two paragraphs.
a_long_dictation_is_pasted_in_paragraphs() {
  local why=""
  if ! until_n 90 laid_out; then
    why="the newest done dictation (app '$(sql "SELECT app FROM dictations ORDER BY id DESC LIMIT 1")') says '$(newest_done_text)', not the block in two paragraphs"
  fi
  report a_long_dictation_is_pasted_in_paragraphs "$why"
}

# --- Issue 1233: the maximum length and its countdown -------------------------------------------

# AC-7: the start's first config had 120 s as 0.3.2 wrote it; the app raised it as it started.
an_old_length_limit_is_raised() {
  local got
  got=$(grep '^max_length_s' "${data_dir:-$work/data}/config.toml" 2> /dev/null)
  if [ "$got" = "max_length_s = 300" ]; then
    report an_old_length_limit_is_raised ""
  else
    report an_old_length_limit_is_raised "config.toml says '$got'"
  fi
}

# pill_watch: the pill's page keeps each look it draws: its kind, its label, the width of its
# window, and whether the voice bars show beside a label.
pill_watch() {
  js pill "if (!window.__looks) {
      window.__looks = [];
      const pill = document.getElementById('pill');
      const look = () => {
        const kind = pill.className.replace(/svelte-\\S+|pill/g, '').trim();
        const label = pill.querySelector('.label').textContent;
        const bars = getComputedStyle(pill.querySelector('canvas')).display !== 'none';
        const next = JSON.stringify({kind, label, width: window.innerWidth, bars});
        if (window.__looks.at(-1) !== next) window.__looks.push(next);
      };
      new MutationObserver(look).observe(pill, {subtree: true, childList: true, characterData: true, attributes: true});
    }
    return true" > /dev/null
}
pill_looks() { js pill "return (window.__looks || []).map(l => JSON.parse(l))"; }
counted_to() { pill_looks | jq -e --arg l "$1" 'any(.[]; .label == $l)' > /dev/null 2>&1; }
# countdown_verdict <looks> <recording or locked>: 0:10 to 0:01 once each and in order, in that
# kind of pill (locked is hands-free, with its ✕ and ✓), without its bars, at the width the pill recorded at, and gone from the pill after them.
countdown_verdict() {
  echo "$1" | jq -e --arg kind "$2" '
    [.[] | select(.label | test("^0:[0-9]{2}$"))] as $count
    | ([.[] | select(.kind == $kind and .label == "" and .bars)] | last) as $before
    | [$count[].label] == ["0:10","0:09","0:08","0:07","0:06","0:05","0:04","0:03","0:02","0:01"]
      and (last | .label | test("^0:[0-9]{2}$") | not)
      and all($count[]; .kind == $kind and (.bars | not) and .width == $before.width)
  ' > /dev/null 2>&1
}
# insert_times: one line per dictation, `<outcome> <ms the insert step took>`. A dictation is
# `copied` when a panel of HyperMe's is key or, once one of its fields was used, the main thread did
# not say within 250 ms (runtime.rs, PANEL_KEY_WAIT): 250 or more is the second, a few ms the first.
insert_times() {
  sql "SELECT t.outcome || ' ' || (s.duration_us / 1000) FROM trace t
       JOIN span s ON s.trace_id = t.id AND s.name = 'insert' ORDER BY t.id"
}
inserts_kept() { [ "$(insert_times | grep -c .)" -ge "$1" ]; }
# insert_verdict <n> [ms]: #1266 AC-5: the start's nth dictation was pasted, by its trace; a missing
# trace fails too, and so does an insert of that many ms or more.
insert_verdict() {
  local got
  got=$(insert_times | sed -n "$1p")
  case "$got" in
    "pasted "*)
      if [ -n "${2:-}" ] && [ "${got#pasted }" -ge "$2" ]; then
        echo "dictation $1 was pasted only after ${got#pasted } ms, not under $2"
        return 1
      fi
      ;;
    "") echo "dictation $1 left no trace of its insert"; return 1 ;;
    *) echo "dictation $1 ended '$got' (outcome and ms), not pasted"; return 1 ;;
  esac
}
# counts_down <test> <kind> <shot> <dictations done after it>
counts_down() {
  local why="" looks done_after=$4
  pill_watch
  if ! until_n 90 counted_to "0:05"; then
    why="the pill never said 0:05"
  else
    shot pill "$3"
  fi
  if [ -z "$why" ] && ! until_n 30 counted_to "0:01"; then why="the pill never said 0:01"; fi
  # shellcheck disable=SC2329 # called through until_n
  limit_done() { [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done'")" = "$done_after" ]; }
  if [ -z "$why" ] && ! until_n 30 limit_done; then
    why="not $done_after done: $(sql "SELECT group_concat(state) FROM dictations")"
  fi
  # shellcheck disable=SC2329 # called through until_n
  count_gone() { pill_looks | jq -e 'last | .label | test("^0:[0-9]{2}$") | not' > /dev/null 2>&1; }
  if [ -z "$why" ] && ! until_n 10 count_gone; then why="the seconds stay on the pill after the dictation"; fi
  looks=$(pill_looks)
  if [ -z "$why" ] && ! countdown_verdict "$looks" "$2"; then why="the countdown is not as asked"; fi
  until_n 10 inserts_kept "$done_after" || true
  say "#   inserts, outcome and ms: $(insert_times | command paste -sd ',' -)"
  if [ -z "$why" ]; then why=$(insert_verdict "$done_after") || true; fi
  mkdir -p "$work/panel"
  cp "$work/perf.log" "$work/panel/$1-perf.log" 2> /dev/null
  # The next test sees only its own dictation.
  js pill "window.__looks = []; return true" > /dev/null
  report "$1" "${why:+$why; what the pill showed: $looks}"
}
# AC-2, AC-3: the press is held past the limit; the pill counts down, and the words are written.
# The morning card rises at start, and a dictation leaves a card on the panel (issue 561), so the
# pill would never show: it is dismissed first, as a user would. The press comes 20 s after start.
a_dictation_at_its_limit_counts_down() {
  if until_n 10 page_has pill "Good morning"; then clear_pill; fi
  counts_down a_dictation_at_its_limit_counts_down recording countdown 1
}
# The same hands-free, 30 s after the first ended: the pill keeps its hands-free look.
a_hands_free_dictation_counts_down() {
  counts_down a_hands_free_dictation_counts_down locked countdown-hands-free 2
}

# --- Issue 1481: speech stops reading in the middle of a dictation --------------------------------
# A Mac's loopback buffers take 11.6 s of sound before a send waits (554 KB, measured on
# 25 December 2026), and the app gives a send up after 10 s more: 16 and 18 s fall between.

# speech_stall <on|off>: the rig's speech stall (rig.rs `SPEECH_STALL`); fails when the rig did not
# take it.
speech_stall() {
  [ "$(rig_post "/rig/speech-stall/$1" | jq -r '.speech_stalls | tostring' 2> /dev/null)" = "$([ "$1" = on ] && echo true || echo false)" ]
}
# hold <ms>: a press of the dictation key held that long.
hold() { [ "$(rig_post "/rig/press/$1" | jq -r '.sent // empty' 2> /dev/null)" = press ]; }
# The pill says recording only with Hyper hidden: otherwise Hyper draws it (pill.rs,
# change_with).
pill_kind_is() { [ "$(pill_view_now | jq -r '.ok.kind // empty' 2> /dev/null)" = "$1" ]; }
# pill_left_recording: the app answered, and the pill no longer says recording.
pill_left_recording() { pill_view_now | jq -e 'has("ok") and .ok.kind != "recording"' > /dev/null 2>&1; }
# pill_over: the app answered, and the pill no longer records or works. A pill at rest has no view
# (`{"ok":null}`), as right after Esc, which pill_settled never takes as an answer.
pill_over() {
  pill_view_now | jq -e 'has("ok") and (.ok.kind | IN("recording", "locked", "working") | not)' > /dev/null 2>&1
}
# stalled_verdict <seconds asked> <seconds until the pill left recording> <audio bytes kept>
# <message>: recording ended when asked, the audio kept lasts as long (48000 bytes a second), and
# the connection was given up on as stalled, so the send did wait. Says each fault.
stalled_verdict() {
  local bad=0
  if [ "$2" -gt $(($1 + 3)) ]; then echo "recording ended after $2 s, not $1"; bad=1; fi
  if [ "${3:-0}" -lt $((($1 - 1) * 48000)) ] || [ "${3:-0}" -gt $((($1 + 2) * 48000)) ]; then
    echo "$((${3:-0} / 48000)) s of audio kept, not $1"
    bad=1
  fi
  case "$4" in *"nothing more went through"*) ;; *) echo "it failed with '$4', not as a stalled connection"; bad=1 ;; esac
  return "$bad"
}
# stalled_ends <hold in ms> <the second recording must end at>: one dictation under the stall, its
# id left in $stalled. Prints why and fails when it did not end as a dropped connection does.
stalled_ends() {
  local was began took
  clear_pill
  was=$(newest_failed)
  if ! speech_stall on; then echo "the rig took no speech stall"; return 1; fi
  began=$(date +%s)
  if ! hold "$1"; then echo "the rig sent no press"; return 1; fi
  if ! until_n 5 pill_kind_is recording; then echo "the pill never said recording: $(pill_view_now)"; return 1; fi
  if ! until_n 30 pill_left_recording; then echo "the pill still says recording"; return 1; fi
  took=$(($(date +%s) - began))
  if ! until_n 30 newer_failed "${was:-0}"; then echo "no failed dictation was kept"; return 1; fi
  stalled=$(newest_failed)
  stalled_verdict "$2" "$took" "$(sql "SELECT audio_bytes FROM dictations WHERE id = $stalled")" \
    "$(sql "SELECT message FROM dictations WHERE id = $stalled")"
}
# AC-1, AC-2: the key goes up at 16 s, when the buffers are full and a send waits. Then speech reads
# again, and Retry gives that dictation's words.
a_stalled_dictation_ends_at_the_release() {
  local t=a_stalled_dictation_ends_at_the_release why=""
  if until_n 10 page_has pill "Good morning"; then clear_pill; fi
  # Not in a subshell: it leaves the dictation's id in $stalled.
  stalled_ends 16000 16 > "$work/stalled.txt" || why=$(cat "$work/stalled.txt")
  speech_stall off > /dev/null
  if [ -z "$why" ]; then
    invoke stall_retry home_retry "{\"id\":$stalled}"
    answer stall_retry > /dev/null
    until_n 60 dictation_done "$stalled" \
      || why="after Retry dictation $stalled is '$(dictation_state "$stalled")', not done"
  fi
  until_n 20 pill_over
  report "$t" "$why"
}
# AC-1: the key stays down past the limit of 18 s, which ends the recording.
a_stalled_dictation_ends_at_its_limit() {
  local why=""
  stalled_ends 30000 18 > "$work/stalled.txt" || why=$(cat "$work/stalled.txt")
  speech_stall off > /dev/null
  # The key goes up at 30 s, before the next test's press.
  sleep 12
  report a_stalled_dictation_ends_at_its_limit "$why"
}
# AC-1, AC-2: Esc at about 15 s, with the key still down: gone within 3 s, and nothing kept.
esc_ends_a_stalled_dictation() {
  local why="" was
  clear_pill
  was=$(sql "SELECT count(*) FROM dictations")
  if ! speech_stall on; then
    why="the rig took no speech stall"
  elif ! hold 19500; then
    why="the rig sent no press"
  elif ! until_n 5 pill_kind_is recording; then
    why="the pill never said recording: $(pill_view_now)"
  else
    sleep 14
    invoke stall_esc pill_hands_free '{"stop":false}'
    if ! until_n 3 pill_over; then
      why="3 s after Esc the pill still says '$(pill_text)'"
    elif [ "$(sql "SELECT count(*) FROM dictations")" != "$was" ]; then
      why="Esc kept the dictation"
    fi
  fi
  speech_stall off > /dev/null
  # The key goes up at 19.5 s, before the next test's press.
  sleep 6
  report esc_ends_a_stalled_dictation "$why"
}

# --- Issue 1485: the recording loop is held while sound and keys wait ----------------------------
# The rig holds it inside a block's write to History (`POST /rig/hold-loop/<ms>`), from 1 to 3 s
# into the recording: the speech session opens on the same task, and must be open by then. Without
# the fix a queue of 1,024 blocks, 20.5 s of sound, is full before the key goes up at 25 s.

# held_loop_verdict <seconds of sound> <state> <audio bytes kept>: the dictation was written, with
# all the sound up to its end and none after it (48000 bytes a second). Says each fault.
held_loop_verdict() {
  local bad=0
  if [ "$2" != "done" ]; then echo "the dictation is '$2', not done"; bad=1; fi
  if [ "${3:-0}" -lt $((($1 - 1) * 48000)) ] || [ "${3:-0}" -gt $((($1 + 2) * 48000)) ]; then
    echo "$((${3:-0} / 48000)) s of sound kept, not $1"
    bad=1
  fi
  return "$bad"
}
# newest_dictation: the id of the newest dictation; 0 when none.
newest_dictation() { sql "SELECT coalesce(max(id), 0) FROM dictations"; }
# held_loop <ms the loop is held> <ms the key is held> <seconds of sound to keep>: prints why not.
held_loop() {
  local was id
  clear_pill
  was=$(newest_dictation)
  if ! hold "$2"; then echo "the rig sent no press"; return 1; fi
  if ! until_n 5 pill_kind_is recording; then echo "the pill never said recording: $(pill_view_now)"; return 1; fi
  sleep 1.5
  id=$(newest_dictation)
  if [ "$id" = "$was" ]; then echo "no dictation was begun"; return 1; fi
  if [ "$(rig_post "/rig/hold-loop/$1" | jq -r '.hold_loop_ms // empty' 2> /dev/null)" != "$1" ]; then
    echo "the rig took no hold of the loop"
    return 1
  fi
  until_n 60 dictation_done "$id" || true
  held_loop_verdict "$3" "$(dictation_state "$id")" "$(sql "SELECT audio_bytes FROM dictations WHERE id = $id")"
}
# AC-2: a limit of 18 s passes while the loop is held for 21 s: all is kept, 22 to 24 s.
a_held_loop_keeps_the_sound_at_the_limit() {
  local why
  why=$(held_loop 21000 30000 23)
  # The key goes up at 30 s, before the next test's press.
  sleep 10
  report a_held_loop_keeps_the_sound_at_the_limit "$why"
}
# AC-1: the key goes up at 25 s while the loop is held for 25 s: it ends there, not at the limit.
a_held_loop_keeps_the_release() {
  local why
  why=$(held_loop 25000 25000 25)
  report a_held_loop_keeps_the_release "$why"
}

# --- Issue 1511: a Retry on a network that only trickles ----------------------------------------
# Speech reads 100 ms of sound, then rests 1 s. Measured on a Mac on 25 December 2026, the two ends
# hold some 21 s of a Retry's sound not read yet, and a waiting piece goes out in 5.5 s at most,
# under the 10 s that make a connection stalled (rig.rs `paced`). So the other 39 of a dictation of
# 60 s need about 390 s, while the Retry has 75 s and twice its length: 195.

# speech_pace <ms>: speech rests that long after each 100 ms of sound (rig.rs `SPEECH_PACE`).
speech_pace() {
  [ "$(rig_post "/rig/speech-pace/$1" | jq -r '.speech_pace_ms | tostring' 2> /dev/null)" = "$1" ]
}
# hear_retries: the pill's page keeps what Home is told of its Retries from now on. A Retry that
# fails leaves its row in History as it was, so the event alone says how it ended.
hear_retries() {
  js pill "window.__rigRetries = []; window.__TAURI__.event.listen('home://retry', (e) => window.__rigRetries.push(e.payload)); return true" > /dev/null
  sleep 0.5
}
# retry_failure <id>: why the last failed Retry of that dictation failed; empty when none did.
retry_failure() {
  js pill "return window.__rigRetries || []" \
    | jq -r --argjson id "$1" '[.[] | select(.id == $id and .state == "failed")] | last | .message // empty' 2> /dev/null
}
# retry_taken <id>: Home's Retry of that dictation was accepted; it is refused while the pill of
# the last one is still up.
retry_taken() {
  invoke retry_taken home_retry "{\"id\":$1}"
  answer retry_taken | jq -e 'has("ok")' > /dev/null 2>&1
}
# trickled_verdict <audio bytes before> <after> <seconds the Retry took> <message>: it ended for
# being slow, at 75 s and twice its sound (48000 bytes a second), with all of it kept. Says each
# fault.
trickled_verdict() {
  local bad=0 limit=$((75 + 2 * ${1:-0} / 48000))
  if [ "${1:-0}" -lt $((58 * 48000)) ]; then echo "$((${1:-0} / 48000)) s of sound to retry, not 60"; bad=1; fi
  if [ "${2:-0}" != "${1:-0}" ]; then echo "${2:-0} bytes of sound kept, not ${1:-0}"; bad=1; fi
  if [ "$3" -lt $((limit - 2)) ] || [ "$3" -gt $((limit + 10)) ]; then
    echo "the Retry ended after $3 s, not $limit"
    bad=1
  fi
  case "$4" in *"too slow for the audio"*) ;; *) echo "it failed with '$4', not as too slow"; bad=1 ;; esac
  return "$bad"
}
# A dictation of 60 s fails with its sound kept; its Retry trickles and ends by
# itself; the next Retry, with speech at full speed, writes it.
a_trickling_retry_ends_at_its_limit() {
  local t=a_trickling_retry_ends_at_its_limit why="" was id kept began took said=""
  clear_pill
  was=$(newest_failed)
  if ! speech_fault on; then
    why="the rig took no speech fault"
  elif ! hold 60000; then
    why="the rig sent no press"
  elif ! until_n 90 newer_failed "${was:-0}"; then
    why="no failed dictation was kept"
  fi
  speech_fault off > /dev/null
  if [ -z "$why" ]; then
    id=$(newest_failed)
    kept=$(sql "SELECT audio_bytes FROM dictations WHERE id = $id")
    hear_retries
    if ! speech_pace 1000; then
      why="the rig took no pace"
    elif ! until_n 20 retry_taken "$id"; then
      why="Home's Retry was refused"
    else
      began=$(date +%s)
      # Past the limit, and before all the sound could be through.
      while [ -z "$said" ] && [ $(($(date +%s) - began)) -lt 230 ]; do
        sleep 1
        said=$(retry_failure "$id")
      done
      took=$(($(date +%s) - began))
      why=$(trickled_verdict "$kept" "$(sql "SELECT audio_bytes FROM dictations WHERE id = $id")" \
        "$took" "$said") || true
    fi
  fi
  speech_pace 0 > /dev/null
  if [ -z "$why" ]; then
    if ! until_n 20 retry_taken "$id"; then
      why="the second Retry was refused"
    elif ! until_n 60 dictation_done "$id"; then
      why="after the second Retry dictation $id is '$(dictation_state "$id")', not done"
    fi
  fi
  until_n 20 pill_over
  report "$t" "$why"
}

# Issue 1021, AC-5: the scripted press dictates "Kyper, add buy oat milk to my list" through the
# speech stand-in, and the router takes it as a command: its `router` span is in the trace store
# (written only in the command stages, crates/hyperme-core/src/commands/stages.rs; a command never
# hands its words back to paste, spec 27 R-23). The speech session the stand-in saw asked for
# `multi`, sent no word list, and (issue 1025, AC-1 and AC-5) expected English and Spanish.
# --- Spec 1037, AC-6c: Automatic names the Commands model in Privacy ----------------------------

# The scored stand-in that start `auto` adds (automatic_config): a provider that needs a key,
# with a joined command score, as a hand-added provider file holds one (R-13).
scored=rig-scored
scored_name="Rig scored commands"
scored_model=rig-scored
# Its second model, unscored, which Settings' Test is asked to check (R-16): Automatic never
# shows it.
scored_pick=rig-scored-pick
# automatic_config <config.toml> [port]: the rig's first config made Automatic for commands. Its
# [models.commands] goes (R-11), the default model is the cleanup stand-in's (so every task still
# reaches a stand-in and a restart takes the config, rig.rs `ports_in`), and the scored stand-in
# joins on a loopback port of its own (AC-10: a Commands host that is not cleanup's), which the
# restarted app serves (rig.rs `other_ports`): <port>, or a free one. Fails when the config names
# no cleanup stand-in or no port is free.
automatic_config() {
  local file=$1 port=${2:-} endpoint
  grep -Eq '^endpoint = "http://127\.0\.0\.1:[0-9]+/v1"' "$file" || return 1
  [ -n "$port" ] || port=$(free_port) || return 1
  endpoint="endpoint = \"http://127.0.0.1:$port/v1\""
  awk '
    /^\[/ { drop = ($0 == "[models.commands]"); dflt = ($0 == "[models.default]") }
    drop { next }
    dflt && /^provider = / { print "provider = \"rig-cleanup\""; next }
    dflt && /^model = / { print "model = \"rig\""; next }
    dflt && /^reasoning = / { next }
    { print }' "$file" > "$file.new" || return 1
  cat >> "$file.new" << EOF

# Spec 1037, AC-6c (scripts/rig-e2e-lib.sh, automatic_config): a scored stand-in that needs a key.
[providers.$scored]
name = "$scored_name"
protocol = "openai-chat"
$endpoint
roles = ["cleanup", "tasks"]

[[providers.$scored.models]]
id = "$scored_model"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0
reasoning = ["off"]

[[providers.$scored.models.commands]]
split = "joined"
reasoning = "off"
answers = 10
right = 9
p50_ms = 300
p90_ms = 500
usd_per_command = 0.0
measured = "2026-12-18"
source = "docs/results/2026-12-18-command-split.md"

[[providers.$scored.models]]
id = "$scored_pick"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0
reasoning = ["off"]
EOF
  mv "$file.new" "$file"
}
# agent_config <config.toml>: the rig's first config with what the agent needs before it may run
# (spec 922, R-2, R-7, R-18): the Commands model with a measured score, since only such a one is
# offered the door, and in [models.agent] a model the catalogue marks as fit, on the same stand-in.
# Nothing HyperMe ships sets the mark: the catalogue marks no model. A person can write it by hand
# in their own config.toml, as this does. The switch is left as it ships, off. Fails when the
# config has not the rig's own Commands model.
agent_config() {
  local file=$1
  awk '
    /^\[/ { commands = ($0 == "[models.commands]") }
    commands && /^reasoning = / { next }
    { print }
    commands && /^model = "rig-commands"$/ { print "reasoning = \"off\""; picked = 1 }
    $0 == "id = \"rig-commands\"" { mine = 1 }
    mine && /^tools = true$/ {
      print "price_input_per_million_usd = 0\nprice_output_per_million_usd = 0\nreasoning = [\"off\"]\n"
      print "[[providers.rig-cleanup.models.commands]]\nsplit = \"joined\"\nreasoning = \"off\""
      print "answers = 10\nright = 9\np50_ms = 300\np90_ms = 500\nusd_per_command = 0.0"
      print "measured = \"2026-12-18\"\nsource = \"docs/results/2026-12-18-command-split.md\""
      mine = 0; scored = 1
    }
    END { exit !(picked && scored) }' "$file" > "$file.new" || return 1
  cat >> "$file.new" << 'EOF'

# Spec 922 (scripts/rig-e2e-lib.sh, agent_config): a stand-in that may run the agent.
[[providers.rig-cleanup.models]]
id = "rig-agent"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0
reasoning = ["off"]

[[providers.rig-cleanup.models.agent]]
reasoning = "off"
measured = "2026-12-25"
source = "scripts/rig-e2e-lib.sh"

[models.agent]
provider = "rig-cleanup"
model = "rig-agent"
reasoning = "off"
EOF
  mv "$file.new" "$file"
}
# free_port: a loopback port nothing listens on now, for automatic_config.
free_port() {
  python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}
# #1146 (the owner's sitting, 20 December 2026): in Settings → Language model, a provider picked
# without a key, its key pasted and "Save and test" pressed: the page stays on that provider the
# whole time (no flip to the one in use and back), the green "Works · answered in … ms" line stays
# after the provider becomes active, and that line is the same element throughout. In `keysave`,
# whose scored stand-in has no key until this test; it ends with cleanup back on the rig's own.
language_tab() { # <provider name>: clicks its tab on the Language model page
  js home "const b = [...document.querySelectorAll('#language .providers button.prov')]
    .find(x => x.textContent.includes($(jq -n --arg n "$1" '$n'))); if (b) b.click(); return !!b"
}
key_input_shown() {
  [ "$(js home "return !!document.querySelector('#language input[aria-label=' + JSON.stringify($(jq -n --arg n "$scored_name key" '$n')) + ']')")" = true ]
}
scored_active_for_cleanup() {
  [ "$(js home "const m = document.querySelector('#language button.model[aria-checked=true]');
    return !!m && m.textContent.includes('Active') && m.textContent.includes($(jq -n --arg n "$scored_model" '$n'))")" = true ]
}
a_saved_key_keeps_its_works_line() {
  local log line same why=""
  open_home home
  if ! until_n 10 settings_place language "!!document.querySelector('#language .providers')"; then
    why="Settings → Language model shows no provider tabs"
  elif [ "$(language_tab "$scored_name")" != true ]; then
    why="the Language model page has no $scored_name tab"
  elif ! until_n 10 key_input_shown; then
    why="picking $scored_name showed no key box"
  fi
  if [ -z "$why" ]; then
    # Every state the page passes through, as "<the selected tab>|<the key's state line>", and
    # the line's element, to tell a flip or a remount from a plain update.
    js home "const sec = document.querySelector('#language');
      const tab = () => sec.querySelector('.providers [aria-selected=true]')?.textContent.trim() ?? '';
      const line = () => document.getElementById('role-state-cleanup')?.textContent ?? '';
      window.__keyLog = []; window.__keyLine = document.getElementById('role-state-cleanup');
      const note = () => { const v = tab() + '|' + line(); if (window.__keyLog.at(-1) !== v) window.__keyLog.push(v); };
      window.__keyObs?.disconnect();
      window.__keyObs = new MutationObserver(note);
      window.__keyObs.observe(sec, {subtree: true, childList: true, characterData: true, attributes: true});
      note();
      const i = sec.querySelector('input[type=password]');
      i.value = 'rig-test-key'; i.dispatchEvent(new Event('input', {bubbles: true}));
      [...sec.querySelectorAll('button.main')].find(b => b.textContent.includes('Save and test')).click();
      return true" > /dev/null
    if ! until_n 20 scored_active_for_cleanup; then
      why="after Save and test, $scored_model never became the Active model"
    else
      sleep 1
      log=$(js home "window.__keyObs.disconnect(); return window.__keyLog")
      line=$(js home "return document.getElementById('role-state-cleanup')?.textContent ?? null" | jq -r '. // empty')
      same=$(js home "return window.__keyLine === document.getElementById('role-state-cleanup')")
      if echo "$log" | jq -e --arg n "$scored_name" 'any(.[]; (split("|")[0] | contains($n)) | not)' > /dev/null; then
        why="the page left $scored_name while saving: $log"
      elif [ "${line#Works · answered in }" = "$line" ]; then
        why="after the key was saved the line read '$line', not 'Works · answered in … ms' (states: $log)"
      elif [ "$same" != true ]; then
        why="the state line was drawn again while saving (states: $log)"
      else
        shot home language-key-saved
      fi
    fi
  fi
  invoke back provider_choose "{\"role\":\"cleanup\",\"provider\":\"rig-cleanup\",\"model\":\"rig\"}"
  answer back > /dev/null
  gone_home
  report a_saved_key_keeps_its_works_line "$why"
}

# The Privacy row for voice commands, as the page shows it: "<provider> | <its small line>".
commands_row() {
  js home "const r = [...document.querySelectorAll('#privacy .row .what')]
      .find(w => (w.querySelector('small') || {}).textContent?.startsWith('Voice commands'));
    return r ? r.firstChild.textContent.trim() + ' | ' + r.querySelector('small').textContent : null" \
    | jq -r '. // empty' 2> /dev/null
}
commands_row_is() { [ "$(commands_row)" = "$1" ]; }
# privacy_lists <row>: Settings opened at Privacy, in a Home opened afresh (Settings reads its
# view when it opens), lists <row> for voice commands within 10 s. Prints what it read.
privacy_lists() {
  open_home home
  until_n 10 privacy_selects
  until_n 10 commands_row_is "$1"
  local code=$?
  commands_row
  gone_home
  return $code
}
# AC-6c, in the running app: under Automatic (no [models.commands]), with the scored stand-in's
# provider keyless Privacy lists the default model's provider for voice commands, as today; once
# Settings saves a key for it (key_set, as its key field does; a test value, in the rig's
# in-memory keychain), Privacy lists the scored stand-in.
privacy_names_the_automatic_commands_provider() {
  local without="Rig cleanup | Voice commands · rig" with="$scored_name | Voice commands · $scored_model"
  local read_without read_with saved why=""
  if ! read_without=$(privacy_lists "$without"); then
    why="without its key, Privacy listed '${read_without:-no commands row}', not '$without'"
  fi
  invoke key key_set "{\"role\":\"commands\",\"key\":\"rig-test-key\",\"provider\":\"$scored\"}"
  saved=$(answer key)
  if [ "$(echo "$saved" | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
    why="${why:+$why; }saving its key answered $saved"
  elif ! read_with=$(privacy_lists "$with"); then
    why="${why:+$why; }with its key, Privacy listed '${read_with:-no commands row}', not '$with'"
  fi
  if [ -z "$why" ]; then
    ok privacy_names_the_automatic_commands_provider
  else
    not_ok privacy_names_the_automatic_commands_provider "$why"
  fi
}

# Spec 1037 R-16, AC-12: the Commands row's Test checks the model it is asked about, not the one
# Automatic shows. With the scored stand-in's key saved (again, so the test stands alone), Test on
# its other model answers ok; the stand-in counts one more request for that model and none for
# the shown one. Its scripted just_dictation call (scripts/rig-e2e.sh, `auto`) is the tool call
# Test asks for.
a_commands_test_checks_the_model_picked() {
  local saved tested pick_before pick_after shown_before shown_after why=""
  invoke key key_set "{\"role\":\"commands\",\"key\":\"rig-test-key\",\"provider\":\"$scored\"}"
  saved=$(answer key)
  pick_before=$(rig_count /rig/requests "$scored_pick")
  shown_before=$(rig_count /rig/requests "$scored_model")
  invoke test key_test "{\"role\":\"commands\",\"provider\":\"$scored\",\"model\":\"$scored_pick\"}"
  tested=$(answer test)
  pick_after=$(rig_count /rig/requests "$scored_pick")
  shown_after=$(rig_count /rig/requests "$scored_model")
  if [ "$(echo "$saved" | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
    why="saving its key answered $saved"
  elif [ "$(echo "$tested" | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
    why="Test answered $tested"
  elif ! is_number "$pick_before" || ! is_number "$pick_after" || ! is_number "$shown_before" || ! is_number "$shown_after"; then
    why="the stand-in's request count was not read ($scored_pick: ${pick_before:-?} to ${pick_after:-?}; $scored_model: ${shown_before:-?} to ${shown_after:-?})"
  elif [ "$pick_after" -le "$pick_before" ] || [ "$shown_after" -ne "$shown_before" ]; then
    why="Test reached $scored_pick $((pick_after - pick_before)) time(s) and the shown $scored_model $((shown_after - shown_before)) time(s); want 1 or more and 0"
  fi
  if [ -z "$why" ]; then
    ok a_commands_test_checks_the_model_picked
  else
    not_ok a_commands_test_checks_the_model_picked "$why"
  fi
}

# The Advanced row's state, as the page shows it: "<its line>|<the menu's value>", read only once
# its line names <model> (a pick shows "<provider> <model>").
advanced_row() {
  js home "const r = document.querySelector('#commands-model');
    return r ? r.querySelector('#commands-model-line').textContent + '|' + r.querySelector('select').value : null" \
    | jq -r '. // empty' 2> /dev/null
}
advanced_row_names() { case "$(advanced_row)" in *"$1"*) return 0 ;; esac; return 1; }
# advanced_pick <value>: picks a menu entry as a person does ("" is Automatic).
advanced_pick() {
  js home "const s = document.querySelector('#commands-model select'); s.value = $(jq -n --arg v "$1" '$v');
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
}
# The start's own config: `auto` writes to its data folder (data_dir), not main's (review).
commands_config() { echo "${data_dir:-$work/data}/config.toml"; }
commands_section_in_config() { grep -q '^\[models.commands\]$' "$(commands_config)" 2> /dev/null; }
picked_in_config() {
  sed -n '/^\[models.commands\]$/,/^\[/p' "$(commands_config)" 2> /dev/null | grep -q "^model = \"$scored_pick\"$"
}
no_commands_section() { ! commands_section_in_config; }
# Spec 1037 AC-13 (R-10, R-11, R-14, R-16): with the scored stand-in's key saved, Advanced shows
# "Voice commands model" with "Automatic: <its provider> <its model>, the most accurate …";
# picking the other model writes [models.commands] with it, and Test then reaches that model, the
# one shown; picking Automatic removes the section. The Voice commands page has no model menu,
# only the line that sends to Advanced.
the_commands_model_is_set_under_advanced() {
  local saved before after why=""
  invoke key key_set "{\"role\":\"commands\",\"key\":\"rig-test-key\",\"provider\":\"$scored\"}"
  saved=$(answer key)
  open_home home
  if [ "$(echo "$saved" | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
    why="saving its key answered $saved"
  elif ! until_n 10 settings_place advanced "!!document.querySelector('#commands-model')"; then
    why="Advanced has no Voice commands model row"
  elif ! until_n 10 advanced_row_names "Automatic: $scored_name $scored_model, the most accurate"; then
    why="the row read '$(advanced_row)', not Automatic on $scored_name $scored_model"
  fi
  if [ -z "$why" ]; then
    shot home advanced-commands-automatic
    advanced_pick "$scored	$scored_pick"
    if ! until_n 10 picked_in_config; then
      why="picking $scored_pick left [models.commands] as: $(sed -n '/^\[models.commands\]$/,/^\[/p' "$(commands_config)" 2> /dev/null | tr '\n' ' ')"
    elif ! until_n 10 advanced_row_names "$scored_name $scored_pick|$scored	$scored_pick"; then
      why="after the pick the row read '$(advanced_row)'"
    fi
  fi
  if [ -z "$why" ]; then
    before=$(rig_count /rig/requests "$scored_pick")
    js home "document.querySelector('#commands-model button').click(); return true" > /dev/null
    until_n 15 page_has home "Works · answered in"
    after=$(rig_count /rig/requests "$scored_pick")
    if ! is_number "$before" || ! is_number "$after" || [ "$after" -le "$before" ]; then
      why="Test reached the shown $scored_pick ${before:-?} to ${after:-?} times; state '$(js home "return document.querySelector('#commands-model-state')?.textContent")'"
    fi
  fi
  if [ -z "$why" ]; then
    if ! until_n 10 settings_place commands "!!document.querySelector('#commands-model-here')"; then
      why="the Voice commands page has no line pointing to Advanced"
    elif [ "$(js home "return !!document.querySelector('#commands .models')")" != false ]; then
      why="the Voice commands page still shows a model menu"
    fi
  fi
  if [ -z "$why" ]; then
    until_n 10 settings_place advanced "!!document.querySelector('#commands-model select')" > /dev/null
    advanced_pick ""
    until_n 10 no_commands_section || why="picking Automatic left [models.commands] in the config"
  fi
  gone_home
  if [ -z "$why" ]; then
    ok the_commands_model_is_set_under_advanced
  else
    not_ok the_commands_model_is_set_under_advanced "$why"
  fi
}

# #1086 (the owner, "Sí, con botón"): a command typed after the name in the quick sheet, with
# the Commands model's provider keyless, shows "Commands have no key" with Open Settings; the
# button opens Home at Settings → Voice commands, on the key box of that provider. The pick is
# made while the app runs, as a hand-edited config would make it: `[models.commands]` on the
# scored stand-in, whose key is never saved, then the providers built again through Settings'
# own write (the cleanup deadline saved at its value), as at a start (`hold_command_models`).
keyless_pick() {
  local file deadline
  file=$(commands_config)
  [ -f "$file" ] || return 1
  printf '\n[models.commands]\nprovider = "%s"\nmodel = "%s"\n' "$scored" "$scored_model" >> "$file"
  deadline=$(awk '/^\[/ { on = ($0 == "[cleanup]") } on && /^deadline_ms = / { print $3; exit }' "$file")
  invoke pick settings_set "{\"section\":\"cleanup\",\"key\":\"deadline_ms\",\"value\":${deadline:-800}}"
  [ "$(answer pick | jq -r 'has("ok")' 2> /dev/null)" = true ]
}
key_box_shown() {
  [ "$(js home "const p = document.querySelector('#commands');
    return !!p && p.classList.contains('on') && !!p.querySelector('input[aria-label=' + JSON.stringify($(jq -n --arg n "$scored_name key" '$n')) + ']')")" = true ]
}
# --- "Hyper, remember …" (spec 12, AC-12 and AC-14) ---

# known <page>: that page of the start's knowledge folder; nothing when it is not there.
known() { cat "${data_dir:-$work/data}/Knowledge/$1" 2> /dev/null; }
known_has() { known "$1" | grep -qF -- "$2"; }
known_lacks() { ! known_has "$1" "$2"; }
# card_press <label>: the first button of the pill's card with those words in it, whatever key it
# shows beside them, past the half second in which a click is taken for a double click on the card before.
card_press() {
  sleep 1
  [ "$(js pill "const b = [...document.querySelectorAll('button')].find(b => b.textContent.includes($(jq -n --arg t "$1" '$t')) && !b.disabled);
    if (b) b.click(); return !!b")" = true ]
}
# model_requests: how many the stand-in has answered, over every model.
model_requests() { rig_get /rig/requests | jq '[.. | numbers] | add // 0' 2> /dev/null; }
# remember_said <words>: types them, as the ask box does.
remember_said() {
  invoke remember sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$1" '$t')}"
  answer remember > /dev/null
}

# R-1: a folder in that place with other files in it is not HyperMe's: nothing is written there, and
# the card says so. It is moved away at the end, so the next test finds none.
remember_not_in_their_folder() {
  local why="" there folder="${data_dir:-$work/data}/Knowledge"
  if [ -e "$folder" ]; then
    why="the knowledge folder was there before the first remember"
  else
    mkdir -p "$folder" && echo theirs > "$folder/README.md"
    remember_said "Hyper, remember that Alex Example likes tea"
    if ! until_n 15 page_has pill "already has other files in it"; then
      why="the card read: $(pill_text)"
    elif [ "$(js pill "const l = [...document.querySelectorAll('.line')];
      return l.length > 0 && l.every(l => l.scrollWidth <= l.clientWidth)")" != true ]; then
      why="a line of the card is cut: $(pill_text)"
    else
      shot pill remember-not-ours
    fi
    there=$(ls -A "$folder")
    if [ "$there" != README.md ]; then
      why="${why:+$why; }it wrote in their folder: $(echo "$there" | tr '\n' ' ')"
    fi
    mv "$folder" "$work/their-folder"
  fi
  clear_pill
  report remember_not_in_their_folder "$why"
}
# AC-12 and R-25: an unknown name saves nothing before the user picks; the page is then made of the
# kind they say.
remember_unknown_name() {
  local why=""
  remember_said "Hyper, remember that Alex Example likes tea"
  if ! until_n 15 page_has pill "Who or what is"; then
    why="the card read: $(pill_text)"
  elif grep -rqF "likes tea" "${data_dir:-$work/data}/Knowledge" 2> /dev/null; then
    why="it was saved before a pick"
  else
    shot pill remember-asks
    if ! until_n 5 card_press "New page: Alex Example" || ! until_n 10 page_has pill "What is"; then
      why="New page did not ask what it is: $(pill_text)"
    elif ! until_n 5 card_press "A person" || ! until_n 10 known_has "people/Alex Example.md" "- likes tea"; then
      why="no page with the fact after the pick; the card read: $(pill_text)"
    elif ! until_n 5 page_has pill "Remembered"; then
      why="the card did not say it was remembered: $(pill_text)"
    fi
  fi
  clear_pill
  report remember_unknown_name "$why"
}
# AC-12 and R-14: a known name is saved with one model request, the card shows the words, the page
# and Undo, and Undo takes it back, on the card and, with the older fact it replaced (R-13), on the
# Commands page.
remember_a_fact() {
  local why="" before after words="prefers a call" page="people/Alex Example.md"
  # Its own request, by its sentence: the rig keeps every request of the start, and the form that goes
  # with each of them has "prefers a call to email" as an example.
  local asked="Alex Example $words"
  before=$(model_requests)
  remember_said "Hyper, remember that Alex Example prefers a call"
  if ! until_n 15 known_has "$page" "- $words"; then
    why="the fact is not on the page; the card read: $(pill_text)"
  elif ! until_n 5 page_has pill "On: Alex Example" || ! page_has pill "$words"; then
    why="the card does not show the words and the page: $(pill_text)"
  else
    after=$(model_requests)
    if [ "$((${after:-0} - ${before:-0}))" != 1 ]; then
      why="it took $((${after:-0} - ${before:-0})) model requests, not one"
    elif ! rig_get /rig/said | jq -e --arg w "$asked" '[.[][][] | select(contains($w))] | length > 0' > /dev/null 2>&1; then
      why="the rig does not show the request, so what it held is not known"
    elif rig_get /rig/said | jq -e --arg w "$asked" '[.[][][] | select(contains($w) and contains("likes tea"))] | length > 0' > /dev/null 2>&1; then
      why="the request had a fact of the page"
    elif ! card_press "Undo" || ! until_n 10 known_lacks "$page" "$words"; then
      why="Undo on the card left the fact on the page"
    fi
  fi
  clear_pill
  if [ -z "$why" ]; then
    remember_said "Hyper, remember that Alex Example prefers a call"
    until_n 15 known_has "$page" "- $words"
    if until_n 5 page_has pill "Replaces: likes tea"; then shot pill remember-replaces; fi
    if ! until_n 5 card_press "Replaces: likes tea" || ! until_n 10 page_has pill "Replaced: likes tea"; then
      why="no key replaced the older fact: $(pill_text)"
    fi
    shot pill remember-saved
    clear_pill
  fi
  if [ -z "$why" ]; then
    until_n 10 command_ended_as "$words" "done"
    if ! open_home home || ! until_n 15 undo_on_page "$words" || ! until_n 10 known_lacks "$page" "$words"; then
      why="Undo on the Commands page left the fact on the page (it ended $(command_ended "$words"))"
    elif ! until_n 10 command_ended_as "$words" undone; then
      why="the command did not end as undone: $(command_ended "$words")"
    elif ! known "$page" | sed '/^## History/,$d' | grep -qF "likes tea"; then
      why="the older fact is not current again"
    fi
    gone_home
  fi
  report remember_a_fact "$why"
}
# AC-14 and R-81: something private is saved at once with its mark, and the card says what it does.
remember_something_private() {
  local why="" page="people/Alex Example.md"
  remember_said "Hyper, remember that Alex Example is on sick leave"
  if ! until_n 15 known_has "$page" "is on sick leave"; then
    why="the fact is not on the page; the card read: $(pill_text)"
  elif ! known "$page" | grep -F "is on sick leave" | grep -qF "#private"; then
    why="the line has no private mark"
  elif ! until_n 5 page_has pill "not used in drafts or summaries"; then
    why="the card does not say what private means: $(pill_text)"
  else
    shot pill remember-private
  fi
  clear_pill
  report remember_something_private "$why"
}
# AC-102, R-132 and R-135: something to do is a to-do that comes back the day said, as "remind me"
# does, and nothing of it is in the folder.
remember_something_to_do() {
  local why="" asked folder="${data_dir:-$work/data}/Knowledge"
  asked=$(alert_now)
  remember_said "Hyper, recuerda llamar a Ana el jueves"
  if ! until_n 15 page_has pill "To-do"; then
    why="the card read: $(pill_text)"
  elif ! page_has pill "Llamar a Ana" || ! page_has pill "reminder" || ! page_has pill "Remember it instead"; then
    why="the card does not show the to-do, its reminder and the other choice: $(pill_text)"
  else
    shot pill remember-to-do
    why=$(remind_verdict "el jueves" "thursday 09:00" "$asked" "$(remind_at "Llamar a Ana")")
  fi
  if grep -rqiF "llamar a Ana" "$folder" 2> /dev/null; then why="${why:+$why; }it is in the knowledge folder too"; fi
  clear_pill
  report remember_something_to_do "$why"
}
# AC-103, R-134 and R-136: what "we" owe is a to-do though the model called it a fact; 1 makes it a
# fact, once the card knows whose, and 1 again a to-do, each gone from where it was; Undo leaves
# neither. A fact that cannot be saved leaves the to-do.
remember_the_other_way() {
  local why="" title="Mañana entregamos el informe" words="mañana entregamos el informe"
  local folder="${data_dir:-$work/data}/Knowledge" away="$work/knowledge-away"
  # The pages only: its log keeps the line of a fact taken back.
  in_folder() { grep -rqF --include='*.md' -- "- $words" "$folder" 2> /dev/null; }
  not_in_folder() { ! in_folder; }
  is_to_do() { [ -n "$(task_id "$title")" ]; }
  is_no_to_do() { [ -z "$(task_id "$title")" ]; }
  remember_said "Hyper, recuerda que $words"
  if ! until_n 15 page_has pill "To-do" || ! is_to_do || in_folder; then
    why="what we owe is not only a to-do; the card read: $(pill_text)"
  elif ! card_press "Remember it instead" || ! until_n 10 page_has pill "Whose is this?"; then
    why="the card did not ask whose it is: $(pill_text)"
  elif ! is_to_do || in_folder; then
    why="the to-do did not stay while the card asked"
  elif ! card_press "Keep it on my own page" || ! until_n 10 page_has pill "Remembered"; then
    why="it was not remembered: $(pill_text)"
  elif ! in_folder || is_to_do; then
    why="made a fact, it is not only in the folder"
  else
    shot pill remember-other-way
    if ! card_press "Make it a to-do" || ! until_n 10 page_has pill "Remember it instead"; then
      why="it was not made a to-do: $(pill_text)"
    elif ! is_to_do || in_folder; then
      why="made a to-do, it is not only in the list"
    elif [ "$(remind_at "$title")" = none ]; then
      why="made a to-do, it does not come back tomorrow"
    elif ! card_press "Undo" || ! until_n 10 is_no_to_do || ! not_in_folder; then
      why="Undo left one of the two: $(pill_text)"
    fi
  fi
  clear_pill
  if [ -z "$why" ]; then
    remember_said "Hyper, recuerda que $words"
    until_n 15 page_has pill "To-do"
    mv "$folder" "$away"
    if ! card_press "Remember it instead" || ! until_n 10 page_has pill "Not changed"; then
      why="with no folder the card read: $(pill_text)"
    elif ! is_to_do; then
      why="a fact that could not be saved took the to-do with it"
    else
      shot pill remember-not-changed
    fi
    if [ -e "$folder" ]; then why="${why:+$why; }the folder was made again"; else mv "$away" "$folder"; fi
    clear_pill
  fi
  report remember_the_other_way "$why"
}

the_no_key_card_opens_the_key_box() {
  local asked why=""
  if ! keyless_pick; then
    not_ok the_no_key_card_opens_the_key_box "the keyless pick was not saved: $(answer pick)"
    return
  fi
  invoke nokey sheet_ask "{\"thread\":null,\"text\":\"Hyper, add buy oat milk to my list\"}"
  asked=$(answer nokey)
  if [ "$(echo "$asked" | jq -r '.ok.kind // empty' 2> /dev/null)" != card ]; then
    why="the box answered $asked, not a card"
  elif ! until_n 10 page_has pill "Commands have no key"; then
    why="the card read: $(pill_text)"
  elif ! until_n 5 pill_button "Open Settings"; then
    why="the card has no Open Settings button: $(pill_text)"
  else
    shot pill no-key-card
    press_pill "Open Settings"
    if ! until_n 15 home_is_open; then
      why="Open Settings opened no Home window"
    elif ! until_n 15 key_box_shown; then
      why="Home is not at Settings → Voice commands with the $scored_name key box (at $(js home 'return location.hash'))"
    else
      shot home no-key-settings
    fi
  fi
  home_is_open && gone_home
  if [ -z "$why" ]; then
    ok the_no_key_card_opens_the_key_box
  else
    not_ok the_no_key_card_opens_the_key_box "$why"
  fi
}

# #1086 (the owner, "Sí, con botón"): with the Commands model's key unreadable (the rig's
# keychain fault on the scored stand-in's account, as a locked keychain), a typed command shows
# "Commands could not start" with Open Settings, which opens Home at Settings → Advanced on the
# Voice commands model row, though "Show advanced" is off (no Advanced link in the sidebar).
advanced_row_shown() {
  [ "$(js home "const p = document.querySelector('#advanced');
    return !!p && p.classList.contains('on') && !!p.querySelector('#commands-model')
      && !document.querySelector('nav a[href=\"#advanced\"]')")" = true ]
}
the_could_not_start_card_opens_advanced() {
  local asked why="" deadline
  if [ "$(rig_post "/rig/keychain-fault/$scored" | jq -r '.failing // empty' 2> /dev/null)" != "$scored" ]; then
    not_ok the_could_not_start_card_opens_advanced "the rig did not fail reads of the $scored key"
    return
  fi
  # The providers built again, as at a start, with that key unreadable. The keyless pick of the
  # no-key test is still in the config; made again if that test did not run first.
  grep -q '^\[models.commands\]' "$(commands_config)" || keyless_pick || true
  deadline=$(awk '/^\[/ { on = ($0 == "[cleanup]") } on && /^deadline_ms = / { print $3; exit }' "$(commands_config)")
  invoke rebuild settings_set "{\"section\":\"cleanup\",\"key\":\"deadline_ms\",\"value\":${deadline:-800}}"
  if [ "$(answer rebuild | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
    not_ok the_could_not_start_card_opens_advanced "the providers were not built again: $(answer rebuild)"
    return
  fi
  invoke unready sheet_ask "{\"thread\":null,\"text\":\"Hyper, add buy oat milk to my list\"}"
  asked=$(answer unready)
  if [ "$(echo "$asked" | jq -r '.ok.kind // empty' 2> /dev/null)" != card ]; then
    why="the box answered $asked, not a card"
  elif ! until_n 10 page_has pill "Commands could not start"; then
    why="the card read: $(pill_text)"
  elif ! until_n 5 pill_button "Open Settings"; then
    why="the card has no Open Settings button: $(pill_text)"
  else
    shot pill could-not-start-card
    press_pill "Open Settings"
    if ! until_n 15 home_is_open; then
      why="Open Settings opened no Home window"
    elif ! until_n 15 advanced_row_shown; then
      why="Home is not at Settings → Advanced on the Voice commands model with Show advanced off (at $(js home 'return location.hash'))"
    else
      shot home could-not-start-settings
    fi
  fi
  home_is_open && gone_home
  if [ -z "$why" ]; then
    ok the_could_not_start_card_opens_advanced
  else
    not_ok the_could_not_start_card_opens_advanced "$why"
  fi
}

# Spec 1037 AC-10 (R-1, R-3, R-20): a spoken command stage 1 cannot decide, under Automatic with
# the scored stand-in's key saved, is one request to the Commands host (the scored stand-in, on a
# port of its own, automatic_config) that carries its words, and no request to any other port
# carries them; its trace shows the joined call (a router miss, no classifier, one `fields` span
# offered more than one row's tools). The words are `auto`'s transcript (scripts/rig-e2e.sh),
# said with nothing selected (its scenario's selection; a stage 1 miss over a selection is a voice
# edit, spec 27 R-5), pressed when this test asks (/rig/press). The scored stand-in answers them
# with a scripted add_tasks call, so no second request or rescue follows a right answer. The
# selection's part of AC-10 is checked below the app
# (commands_golden::a_joined_miss_reaches_only_the_commands_host).
joined_words="pasa lo del seguro del coche al lunes"
# scored_port: the scored stand-in's port, from the config automatic_config wrote.
scored_port() {
  sed -n '/^\[providers.rig-scored\]$/,/^\[/s|^endpoint = "http://127.0.0.1:\([0-9]*\)/v1"$|\1|p' \
    "${data_dir:-$work/data}/config.toml" 2> /dev/null | head -1
}
# said_count <port> [others]: requests whose body holds the words, received on that port, or with
# `others` on any other port; empty when the rig gave no JSON answer.
said_count() {
  local body
  body=$(rig_get /rig/said)
  [ -n "$body" ] && printf '%s' "$body" | jq -er --arg p "$1" --arg o "${2:-}" --arg w "$joined_words" '
    to_entries
    | map(select(if $o == "others" then .key != $p else .key == $p end))
    | map(.value | to_entries[] | .value[] | select(contains($w))) | length' 2> /dev/null
}
commands_told() { [ "$(said_count "$1")" -gt "$2" ] 2> /dev/null; }
told_again() { # <port> <its count before> <others before>: one more request with the words
  [ "$(said_count "$1")" -gt $(($2 + 1)) ] 2> /dev/null \
    || [ "$(said_count "$1" others)" -gt "$3" ] 2> /dev/null
}
# joined_traces: dictations whose trace shows a joined call (R-8).
joined_traces() {
  sql "SELECT count(*) FROM span r WHERE r.name = 'router' AND json_extract(r.fields, '$.stage1') = 'miss'
    AND NOT EXISTS (SELECT 1 FROM span c WHERE c.trace_id = r.trace_id AND c.name = 'classifier')
    AND (SELECT count(*) FROM span f WHERE f.trace_id = r.trace_id AND f.name = 'fields') = 1
    AND EXISTS (SELECT 1 FROM span f WHERE f.trace_id = r.trace_id AND f.name = 'fields'
      AND json_extract(f.fields, '$.tools_offered') > 4)"
}
joined_traced() { [ "$(joined_traces)" -gt "$1" ] 2> /dev/null; }
a_spoken_command_reaches_only_the_commands_host() {
  local saved pressed port scored_before others_before traced_before scored_after others_after why=""
  invoke key key_set "{\"role\":\"commands\",\"key\":\"rig-test-key\",\"provider\":\"$scored\"}"
  saved=$(answer key)
  port=$(scored_port)
  scored_before=$(said_count "$port")
  others_before=$(said_count "$port" others)
  traced_before=$(joined_traces)
  if [ "$(echo "$saved" | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
    why="saving its key answered $saved"
  elif ! is_number "$port"; then
    why="no port of its own for $scored in the config"
  elif ! is_number "$scored_before" || ! is_number "$others_before" || ! is_number "$traced_before"; then
    why="the stand-in's record or the trace store was not read (${scored_before:-?}, ${others_before:-?}, ${traced_before:-?})"
  else
    pressed=$(rig_post /rig/press)
    if [ "$(echo "$pressed" | jq -r '.sent // empty' 2> /dev/null)" != press ]; then
      why="the press was not sent: ${pressed:-no answer}"
    elif ! until_n 60 commands_told "$port" "$scored_before"; then
      why="port $port never received the words in 60 s; other ports: $(said_count "$port" others)"
    # The command's deadline: a request that follows (asked again, a rescue) comes within it.
    elif until_n 10 told_again "$port" "$scored_before" "$others_before"; then
      scored_after=$(said_count "$port")
      others_after=$(said_count "$port" others)
      why="the words reached port $port $((scored_after - scored_before)) time(s) and other ports $((others_after - others_before)) time(s); want 1 and 0"
    elif ! until_n 10 joined_traced "$traced_before"; then
      why="no trace of a joined call (router miss, no classifier, one fields span offered every row): $(sql "SELECT name || ' ' || fields FROM span WHERE name IN ('router', 'classifier', 'fields')" | tail -3 | paste -sd'|' -)"
    fi
  fi
  report a_spoken_command_reaches_only_the_commands_host "$why"
}

# #1567 AC-1 (spec 27 R-30): the `selected` start reports SELECTED_TEXT as selected and speaks
# four commands in turn (scripts/rig-e2e.sh): one that has nothing to do with it, two that may
# mean it ("that"), and one that says "this text". Each reaches the model; as said, only the last
# carries the selected text, in any request to any port, and the cards of the two say it was not used. The
# third is not understood, so its card offers "Include the selected text": only that click sends
# it, and the card that comes back offers nothing more.
SELECTED_TEXT="the harbour ledger, page nine"
SELECTED_NONE="water the plants"
SELECTED_MAYBE="call the printer about that"
SELECTED_LOST="look into that"
SELECTED_THIS="check this text"
INCLUDE_SELECTED="Include the selected text"
# asked_with <words> [selection]: requests that hold those words, or those words and the selected
# text; empty when the rig gave no JSON answer.
asked_with() {
  local body selected=""
  if [ "${2:-}" = selection ]; then selected=$SELECTED_TEXT; fi
  body=$(rig_get /rig/said)
  [ -n "$body" ] && printf '%s' "$body" | jq -er --arg w "$1" --arg s "$selected" '
    [.[] | .[] | .[] | select(contains($w) and contains($s))] | length' 2> /dev/null
}
was_asked() { [ "$(asked_with "$1")" -ge 1 ] 2> /dev/null; }
was_asked_with_it() { [ "$(asked_with "$1" selection)" -ge 1 ] 2> /dev/null; }
no_include() { pill_button "Try again" && ! pill_button "$INCLUDE_SELECTED"; }
# say_over_selection <words> <0 or 1: the selected text goes with them> [the card's button, Undo]:
# presses, waits for the model to get the words and for the card, and prints what went wrong.
say_over_selection() {
  local pressed with
  pressed=$(rig_post /rig/press)
  if [ "$(echo "$pressed" | jq -r '.sent // empty' 2> /dev/null)" != press ]; then
    echo "'$1': the press was not sent: ${pressed:-no answer}"
  elif ! until_n 60 was_asked "$1"; then
    echo "'$1' never reached the model in 60 s; the pill: $(pill_text)"
  elif ! until_n 20 pill_button "${3:-Undo}"; then
    echo "'$1' showed no card with ${3:-Undo}: $(pill_text)"
  else
    with=$(asked_with "$1" selection)
    if [ "$2" = 0 ] && [ "$with" != 0 ]; then
      echo "'$1' sent the selected text in ${with:-?} request(s); want none"
    elif [ "$2" = 1 ] && ! [ "$with" -ge 1 ] 2> /dev/null; then
      echo "'$1' reached the model without the selected text"
    fi
  fi
}
the_selected_text_goes_only_when_the_words_refer_to_it() {
  local why
  # The morning card may be up at the start.
  clear_pill
  why=$(say_over_selection "$SELECTED_NONE" 0)
  if [ -z "$why" ] && page_has pill "Selected text not used"; then
    why="'$SELECTED_NONE' has nothing to do with the selected text, and its card speaks of it"
  fi
  if [ -z "$why" ]; then
    clear_pill
    why=$(say_over_selection "$SELECTED_MAYBE" 0)
  fi
  if [ -z "$why" ] && ! page_has pill "Selected text not used"; then
    why="'$SELECTED_MAYBE' may mean the selected text, and its card does not say it was left out: $(pill_text)"
  fi
  if [ -z "$why" ]; then
    shot pill selection-left-out
    if pill_button "$INCLUDE_SELECTED"; then why="the card of a task already saved offers to run it again"; fi
  fi
  if [ -z "$why" ]; then
    clear_pill
    why=$(say_over_selection "$SELECTED_LOST" 0 "$INCLUDE_SELECTED")
  fi
  if [ -z "$why" ] && ! page_has pill "Selected text not used"; then
    why="'$SELECTED_LOST' was not understood, and its card does not say the selected text was left out: $(pill_text)"
  fi
  # Spec 922 R-7: the card names the agent's switch only when it is on with no model.
  # shellcheck disable=SC1111 # the card's own quotes
  if [ -z "$why" ] && page_has pill "“Let Hyper work things out” has no model yet"; then
    why="the card names a switch that is off: $(pill_text)"
  fi
  if [ -z "$why" ]; then
    shot pill selection-include
    press_pill "$INCLUDE_SELECTED"
    if ! until_n 20 was_asked_with_it "$SELECTED_LOST"; then
      why="'$INCLUDE_SELECTED' did not send the selected text with '$SELECTED_LOST': $(pill_text)"
    elif ! until_n 20 no_include; then
      why="no card after '$INCLUDE_SELECTED', or one that offers it again: $(pill_text)"
    fi
  fi
  if [ -z "$why" ]; then
    clear_pill
    why=$(say_over_selection "$SELECTED_THIS" 1)
  fi
  clear_pill
  report the_selected_text_goes_only_when_the_words_refer_to_it "$why"
}

routed() { [ "$(sql "SELECT count(*) FROM span WHERE name = 'router'")" -ge 1 ] 2> /dev/null; }
a_near_form_of_the_name_routes() {
  local why="" starts
  if ! until_n 90 routed; then
    why="no router span in the trace store; dictations: $(sql "SELECT state || ' ' || coalesce(kind, '-') FROM dictations" | paste -sd, -)"
  fi
  starts=$(rig_get /rig/speech-starts)
  if [ -z "$why" ] && ! echo "$starts" | jq -e 'length >= 1 and all(.[]; .language == "multi" and (has("additional_vocab") | not) and .language_hints == ["en", "es"])' > /dev/null 2>&1; then
    why="the speech stand-in saw: $starts"
  fi
  report a_near_form_of_the_name_routes "$why"
}

# Issue 1025, AC-3 and AC-5: the start `languages` presses twice (scripts/rig-e2e.sh). The first
# speech session expects English and Spanish; then "I dictate in English and Spanish" is turned off
# on Settings › Speech to text, the line reaches `[speech]` in config.toml, and the second session,
# with no restart, sends no `language_hints`.
speech_starts() { [ "$(rig_get /rig/speech-starts | jq 'length' 2> /dev/null)" -ge "$1" ] 2> /dev/null; }
one_start() { speech_starts 1; }
two_starts() { speech_starts 2; }
# Settings › Speech to text with its languages switch (a lost first ask: b8ed3a8's run).
languages_row() { settings_place speech "!!document.querySelector('#speech .languages input[type=checkbox]')"; }
languages_off_in_config() { grep -Eq '^english_and_spanish_only = false' "$data_dir/config.toml" 2> /dev/null; }
the_languages_switch_reaches_the_next_dictation() {
  local why="" starts
  if ! until_n 60 one_start; then why="no speech session in 60 s"; fi
  if [ -z "$why" ]; then
    open_home home
    if ! until_n 10 languages_row; then
      why="no languages switch on Speech to text: $(js home 'return (document.querySelector("#speech") || document.body).innerText.slice(0, 300)')"
    else
      js home "const b = document.querySelector('#speech .languages input[type=checkbox]');
        if (b.checked) b.click(); return b.checked" > /dev/null
      if ! until_n 10 languages_off_in_config; then why="config.toml says: $(grep -E '^english_and_spanish_only' "$data_dir/config.toml" 2> /dev/null)"; fi
    fi
    if home_is_open; then close_home; fi
  fi
  if [ -z "$why" ] && ! until_n 120 two_starts; then why="no second speech session in 120 s"; fi
  starts=$(rig_get /rig/speech-starts)
  if [ -z "$why" ] && ! echo "$starts" | jq -e '.[0].language_hints == ["en", "es"] and (.[1] | has("language_hints") | not) and .[1].language == "multi"' > /dev/null 2>&1; then
    why="the speech stand-in saw: $starts"
  fi
  report the_languages_switch_reaches_the_next_dictation "$why"
}

# #1043, AC-6: with speech on AssemblyAI (the start's config names the `assemblyai-rt` stand-in),
# the scripted press dictates through it and the History page shows the cleaned text. The session
# the stand-in saw asked for the dictionary's terms (the name, "Hyper", is always one), language
# detection, and no language list.
a_dictation_through_assemblyai_reaches_history() {
  local why="" starts
  if ! grep -q '^protocol = "assemblyai-rt"' "${data_dir:-$work/data}/config.toml" 2> /dev/null; then
    why="the start's config does not name AssemblyAI's protocol"
  elif ! until_n 90 in_history_db; then
    why="no done dictation with the cleaned text; dictations: $(sql "SELECT state || ' ' || coalesce(text, '-') FROM dictations" | paste -sd, -)"
  else
    open_home history
    if ! until_n 15 on_history; then
      why="in the store, not on the History page: $(js home 'return location.hash')"
    fi
  fi
  starts=$(rig_get /rig/speech-starts)
  if [ -z "$why" ] && ! echo "$starts" | jq -e '[.[] | select(.protocol == "assemblyai")] as $a
      | ($a | length) >= 1 and all($a[]; (.keyterms_prompt | index("Hyper")) != null
        and .language_detection == "true" and (has("language_codes") | not))' > /dev/null 2>&1; then
    why="the speech stand-in saw: $starts"
  fi
  if home_is_open; then gone_home; fi
  report a_dictation_through_assemblyai_reaches_history "$why"
}

# AC-28: Home asked for twice at once is one more window than before; closed through the
# window's own close, it is gone again; twice over.
home_opens_once() {
  local steps=""
  for _ in 1 2; do
    invoke first sheet_review '{"place":{"kind":"home"}}'
    invoke second sheet_review '{"place":{"kind":"home"}}'
    answer first > /dev/null
    answer second > /dev/null
    until_n 10 home_is_open
    steps="$steps open $(($(windows) - baseline))"
    # The open that lost the race must not have torn down Home's state (home.rs, a failed build
    # runs `closed`): Settings, part of Home's page, still opens in it.
    if until_n 10 settings_open; then steps="$steps settings"; else steps="$steps no-settings"; fi
    if close_home; then steps="$steps closed $(($(windows) - baseline))"; else steps="$steps not-closed"; fi
  done
  if [ "$steps" = " open 1 settings closed 0 open 1 settings closed 0" ]; then
    ok "home_opens_once"
  else
    not_ok "home_opens_once" "windows beyond the $baseline before Home, after each step:$steps; open now: $(wd GET "/session/$session/window/handles" | jq -c '.value')"
  fi
  if home_is_open; then gone_home; fi
}

# #1455: History opens and its first page is kept back once read (/rig/hold-history, rig.rs); a
# search typed meanwhile is listed once that page is let go. Without the fix nothing reads the
# search and the list stays blank. history_held says that a page is held; that no row shows yet
# says it is History's.
history_held() { [ "$(rig_get /rig/hold-history | jq -r '.held // empty' 2> /dev/null)" = true ]; }
history_rows() { js home "return document.querySelectorAll('#page-history .row').length"; }
history_search() { # <words>: typed in History's search box; fails when it is not there
  [ "$(js home "const s = document.querySelector('#search'); if (!s) return false;
    s.value = $(jq -n --arg w "$1" '$w'); s.dispatchEvent(new Event('input', {bubbles: true})); return true")" = true ]
}
history_found() { # <words>: the search box holds them and every row listed, one at least, has them
  [ "$(js home "const w = $(jq -n --arg w "$1" '$w'), rows = [...document.querySelectorAll('#page-history .row')];
    return document.querySelector('#search')?.value === w && rows.length > 0 && rows.every((r) => r.innerText.includes(w))")" = true ]
}
a_search_typed_during_a_slow_read_is_listed() {
  local t=a_search_typed_during_a_slow_read_is_listed why="" rows
  if ! until_n 90 in_history_db; then
    why="no done dictation with the cleaned text in the history store"
  elif [ "$(rig_post /rig/hold-history/on | jq -r '.hold_history // empty' 2> /dev/null)" != true ]; then
    why="the rig did not take the hold"
  else
    open_home history
    if ! until_n 15 history_held; then
      why="History's first page was not held: $(js home 'return location.hash')"
    elif rows=$(history_rows) && [ "$rows" != 0 ]; then
      why="the page held is not History's: $rows rows show already"
    elif ! until_n 10 history_search "$cleaned"; then
      why="no search box on History"
    else
      # Longer than the page waits after the last key (120 ms).
      sleep 1
      if ! history_held; then
        why="the page was let go before the search was typed"
      else
        rig_post /rig/hold-history/off > /dev/null
        until_n 10 history_found "$cleaned" || why="the search is not listed: $(history_rows) rows, under the list '$(js home "return document.querySelector('#more')?.textContent ?? null" | jq -r '. // "nothing"')'"
        shot home "$t"
      fi
    fi
  fi
  rig_post /rig/hold-history/off > /dev/null
  gone_home
  report "$t" "$why"
}

# #1028 (feedback item 45): a Dock click, the reopen Apple Event scripts/rig-reopen.swift sends,
# brings Home back as it was left: History, with the correction open and its edited text; with
# Home closed, the same event opens Home. The second half proves the event reaches the app, so
# the first cannot pass because nothing arrived. Runs after a_dictation_reaches_history, whose
# dictation it corrects.
correction_box='textarea[aria-label="The text as it should have been"]'
edit_mark="rig reopen keeps this edit"
correction_kept() {
  [ "$(js home "const t = document.querySelector('$correction_box');
    return location.hash.startsWith('#history') && !!t && t.value === '$edit_mark'")" = true ]
}
correcting() { [ "$(js home "return !!document.querySelector('$correction_box')")" = true ]; }
at_home() { [ "$(js home "return location.hash")" = '"#home"' ]; }
# open_correction: Home on History, the first dictation's correction open with edit_mark typed in;
# fails, saying the row's buttons, when no correction opened (also used by scripts/rig-live.sh).
open_correction() {
  open_home history
  until_n 15 on_history
  js home "const b = document.querySelector('button[aria-label=\"Correct for ground truth\"]'); if (b) b.click(); return !!b" > /dev/null
  if ! until_n 10 correcting; then
    echo "no correction opened: $(js home "return [...document.querySelectorAll('#page-history button[aria-label]')].map(b => b.getAttribute('aria-label')).slice(0, 12).join(', ')")"
    return 1
  fi
  js home "const t = document.querySelector('$correction_box'); t.value = '$edit_mark';
    t.dispatchEvent(new Event('input', {bubbles: true})); return true" > /dev/null
}
a_dock_click_keeps_the_correction() {
  local reopen="$work/rig-reopen" opened="" steps="" why=""
  if ! swiftc -O "$root/scripts/rig-reopen.swift" -o "$reopen" 2> "$work/rig-reopen-build.txt"; then
    not_ok "a_dock_click_keeps_the_correction" "scripts/rig-reopen.swift did not compile: $(head -3 "$work/rig-reopen-build.txt")"
    return
  fi
  if why=$(open_correction); then
    # Another app in front, as when the owner switched away before the Dock click.
    open -a Finder 2> /dev/null
    sleep 1
    if "$reopen" "$pid" 2> "$work/rig-reopen.txt"; then
      # Long enough for the move to History's opposite to land if the reopen still did it.
      sleep 3
      if correction_kept; then steps="kept"; else steps="lost: $(js home 'return location.hash')"; fi
    else
      steps="not sent: $(head -1 "$work/rig-reopen.txt")"
    fi
  else
    steps=$why
  fi
  gone_home
  if [ "$steps" = kept ] && home_is_closed && "$reopen" "$pid" 2>> "$work/rig-reopen.txt" && until_n 10 home_is_open; then
    # A closed Home opens at its home page, as before the fix.
    if until_n 10 at_home; then opened="opened"; else opened="opened at $(js home 'return location.hash')"; fi
  fi
  if [ "$steps" = kept ] && [ "$opened" = opened ]; then
    ok "a_dock_click_keeps_the_correction"
  else
    not_ok "a_dock_click_keeps_the_correction" "with the correction open: $steps; with Home closed: ${opened:-not opened}; windows: $(wd GET "/session/$session/window/handles" | jq -c '.value')"
  fi
  if home_is_open; then gone_home; fi
}

# AC-28: a setting changed in the page reaches the scenario's config.toml.
a_setting_reaches_the_config() {
  open_home home
  until_n 10 privacy_selects
  js home "const s = document.querySelector('#privacy select'); s.value = 'unlimited';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  if until_n 10 set_in_config; then
    ok "a_setting_reaches_the_config"
  else
    not_ok "a_setting_reaches_the_config" "config.toml says: $(grep -E '^retention_days' "$work/data/config.toml" 2> /dev/null)"
  fi
  gone_home
}
# Spec 1293 (R-49): a start with nothing set has Meetings in Home and in Settings. It has no streams of
# its own: that nothing opens before a yes is meeting_needs_a_yes, and for a build without the rig the
# check `meetings-idle` of rig-app-start.sh.
a_normal_start_has_meetings() {
  local said why=""
  if ! home_is_open; then open_home home; fi
  if ! until_n 10 meetings_listed; then why="Home does not list Meetings"; fi
  until_n 10 settings_place meetings "!!document.querySelector('#meetings select')" || why="${why:-Settings has no Meetings}"
  invoke meet_on meetings_settings '{}'
  said=$(answer meet_on | jq -r '.ok.too_old' 2> /dev/null)
  if [ "$said" != false ]; then why="${why:-the app says that the Mac is too old: $said}"; fi
  report a_normal_start_has_meetings "$why"
  gone_home
}
meetings_listed() { [ "$(js home "return !!document.querySelector('#sections a[href=\"#meetings\"]')")" = true ]; }

# --- Learning from the user's questions (spec 12, AC-57) ---

# The start's quiet time, in seconds (its scenario's learn_quiet_s), and what its questions say.
LEARN_QUIET_S=10
LEARN_OFF="runs the night shift"
LEARN_FACT="leads the design team"
FORGET_WORD="cello"
FORGET_FACT="plays the $FORGET_WORD"
FORGET_SPOKEN="Hyper, sort out the music room"
FORGET_TASK="Hyper, sort out the music room now that Alex Example $FORGET_FACT"
GONE_WORD="harpsichord"
GONE_FACT="tunes the $GONE_WORD at Birch Works"
# learn_sent: every request that asks a model for facts, one JSON string a line; fails when the rig
# gave no answer.
learn_sent() { rig_get /rig/said | jq -ec '[.[][][] | select(contains("save_facts"))] | (length, .[])' 2> /dev/null; }
learn_count() { learn_sent | head -1; }
learn_asked() { [ "$(learn_count)" -ge 1 ] 2> /dev/null; }
# learn_question <fact>: asks about it in a chat of its own and waits for the answer.
learn_question() {
  local thread
  invoke learn sheet_ask "{\"thread\":null,\"text\":\"Hyper, what is a good first week now that Alex Example $1?\"}"
  thread=$(answer learn | jq -r '.ok.thread // empty' 2> /dev/null)
  is_number "$thread" && until_n 15 learn_answered "$thread"
}
learn_answered() { [ "$(sql "SELECT count(*) FROM chat_turns WHERE thread_id = $1 AND state = 'answered'")" = 1 ]; }
# learn_waiting <words>: how many facts wait for a yes, and how many of them say that.
learn_waiting() {
  sqlite3 "file:${data_dir:-$work/data}/knowledge.sqlite3?mode=ro" \
    "SELECT count(*) || ' ' || coalesce(sum(instr(body, '$1') > 0), 0) FROM fact WHERE change IS NULL" 2> /dev/null
}
learn_waits() { [ "$(learn_waiting "$LEARN_FACT")" = "1 1" ]; }
# knowledge_untouched <test>: AC-73, where nothing was ever remembered: the page is there and empty, learning
# from Chat is off, no model was asked for facts, and looking made no folder and no file. The settings of an
# older version, and that a question asked long ago sends nothing, are kb_page's an_update and learning_is_off.
knowledge_untouched() {
  local why="" sent made data="${data_dir:-$work/data}"
  if ! open_home home || ! until_n 10 page_has home "Knowledge"; then
    why="no Knowledge in the sidebar: $(js home 'return document.body.innerText.slice(0, 300)')"
  else
    js home "location.hash = '#knowledge'; return true" > /dev/null
    if ! until_n 10 page_has home "Nothing yet." || ! until_n 10 page_has home "It is off."; then
      why="the page is not the empty one: $(js home 'return document.body.innerText.slice(0, 300)')"
    elif shot home "$1"; ! until_n 10 settings_place knowledge "!!document.querySelector('#knowledge.on input[type=checkbox]:disabled:not(:checked)') && document.querySelector('#knowledge').innerText.includes('It is made with the first thing Hyper keeps')"; then
      why="Settings does not show learning from Chat as off: $(js home 'return document.body.innerText.slice(0, 300)')"
    fi
  fi
  gone_home
  made=$(cd "$data" && for it in Knowledge knowledge.sqlite3 knowledge-writer; do [ ! -e "$it" ] || printf '%s ' "$it"; done)
  sent=$(learn_count)
  if [ -n "$made" ]; then why="${why:+$why; }looking made: $made"; fi
  if [ "$sent" != 0 ]; then why="${why:+$why; }requests for facts: ${sent:-unread}"; fi
  report "$1" "$why"
}
knowledge_on_a_fresh_install() { knowledge_untouched knowledge_on_a_fresh_install; }
knowledge_after_an_update() { knowledge_untouched knowledge_after_an_update; }

# learn_config: all that learning needs but its switch, with a model of its own on the stand-in.
learn_config() {
  cat >> "${data_dir:-$work/data}/config.toml" << EOF

# Spec 12, AC-57 (scripts/rig-e2e-lib.sh, learn_config).
[[providers.rig-cleanup.models]]
id = "rig-learning"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0

[learning]
month_usd = 1.0

[learning.model]
provider = "rig-cleanup"
model = "rig-learning"
EOF
}
# learn_switch: turns it on, from now.
learn_switch() {
  printf '\n[learning.questions]\nsince = "%s"\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "${data_dir:-$work/data}/config.toml"
}
# learn_restart <change>: starts the app again on the same folder, with that change to its config.
learn_restart() {
  keep_keychain knowledge
  stop
  "$1" && launch "$work/knowledge/scenario.toml"
}

# AC-57: with only the switch missing no model is asked for facts, well after the chat is quiet. That
# the wait is long enough and the rest is there, learn_from_a_question shows.
learning_is_off() {
  local why="" sent
  if ! learn_restart learn_config; then
    why="the app did not start again with learning's model"
  elif ! learn_question "$LEARN_OFF"; then
    why="the question had no answer in Chat: $(pill_text)"
  else
    sleep $((LEARN_QUIET_S * 2))
    sent=$(learn_count)
    if [ "$sent" != 0 ]; then why="requests for facts with the switch off: ${sent:-unread}"; fi
  fi
  clear_pill
  report learning_is_off "$why"
}
# AC-57: with it on, one request goes, with the question and neither its answer nor the chat from
# before; the fact waits, and no page has it.
learn_from_a_question() {
  local why="" sent
  if ! learn_restart learn_switch; then
    why="the app did not start again with learning on"
  elif ! learn_question "$LEARN_FACT"; then
    why="the question had no answer in Chat: $(pill_text)"
  elif ! until_n $((LEARN_QUIET_S * 2)) learn_asked; then
    why="no request for facts, $((LEARN_QUIET_S * 2)) s after the answer"
  elif ! until_n 10 learn_waits; then
    why="facts that wait, and those that say it: $(learn_waiting "$LEARN_FACT")"
  else
    sent=$(learn_sent)
    if [ "$(head -1 <<< "$sent")" != 1 ]; then
      why="$(head -1 <<< "$sent") requests for facts, not one"
    elif ! grep -qF "$LEARN_FACT" <<< "$sent"; then
      why="the request does not have the question"
    elif grep -qF "$reply" <<< "$sent"; then
      why="the request has the answer"
    elif grep -qF "$LEARN_OFF" <<< "$sent"; then
      why="the request has a chat from before the switch"
    elif grep -rqF "$LEARN_FACT" "${data_dir:-$work/data}/Knowledge" 2> /dev/null; then
      why="a page has the fact before a yes"
    fi
  fi
  clear_pill
  report learn_from_a_question "$why"
}
# learn_since: the moment in the settings file from which chats are read; nothing when it is off.
learn_since() { sed -n 's/^since = "\(.*\)"$/\1/p' "${data_dir:-$work/data}/config.toml"; }
learn_is_off() { [ -z "$(learn_since)" ]; }
learn_is_on() { [ -n "$(learn_since)" ]; }
learn_place() { settings_place knowledge "!!document.querySelector('#knowledge.on input[type=checkbox]:not(:disabled)')"; }
# learn_click: clicks Chat's switch in Settings.
learn_click() {
  [ "$(js home "const b = document.querySelector('#knowledge input[type=checkbox]:not(:disabled)'); if (b) b.click(); return !!b")" = true ]
}
# AC-81: Chat's switch in Settings, off, takes the moment out of the file and no question goes to the
# model; Meetings, Mail and To-dos have nothing to turn on, and a click on them changes nothing; on
# again, it begins from now.
learning_settings() {
  local why="" sent was file="${data_dir:-$work/data}/config.toml"
  sent=$(learn_count)
  was=$(learn_since)
  if ! open_home home || ! until_n 10 learn_place; then
    why="no switch for Chat in Settings: $(js home 'return document.body.innerText.slice(0, 300)')"
  elif [ "$(js home "return document.querySelector('#knowledge input[type=checkbox]').checked")" != true ]; then
    why="the switch does not show that learning is on"
  elif shot home settings-knowledge-on; ! learn_click || ! until_n 10 learn_is_off; then
    why="the switch turned off left learning on in the settings file"
  elif [ "$(js home "const rows = [...document.querySelectorAll('#knowledge .not-yet')];
      rows.forEach(r => { r.click(); r.querySelector('.tag').click(); });
      return rows.length === 3 && !rows.some(r => r.querySelector('input, button, select, a'))")" != true ]; then
    why="Meetings, Mail and To-dos are not three rows with nothing to turn on"
  elif ! learn_question "$LEARN_OFF"; then
    why="the question had no answer in Chat: $(pill_text)"
  else
    sleep $((LEARN_QUIET_S * 2))
    if [ "$(learn_count)" != "$sent" ]; then
      why="requests for facts with the switch off: $(learn_count), and $sent before"
    elif learn_is_on || grep -qE '^\[learning\.(mail|meetings|tasks|todos)' "$file"; then
      why="a click on a row that is not yet changed the settings file"
    elif ! learn_place || ! learn_click || ! until_n 10 learn_is_on; then
      why="the switch did not turn learning on again"
    elif [ "$(learn_since)" = "$was" ]; then
      why="on again, it begins from the first time and not from now"
    fi
  fi
  clear_pill
  gone_home
  report learning_settings "$why"
}
# knowledge_press <button> <list>: presses that button on the row of the Knowledge page with the fact,
# in `#knowledge-waiting` or in `.press`, what was learned; fails while there is none.
knowledge_press() {
  [ "$(js home "const row = [...document.querySelectorAll('$2[data-key]')].find(r => r.innerText.includes('$LEARN_FACT'));
    const b = row && [...row.querySelectorAll('button')].find(b => b.innerText.trim() === '$1' && !b.disabled);
    if (b) b.click(); return !!b")" = true ]
}
# AC-83: Home says that the fact waits, Keep on the Knowledge page saves it on its page, and Undo takes
# it off.
knowledge_page() {
  local why="" page="people/Alex Example.md"
  if ! open_home home || ! until_n 15 page_has home "1 fact waits for you"; then
    why="Home does not say that a fact waits: $(js home 'return document.body.innerText.slice(0, 300)')"
  else
    shot home knowledge-home-line
    js home "document.querySelector('#facts-line a').click(); return true" > /dev/null
    if ! until_n 15 page_has home "now that Alex Example $LEARN_FACT"; then
      why="the page does not show the exact words: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
    elif known_has "$page" "$LEARN_FACT"; then
      why="the page of the folder had it before the yes"
    else
      shot home knowledge-waits
      if ! knowledge_press Keep "#knowledge-waiting " || ! until_n 10 known_has "$page" "- $LEARN_FACT"; then
        why="Keep did not save it on its page: $(js home 'return document.body.innerText.slice(0, 300)')"
      elif [ "$(learn_waiting "$LEARN_FACT")" != "0 0" ]; then
        why="it still waits after Keep: $(learn_waiting "$LEARN_FACT")"
      elif ! until_n 10 knowledge_press Undo .press; then
        why="no Undo on what was learned: $(js home 'return document.body.innerText.slice(0, 300)')"
      elif ! until_n 10 known_lacks "$page" "$LEARN_FACT"; then
        why="Undo left it on its page"
      fi
      shot home knowledge-undone
    fi
  fi
  gone_home
  report knowledge_page "$why"
}

# AC-109, R-144: nothing is said of the usual folder; moved to a service's place, with a link where it was,
# its row in Settings names the service.
a_synced_folder() {
  local why="" data="${data_dir:-$work/data}" warns="This folder is in Dropbox, so your facts may be copied there"
  if ! open_home home || ! until_n 10 learn_place; then
    why="Settings' Knowledge page did not open: $(js home 'return document.body.innerText.slice(0, 300)')"
  elif page_has home "This folder is in"; then
    why="it warns of the usual folder"
  elif ! mkdir "$data/Dropbox" || ! mv "$data/Knowledge" "$data/Dropbox/Notes" || ! ln -s "$data/Dropbox/Notes" "$data/Knowledge"; then
    why="the folder could not be moved"
  fi
  if [ -z "$why" ]; then
    gone_home
    if ! open_home home || ! until_n 10 learn_place || ! until_n 10 page_has home "$warns"; then
      why="no warning with the folder in Dropbox: $(js home 'return document.querySelector("#knowledge")?.innerText.slice(0, 300)')"
    fi
    shot home settings-knowledge-synced
  fi
  if [ -d "$data/Dropbox/Notes" ]; then
    rm -f "$data/Knowledge" && mv "$data/Dropbox/Notes" "$data/Knowledge" && rmdir "$data/Dropbox" \
      || why="$why; the folder is not back where it was"
  fi
  gone_home
  report a_synced_folder "$why"
}

# gone_press <words of the button>: presses it on the row of the fact whose line is gone.
gone_press() { [ "$(js home "const b = document.querySelector('.press button[aria-label=\"$1: $GONE_FACT\"]:not(:disabled)'); if (b) b.click(); return !!b")" = true ]; }
# gone_cut <page>: takes its line off that page, as an editor does.
gone_cut() {
  local file="${data_dir:-$work/data}/Knowledge/$1"
  grep -vF "$GONE_WORD" "$file" > "$work/gone-cut"
  cat "$work/gone-cut" > "$file"
}
# gone_seen <other page>: opens Knowledge: the row says it, and the other page has lost the line.
gone_seen() {
  open_home home || return 1
  js home "location.hash = '#knowledge'; return true" > /dev/null
  until_n 15 page_has home "Not on its page any more" && until_n 5 known_lacks "$1" "$GONE_WORD"
}
# gone_mark <page>: types the private mark on its line, as a person does in an editor.
gone_mark() {
  local file="${data_dir:-$work/data}/Knowledge/$1"
  sed "/$GONE_WORD/s/ ^/ #private ^/" "$file" > "$work/gone-mark"
  cat "$work/gone-mark" > "$file"
}
# gone_marked <page>: its line is there, with the mark.
gone_marked() { known "$1" | grep -F -- "$GONE_WORD" | grep -qF -- '#private'; }
# gone_private: Knowledge has seen the mark.
gone_private() { [ "$(js home "return [...document.querySelectorAll('.press')].some(r => r.innerText.includes('$GONE_FACT') && r.querySelector('.fact .tag'))")" = true ]; }
# AC-104: a line deleted in the files goes from the other page too when Knowledge is opened, Put back puts
# it on both, and, deleted again, Forget leaves its words in no file of the app. AC-116: the row says whether
# the line comes back marked private, and a mark typed by hand comes back with it.
deleted_by_hand() {
  local why="" page="people/Alex Example.md" other="organisations/Birch Works.md" left
  local FORGET_WORD="$GONE_WORD"
  printf -- '---\nid: birch\ntype: organisation\n---\n# Birch Works\n' > "${data_dir:-$work/data}/Knowledge/$other"
  remember_said "Hyper, remember that Alex Example $GONE_FACT"
  if ! until_n 15 known_has "$page" "$GONE_WORD" || ! known_has "$other" "$GONE_WORD"; then
    why="it is not on both pages: $(pill_text)"
  fi
  clear_pill
  if [ -z "$why" ]; then
    gone_cut "$page"
    if ! gone_seen "$other"; then
      why="the deleted line was not seen, or the other page has it still: $(js home 'return document.body.innerText.slice(0, 300)')"
    elif ! page_has home "If you put it back, it will not be marked private"; then
      why="the row does not say that it comes back not private: $(js home 'return document.body.innerText.slice(0, 300)')"
    elif shot home knowledge-gone; ! until_n 5 gone_press "Put back" || ! until_n 10 known_has "$page" "$GONE_WORD" || ! until_n 5 known_has "$other" "$GONE_WORD"; then
      why="Put back did not put it on both: $(js home 'return document.body.innerText.slice(0, 300)')"
    fi
    gone_home
  fi
  if [ -z "$why" ]; then
    gone_mark "$page"
    if ! open_home home || ! js home "location.hash = '#knowledge'; return true" > /dev/null || ! until_n 15 gone_private; then
      why="the mark typed by hand was not seen: $(js home 'return document.body.innerText.slice(0, 300)')"
    fi
    gone_home
  fi
  if [ -z "$why" ]; then
    gone_cut "$page"
    if ! gone_seen "$other" || ! page_has home "If you put it back, it will be marked private"; then
      why="the row does not say that it comes back private: $(js home 'return document.body.innerText.slice(0, 300)')"
    elif shot home knowledge-gone-private; ! until_n 5 gone_press "Put back" || ! until_n 10 gone_marked "$page" || ! until_n 5 gone_marked "$other"; then
      why="Put back lost the private mark"
    fi
    gone_home
  fi
  if [ -z "$why" ]; then
    gone_cut "$page"
    if ! gone_seen "$other"; then
      why="deleted again, it was not seen: $(js home 'return document.body.innerText.slice(0, 300)')"
    elif ! until_n 5 gone_press "Forget" || ! until_n 10 page_has home "This cannot be undone"; then
      why="no card of Forget: $(js home 'return document.body.innerText.slice(0, 300)')"
    elif shot home knowledge-gone-forget; ! forget_press Forget all || ! until_n 20 forget_said; then
      why="it did not say Forgotten: $(js home 'return document.querySelector("#forget")?.innerText')"
    else
      left=$(forget_kept)
      if [ -n "$left" ]; then why="its word is still in: $(echo "$left" | tr '\n' ' ')"; fi
    fi
    gone_home
  fi
  report deleted_by_hand "$why"
}

# forget_kept: the files of the app that have the word no other test says, by their names.
forget_kept() { grep -rlaiF "$FORGET_WORD" "${data_dir:-$work/data}" "$work/knowledge/logs" 2> /dev/null; }
forget_dictated() { [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done' AND instr(text, '$FORGET_WORD') > 0")" -ge 1 ] 2> /dev/null; }
# forget_press <button> [all]: presses it in Forget's sheet, with every box ticked first.
forget_press() {
  [ "$(js home "const s = document.querySelector('#forget');
    if ('${2:-}') s?.querySelectorAll('input[type=checkbox]').forEach(b => b.checked || b.click());
    const b = s && [...s.querySelectorAll('button')].find(b => b.innerText.trim() === '$1' && !b.disabled);
    if (b) b.click(); return !!b")" = true ]
}
# forget_open: opens the fact on the Knowledge page, and Forget's card from it.
forget_open() {
  js home "location.hash = '#knowledge'; return true" > /dev/null
  until_n 15 page_has home "$FORGET_WORD" || return 1
  js home "[...document.querySelectorAll('.press[data-key]')].find(r => r.innerText.includes('$FORGET_WORD'))?.click(); return true" > /dev/null
  until_n 5 page_has home "If it is not right" || return 1
  js home "[...document.querySelectorAll('#knowledge-fact button')].find(b => b.innerText.trim() === 'Forget…')?.click(); return true" > /dev/null
  until_n 10 page_has home "This cannot be undone"
}
# copied_last: "Copy last dictation" of the menu, then what the clipboard holds. It takes the same text as
# "Paste last dictation", in the same lines of the app, and needs no field to paste in.
copied_last() {
  printf 'rig clipboard' | pbcopy
  # An app that did not take it is no proof that nothing was copied.
  [ "$(curl -s --max-time 5 -o /dev/null -w '%{http_code}' -X POST "$(rig_url /rig/menu/copy-last)")" = 202 ] || return 1
  sleep 2
  clip
}
# AC-96 and AC-97: with a card of "remember" on screen Forget is refused and the fact stays; then,
# with all ticked, no file of the app has its word.
forget_everywhere() {
  local why="" page="people/Alex Example.md" left last
  remember_said "Hyper, remember that Alex Example $FORGET_FACT"
  if ! until_n 15 known_has "$page" "- $FORGET_FACT" || ! until_n 5 page_has pill "Remembered"; then
    why="it was not remembered: $(pill_text)"
  elif [ ! -d "$work/knowledge/logs" ] || [ -z "$(forget_kept)" ]; then
    why="its word is in no file before Forget, so the files are not where this test looks"
  fi
  clear_pill
  if [ -n "$why" ]; then
    report forget_everywhere "$why"
    return
  fi
  # The other command comes when Forget's card is open already: its own card stays about ten seconds.
  if ! open_home home || ! forget_open; then
    why="no card of Forget: $(js home 'return document.body.innerText.slice(0, 300)')"
  elif remember_said "Hyper, remember that Alex Example prefers a call"; ! until_n 15 page_has pill "Remembered"; then
    why="no card of remember over Forget's: $(pill_text)"
  elif ! forget_press Forget || ! until_n 10 page_has home "Close the card of your last command first"; then
    why="Forget was not refused with the card of remember on screen: $(js home 'return document.querySelector("#forget")?.innerText')"
  elif ! known_has "$page" "$FORGET_FACT"; then
    why="a Forget that was refused took it off its page"
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  if [ -z "$why" ]; then
    if ! learn_question "$FORGET_FACT"; then
      why="the question had no answer in Chat: $(pill_text)"
    elif ! key_pressed || ! until_n 60 forget_dictated; then
      why="no dictation with it in History"
    elif ! last=$(copied_last) || ! grep -qiF "$FORGET_WORD" <<< "$last"; then
      why="the last dictation is not copied before Forget either: $(clip)"
    elif ! open_home home || ! forget_open; then
      why="no second card of Forget: $(js home 'return document.body.innerText.slice(0, 300)')"
    else
      shot home forget-card
      if ! page_has home "The whole question and its answer" || ! page_has home "The whole dictation"; then
        why="the card does not name the chat and the dictation: $(js home 'return document.querySelector("#forget").innerText')"
      elif ! forget_press Forget all || ! until_n 20 forget_said; then
        why="it did not say Forgotten: $(js home 'return document.querySelector("#forget")?.innerText')"
      else
        shot home forget-done
        left=$(forget_kept)
        if [ -n "$left" ]; then
          why="its word is still in: $(echo "$left" | tr '\n' ' ')"
        elif ! last=$(copied_last); then
          why="the menu did not take \"Copy last dictation\" after Forget"
        elif grep -qiF "$FORGET_WORD" <<< "$last"; then
          why="the last dictation still has it after Forget: $(clip)"
        fi
      fi
    fi
    if home_is_open; then gone_home; fi
  fi
  clear_pill
  report forget_everywhere "$why"
}
# AC-96: a to-do with the fact's words comes due while Forget's card is open. After the yes its alert goes
# and is not said again from the plan that the app keeps in memory.
forget_a_to_do_that_speaks() {
  local why="" page="people/Alex Example.md" title="Hear how Alex $FORGET_FACT" due left
  alert_begin
  remember_said "Hyper, remember that Alex Example $FORGET_FACT"
  if ! until_n 15 known_has "$page" "- $FORGET_FACT"; then why="it was not remembered: $(pill_text)"; fi
  clear_pill
  due=$(alert_due 20)
  [ -n "$why" ] || why=$(alert_task "$title" "$due")
  if [ -n "$why" ]; then
    :
  elif ! open_home home || ! forget_open || ! page_has home "$title"; then
    why="no card of Forget with the to-do: $(js home 'return document.body.innerText.slice(0, 300)')"
  elif ! alert_go "$due" || ! until_n 10 alert_up "$title"; then
    why="its alert did not come: $(alerts_of "$title")"
  elif ! forget_press Forget all || ! until_n 20 forget_said; then
    why="it did not say Forgotten: $(js home 'return document.querySelector("#forget")?.innerText')"
  elif ! until_n 5 alert_down "$title"; then
    why="its alert is still up"
  elif until_n 5 alert_up "$title"; then
    why="its alert came back after Forgotten"
  else
    left=$(forget_kept)
    if [ -n "$left" ]; then why="its word is still in: $(echo "$left" | tr '\n' ' ')"; fi
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report forget_a_to_do_that_speaks "$why"
}
# AC-97 (R-130, R-131): first an answer that does not end: Forget waits for it, a dictation begun meanwhile
# is pasted, and Forget then says that it did nothing. Then Forget is kept back just before it looks. A
# dictation is pasted and kept meanwhile as ever, and is found; a follow-up in the agent's chat waits, and what its model then gets has nothing of it.
# The third press of this start says a request for the agent; the two before it, the start's own words.
forget_config() {
  local words file="$work/knowledge/scenario.toml"
  agent_config "${data_dir:-$work/data}/config.toml" || return 1
  words=$(sed -n 's/^transcript = //p' "$file")
  awk -v words="$words" -v asks="$FORGET_SPOKEN" '{ print }
    /^transcript = / { print "transcripts = [" words ", " words ", \"" asks "\"]" }' "$file" > "$file.new" \
    && mv "$file.new" "$file"
}
forget_held() { [ "$(rig_get /rig/hold-forget | jq -r '.held' 2> /dev/null)" = true ]; }
forget_hold() { [ "$(rig_post /rig/hold-forget/on | jq -r '.hold_forget' 2> /dev/null)" = true ]; }
forget_let_go() { rig_post /rig/hold-forget/off > /dev/null; }
forget_waits() { [ "$(rig_get /rig/hold-answer | jq -r '.forget_waits' 2> /dev/null)" = true ]; }
forget_says() { js home 'return document.querySelector("#forget")?.innerText'; }
# sent_marks: how many requests each model has had, by port, and how many speech sessions began.
# sent_since <those marks>: each request that came after, whatever the model, as {"to", "body"}, a line
# each, and the settings of the speech sessions that began. Both fail when the rig shows nothing. The
# other stand-ins (Google, GitHub) write what they get in the app's folder, where forget_kept looks.
sent_marks() {
  local said speech
  said=$(rig_get /rig/said | jq -c 'map_values(map_values(length))' 2> /dev/null)
  speech=$(rig_get /rig/speech-starts | jq length 2> /dev/null)
  [ -n "$said" ] && [ -n "$speech" ] && echo "{\"said\":$said,\"speech\":$speech}"
}
sent_since() {
  local said speech
  said=$(rig_get /rig/said | jq -c --argjson was "$1" 'to_entries[] | .key as $port | .value | to_entries[]
    | .key as $model | .value[($was.said[$port][$model] // 0):][] | {to: $model, body: .}' 2> /dev/null) || return 1
  speech=$(rig_get /rig/speech-starts | jq -c --argjson was "$1" '{to: "speech", body: .[$was.speech:]}' 2> /dev/null) || return 1
  [ -n "$said" ] && [ -n "$speech" ] && printf '%s\n' "$said" "$speech"
}
forget_while_chat_is_used() {
  local why="" page="people/Alex Example.md" thread said agent left pasted failed mark got
  went_on() { [ "$(asked_of rig-agent)" != "$agent" ] || [ "$(turns_of "$thread")" != "answered:|answered:" ]; }
  if ! learn_restart forget_config || ! agent_opened; then
    why="the app did not start again with the agent"
  elif remember_said "Hyper, remember that Alex Example $FORGET_FACT"; ! until_n 15 known_has "$page" "- $FORGET_FACT"; then
    why="it was not remembered: $(pill_text)"
  fi
  clear_pill
  if [ -z "$why" ]; then
    thread=$(chat_asks music1 null "$FORGET_TASK")
    invoke music2 chat_ask "{\"thread\":${thread:-null},\"text\":\"And how many chairs are there?\"}"
    answer music2 > /dev/null
    if ! turn_is "music room" 1 "answered:" || [ "$(turns_of "$thread")" != "answered:|answered:" ]; then
      why="the agent's chat: $(turn_of "music room"), and $(turns_of "${thread:-0}")"
    elif ! open_home home || ! forget_open; then
      why="no card of Forget: $(js home 'return document.body.innerText.slice(0, 300)')"
    fi
    clear_pill
  fi
  if [ -z "$why" ]; then
    pasted=$(insert_times | grep -c .)
    if [ "$(rig_post /rig/hold-answer/on | jq -r '.hold_answer' 2> /dev/null)" != true ]; then
      why="the rig kept no answer going"
    elif ! forget_press Forget all || ! until_n 4 forget_waits; then
      why="Forget did not wait for the answer: $(forget_says)"
    elif ! key_pressed || ! until_n 4 in_progress || ! forget_waits; then
      why="no dictation began while Forget waited: $(pill_text), $(forget_says)"
    elif ! until_n 30 inserts_kept $((pasted + 1)) || ! why=$(insert_verdict $((pasted + 1)) 1500); then
      why="a dictation while Forget waited: ${why:-it was not pasted}"
    elif ! until_n 10 page_has home "Your knowledge is changing right now. Try again in a moment."; then
      why="Forget did not give up: $(forget_says)"
    elif ! known_has "$page" "- $FORGET_FACT"; then
      why="Forget gave up, and the fact is gone"
    fi
    rig_post /rig/hold-answer/off > /dev/null
    until_n 10 not_busy
    clear_pill
    if [ -z "$why" ]; then
      forget_press Done
      js home "[...document.querySelectorAll('#knowledge-fact button')].find(b => b.innerText.trim() === 'Forget…')?.click(); return true" > /dev/null
      if ! until_n 10 page_has home "This cannot be undone"; then why="Forget did not open again: $(forget_says)"; fi
    fi
  fi
  if [ -z "$why" ]; then
    said=$(newest_done)
    pasted=$(insert_times | grep -c .)
    if ! forget_hold || ! forget_press Forget all || ! until_n 10 forget_held; then
      why="Forget was not kept back: $(js home 'return document.querySelector("#forget")?.innerText')"
    elif ! key_pressed || ! until_n 30 newer_done "${said:-0}" || ! until_n 10 not_busy; then
      why="a dictation did not end while Forget was under way: $(pill_text)"
    elif ! until_n 10 inserts_kept $((pasted + 1)) || ! why=$(insert_verdict $((pasted + 1)) 1500); then
      why="a dictation while Forget was under way: ${why:-it was not pasted}"
    else
      # A spoken question is refused at once, and kept with its sound.
      failed=$(newest_failed)
      agent=$(asked_of rig-agent)
      if ! key_pressed || ! until_n 30 newer_failed "$failed" || ! until_n 10 not_busy; then
        why="a spoken question was not refused: $(pill_text)"
      elif ! until_n 5 page_has pill "Your knowledge is changing right now · Retry"; then
        why="the refusal of a spoken question says: $(pill_text)"
      elif ! kept_with_its_sound "$(newest_failed)"; then
        why="a refused question was not kept with its sound"
      elif [ "$(sql "SELECT message FROM dictations WHERE id = $(newest_failed)")" != "Your knowledge is changing right now. Try again in a moment." ]; then
        why="History does not say why the question was refused"
      elif [ "$(asked_of rig-agent)" != "$agent" ]; then
        why="a refused question went to the agent's model"
      elif ! forget_held; then
        why="Forget went on before they had ended"
      fi
      clear_pill
    fi
    forget_let_go
    if [ -z "$why" ] && ! until_n 20 page_has home "Something changed. Look again"; then
      why="the dictation was not seen: $(js home 'return document.querySelector("#forget")?.innerText')"
    fi
  fi
  if [ -z "$why" ]; then
    agent=$(asked_of rig-agent)
    # A card made again keeps its Forget off for a second (R-126).
    if ! is_number "$agent" || ! forget_hold || ! until_n 4 forget_press Forget all || ! until_n 10 forget_held; then
      why="Forget was not kept back again: $(js home 'return document.querySelector("#forget")?.innerText')"
    elif ! mark=$(sent_marks); then
      why="the rig does not show what was asked before"
    else
      invoke music3 chat_ask "{\"thread\":$thread,\"text\":\"And when is it free?\"}"
      if until_n 5 went_on; then why="a question did not wait for Forget: $(turns_of "$thread")"; fi
      if ! forget_held; then why="${why:-Forget went on by itself}"; fi
    fi
    forget_let_go
    if [ -z "$why" ] && ! until_n 20 forget_said; then
      why="it did not say Forgotten: $(js home 'return document.querySelector("#forget")?.innerText')"
    elif [ -z "$why" ] && [ "$(answer music3 | jq -r 'has("ok")' 2> /dev/null)" != true ]; then
      why="the question that waited had no answer: $(answer music3)"
    elif [ -z "$why" ] && [ "$(asked_of rig-agent)" = "$agent" ]; then
      why="the agent's model did not get the question that waited"
    elif [ -z "$why" ] && { ! got=$(sent_since "$mark") || ! grep -q '^{"to":"rig-agent"' <<< "$got"; }; then
      why="the rig does not show what the agent's model got"
    elif [ -z "$why" ] && grep -qiF "$FORGET_WORD" <<< "$got"; then
      why="its word was sent after Forget, to: $(grep -iF "$FORGET_WORD" <<< "$got" | jq -rs 'map(.to) | unique | join(", ")')"
    elif [ -z "$why" ]; then
      left=$(forget_kept)
      if [ -n "$left" ]; then why="its word is still in: $(echo "$left" | tr '\n' ' ')"; fi
    fi
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report forget_while_chat_is_used "$why"
}
forget_said() { [ "$(js home 'return document.querySelector("#forget h2")?.innerText')" = '"Forgotten"' ]; }

# M-9 of docs/results/0-3-1-hands-on-steps.md, typed in the quick sheet's box: a question after
# the name is asked in Chat without the name, in the store and on the page; the answer is the
# cleanup stand-in's words.
a_typed_question_reaches_chat() {
  local asked thread
  invoke ask sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$question" '$t')}"
  asked=$(answer ask)
  thread=$(echo "$asked" | jq -r '.ok.thread // empty' 2> /dev/null)
  if ! [[ "$thread" =~ ^[0-9]+$ ]]; then
    not_ok "a_typed_question_reaches_chat" "the box answered: $asked"
    return
  fi
  invoke pop sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
  answer pop > /dev/null
  until_n 10 home_is_open
  if ! asked_without_the_name "$thread"; then
    not_ok "a_typed_question_reaches_chat" "thread $thread's question and title in the store: $(sql "SELECT question FROM chat_turns WHERE thread_id = $thread") | $(sql "SELECT title FROM chat_threads WHERE id = $thread")"
  elif until_n 15 chat_shows && ! page_has home "Hyper, what is"; then
    ok "a_typed_question_reaches_chat"
  else
    not_ok "a_typed_question_reaches_chat" "thread $thread; Chat page: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
  fi
  gone_home
}

# #1027 (owner's feedback 22): the task store's newest task titled exactly <title>, case kept.
task_titled() {
  local db="${data_dir:-$work/data}/hyperme.sqlite3"
  [ -f "$db" ] && sqlite3 "file:$db?mode=ro" "SELECT id FROM task WHERE title = '$1' ORDER BY id DESC LIMIT 1" 2> /dev/null | grep -q .
}
task_id() {
  sqlite3 "file:${data_dir:-$work/data}/hyperme.sqlite3?mode=ro" "SELECT id FROM task WHERE title = '$1' ORDER BY id DESC LIMIT 1" 2> /dev/null
}
# Home's page holds <title>, case kept (page_has ignores case).
home_shows_exactly() {
  [ "$(js home "return document.body.innerText.includes($(jq -n --arg t "$1" '$t'))")" = true ]
}
# typed_task <test> <words> <title>: <words> typed in the quick sheet's box; the router's stage 3
# gets the scenario's scripted add_tasks call, whose title is lower-case as a model may write it.
# The store must hold the task as <title>, with its capital, and Today must show it so.
typed_task() {
  local id
  invoke task sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$2" '$t')}"
  answer task > /dev/null
  if ! until_n 15 task_titled "$3"; then
    not_ok "$1" "no task titled '$3' in the store; newest: $(sqlite3 "file:${data_dir:-$work/data}/hyperme.sqlite3?mode=ro" 'SELECT title FROM task ORDER BY id DESC LIMIT 3' 2> /dev/null | tr '\n' '|')"
    clear_pill
    return
  fi
  id=$(task_id "$3")
  clear_pill
  invoke open sheet_review "{\"place\":{\"kind\":\"today\",\"task\":$id}}"
  answer open > /dev/null
  if until_n 10 home_is_open && until_n 15 home_shows_exactly "$3"; then
    shot home "$1"
    ok "$1"
  else
    not_ok "$1" "task $id; Today: $(js home 'return document.body.innerText.slice(0, 300)')"
  fi
  gone_home
}
a_typed_task_starts_with_a_capital() {
  typed_task a_typed_task_starts_with_a_capital "Hyper, add a task: call the bank" "Call the bank"
}
a_spanish_typed_task_starts_with_a_capital() {
  typed_task a_spanish_typed_task_starts_with_a_capital "Hyper, añade una tarea: llamar al banco" "Llamar al banco"
}

# undo_page_verdict <given> <ended> <left>: #1345: the command gave the task a day and a due time
# (`when_of` read it), Undo on the Commands page ended it as undone, and the task has neither
# again. Says each fault.
undo_page_verdict() {
  local bad=0
  case "$1" in
    *-*-*" "*-*-*" 10:00"*) ;;
    *) echo "the command did not give the task tomorrow and 10:00: '$1'"; bad=1 ;;
  esac
  if [ "$2" != undone ]; then echo "Undo on the Commands page did not end the command as undone: '$2'"; bad=1; fi
  if [ "$3" != "none none none" ]; then echo "after Undo the task still has a day or a due time it did not have: '$3'"; bad=1; fi
  return "$bad"
}
# when_of <title>: that task's day, due date and due time, "none" for each it does not have.
when_of() {
  task_db "SELECT coalesce(day, 'none') || ' ' || coalesce(due_date, 'none') || ' ' || coalesce(due_time, 'none')
    FROM task WHERE title = '$1' ORDER BY id DESC LIMIT 1"
}
has_due_time() { case "$(when_of "$1")" in "" | *" none") return 1 ;; esac; }
# command_ended <words>: how the newest command said with them ended; its row is written when its
# card goes.
command_ended() { sql "SELECT outcome FROM command_log WHERE said LIKE '%$1%' ORDER BY id DESC LIMIT 1"; }
command_ended_as() { [ "$(command_ended "$1")" = "$2" ]; }
# undo_on_page <words>: goes to Home's Commands page and presses Undo on the row that shows them;
# fails while there is no such row or button. retry_on_page <words>: the same for Retry.
undo_on_page() { on_commands_page "$1" Undo; }
retry_on_page() { on_commands_page "$1" Retry; }
on_commands_page() { # words, button
  [ "$(js home "if (location.hash !== '#commands') { location.hash = 'commands'; return false; }
    const row = [...document.querySelectorAll('#page-commands .row')].find(r => r.innerText.includes('$1'));
    const button = row && [...row.querySelectorAll('button')].find(b => b.innerText.trim() === '$2');
    if (button) button.click(); return !!button")" = true ]
}
# #1345: a task with no day and no due time gets both by a typed command (the scenario's scripted
# update_task call); Undo on the Commands page, which reads the undo kept as JSON, takes both away.
the_commands_page_undoes_a_first_due_time() {
  local t=the_commands_page_undoes_a_first_due_time title="Send the tax form" given="" ended="" left=""
  seed_today_task "$title" > /dev/null
  if [ "$(when_of "$title")" = "none none none" ]; then
    invoke task sheet_ask '{"thread":null,"text":"Hyper, move the tax form to tomorrow, due tomorrow at 10"}'
    answer task > /dev/null
    until_n 15 has_due_time "$title"
    given=$(when_of "$title")
    clear_pill
    until_n 10 command_ended_as "the tax form" "done"
    if open_home home && until_n 15 undo_on_page "the tax form"; then until_n 10 command_ended_as "the tax form" undone; fi
    ended=$(command_ended "the tax form")
    left=$(when_of "$title")
    shot home "$t"
    gone_home
  fi
  unseed_task "$title"
  report "$t" "$(undo_page_verdict "$given" "$ended" "$left")"
}

# Issue 1361: the done card, by a typed command that adds a task. It has to be there past the 5 s it
# had before, so each test looks at 7 s.
done_card_up() { [ "$(js pill "return document.querySelector('#card:not([hidden]) h1')?.innerText ?? ''")" = '"Added"' ]; }
done_card_gone() { ! done_card_up; }
# done_card_for <words> <title>: types the command and waits for its card; fails when none shows.
done_card_for() {
  clear_pill
  invoke task sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$1" '$t')}"
  answer task > /dev/null
  until_n 15 task_titled "$2" && until_n 5 done_card_up
}
# done_card_verdict <shown> <line> <at 7 s> <left> <ended> <status>: AC-1, AC-2. Says each fault.
done_card_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "no done card showed"; return 1; fi
  if [ "$2" != true ]; then echo "the card has no line that runs: '$2'"; bad=1; fi
  if [ "$3" != yes ]; then echo "the card was gone before 7 s"; bad=1; fi
  if [ "$4" != yes ]; then echo "the card was still there after 15 s"; bad=1; fi
  if [ "$5" != "done" ]; then echo "the command did not end as done: '$5'"; bad=1; fi
  if [ "$6" != open ]; then echo "the task was not kept: '$6'"; bad=1; fi
  return "$bad"
}
done_card_stays() {
  local t=done_card_stays title="Water the plants" shown=no line="" late=no left=no
  if done_card_for "Hyper, add a task: water the plants" "$title"; then
    shown=yes
    line=$(js pill "return !!document.querySelector('#card .time-left.running')")
    shot pill "$t"
    sleep 7
    if done_card_up; then late=yes; fi
    if until_n 8 done_card_gone; then left=yes; fi
    until_n 5 command_ended_as "water the plants" "done"
  fi
  report "$t" "$(done_card_verdict "$shown" "$line" "$late" "$left" "$(command_ended "water the plants")" "$(task_status "$(task_id "$title")")")"
}
# line_stopped: the card's line is there and does not run (AC-5: a dictation stops it).
line_stopped() { [ "$(js pill "return !!document.querySelector('#card .time-left:not(.running)')")" = true ]; }
card_shows_keys() { js pill "return document.querySelector('#card').innerText.includes('⌘Z')"; }
# shellcheck disable=SC2329 # called through until_n, in scripts/rig-live.sh
keys_on_card() { [ "$(card_shows_keys)" = true ]; }
undone_card_up() { [ "$(js pill "return document.querySelector('#card:not([hidden]) h1')?.innerText ?? ''")" = '"Undone"' ]; }
# undone_as <words>: the card that says Undone is up, and once it is closed the log has the command as
# undone. A command is written there when its last card goes, and that one stays for its own time.
undone_as() {
  until_n 10 undone_card_up || return 1
  clear_pill
  until_n 10 command_ended_as "$1" undone
}
# after_dictation_verdict <stopped> <up at 6 s after> <pressed> <ended>: AC-5. The card showed 4 s before
# the press, so 6 s after the dictation its first 10 s are long over. Its ⌘Z is a real key's: this copy
# holds none, so live::undo_key_after_a_dictation_goes_to_the_app looks at that. Says each fault.
after_dictation_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "the line did not stop for the dictation"; bad=1; fi
  if [ "$2" != yes ]; then echo "the card was gone 6 s after the dictation"; return 1; fi
  if [ "$3" != true ]; then echo "no Undo to press after the dictation: '$3'"; bad=1; fi
  if [ "$4" != undone ]; then echo "the command did not end as undone: '$4'"; bad=1; fi
  return "$bad"
}
# keep_line: from now on the pill's page notes each change of the done card's line with its time, in ms:
# runs, stopped, none (a card with no line) or gone (no done card). A look from here takes a while on a
# slow Mac and can miss the second or so the line stands still.
keep_line() {
  js pill "const kept = window.__line = [];
    const look = () => {
      const up = document.querySelector('#card:not([hidden]) h1')?.innerText === 'Added', line = document.querySelector('#card .time-left');
      const is = !up ? 'gone' : !line ? 'none' : line.classList.contains('running') ? 'runs' : 'stopped';
      if (kept.at(-1)?.[1] !== is) kept.push([Math.round(performance.now()), is]);
    };
    window.__lineWatch?.disconnect();
    look();
    (window.__lineWatch = new MutationObserver(look)).observe(document.body, { subtree: true, childList: true, attributes: true });
    return true" > /dev/null
}
line_kept() { js pill "return window.__line ?? []"; }
page_now() { js pill "return Math.round(performance.now())"; }
# line_stopped_and_went_on <what the page kept> <ms of the press>: within 5 s of the press the line stood
# still, and what came next is that it runs.
line_stopped_and_went_on() {
  [ -n "$1" ] && [ -n "$2" ] && echo "$1" | jq -e --argjson press "$2" \
    '. as $l | any(range(length - 1); $l[.][1] == "stopped" and $l[. + 1][1] == "runs" and $l[.][0] >= $press and $l[.][0] <= $press + 5000)' > /dev/null 2>&1
}
# line_wait <what the page kept> <its clock now>: how many seconds are left of the 6 after the line last began
# to run; 6 when that is not known.
line_wait() {
  jq -rn --argjson l "${1:-null}" --argjson now "${2:-null}" \
    '([$l // [] | .[] | select(.[1] == "runs") | .[0]] | last) as $on
     | if $on == null or $now == null then 6 else [[0, 6000 - ($now - $on)] | max, 6000] | min / 1000 end' 2> /dev/null || echo 6
}
line_went_on() { line_stopped_and_went_on "$(line_kept)" "$1"; }
done_card_after_a_dictation() {
  local t=done_card_after_a_dictation stopped=no up=no pressed="" sent="" at=""
  if done_card_for "Hyper, add a task: feed the cat" "Feed the cat"; then
    keep_line
    sleep 4
    at=$(page_now)
    sent=$(rig_post /rig/press)
    if until_n 15 line_went_on "$at"; then stopped=yes; fi
    until_n 15 not_busy
    # 6 s from the line's new start, by the page's clock, and one look that also presses: what a slow Mac
    # takes for each look is not time the card had.
    sleep "$(line_wait "$(line_kept)" "$(page_now)")"
    pressed=$(js pill "if (document.querySelector('#card:not([hidden]) h1')?.innerText !== 'Added') return 'gone';
      const undo = [...document.querySelectorAll('#card .keys button')].find(b => b.innerText.startsWith('Undo'));
      if (undo) undo.click(); return !!undo")
    if [ "$pressed" != '"gone"' ]; then up=yes; fi
    # Text left on the clipboard has a card of its own to show, so the done card rightly goes.
    say "#   the press at $at: $sent; the card's line, by the page (ms): $(line_kept); now $(page_now)"
    say "#   the dictation ended as (outcome and ms): $(insert_times | tail -1); dictations so far: $(insert_times | grep -c .)"
    if [ "$up" = yes ]; then undone_as "feed the cat"; fi
  fi
  report "$t" "$(after_dictation_verdict "$stopped" "$up" "$pressed" "$(command_ended "feed the cat")")"
  clear_pill
}
# undo_late_verdict <pressed> <ended> <task>: AC-3: Undo pressed 7 s after the card showed took
# the task away. Says each fault.
undo_late_verdict() {
  local bad=0
  if [ "$1" != true ]; then echo "no Undo to press 7 s after the card showed: '$1'"; bad=1; fi
  if [ "$2" != undone ]; then echo "the command did not end as undone: '$2'"; bad=1; fi
  if [ "$3" = open ]; then echo "the task is still open"; bad=1; fi
  return "$bad"
}
undo_late_on_the_card() {
  local t=undo_late_on_the_card title="Buy the stamps" pressed=""
  if done_card_for "Hyper, add a task: buy the stamps" "$title"; then
    sleep 7
    pressed=$(js pill "const undo = [...document.querySelectorAll('#card .keys button')].find(b => b.innerText.startsWith('Undo'));
      if (undo) undo.click(); return !!undo")
    undone_as "buy the stamps"
  fi
  report "$t" "$(undo_late_verdict "$pressed" "$(command_ended "buy the stamps")" "$(task_status "$(task_id "$title")")")"
  clear_pill
}

# #1301: stand-ins for the tools HyperMe starts; each notes its name when it runs, and none may
# (scripts/rig-e2e.sh, launch).
other_tools() { # <folder> <file for the names>
  local name
  mkdir -p "$1"
  for name in open osascript sysctl sw_vers date ps id sh; do
    printf '#!/bin/sh\necho %s >> "%s"\n' "$name" "$2" > "$1/$name"
    chmod +x "$1/$name"
  done
}
# tools_verdict <report_build's answer> <macOS version> <file for the names>: what is wrong, one
# line each; nothing when the report holds what the system's own tools say and no other tool ran.
tools_verdict() {
  local text
  text=$(echo "$1" | jq -r '.ok.text // empty' 2> /dev/null)
  case "$text" in *"macOS $2"*) ;; *) echo "the report does not name macOS $2" ;; esac
  case "$text" in *"$(date +%Y)-"*) ;; *) echo "the report has no date" ;; esac
  if [ -s "$3" ]; then echo "other tools ran: $(sort -u "$3" | tr '\n' ' ')"; fi
}
# untold <windows> <pid> [<name>]: the window server's list has a window of that process, of that name
# when one is given, marked `?`: it came or went while the list was read (scripts/rig-windows.swift).
# It is not on screen and not gone: a check that needs it reads again within its limit, or fails.
untold() {
  awk -F'\t' -v pid="$2" -v name="${3:-}" '$2 == pid && $5 == "?" && (name == "" || $10 == name) { found = 1 } END { exit !found }' "$1" 2> /dev/null
}
# window_of <app> [<window>]: `pid x y width height` of that app's first window on screen, or of its
# window of that name; fails with none.
window_of() {
  rw list | awk -F'\t' -v app="$1" -v name="${2:-}" \
    '$3 == app && $5 == 1 && (name == "" || $10 == name) { print $2, $6, $7, $8, $9; found = 1; exit } END { exit !found }'
}
shows() { window_of "$@" > /dev/null; }
save_panel_pid() { [ -n "$pid" ] && pgrep -P "$pid" -f '^/usr/bin/osascript -e POSIX path of' | head -1; }
save_panel_up() { [ -n "$(save_panel_pid)" ]; }
save_panel_gone() { ! save_panel_up; }
# AC-1 and AC-3: the report has the system's facts, a System Settings page opens, the report's save
# panel waits for an answer (the program that shows it ends at once when it cannot), and in the
# whole run none of the other tools ran.
the_apps_tools_are_the_systems() {
  local why="" saved panel
  invoke report report_build '{"description":"","includeReports":false,"fromItem":null}'
  why=$(tools_verdict "$(answer report)" "$(sw_vers -productVersion)" "$work/other-tools.txt")
  invoke opened settings_open '{"what":"microphone"}'
  if [ "$(answer opened | jq -c 'has("ok")' 2> /dev/null)" != true ] || ! until_n 20 shows "System Settings"; then why="$why; no System Settings page"; fi
  invoke saved report_save '{"text":"a report"}'
  until_n 15 save_panel_up
  panel=$(save_panel_pid)
  sleep 3
  if [ -z "$panel" ] || [ "$(save_panel_pid)" != "$panel" ]; then why="$why; no save panel"; fi
  say "#   windows with the save panel up: $(rw list | awk -F'\t' '$5 == 1 { printf "%s (pid %s, %sx%s); ", $3, $2, $8, $9 }')"
  # Its own process, by its number: the app then reads that nothing was chosen.
  if save_panel_up; then kill "$(save_panel_pid)"; fi
  saved=$(answer saved)
  if [ "$(echo "$saved" | jq -c 'has("ok") and .ok == null' 2> /dev/null)" != true ]; then why="$why; the closed panel answered $saved"; fi
  if [ -s "$work/other-tools.txt" ]; then why="$why; other tools ran: $(sort -u "$work/other-tools.txt" | tr '\n' ' ')"; fi
  if [ -z "$why" ]; then ok "the_apps_tools_are_the_systems"; else not_ok "the_apps_tools_are_the_systems" "$why"; fi
}
# AC-3: a test copy never opens itself again (#750), so the script that does it for the installed
# app is run here as the app runs it, on an app of the system's that is not running.
reopen_script() { sed -n 's/^pub(crate) const REOPEN: &str = "\(.*\)";$/\1/p' "$root/app/src-tauri/src/walkthrough.rs" | sed 's/\\"/"/g'; }
chess_pid() { pgrep -f '^/System/Applications/Chess.app/Contents/MacOS/Chess' | head -1; }
chess_runs() { [ -n "$(chess_pid)" ]; }
the_reopen_script_opens_a_bundle() {
  local script
  script=$(reopen_script)
  if [ -z "$script" ] || [ -z "$pid" ] || chess_runs; then
    not_ok "the_reopen_script_opens_a_bundle" "nothing to run it with: script \"$script\", app \"$pid\""
    return
  fi
  /bin/sh -c "$script" /System/Applications/Chess.app
  if until_n 20 chess_runs; then
    ok "the_reopen_script_opens_a_bundle"
    kill "$(chess_pid)" 2> /dev/null
  else
    not_ok "the_reopen_script_opens_a_bundle" "it opened nothing in 20 s"
  fi
}

# #1318 AC-1: "Get a key" on a provider whose key page is an address only this test has, on this
# machine: the address is asked for there, and the default browser has a window on screen. No page
# is served, and nothing leaves the runner for it.
default_browser() {
  osascript -l JavaScript -e 'ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.URLForApplicationToOpenURL($.NSURL.URLWithString("https://example.com")).path.js' 2> /dev/null \
    | sed -n 's|.*/\(.*\)\.app$|\1|p'
}
listen() { nc -d -l 127.0.0.1 "$1" > "$2" & listener=$!; }
asked_for() { [ -s "$work/link.bin" ]; }
key_page() { # <address>: the rig's speech provider gets that key page in the config
  local config="${data_dir:-$work/data}/config.toml"
  awk -v url="$1" '{ print } $0 == "[providers.rig-speech]" { print "key_url = \"" url "\"" }' "$config" > "$work/config.new" \
    && cp "$work/config.new" "$config"
}
a_link_opens_in_the_browser() {
  local t=a_link_opens_in_the_browser why="" at browser before said listener=""
  if [ -z "$pid" ]; then not_ok "$t" "no app runs"; return; fi
  browser=$(default_browser)
  before=$(window_of "$browser")
  at=$((40000 + RANDOM % 9000))
  key_page "https://127.0.0.1:$at/"
  : > "$work/link.bin"
  listen "$at" "$work/link.bin"
  invoke link provider_key_page '{"provider":"rig-speech"}'
  said=$(answer link)
  until_n 30 asked_for || why="the link's address was never asked for (the app answered $said)"
  if [ -z "$browser" ] || ! until_n 20 shows "$browser"; then why="${why:+$why; }no window of the default browser ('$browser')"; fi
  if [ -n "$listener" ]; then kill "$listener" 2> /dev/null; fi
  # Only a browser this test started.
  if [ -z "$before" ] && [ -n "$browser" ] && shows "$browser"; then kill "$(window_of "$browser" | cut -d' ' -f1)"; fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}
# #1318 AC-2: Settings' "Show in Finder" opens the samples folder: a Finder window of that name,
# which was not there before.
show_in_finder_opens_the_folder() {
  local t=show_in_finder_opens_the_folder why="" said
  if shows Finder samples; then
    why="Finder showed a window named samples before"
  else
    invoke folder samples_reveal '{}'
    said=$(answer folder)
    until_n 20 shows Finder samples || why="no Finder window named samples (the app answered $said)"
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}
# #1318 AC-3: a name typed in the save panel, then ↵, with real keys: the report is in Downloads
# under that name, whole, and the app says that place. The panel opens with the name selected but
# not its .txt, which it may keep or not: the name typed is one only this run has, without it.
a_saved_report_is_where_the_panel_says() {
  local t=a_saved_report_is_where_the_panel_says why="" said at x y w name="rig report $RANDOM$RANDOM" text="a report saved by the rig" file
  invoke kept report_save "{\"text\":\"$text\"}"
  if ! until_n 15 save_panel_up || ! until_n 15 shows osascript; then
    why="no save panel"
  else
    at=$(window_of osascript)
    read -r _ x y w _ <<< "$at"
    # Its top edge, where it has no control: the panel then has the keys.
    real_gesture click $((x + w / 2)) $((y + 8))
    real_gesture type "$name" hid
    mkdir -p "$work/shots"
    screencapture -x "$work/shots/$t.png" 2> /dev/null
    real_gesture key return hid
    until_n 15 save_panel_gone || why="the panel stayed after ↵"
    if save_panel_up; then kill "$(save_panel_pid)"; fi
    said=$(answer kept)
    file=$(echo "$said" | jq -r '.ok // empty' 2> /dev/null)
    case "$file" in
      "$HOME/Downloads/"*/*) why="${why:+$why; }the app answered $said, a folder below Downloads" ;;
      "$HOME/Downloads/"*"$name"*)
        if [ "$(cat "$file" 2> /dev/null)" != "$text" ]; then why="${why:+$why; }no whole report at $file"; fi
        rm -f "$file"
        ;;
      *) why="${why:+$why; }the app answered $said, not $name in Downloads" ;;
    esac
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}

# #1318 AC-4: HyperMe opens itself again. `installed_pids` and `installed_version` (the running
# processes of /Applications/HyperMe.app and its version) and `start_installed` (starts it under a
# scenario; sets pid and session) are scripts/update-test.sh's, whose `reopen` runs these.
#
# came_back <old pid>: that process is gone and the installed app runs in another.
came_back() { ! kill -0 "$1" 2> /dev/null && installed_pids | grep -qvx "$1"; }
# opens_again <command…>: runs the command that restarts the app; again_why says why when HyperMe
# did not end, did not come back once, or did not stay for 5 s. pid is then the new process.
again_why=""
# The copy that came back runs under the scenario: it wrote the scenario's config anew.
in_the_scenario() { grep -qx '\[providers.rig-speech\]' "$data_dir/config.toml" 2> /dev/null; }
opens_again() {
  local old=$pid waited=0
  again_why=""
  if [ -z "$old" ]; then again_why="no app runs"; return 1; fi
  # The copy that comes back starts under the same scenario while this one may still hold its
  # stand-ins' ports; without a config it takes ports of its own (rig.rs, prepare).
  rm -f "$data_dir/config.toml"
  "$@"
  session=""
  # The copy that ends reads its config again, as at the end of a meeting, and writes the default for the
  # missing one, which the scenario refuses. The scenario's own is the next copy's, which may start
  # while this one still ends.
  while [ "$waited" -lt 1200 ] && kill -0 "$old" 2> /dev/null; do
    [ ! -e "$data_dir/config.toml" ] || in_the_scenario || rm -f "$data_dir/config.toml"
    sleep 0.1
    waited=$((waited + 1))
  done
  if ! until_n 120 came_back "$old"; then
    if kill -0 "$old" 2> /dev/null; then again_why="it never ended"; else again_why="it ended and nothing opened it again in 120 s"; fi
    return 1
  fi
  pid=$(installed_pids | grep -vx "$old" | head -1)
  sleep 5
  if ! kill -0 "$pid" 2> /dev/null; then again_why="it opened again (pid $pid) and ended within 5 s"; return 1; fi
  if [ "$(installed_pids | sort -u | grep -c .)" != 1 ]; then again_why="more than one copy runs: $(installed_pids | xargs)"; return 1; fi
  if ! until_n 20 in_the_scenario; then again_why="it opened again (pid $pid) outside the scenario"; return 1; fi
}
again() { # <test> <command…>
  local t=$1
  shift
  if opens_again "$@"; then ok "$t"; else not_ok "$t" "$again_why"; fi
}
press_relaunch() { invoke relaunch onboarding_relaunch '{"step":"permissions"}'; }
relaunch_opens_hyperme_again() {
  start_installed || { not_ok relaunch_opens_hyperme_again "the installed app did not start"; return; }
  again relaunch_opens_hyperme_again press_relaunch
}
# runs: each copy's `start <pid>` and `exit <pid>` in the order they came (rig.rs, note_run).
runs() { cat "$work/logs/runs.txt" 2> /dev/null; }
# ended_first <old pid> <new pid>: the old copy's Exit ran once, then exactly one copy started, the
# new one. A copy that was replaced without its Exit wrote no `exit` line.
ended_first() {
  runs | awk -v old="$1" -v new="$2" '
    $1 == "exit" && $2 == old { exits++ }
    $1 == "start" && exits { starts++; last = $2 }
    $1 == "start" && $2 == new && !exits { early = 1 }
    END { exit !(exits == 1 && starts == 1 && last == new && !early) }'
}
key_pressed() { [ "$(rig_post /rig/press | jq -r '.sent // empty' 2> /dev/null)" = press ]; }
in_progress() { [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'recording'")" = 1 ]; }
kept_with_its_sound() { # <dictation id>
  [ -s "$data_dir/history/audio/$1.wav" ] && [ "$(sql "SELECT count(*) FROM dictations WHERE id = $1
    AND audio_bytes > 44 AND (state = 'failed' OR (state = 'done' AND text <> ''))")" = 1 ]
}
# #1465: Restart, pressed while a dictation waits for its transcript, runs the old copy's Exit and
# then opens one copy (AC-1, AC-2), and History has that dictation, with its sound (AC-3). Its text
# was not there yet, so today it is a failed dictation with Retry, as after Quit; done with its
# text is right too. The store is read, not the page: History lists every row that is not
# `recording`, and the new copy's driver may not have got the old one's port.
a_settings_restart_opens_hyperme_again() {
  local t=a_settings_restart_opens_hyperme_again why="" id="" old
  allow_installed
  start_installed || { not_ok "$t" "the installed app did not start"; return; }
  old=$pid
  if ! restart_offered; then
    not_ok "$t" "no Restart HyperMe after a setting was saved"
    return
  fi
  # Without a dictation the test is red, but the restart is still judged.
  if ! until_n 30 key_pressed; then
    why="the app takes no dictation key"
  elif ! until_n 10 in_progress; then
    why="no dictation in progress after the key"
  else
    id=$(sql "SELECT max(id) FROM dictations WHERE state = 'recording'")
    # The key is held 1.6 s; the stand-in answers 10 s after it is let go.
    sleep 3
    in_progress || why="the dictation was over before Restart"
  fi
  if ! opens_again press_restart; then
    why="${why:+$why; }$again_why"
  elif ! ended_first "$old" "$pid"; then
    why="${why:+$why; }pid $old did not run its Exit once before pid $pid, alone, started: $(runs | xargs)"
  fi
  if [ -n "$id" ] && ! until_n 10 kept_with_its_sound "$id"; then
    why="${why:+$why; }dictation $id after the restart: $(sql "SELECT state || ', ' || audio_bytes || ' bytes, ' || coalesce(text, 'no text') FROM dictations WHERE id = $id")"
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}
# one_panel <native|web>: a click on Hyper opens that quick panel and not the other; closed after.
# Prints why and fails otherwise.
one_panel() {
  local said=""
  mkdir -p "$work/panel"
  rig_post /rig/bubble-click > /dev/null
  if [ "$1" = web ]; then
    if ! until_n 10 web_sheet_shown; then said="no web panel 10 s after a click on Hyper"; fi
    sleep 1
    if panel_read; then said="${said:+$said; }the native panel shows"; fi
  else
    if ! until_n 10 panel_read; then said="no native panel 10 s after a click on Hyper"; fi
    if ! web_sheet_gone; then said="${said:+$said; }the web panel shows, or the page did not answer"; fi
  fi
  rig_post /rig/bubble-click > /dev/null
  sleep 1
  [ -z "$said" ] || { echo "$said"; return 1; }
}
# Spec 1049 AC-16 (R-17a): the way back as a person takes it, on the installed app: opened with
# `open --env HYPERME_NATIVE_PANEL=0` it has the old panel, still after it opens itself again, and
# opened as usual it has the native one.
the_old_panel_opens_on_the_installed_app() {
  local t=the_old_panel_opens_on_the_installed_app why="" usual
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  usual=(${session_env[@]+"${session_env[@]}"})
  session_env+=(HYPERME_NATIVE_PANEL=0)
  if ! start_installed; then
    why="the installed app did not start with the switch"
  elif ! why=$(one_panel web); then
    why="with the switch: $why"
  elif ! opens_again press_relaunch || ! driver_up; then
    why="with the switch, relaunched: ${again_why:-no driver}"
  elif ! why=$(one_panel web); then
    why="with the switch, relaunched: $why"
  fi
  session_env=(${usual[@]+"${usual[@]}"})
  if [ -z "$why" ]; then
    if ! start_installed; then
      why="the installed app did not start without the switch"
    elif ! why=$(one_panel native); then
      why="without the switch: $why"
    fi
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}
# #1318 AC-5: the menu's own check and Install, on an update signed with a key made for this run,
# whose public half this build has in place of the release's (e2e.yml).
UPDATE_TO=99.0.0
menu_line() { # <line>: opens the menu and presses it; the menu may still say something else
  local n
  for n in 1 2 3 4 5; do
    if tray_open "update-$n" > "$work/panel/update.txt" && tray_choose "$1"; then return 0; fi
    real_gesture key escape hid
    sleep 2
  done
  return 1
}
press_install() { menu_line "Install HyperMe $UPDATE_TO and restart"; }
the_install_button_updates_and_opens_hyperme_again() {
  local t=the_install_button_updates_and_opens_hyperme_again
  start_installed || { not_ok "$t" "the installed app did not start"; return; }
  mkdir -p "$work/panel"
  if ! menu_line "Check for updates…"; then
    not_ok "$t" "no Check for updates… in the menu: $(cat "$work/panel/update.txt" "$work/panel/chose.json" 2> /dev/null)"
  elif ! opens_again press_install; then
    # The menu's line says what stopped an update ("Update failed: …").
    tray_open update-after > "$work/panel/after.txt" 2>&1
    not_ok "$t" "$again_why; the menu: $(cat "$work/panel/after.txt" "$work/panel/chose.json" 2> /dev/null)"
  elif [ "$(installed_version)" != "$UPDATE_TO" ]; then
    not_ok "$t" "it opened again as $(installed_version), not $UPDATE_TO"
  else
    ok "$t"
  fi
}
# Spec 1293 AC-8 (R-17): Install pressed while a meeting is recorded. The menu says why nothing
# happens, the same process goes on recording and the app on disk is the old one; once the meeting is
# stopped, with nothing else pressed, HyperMe is updated and opens again.
UPDATE_WAITS="The update waits until the meeting ends"
# menu_says <line>: the menu, opened, has that line and it cannot be pressed. It is closed again,
# since the app changes no line of an open one.
menu_says() {
  local said=1
  if tray_open update-says > "$work/panel/update.txt"; then
    jq -se --arg t "$1" 'any(.[]; .role == "AXMenuItem" and .title == $t and .enabled == false)' \
      "$work/panel/tray.jsonl" > /dev/null 2>&1
    said=$?
  fi
  real_gesture key escape hid
  sleep 1
  return "$said"
}
# not_updated <version>: that one is still on disk, and the process that was started still records.
not_updated() { [ "$(installed_version)" = "$1" ] && [ "$(installed_pids)" = "$pid" ] && meet_recording; }
end_meeting() { invoke meet_end meetings_stop "{\"id\":\"$1\",\"asks\":false}"; }
update_waits_for_a_meeting() {
  local t=update_waits_for_a_meeting old id
  if ! reinstall_old || ! start_installed; then
    not_ok "$t" "the installed app did not start"
    return
  fi
  mkdir -p "$work/panel"
  old=$(installed_version)
  id=$(meet_begin)
  if [ -z "$id" ]; then
    not_ok "$t" "no meeting began: $(rig_get /rig/meeting) $(cat "$work/meet.refused" 2> /dev/null)"
  elif [ "$old" = "$UPDATE_TO" ] || ! not_updated "$old"; then
    not_ok "$t" "nothing to update while it records: version $old, $(rig_get /rig/meeting)"
  elif ! menu_line "Check for updates…" || ! press_install; then
    not_ok "$t" "no update to press in the menu: $(cat "$work/panel/update.txt" "$work/panel/chose.json" 2> /dev/null)"
  elif ! until_n 10 menu_says "$UPDATE_WAITS"; then
    not_ok "$t" "the menu does not say '$UPDATE_WAITS': $(cat "$work/panel/update-says-tray.jsonl" 2> /dev/null)"
  elif ! sleep 5 || ! not_updated "$old"; then
    not_ok "$t" "the meeting did not hold the update back: version $(installed_version), $(rig_get /rig/meeting)"
  elif ! opens_again end_meeting "$id"; then
    not_ok "$t" "after the meeting: $again_why"
  elif [ "$(installed_version)" != "$UPDATE_TO" ]; then
    not_ok "$t" "it opened again as $(installed_version), not $UPDATE_TO"
  else
    ok "$t"
  fi
}

# restart_offered: a setting changed in Settings shows "Restart HyperMe"; press_restart clicks it.
restart_offered() {
  open_home home
  until_n 10 privacy_selects
  js home "const s = document.querySelectorAll('#privacy select')[1]; s.value = 'unlimited';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  until_n 10 banner
}
press_restart() { js home "document.querySelector('#banner button.main').click(); return true" > /dev/null; }
# M-14: a setting saved shows "Restart HyperMe"; its button quits a test copy, which does not
# start again (#750). Last, since it ends the app.
restart_quits_a_test_copy() {
  local code again
  if ! restart_offered; then
    not_ok "restart_quits_a_test_copy" "no Restart HyperMe after a setting was saved"
    return
  fi
  press_restart
  if ! until_n 15 gone; then
    not_ok "restart_quits_a_test_copy" "still running 15 s after Restart HyperMe"
    return
  fi
  # The app is this script's child: a quit ends with 0, a crash or a signal does not.
  wait "$pid"
  code=$?
  pid=""
  session=""
  sleep 5
  # A restart would start the same binary again; only this run's binary is looked for.
  again=$(pgrep -f "^$binary" | tr '\n' ' ')
  if [ "$code" -ne 0 ]; then
    not_ok "restart_quits_a_test_copy" "it ended with status $code, not a quit"
  elif [ -z "$again" ]; then
    ok "restart_quits_a_test_copy"
  else
    not_ok "restart_quits_a_test_copy" "it quit, then started again: pids $again"
    # shellcheck disable=SC2086 # one word per pid
    kill $again 2> /dev/null
  fi
}

# --- Spec 975: the stand-in Google connector ---------------------------------------------------

# The stand-in's record (rig/google.rs, RECORD): one JSON line per request, a `start` line at
# each start after the first.
record() { cat "${data_dir:-$work/data}/google-calls.jsonl" 2> /dev/null; }
record_count() { record | grep -c .; }
# calls_since <n> <tool>: how many calls of <tool> the record holds after its first <n> lines.
calls_since() {
  record | tail -n +"$(($1 + 1))" | jq -c --arg t "$2" 'select(.rpc == "tools/call" and .tool == $t)' 2> /dev/null | grep -c .
}
# A forbidden tool or a token the stand-in does not know was asked for (R-4, R-5).
forbidden_lines() { record | jq -c 'select(.forbidden == true)' 2> /dev/null; }
# review <server>: Review on the rig account's <server>, as the account page's button does
# (`connectors_review`); runs its pulls now. Prints the command's answer.
review() {
  invoke "review_$1" connectors_review "{\"account\":\"$account\",\"server\":\"$1\"}"
  answer "review_$1"
}
tool_select() { [ "$(js home "return !!document.querySelector('select[aria-label=\"$1\"]')")" = true ]; }
tool_is() { [ "$(js home "return (document.querySelector('select[aria-label=\"$1\"]') || {}).value || null")" = "\"$2\"" ]; }
# open_account: Settings → Connectors → the rig account, its Tools shown.
open_account() {
  open_home home
  until_n 10 account_page_up
}
account_page_up() { settings_place "connectors/$account" "!!document.querySelector('select[aria-label=\"search_threads\"]')"; }
# set_tool <tool> <read|ask|off>: through the tool's own <select>, as a person's change does.
set_tool() {
  js home "const s = document.querySelector('select[aria-label=\"$1\"]'); s.value = '$2';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  until_n 10 tool_is "$1" "$2"
}
# tool_says <tool>: what the tool's own row says of the sync it stops or narrows (#1362).
tool_says() { js home "const s = document.querySelector('select[aria-label=\"$1\"]'); return ((s && s.closest('.row').querySelector('.sync-off')) || {}).textContent || ''"; }
tool_says_line() { [[ "$(tool_says "$1")" == *"$2"* ]]; }
# account_state: the account's state at the top of its page.
account_state() { js home "return (document.querySelector('#connectors .lead .state') || {}).textContent || ''"; }
account_state_is() { [[ "$(account_state)" == *"$1"* ]]; }
# line_gone <line> <tool>: the page is read (its tool's select is there), shows no <line>, and says
# "Works" at the top, so a page that cannot be read never passes for one without the line (review
# of PR 998).
line_gone() { tool_select "$2" && ! page_has home "$1" && account_state_is "Works"; }

# switched <test> <tool> <access> <state> <line> [while]: sets <tool> to <access> on the account
# page; the tool's own row must show <line> and the top of the page <state> (#1362); then runs
# <while>, a check of its own, which prints why it failed; then sets the tool back to Read, and
# both must go. Every test also asserts the record holds no forbidden line.
switched() {
  local t=$1 tool=$2 access=$3 state=$4 line=$5 check=${6:-} why=""
  if ! open_account; then
    not_ok "$t" "the account page showed no Tools: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
    gone_home
    return
  fi
  if ! set_tool "$tool" "$access"; then
    why="the select of $tool did not take $access"
  elif ! until_n 10 tool_says_line "$tool" "$line"; then
    why="no \"$line\" beside $tool set to $access, but: $(tool_says "$tool")"
  elif ! account_state_is "$state"; then
    why="the top of the page does not say \"$state\" with $tool set to $access, but: $(account_state)"
  elif [ -n "$check" ]; then
    why=$("$check")
  fi
  # Back to Read whatever happened, so the next test starts from the shipped switches.
  if ! set_tool "$tool" read; then
    [ -n "$why" ] || why="the select of $tool did not go back to read"
  elif [ -z "$why" ] && ! until_n 10 line_gone "$line" "$tool"; then
    why="\"$line\" still shows with $tool back to Read, or the top is not Works: $(account_state)"
  fi
  if [ -z "$why" ] && [ -n "$(forbidden_lines)" ]; then
    why="the stand-in recorded a forbidden call: $(forbidden_lines | head -1)"
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
  gone_home
}

# reviewed <off server> <on server> <off tool> <on tool>: Review on both servers (the preset's ids,
# gmail and calendar); both must answer, and the record must show the review's <on tool> (so the
# reviews ran) and no <off tool>.
reviewed() {
  local mark on off after first second
  mark=$(record_count)
  first=$(review "$1")
  second=$(review "$2")
  on=$(calls_since "$mark" "$4")
  off=$(calls_since "$mark" "$3")
  # Each Review must have answered, or one that failed before calling anything would pass for
  # one that left the switched tool alone (the first run's "mail" was no server).
  if ! echo "$first" | jq -e 'has("ok")' > /dev/null 2>&1 || ! echo "$second" | jq -e 'has("ok")' > /dev/null 2>&1; then
    echo "a Review did not answer: $1 said $first; $2 said $second"
  elif [ "$on" -lt 1 ]; then
    after=$(record | tail -n "+$((mark + 1))" | jq -c '[.path, .tool]' 2> /dev/null | tr '\n' ' ')
    echo "the reviews made no $4 call, so they did not run (record since: $after)"
  elif [ "$off" -ne 0 ]; then
    echo "the reviews called $3 $off times while it was not Read"
  fi
}
mail_reviewed_without_search() { reviewed gmail calendar search_threads list_events; }
calendar_reviewed_without_events() { reviewed calendar gmail list_events search_threads; }

# AC-18, M-2: search_threads Off.
mail_tool_off_shows_its_line() {
  switched mail_tool_off_shows_its_line search_threads off \
    "Mail is not updating" "Mail is not updating while this is Off." mail_reviewed_without_search
}

# AC-19, M-3 (#953): with search_threads Off, the day answer says mail is not updating.
day_says_mail_off() {
  local asked
  invoke day sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
  asked=$(answer day)
  if [ "$(echo "$asked" | jq -r '.ok.kind // empty' 2> /dev/null)" != card ]; then
    echo "the box answered: $asked, not the day card"
  elif ! until_n 10 page_has pill "$mail_off"; then
    echo "the day card does not say \"$mail_off\": $(js pill 'return document.body.innerText.slice(0, 400)')"
  fi
}
the_day_answer_says_mail_is_not_updating() {
  switched the_day_answer_says_mail_is_not_updating search_threads off \
    "Mail is not updating" "Mail is not updating while this is Off." day_says_mail_off
}

# AC-20, M-4: search_threads set to Ask before.
mail_tool_ask_before_shows_its_line() {
  switched mail_tool_ask_before_shows_its_line search_threads ask \
    "Mail is not updating" "Mail is not updating while this is set to Ask before."
}

# AC-21, M-5: get_thread Off.
thread_read_off_shows_its_line() {
  switched thread_read_off_shows_its_line get_thread off \
    "Works" "On a busy inbox, archived mail may stay in HyperMe while this is Off."
}

# AC-22, M-6: list_events Off.
calendar_tool_off_shows_its_line() {
  switched calendar_tool_off_shows_its_line list_events off \
    "Calendar is not updating" "Calendar is not updating while this is Off." calendar_reviewed_without_events
}

# #1378 AC-1 to AC-3, AC-9: the all-day event of four days around today comes through the stand-in's
# list_events; Week draws it as one bar, from its first to its last day in this week as the app's
# store has them, cut where it goes on, and its tooltip has its own days. The bar is measured on
# screen against the day columns.
trip_days() { # its own first and last day, from the store
  task_db "SELECT date(starts_at, 'unixepoch', 'localtime'), date(ends_at - 1, 'unixepoch', 'localtime') FROM events WHERE id = 'event-trip' AND all_day = 1 LIMIT 1"
}
trip_bars() { # [first day, last day, cut before, cut after, tooltip] of each of its bars
  js home "const columns = [...document.querySelectorAll('.week .grid .column')].map(c => [c.dataset.day, c.getBoundingClientRect()]);
    return [...document.querySelectorAll('.cells .allday[data-key\$=\"/event-trip\"]')].map(el => {
      const r = el.getBoundingClientRect();
      const on = columns.filter(([, c]) => r.left < c.right - 2 && r.right > c.left + 2).map(([day]) => day);
      return [on[0], on[on.length - 1], el.matches('.before'), el.matches('.after'), el.title];
    })"
}
trip_drawn() { [ "$(trip_bars | jq 'length' 2> /dev/null)" -ge 1 ] 2> /dev/null; }
an_event_of_several_days_is_one_bar() {
  local why="" own first last monday sunday want got view words
  invoke refresh calendar_refresh '{}'
  answer refresh > /dev/null
  invoke view calendar_view_get '{}'
  view=$(answer view | jq -r '.ok // "week"')
  invoke week calendar_view_set '{"view":"week"}'
  answer week > /dev/null
  open_home home
  js home "location.hash = '#calendar'; return true" > /dev/null
  if ! until_n 15 trip_drawn; then
    why="no bar of the event in Week (in the store: $(trip_days)): $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
  else
    own=$(trip_days)
    first=${own%%|*}
    last=${own##*|}
    monday=$(js home "return document.querySelector('.week .column').dataset.day" | jq -r .)
    sunday=$(js home "return [...document.querySelectorAll('.week .column')].pop().dataset.day" | jq -r .)
    want=$(jq -cn --arg f "$first" --arg l "$last" --arg m "$monday" --arg s "$sunday" \
      '[[([$f, $m] | max), ([$l, $s] | min), ($f < $m), ($l > $s)]]')
    got=$(trip_bars)
    # "Wed 9 Dec": its own ends, also one outside the week.
    words=$(jq -rn --arg f "$first" --arg l "$last" \
      '[$f, $l] | map(strptime("%Y-%m-%d") | mktime | gmtime | (strftime("%a ") + (.[2] | tostring) + strftime(" %b"))) | join(" – ")')
    # The seed's four days, 9 to 12 December, moved together (rig/google/two-threads.toml).
    # With a Google calendar on, the page never asks for one to be connected.
    if page_has home "Connect Google to see your calendar here"; then
      why="Calendar says Google is to be connected, with an account whose calendar is on"
    elif ! jq -en --arg f "$first" --arg l "$last" '[$f, $l] | map(strptime("%Y-%m-%d") | mktime) | .[1] - .[0] == 3 * 86400' > /dev/null 2>&1; then
      why="the store has the event on \"$own\", not over four days"
    elif [ "$(echo "$got" | jq -c 'map(.[:4])')" != "$want" ]; then
      why="the bars [first day, last day, cut before, cut after] are $got, not $want"
    elif ! echo "$got" | jq -e --arg w "Rig trip · $words, All day" '.[0][4] | startswith($w)' > /dev/null; then
      why="the bar's tooltip is $(echo "$got" | jq '.[0][4]'), not \"Rig trip · $words, All day\""
    fi
  fi
  shot home calendar-week-bar
  invoke back calendar_view_set "{\"view\":\"$view\"}"
  answer back > /dev/null
  gone_home
  report an_event_of_several_days_is_one_bar "$why"
}
answered_turns() { sql "SELECT count(*) FROM chat_turns WHERE thread_id = $1 AND state = 'answered'"; }
# Spec 922 (spec 381 R-22, R-23): a summary typed in Chat opens a new chat tied to its mail, and a
# question typed there is answered in that same chat.
a_typed_summary_and_its_question_stay_in_chat() {
  local why="" before thread="" got
  local ask="summarise the mail from Sam Rivera" more="what day does it say?"
  before=$(sql "SELECT coalesce(max(id), 0) FROM chat_threads")
  invoke summary chat_ask "{\"thread\":null,\"text\":\"$ask\"}"
  got=$(answer summary)
  thread=$(sql "SELECT id FROM chat_threads WHERE id > ${before:-0} AND mail_thread = 'thread-t1'")
  if ! [[ "$before" =~ ^[0-9]+$ ]]; then
    bad "the chats could not be read ('$before')"
  elif ! [[ "$thread" =~ ^[0-9]+$ ]]; then
    bad "no one new chat tied to the mail after \"$ask\" (new: '$thread'; answered: $got)"
  elif [ "$(echo "$got" | jq -r '.ok // empty' 2> /dev/null)" != "$thread" ]; then
    bad "\"$ask\" answered $got, not the new chat $thread"
  elif [ "$(answered_turns "$thread")|$(sql "SELECT question FROM chat_turns WHERE thread_id = $thread")" != "1|$ask" ]; then
    bad "the new chat does not hold one answered turn of what was typed: $(sql "SELECT question || ' / ' || state FROM chat_turns WHERE thread_id = $thread")"
  else
    invoke more chat_ask "{\"thread\":$thread,\"text\":\"$more\"}"
    got=$(answer more)
    if [ "$(echo "$got" | jq -r '.ok // empty' 2> /dev/null)" != "$thread" ]; then
      bad "\"$more\" answered $got, not its chat $thread"
    elif [ "$(answered_turns "$thread")|$(sql "SELECT question FROM chat_turns WHERE thread_id = $thread ORDER BY id DESC LIMIT 1")" != "2|$more" ]; then
      bad "the chat does not hold a second answered turn of what was typed: $(sql "SELECT question || ' / ' || state FROM chat_turns WHERE thread_id = $thread")"
    fi
  fi
  if [[ "$thread" =~ ^[0-9]+$ ]]; then
    # Spec 381 R-27: a link in a chat about mail does not open.
    invoke mail_link chat_open_link "{\"url\":\"https://example.com/mail\",\"thread\":$thread}"
    answer mail_link | grep -qF "Links in a chat about mail do not open from HyperMe" || bad "a link in the mail's chat was not refused: $(answer mail_link)"
    if opened "https://example.com/mail"; then bad "a link in the mail's chat opened"; fi
    invoke gone chat_delete "{\"thread\":$thread}"
    answer gone > /dev/null
  fi
  clear_pill
  report a_typed_summary_and_its_question_stay_in_chat "$why"
}

# --- Spec 1049: the native quick panel ----------------------------------------------------------
#
# WebDriver cannot see the native panel, so it is read through accessibility by the reader
# (rig/probe/Reader.swift, its path in RIG_READER; e2e.yml builds it), and driven with the rig's
# injected events (rig.rs, panel_request): a click on Hyper, and the panel's own events of section
# 7.2. What the panel must expose, which slices 2 and 3 build to: its window titled "Quick panel";
# each tab a control with the accessibility id `tab:<todo|chat|dictations>`, its title the tab's
# name, the shown one with value 1 (or selected); To do's count an element `count:todo` whose value
# or title is the number; each row `row:<kind>:<row id>`, kind one of event, waiting, task, mail,
# dictation, turn.
PANEL_TITLE="Quick panel"
# Section 5.7: the three tabs, in order, by id and name.
PANEL_TABS="tab:todo To do|tab:chat Chat|tab:dictations Dictations"
# AC-7: the seeded event, a connector's approval, an overdue task, a GitHub task and a mail thread,
# in section 5.7's order, and the count 4 (the event left out).
PANEL_TODO_KINDS="event waiting task task mail"
PANEL_TODO_COUNT=4

# rig_post <path> [body]: a request to the rig's own answers (rig.rs, rig_url); prints the body.
rig_post() {
  curl -s --max-time 5 -X POST --data-binary "${2:-}" "$(rig_url "$1")"
}
# panel_read: the panel's tree, as the reader prints it, into <work>/panel/tree.jsonl; fails when
# there is no reader or it found no window titled "Quick panel".
panel_read() {
  [ -n "${RIG_READER:-}" ] && [ -n "$pid" ] \
    && "$RIG_READER" tree "$pid" --window "$PANEL_TITLE" > "$work/panel/tree.jsonl" 2>&1
}

# panel_tabs_verdict <tree>: AC-7's tabs, from the reader's lines: the three tabs in order with
# their names, To do shown, its count, and its rows' kinds in order. Says each fault; 0 when none.
panel_tabs_verdict() {
  local tabs shown count kinds bad=0
  tabs=$(jq -rs '[.[] | select((.id // "") | startswith("tab:")) | "\(.id) \(.title // .label // "")"] | join("|")' "$1" 2> /dev/null)
  shown=$(jq -rs '[.[] | select((.id // "") | startswith("tab:")) | select(.value == 1 or .selected == true) | .id] | join(" ")' "$1" 2> /dev/null)
  count=$(jq -rs '[.[] | select(.id == "count:todo") | (.value // .title // "") | tostring] | join(" ")' "$1" 2> /dev/null)
  kinds=$(jq -rs '[.[] | select((.id // "") | startswith("row:")) | .id | split(":")[1]] | join(" ")' "$1" 2> /dev/null)
  if [ "$tabs" != "$PANEL_TABS" ]; then echo "the tabs are '${tabs}', not '$PANEL_TABS'"; bad=1; fi
  if [ "$shown" != tab:todo ]; then echo "the tab shown is '${shown}', not To do"; bad=1; fi
  if [ "$count" != "$PANEL_TODO_COUNT" ]; then echo "To do's count is '${count}', not $PANEL_TODO_COUNT"; bad=1; fi
  if [ "$kinds" != "$PANEL_TODO_KINDS" ]; then echo "To do's rows are '${kinds}', not '$PANEL_TODO_KINDS'"; bad=1; fi
  return "$bad"
}

# panel_task_order_verdict <tree> <overdue task id> <GitHub task id>: AC-7 (5.7's order): To do's two
# task rows are the overdue task, then the GitHub task, by their ids in the store. Says the fault.
panel_task_order_verdict() {
  local order
  order=$(jq -rs '[.[] | select((.id // "") | startswith("row:task:")) | .id] | join(" ")' "$1" 2> /dev/null)
  if [ -z "$2" ] || [ -z "$3" ]; then
    echo "the seed's tasks are not in the store (overdue: '${2}', GitHub: '${3}')"
    return 1
  fi
  if [ "$order" != "row:task:$2 row:task:$3" ]; then
    echo "To do's task rows are '${order}', not the overdue task (row:task:$2) then the GitHub task (row:task:$3)"
    return 1
  fi
}

# panel_row_note <tree> <accessibility id>: the note of that row (its last text that is not its
# title), as the reader prints it; empty when there is none.
panel_row_note() {
  jq -rs --arg id "$2" '. as $a
    | ([range(0; length) | select(($a[.].id // "") == $id)] | first) as $i
    | if $i == null then empty else
        $a[$i] as $r
        | $a[$i + 1:] | (map(.depth <= $r.depth) | index(true)) as $end | .[:($end // length)]
        | map(select(.role == "AXStaticText" and (.value // "") != ($r.title // "")) | .value // "")
        | last // empty
      end' "$1" 2> /dev/null
}
# panel_mail_age <tree>: the age line of the first mail row (its note); empty when there is none.
panel_mail_age() {
  local mail
  mail=$(panel_row "$1" mail) || return 0
  panel_row_note "$1" "row:$mail"
}
# panel_mail_age_verdict <tree> <minutes>: AC-7 (frames A and C): the seed's mail row says its
# thread's age, <minutes> since its newest message (the store's `received_at`), as the mockups write
# it: "now" under 2 minutes, "N min" or "N h" within one of it, "yesterday" an hour or more on.
# Not a date: the run moves the seed's newest message into the 24 hours before it starts. Says
# the fault.
panel_mail_age_verdict() {
  local age n
  age=$(panel_mail_age "$1")
  case "$2" in
    '' | *[!0-9]*) echo "the store has no time for the seed's thread ('${2}'), so its age cannot be checked"; return 1 ;;
  esac
  case "$age" in
    now) [ "$2" -lt 2 ] && return 0 ;;
    *" min") n=${age% min}; [ "$((n - $2))" -le 1 ] && [ "$(($2 - n))" -le 1 ] && return 0 ;;
    *" h") n=${age% h}; [ "$((n - $2 / 60))" -le 1 ] && [ "$(($2 / 60 - n))" -le 1 ] && return 0 ;;
    yesterday) [ "$2" -ge 60 ] && return 0 ;;
  esac
  echo "the mail row's age says '${age}', for a thread whose newest message came $2 min ago"
  return 1
}
# mail_minutes <thread>: minutes since that thread's newest message, from the store; empty when
# the store has no such thread.
mail_minutes() {
  local at
  at=$(task_db "SELECT MAX(received_at) FROM mail_meta WHERE id = '$1'")
  [ -n "$at" ] && echo $((($(date +%s) - at) / 60))
}

# panel_ring_verdict <lit before> <lit after>: AC-7's "showing To do clears both parts of the
# ring", from /rig/marks' `lit` (the whole mark: Today's new items and the waiting items) read
# before the click on Hyper and after To do showed. On before, off after; says the fault.
panel_ring_verdict() {
  if [ "$1" != true ]; then
    echo "the ring was not on before the panel opened (lit: '${1}'), so its clearing is not shown"
    return 1
  fi
  if [ "$2" != false ]; then
    echo "the ring is still on after To do showed (lit: '${2}')"
    return 1
  fi
}

# panel_tab_read_verdict <tree> <task id> <lit>: 5.7 (spec 391 R-13): after Chat's tab event, a
# task written into the store (no command, so nothing but a read shows it), then To do's tab
# event: To do shows row:task:<id>, read again by the tab, and the ring is off. Says each fault.
panel_tab_read_verdict() {
  local bad=0
  if [ -z "$2" ]; then echo "no task written into the store"; return 1; fi
  if ! panel_has "$1" "row:task:$2"; then
    echo "To do's tab event did not read To do again: no row:task:$2 (rows: $(panel_rows "$1" | tr '\n' ' '))"
    bad=1
  fi
  if [ "$3" != false ]; then echo "the ring is on after To do's tab event (lit: '${3}')"; bad=1; fi
  return "$bad"
}
# panel_tab_memory_verdict <tab shown on the first reopening> <on the second>: spec 391 R-14 as the
# panel keeps it (slice 3's own step; AC-7's whole rule is e2e::panel_opens_on_the_right_tab): the
# panel closed on Chat opens on Chat again today, and closed again with no tab event (the slot's
# own tab) still opens on Chat. Says each fault.
panel_tab_memory_verdict() {
  local bad=0
  if [ "$1" != tab:chat ]; then echo "closed on Chat, the panel opened again on '${1}', not Chat"; bad=1; fi
  if [ "$2" != tab:chat ]; then echo "closed again with no tab event, it opened on '${2}', not Chat"; bad=1; fi
  return "$bad"
}
# panel_tab_memory: with the ring off, Chat's tab event, a close and a reopening, a close with no
# tab event and a reopening; panel_tab_memory_verdict on what each reopening showed. Leaves the
# panel as it is; the caller ends with panel_close_on_todo.
panel_tab_memory() {
  local first=none second=none
  rig_post /rig/panel/2 '{"n":1}' > /dev/null
  sleep 0.5
  rig_post /rig/bubble-click > /dev/null
  until_n 5 panel_gone
  rig_post /rig/bubble-click > /dev/null
  if until_n 10 panel_read; then first=$(panel_shown_tab "$work/panel/tree.jsonl"); fi
  panel_keep panel_tab_memory-first
  rig_post /rig/bubble-click > /dev/null
  until_n 5 panel_gone
  rig_post /rig/bubble-click > /dev/null
  if until_n 10 panel_read; then second=$(panel_shown_tab "$work/panel/tree.jsonl"); fi
  panel_keep panel_tab_memory-second
  panel_tab_memory_verdict "$first" "$second"
}
# panel_close_on_todo: whatever state a check left, the panel ends closed with To do as its last
# tab, so later checks open it on To do: opened if it is not shown, To do's tab event, a click on
# Hyper to close it.
panel_close_on_todo() {
  if panel_gone; then
    rig_post /rig/bubble-click > /dev/null
    until_n 10 panel_read
  fi
  rig_post /rig/panel/2 '{"n":0}' > /dev/null
  sleep 0.5
  rig_post /rig/bubble-click > /dev/null
  until_n 5 panel_gone
}
# seed_today_task <title>: an open task for today written straight into the store, as no command
# writes one, so no change notice reaches the panel.
seed_today_task() {
  local db="${data_dir:-$work/data}/hyperme.sqlite3"
  sqlite3 "$db" ".timeout 5000" "INSERT INTO task (title, created_at, arrived_day)
    VALUES ('$1', $(($(date +%s) * 1000)), '$(date +%F)')" 2>&1
}
unseed_task() {
  sqlite3 "${data_dir:-$work/data}/hyperme.sqlite3" ".timeout 5000" "DELETE FROM task WHERE title = '$1'" > /dev/null 2>&1
}
PANEL_TAB_READ_TASK="Water the plants"

# AC-7 (its tab part): a click on Hyper opens the panel (through the bubble's own handler,
# `native_bubble::mac::handle`) on To do, and that opening alone turns the ring off (5.7, read
# before any tab event); the tab event for To do reaches it (`delivered: true`, through
# `quick_panel::mac::deliver`; #1107); the reader finds three tabs and To do's seeded rows in order
# with its count, To do shown. Then Chat's tab event, a task written into the store, and To do's
# tab event: To do reads again and shows it, the ring still off (panel_tab_read_verdict). Then
# closed on Chat it reopens on Chat, twice (panel_tab_memory). It ends closed on To do, whatever
# failed (panel_close_on_todo).
panel_tabs_show_the_seed() {
  local t=panel_tabs_show_the_seed sent why before ring opened id order
  mkdir -p "$work/panel"
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  if ! why=$(panel_seed_ready); then
    not_ok "$t" "$why"
    return
  fi
  before=$(ring_lit)
  rig_post /rig/bubble-click > "$work/panel/click.json"
  if ! until_n 10 panel_read; then
    not_ok "$t" "no window titled $PANEL_TITLE 10 s after a click on Hyper: $(head -c 300 "$work/panel/tree.jsonl" 2> /dev/null)"
  else
    # 5.7: the opening on To do clears the ring itself, before any tab event.
    until_n 5 ring_off
    opened=$(ring_lit)
    sent=$(rig_post /rig/panel/2 '{"n":0}')
    if [ "$(echo "$sent" | jq -r '.delivered // false' 2> /dev/null)" != true ]; then
      not_ok "$t" "the tab event reached no panel: ${sent:-no answer}"
    else
      sleep 1
      panel_read
      panel_keep seed
      why=$(panel_tabs_verdict "$work/panel/tree.jsonl")
      order=$(panel_task_order_verdict "$work/panel/tree.jsonl" \
        "$(task_db "SELECT id FROM task WHERE title = 'Renew the passport' ORDER BY id LIMIT 1")" \
        "$(github_task)") || why="${why:+$why; }$order"
      order=$(panel_mail_age_verdict "$work/panel/tree.jsonl" "$(mail_minutes thread-t1)") || why="${why:+$why; }$order"
      ring=$(panel_ring_verdict "$before" "$opened") || why="${why:+$why; }on opening, $ring"
      if [ -z "$why" ]; then
        rig_post /rig/panel/2 '{"n":1}' > /dev/null
        sleep 0.5
        unseed_task "$PANEL_TAB_READ_TASK"
        seed_today_task "$PANEL_TAB_READ_TASK" > /dev/null
        id=$(task_id "$PANEL_TAB_READ_TASK")
        rig_post /rig/panel/2 '{"n":0}' > /dev/null
        until_n 5 panel_has_task_row "$id"
        panel_keep "$t-tab-read"
        why=$(panel_tab_read_verdict "$work/panel/tree.jsonl" "$id" "$(ring_lit)")
        unseed_task "$PANEL_TAB_READ_TASK"
      fi
      if [ -z "$why" ]; then
        why=$(panel_tab_memory)
      fi
      if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
    fi
  fi
  panel_close_on_todo
}

# panel_hidden_verdict <tree> <windows>: AC-10b, from the reader's lines of the panel and the
# window server's list (`rig-windows list`, its pid in $pid): the ask field has the cursor (a
# focused text field in the panel), and Hyper's window (the app's square window of 64 to 128
# points above normal ones, as bubble_centre finds it) is not on screen. Says each fault; 0 when
# none.
panel_hidden_verdict() {
  local focused hyper bad=0
  focused=$(jq -rs '[.[] | select(.role == "AXTextField" and .focused == true)] | length' "$1" 2> /dev/null)
  hyper=$(awk -F'\t' -v pid="$pid" '$2 == pid && $5 ~ /^[1?]$/ && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128' "$2" 2> /dev/null | grep -c .)
  if [ "${focused:-0}" -lt 1 ]; then echo "no text field in the panel has the cursor"; bad=1; fi
  if [ ! -s "$2" ]; then echo "no window list to look for Hyper in"; bad=1; fi
  if [ "${hyper:-0}" -ne 0 ]; then echo "Hyper's window is on screen, or came or went as the list was read"; bad=1; fi
  return "$bad"
}

# AC-10b (R-14c): with "Show while idle" off, ⌥Space (the shortcut's own handler, through the
# rig) opens the panel on its own, the cursor in its box, and Hyper stays hidden. A second press
# closes it: the reader finds the panel no more.
panel_shortcut_hyper_hidden() {
  local t=panel_shortcut_hyper_hidden why=""
  mkdir -p "$work/panel"
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  rig_post /rig/shortcut > "$work/panel/shortcut.json"
  if ! until_n 10 panel_read; then
    why="no window titled $PANEL_TITLE 10 s after the shortcut: $(head -c 300 "$work/panel/tree.jsonl" 2> /dev/null)"
  else
    sleep 1
    panel_read
    rw list > "$work/panel/windows.tsv" 2> /dev/null
    why=$(panel_hidden_verdict "$work/panel/tree.jsonl" "$work/panel/windows.tsv") || true
  fi
  rig_post /rig/shortcut > /dev/null
  if ! until_n 5 panel_gone; then
    why="${why:+$why; }the panel is still on screen 5 s after a second press"
  fi
  report "$t" "$why"
}

# --- Issue 1266: a paste that never waits for a busy app -----------------------------------------
#
# key_state: `GET /rig/key-state`: `settled`, whether a paste goes without asking the main thread;
# `pill` and `native`, whether each panel is key (AppKit's answer); `pasting`, whether a paste is on
# its way (`POST /rig/keep-pasting/<ms>` makes the next one last); `held_main`, whether the main
# thread was held across a paste (`POST /rig/hold-main/<ms>`).
key_state() { rig_get /rig/key-state; }
# key_state_is <settled> <native>: both, and the pill's panel not key.
key_state_is() {
  key_state | jq -e --argjson s "$1" --argjson n "$2" \
    '.settled == $s and .native == $n and .pill == false' > /dev/null 2>&1
}
held_main() { key_state | jq -e '.held_main == true' > /dev/null 2>&1; }
not_busy() { rig_get /rig/marks | jq -e '.busy == false' > /dev/null 2>&1; }
# AC-1: with Hyper hidden and no field of HyperMe's used yet, the main thread is held for 2 s from
# the moment the paste begins. The first dictation ends as pasted all the same, well before the
# hold is over. Before the fix the paste asked the main thread, had no answer in 250 ms, and only
# copied.
the_first_dictation_pastes_while_the_app_is_busy() {
  local t=the_first_dictation_pastes_while_the_app_is_busy why=""
  if [ "$(rig_post /rig/hold-main/2000 | jq -r '.hold_main_ms // empty' 2> /dev/null)" != 2000 ]; then
    why="the rig did not take the hold of the main thread"
  elif [ "$(rig_post /rig/press | jq -r '.sent // empty' 2> /dev/null)" != press ]; then
    why="the rig sent no press"
  elif ! until_n 30 inserts_kept 1; then
    why="no dictation left a trace of its insert 30 s after the press"
  else
    why=$(insert_verdict 1 1500) || true
    # The trace is there before the hold ends, and the answer needs the main thread: asked until it
    # comes.
    if ! until_n 10 held_main; then
      why="${why:+$why; }the main thread was not held across the paste, so this proves nothing: $(key_state)"
    fi
    # The next test's ⌥Space does nothing until the dictation is over.
    if ! until_n 15 not_busy; then why="${why:+$why; }the dictation is not over: $(marks_now)"; fi
  fi
  rig_post /rig/hold-main/0 > /dev/null
  say "#   inserts, outcome and ms: $(insert_times | command paste -sd ',' -)"
  report "$t" "$why"
}
# AC-2, AC-3: ⌥Space gives the panel's box the cursor: AppKit says the native panel is key, the claims
# are not settled, and a paste would be told to copy only (`GET /rig/paste-key`, the paste's own call). Esc in the box, then a press that opens it again and one that closes it with the
# cursor in it: each time no panel is key and the claims settle.
the_keyboard_claims_follow_the_panel() {
  local t=the_keyboard_claims_follow_the_panel why=""
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  rig_post /rig/shortcut > /dev/null
  if ! until_n 10 key_state_is false true; then
    why="with the cursor in the box: $(key_state)"
  elif ! rig_get /rig/paste-key | jq -e '.copy_only == true' > /dev/null 2>&1; then
    why="with the cursor in the box a paste would go ahead: $(rig_get /rig/paste-key)"
  else
    rig_post /rig/panel/12 > /dev/null
    if ! until_n 5 key_state_is true false; then why="after Esc in the box: $(key_state)"; fi
  fi
  if ! panel_gone; then rig_post /rig/shortcut > /dev/null; fi
  if ! until_n 5 panel_gone; then
    # The press gave the box the cursor again instead of closing the panel: one more closes it.
    rig_post /rig/shortcut > /dev/null
    until_n 5 panel_gone || why="${why:+$why; }the panel is still on screen"
  fi
  if [ -z "$why" ]; then
    rig_post /rig/shortcut > /dev/null
    if ! until_n 10 key_state_is false true; then why="opened again: $(key_state)"; fi
    rig_post /rig/shortcut > /dev/null
    if ! until_n 5 panel_gone; then why="${why:+$why; }the panel is still on screen after a second press"; fi
    if ! until_n 5 key_state_is true false; then why="${why:+$why; }after it closed with the cursor in its box: $(key_state)"; fi
  fi
  report "$t" "$why"
}
# AC-4: a dictation whose paste counts as on its way for 8 s more, and ⌥Space meanwhile. The box
# claims the keyboard and has not got it, so a ⌘V still on its way cannot land in it; once the paste
# is over the box takes it, with nothing pressed again.
box_waits() {
  key_state | jq -e '.pasting and (.settled | not) and (.native | not) and (.pill | not)' > /dev/null 2>&1
}
box_has_it() { key_state | jq -e '(.pasting | not) and .native' > /dev/null 2>&1; }
the_ask_box_waits_out_a_paste() {
  local t=the_ask_box_waits_out_a_paste why="" before
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  before=$(insert_times | grep -c .)
  if [ "$(rig_post /rig/keep-pasting/8000 | jq -r '.keep_pasting_ms // empty' 2> /dev/null)" != 8000 ]; then
    why="the rig did not keep the paste on its way"
  elif [ "$(rig_post /rig/press | jq -r '.sent // empty' 2> /dev/null)" != press ]; then
    why="the rig sent no press"
  elif ! until_n 30 inserts_kept $((before + 1)); then
    why="no dictation left a trace of its insert 30 s after the press"
  elif ! until_n 5 not_busy; then
    why="the dictation is not over: $(marks_now)"
  else
    rig_post /rig/shortcut > /dev/null
    if ! until_n 5 box_waits; then
      why="opened while the paste was on its way: $(key_state)"
    elif ! until_n 15 box_has_it; then
      why="the paste over, the box did not take the keyboard: $(key_state)"
    fi
  fi
  rig_post /rig/keep-pasting/0 > /dev/null
  if ! panel_gone; then rig_post /rig/shortcut > /dev/null; fi
  if ! until_n 5 panel_gone; then why="${why:+$why; }the panel is still on screen"; fi
  report "$t" "$why"
}
# The reader finds no window titled $PANEL_TITLE (it exits 1 then; rig/probe/Reader.swift).
panel_gone() { ! panel_read; }
panel_has_task_row() { [ -n "$1" ] && panel_read && panel_has "$work/panel/tree.jsonl" "row:task:$1"; }

# --- Spec 1049 slice 3: the rig's pieces for To do's checks (AC-7, AC-8, #1107) -----------------
#
# The `panel` and `panel-twelve` starts (scripts/rig-e2e.sh) seed To do through the app's own
# paths: the overdue task through the store's `add` at the first start (rig.rs, [[tasks]]); the
# mail thread T-1 and the event later today through the stand-in Google connector's pulls; the
# GitHub issue through the stand-in GitHub server's pull (rig/github.rs); "Needs your OK" through
# the `work` account's unattended calendar pull, which the stand-in asks for an OK (rig/google.rs,
# `account` on an approval script). What the rig records for a check to read:
#   GET /rig/opened            every address the app opened (Reply, Join), oldest first: ["…"]
#   GET /rig/github            the issues the stand-in GitHub server closed: {"closed": ["o/r#7"]}
#   POST /rig/google/reply/<t> a new reply on thread <t> while the app runs (seen at the next pull)
#   POST /rig/github/reopen/<o>/<r>/<n>  the stand-in opens that closed issue again (202, or 404)
# Their records: <data>/google-calls.jsonl and <data>/github-calls.jsonl.
PANEL_GITHUB_ACCOUNT="github:rig"
PANEL_GITHUB_ISSUE="https://github.com/rig-example/demo/issues/7"
PANEL_GITHUB_CLOSED="rig-example/demo#7"
PANEL_EVENT_LINK="https://meet.example.net/rig-standup"
PANEL_OK_ACCOUNT="google:work"

# github_task: the open task that mirrors the seeded issue, by its id; empty when there is none.
github_task() {
  task_db "SELECT id FROM task WHERE status = 'open' AND source = 'issues' AND source_account = '$PANEL_GITHUB_ACCOUNT' AND source_ref = '$PANEL_GITHUB_ISSUE' ORDER BY id LIMIT 1"
}
has_github_task() { [ -n "$(github_task)" ]; }
# needs_ok <account> <server>: that server's saved state is "Needs your OK" (connector_server_status).
needs_ok() { [ "$(task_db "SELECT state FROM connector_server_status WHERE account = '$1' AND server = '$2'")" = needs_ok ]; }
# A task of that title in the store (any status).
has_task_titled() { [ -n "$(task_db "SELECT id FROM task WHERE title = '$1' LIMIT 1")" ]; }

# panel_seed_ready: the panel start's To do is in the app, each part pulled through the app's own
# command when it is not yet: Gmail's Review for T-1's Reply task, GitHub's Review for the issue's
# task, the calendar's ⌘R (`calendar_refresh`, the unattended sync of every account: the event, and
# `work`'s "Needs your OK"). Waits 30 s for all; prints what is missing and fails when one is.
panel_seed_ready() {
  local missing=""
  has_reply_task thread-t1 rig || review gmail > /dev/null
  if ! has_github_task; then
    invoke review_issues connectors_review "{\"account\":\"$PANEL_GITHUB_ACCOUNT\",\"server\":\"issues\"}"
    answer review_issues > /dev/null
  fi
  if ! needs_ok "$PANEL_OK_ACCOUNT" calendar; then
    invoke refresh calendar_refresh '{}'
    answer refresh > /dev/null
  fi
  until_n 30 panel_seed_in && return 0
  has_reply_task thread-t1 rig || missing="$missing no Reply task for thread-t1;"
  has_github_task || missing="$missing no task for $PANEL_GITHUB_ISSUE;"
  needs_ok "$PANEL_OK_ACCOUNT" calendar || missing="$missing $PANEL_OK_ACCOUNT's calendar is not \"Needs your OK\";"
  has_task_titled "Renew the passport" || missing="$missing no overdue task;"
  echo "the panel's seed is not in:$missing (tasks: $(tasks_seen))"
  return 1
}
panel_seed_in() {
  has_reply_task thread-t1 rig && has_github_task && needs_ok "$PANEL_OK_ACCOUNT" calendar \
    && has_task_titled "Renew the passport"
}

# rig_opened: the addresses the app opened under the scenario, one a line, oldest first.
rig_opened() { rig_get /rig/opened | jq -r '.[]?' 2> /dev/null; }
# opened <address>: the app opened exactly that address at least once.
opened() { rig_opened | grep -qxF "$1"; }
# joined: Join opened the seeded event's meeting link (rig/google/panel.toml).
joined() { opened "$PANEL_EVENT_LINK"; }
# reply_opened <thread>: Reply opened that thread in Gmail (the Google preset's mail link, with
# the account's address when the cache knows it: any Gmail address that names the thread).
reply_opened() { rig_opened | grep -q "^https://mail\.google\.com/.*#all/$1\$"; }
# github_closed: the issues the stand-in GitHub server closed, one a line (`owner/repo#number`).
github_closed() { rig_get /rig/github | jq -r '.closed[]?' 2> /dev/null; }
# github_reopen: the stand-in opens the seeded issue again, as someone at GitHub would (202).
github_reopen() {
  [ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 -X POST "$(rig_url /rig/github/reopen/rig-example/demo/7)")" = 202 ]
}
# issue_closed: the seeded issue was closed at the stand-in; `! issue_closed` before a yes.
issue_closed() { github_closed | grep -qxF "$PANEL_GITHUB_CLOSED"; }
# google_reply <thread>: a new reply on that thread at the stand-in; then pull (review gmail).
# Fails when no account's seed took it.
google_reply() { [ "$(rig_post "/rig/google/reply/$1" | jq -r '.accounts // 0' 2> /dev/null)" -gt 0 ] 2> /dev/null; }
# approvals_sent <label>: how many calls of that account reached the stand-in Google connector
# carrying an approval form back (its `request_state`, or a `choice`) in this start's record:
# AC-8's "the stand-in connector receives no approval" is 0 for `work`. Empty when there is no
# record, so a check on it fails rather than passes unread.
approvals_sent() {
  local record="${data_dir:-$work/data}/google-calls.jsonl"
  [ -r "$record" ] || return 1
  jq -c --arg a "$1" 'select(.rpc == "tools/call" and .account == $a and (.request_state != null or .choice != null))' \
    "$record" 2> /dev/null | grep -c .
  return 0
}

# panel_add_task: a task added while the panel is open, through the app's own typed ask (the
# pill's `sheet_ask`, as typed_task sends it) and the scenario's scripted add_tasks call: "Call the
# bank" (scripts/rig-e2e.sh). Waits 15 s for it in the store; fails when it is not there.
panel_add_task() {
  # Home's own command: the ask box's answer card would take the panel's place (R-11).
  invoke panel_task tasks_add '{"title":"Call the bank"}'
  answer panel_task > /dev/null
  until_n 15 task_titled "Call the bank"
}

# panel_point <tree> <accessibility id>: the centre of that element's frame in the reader's lines
# (global, top-left points), "x y" rounded, for a real click (rig/fixture/Gesture.swift `click`).
# Fails, printing nothing, when the tree has no such element or it has no frame.
panel_point() {
  jq -er --arg id "$2" 'select(.id == $id) | .frame | select(type == "array" and length == 4)
    | "\((.[0] + .[2] / 2) | round) \((.[1] + .[3] / 2) | round)"' "$1" 2> /dev/null | head -1 | grep .
}
# panel_window_frame <tree>: the panel window's frame from the reader's lines, "x y w h"; fails
# when the tree has no window with a frame.
panel_window_frame() {
  jq -er 'select(.role == "AXWindow") | .frame | select(type == "array" and length == 4) | map(tostring) | join(" ")' \
    "$1" 2> /dev/null | head -1 | grep .
}
# panel_shown_tab <tree>: the id of the tab shown (value 1 or selected), as panel_tabs_verdict reads it.
panel_shown_tab() {
  jq -rs '[.[] | select((.id // "") | startswith("tab:")) | select(.value == 1 or .selected == true) | .id] | join(" ")' "$1" 2> /dev/null
}

# --- Spec 1049 slice 3: To do's end to end checks (AC-7, AC-8, #1107) ---------------------------
#
# Each test opens the panel itself with a click on Hyper (panel_open, To do shown, nothing selected,
# as every opening starts) and closes it the same way (panel_close), so the next starts the same.
# It drives the panel as section 9 says: a click on a control is the intent Swift sends for it
# (`POST /rig/panel/1`, panel_intent), a panel key is the key the card-key holder hands the panel
# (`POST /rig/key/<keys>`, panel_keys), and the ⋯ menu, which is AppKit's own, is read and chosen
# from through accessibility (`reader menu`). Each tree read is kept in <work>/panel/<test>-<step>.jsonl.

# The seeded thread's words (rig/google/panel.toml): the stand-in model must not see them before
# Draft (AC-8).
PANEL_THREAD_WORDS="free for lunch on Thursday"
# The ⋯ menu's items, in order (5.6).
PANEL_MENU_ITEMS="Summarise in Chat|Open in HyperMe|Remind me later|Not now"
# AC-7's twelve rows: ten shown, then this line.
PANEL_MORE_LINE="2 more in HyperMe"

# panel_open: the panel open on To do, read into <work>/panel/tree.jsonl; when it is not open, a
# click on Hyper opens it. Prints why and fails when there is no reader, no panel 10 s after the
# click, or the tab event reached none.
panel_open() {
  local sent
  [ -n "${RIG_READER:-}" ] || { echo "no accessibility reader (RIG_READER is not set)"; return 1; }
  mkdir -p "$work/panel"
  if ! panel_read; then
    rig_post /rig/bubble-click > "$work/panel/click.json"
    if ! until_n 10 panel_read; then
      echo "no window titled $PANEL_TITLE 10 s after a click on Hyper: $(head -c 300 "$work/panel/tree.jsonl" 2> /dev/null)"
      return 1
    fi
  fi
  sent=$(rig_post /rig/panel/2 '{"n":0}')
  if [ "$(echo "$sent" | jq -r '.delivered // false' 2> /dev/null)" != true ]; then
    echo "the To do tab's event reached no panel: ${sent:-no answer}"
    return 1
  fi
  sleep 0.5
  panel_read
}
# panel_close: a click on Hyper when the panel is open; it is gone 5 s later.
panel_close() {
  panel_read || return 0
  rig_post /rig/bubble-click > /dev/null
  until_n 5 panel_gone
}
# panel_keep <name>: the last tree read, kept as evidence.
panel_keep() { cp "$work/panel/tree.jsonl" "$work/panel/$1.jsonl" 2> /dev/null || true; }
# panel_row <tree> <kind>: the model id (`<kind>:<id>`) of the first row of that kind; fails when none.
panel_row() {
  jq -r --arg k "row:$2:" 'select((.id // "") | startswith($k)) | .id[4:]' "$1" 2> /dev/null | head -1 | grep .
}
# panel_rows <tree>: the rows' model ids in order, one a line.
panel_rows() { jq -r 'select((.id // "") | startswith("row:")) | .id[4:]' "$1" 2> /dev/null; }
# panel_has <tree> <accessibility id>: the tree holds that element.
panel_has() { jq -e --arg id "$2" 'select(.id == $id)' "$1" > /dev/null 2>&1; }
# panel_text <tree> <accessibility id>: what that element says (value, else title, else label).
panel_text() {
  jq -r --arg id "$2" 'select(.id == $id) | (.value // .title // .label // "") | tostring' "$1" 2> /dev/null | head -1
}
# panel_downs <tree> <row id>: the ↓ presses that select that row from no selection (the first ↓
# selects the first row), as "down,down,…"; fails when the row is not in the tree.
panel_downs() {
  local n
  n=$(panel_rows "$1" | grep -nxF "$2" | cut -d: -f1 | head -1)
  [ -n "$n" ] || return 1
  printf 'down%.0s,' $(seq 1 "$n") | sed 's/,$//'
}
# panel_intent <row id> <action>: the intent Swift sends for a click (interface.md, "Intents");
# fails when no panel took it.
panel_intent() {
  rig_post /rig/panel/1 "$(jq -cn --arg r "$1" --arg a "$2" '{row_id: $r, action: $a}')" \
    | jq -e '.delivered == true' > /dev/null 2>&1
}
# panel_keys <keys>: those panel keys, one after the other (`POST /rig/key/<keys>`, rig.rs);
# fails when no panel took them.
panel_keys() { rig_post "/rig/key/$1" | jq -e '.delivered == true' > /dev/null 2>&1; }
# ring_lit: /rig/marks' `lit`, true or false; empty when the rig did not answer.
ring_lit() { rig_get /rig/marks | jq -r '.lit | select(type == "boolean")' 2> /dev/null; }
ring_off() { [ "$(ring_lit)" = false ]; }
ring_is_lit() { [ "$(ring_lit)" = true ]; }
# thread_said: how many model requests, on any of the stand-in's ports, carried the seeded
# thread's words; empty when the rig gave no JSON answer.
thread_said() {
  local body
  body=$(rig_get /rig/said)
  [ -n "$body" ] && printf '%s' "$body" | jq -er --arg w "$PANEL_THREAD_WORDS" \
    '[.[] | .[] | .[] | select(contains($w))] | length' 2> /dev/null
}
# google_writes: the stand-in Google connector's calls in this start's record that are not reads
# (any tool that creates, changes, sends or deletes); empty when there is no record.
google_writes() {
  local record="${data_dir:-$work/data}/google-calls.jsonl"
  [ -r "$record" ] || return 1
  jq -c 'select(.rpc == "tools/call" and ((.tool // "") | test("^(create|update|delete|send|modify|trash|move|patch|insert|respond|batch)")))' \
    "$record" 2> /dev/null | grep -c .
  return 0
}
task_status() { task_db "SELECT status FROM task WHERE id = $1"; }
task_is() { [ "$(task_status "$1")" = "$2" ]; }
# now_ms: the clock in milliseconds, for the GitHub offer's 400 ms.
now_ms() { perl -MTime::HiRes=time -e 'printf "%d\n", time * 1000'; }

# panel_follows_verdict <tree> <task id>: #1107 (`Main::update`): To do shows the task added while
# it was open, as row:task:<id> saying "Call the bank". Says the fault.
panel_follows_verdict() {
  if [ -z "$2" ]; then echo "no task id"; return 1; fi
  if ! panel_has "$1" "row:task:$2"; then
    echo "To do has no row:task:$2 (rows: $(panel_rows "$1" | tr '\n' ' '))"
    return 1
  fi
  case "$(jq -r --arg id "row:task:$2" 'select(.id == $id) | "\(.label // "")|\(.title // "")"' "$1" 2> /dev/null)" in
    *"Call the bank"*) ;;
    *) echo "row:task:$2 does not say Call the bank"; return 1 ;;
  esac
}

# #1107 (`Renderer for Main::update`): with the panel open, a task added through the app's own
# typed ask shows in To do, with no new opening of the panel.
panel_todo_follows_a_change() {
  local t=panel_todo_follows_a_change why id=""
  if why=$(panel_open); then
    if ! panel_add_task; then
      why="no task titled Call the bank in the store 15 s after the ask"
    else
      id=$(task_id "Call the bank")
      until_n 10 panel_follows "$id"
      panel_keep "$t"
      why=$(panel_follows_verdict "$work/panel/tree.jsonl" "$id")
    fi
  fi
  panel_close
  report "$t" "$why"
}
panel_follows() { panel_read && panel_follows_verdict "$work/panel/tree.jsonl" "$1" > /dev/null; }

# no_web_sheet_verdict <views JSON> <sheet drawn, opened by a click> <sheet drawn, opened by the
# shortcut> <pill_view's answer> <pill_view's answer with the day card shown>: #1107 (R-14b,
# `pill_view`, `sheet_shortcut`): while the native panel shows, no `sheet` view and no `ask` label
# reached the pill's page, the page drew no sheet either way, and `pill_view` answered no sheet;
# with the panel closed and the day card up (the typed day question), `pill_view` answers that card (not
# nothing, not the sheet), so it filters only the sheet. Says each fault.
no_web_sheet_verdict() {
  local bad=0 sheets asks
  sheets=$(echo "$1" | jq '[.[]? | select(.kind == "sheet")] | length' 2> /dev/null)
  asks=$(echo "$1" | jq '[.[]? | select(.label == "ask")] | length' 2> /dev/null)
  if ! echo "$1" | jq -e 'type == "array"' > /dev/null 2>&1; then echo "the pill's page recorded no views: '$1'"; bad=1; fi
  if [ "${sheets:-0}" != 0 ]; then echo "$sheets sheet views reached the pill's page"; bad=1; fi
  if [ "${asks:-0}" != 0 ]; then echo "$asks views with the ask label reached the pill's page"; bad=1; fi
  if [ "$2" != false ]; then echo "the pill's page drew a sheet with the panel opened by a click (${2})"; bad=1; fi
  if [ "$3" != false ]; then echo "the pill's page drew a sheet with the panel opened by the shortcut (${3})"; bad=1; fi
  if ! echo "$4" | jq -e 'has("ok") and ((.ok // {}) | .kind? // "") != "sheet"' > /dev/null 2>&1; then
    echo "pill_view answered a sheet, or nothing: ${4}"; bad=1
  fi
  if ! echo "$5" | jq -e '.ok.kind? == "card"' > /dev/null 2>&1; then
    echo "with the day card shown and the panel closed, pill_view answered ${5:-nothing}, not the card"; bad=1
  fi
  return "$bad"
}
# pill_view_now: pill_view's answer now, as JSON ({"ok": <view or null>}).
pill_view_now() { invoke view_now pill_view '{}'; answer view_now; }
# card_view: pill_view answers the answer card now.
card_view() { pill_view_now | jq -e '.ok.kind? == "card"' > /dev/null 2>&1; }
sheet_drawn() { js pill "return !!document.querySelector('#sheet')"; }

# #1107 (R-14b): the pill's page hears every `pill` view from before the panel opens; with the
# panel opened by a click on Hyper, then by ⌥Space (`/rig/shortcut`), no sheet view and no `ask`
# label reach it, it draws no sheet, and `pill_view` gives none. Then, the panel closed, the day
# card (the typed day question): `pill_view` gives that card (R-14b filters the sheet alone).
no_web_sheet_with_the_native_panel() {
  local t=no_web_sheet_with_the_native_panel why by_click=none by_key=none view=none views card=none
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  mkdir -p "$work/panel"
  panel_close
  js pill "window.__rigViews = []; window.__TAURI__.event.listen('pill', (e) => window.__rigViews.push(e.payload)); return true" > /dev/null
  sleep 0.5
  rig_post /rig/bubble-click > /dev/null
  if until_n 10 panel_read; then
    sleep 0.5
    by_click=$(sheet_drawn)
    invoke view pill_view '{}'
    view=$(answer view)
  fi
  panel_close
  rig_post /rig/shortcut > /dev/null
  if until_n 10 panel_read; then
    sleep 0.5
    by_key=$(sheet_drawn)
  fi
  rig_post /rig/shortcut > /dev/null
  until_n 5 panel_gone
  views=$(js pill "return window.__rigViews || null")
  echo "$views" > "$work/panel/$t-views.json"
  invoke card sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
  answer card > /dev/null
  until_n 15 card_view
  card=$(pill_view_now)
  clear_pill
  why=$(no_web_sheet_verdict "$views" "$by_click" "$by_key" "$view" "$card")
  report "$t" "$why"
}

# The header's date for today, as Rust says it (panel_todo::long_day): "Thursday 17 December".
panel_today() { LC_ALL=C date '+%A %-d %B'; }
# panel_header_verdict <tree> <date>: AC-7 (frames A and C): the header says that date and has
# Open in HyperMe (`open-home`). Says each fault.
panel_header_verdict() {
  local said bad=0
  said=$(panel_text "$1" date)
  if [ "$said" != "$2" ]; then echo "the header says '${said}', not '$2'"; bad=1; fi
  if ! panel_has "$1" open-home; then echo "the header has no Open in HyperMe (open-home)"; bad=1; fi
  return "$bad"
}
# AC-7 (frames A and C): the panel's header says today's date in full and has Open in HyperMe,
# whose click (its intent, `home` / `open`, as section 9 drives a click) opens Home on To do and
# the panel leaves, as ⌘↑ does.
panel_header() {
  local t=panel_header why
  if why=$(panel_open); then
    panel_keep "$t"
    if ! why=$(panel_header_verdict "$work/panel/tree.jsonl" "$(panel_today)"); then
      :
    elif ! panel_intent home open; then
      why="Open in HyperMe reached no panel"
    elif ! until_n 10 home_is_open; then
      why="Open in HyperMe did not open Home"
    elif ! until_n 5 panel_gone; then
      why="the panel stayed after Open in HyperMe opened Home"
    fi
  fi
  if home_is_open; then gone_home; fi
  panel_close
  report "$t" "$why"
}

# panel_soon_verdict <tree>: AC-7 (frames A and C): the event card's line under its title
# (`soon:<row>`) says when it starts as Home's Schedule does: "in …" or "now …". Says the fault.
panel_soon_verdict() {
  local event said
  event=$(panel_row "$1" event) || { echo "To do has no event card (rows: $(panel_rows "$1" | tr '
' ' '))"; return 1; }
  said=$(panel_text "$1" "soon:$event")
  case "$said" in
    "in "* | now*) ;;
    *) echo "the event card's soon:$event says '${said}', not in … or now"; return 1 ;;
  esac
}
# AC-7 (frames A and C): the seed's event later today is a card whose line says when it starts.
panel_event_card_says_when() {
  local t=panel_event_card_says_when why
  if why=$(panel_open); then
    panel_keep "$t"
    why=$(panel_soon_verdict "$work/panel/tree.jsonl")
  fi
  panel_close
  report "$t" "$why"
}

# panel_minute_read_verdict <reads> <minute>: AC-7 (frames A and C): among the panel's reads of To
# do (/rig/marks' `todo_reads`, a JSON array of the Unix ms each began), one began on the minute
# (Unix ms), within 1.5 s after it: To do read again by itself, as its "in …" line asks. Says the fault.
panel_minute_read_verdict() {
  if ! jq -e --argjson m "$2" 'type == "array" and any(.[]; . >= $m and . <= $m + 1500)' <<< "$1" > /dev/null 2>&1; then
    echo "no read of To do began within 1.5 s after the minute ($2); the reads began at: ${1:-none}"
    return 1
  fi
}
# AC-7 (frames A and C): with the event's "in …" line on To do and nothing else done, To do reads
# again by itself on the next minute (panel_todo::read_again_at, quick_panel's read_again). The
# minute is at least 3 s away, so the panel's own read on opening is not taken for it.
panel_reads_again_on_the_minute() {
  local t=panel_reads_again_on_the_minute why now minute
  if why=$(panel_open); then
    panel_keep "$t"
    if [ -z "$(panel_text "$work/panel/tree.jsonl" soon:event:next)" ]; then
      why="no 'in …' line on the event row, so To do has no minute to read again at"
    else
      now=$(now_ms)
      minute=$(((now / 60000 + 1) * 60000))
      [ $((minute - now)) -ge 3000 ] || minute=$((minute + 60000))
      sleep "$(awk -v ms=$((minute - now + 2000)) 'BEGIN { printf "%.3f", ms / 1000 }')"
      why=$(panel_minute_read_verdict "$(rig_get /rig/marks | jq -c '.todo_reads' 2> /dev/null)" "$minute")
    fi
  fi
  panel_close
  report "$t" "$why"
}

# panel_wake_read_verdict <last read before> <last read after> <real ms when read> <real minute>:
# #1142, AC-7: after the wall clock passed To do's next re-read while the timers' clock did not,
# a newer read of To do began, and the real minute had not come yet (else it proves nothing).
# Says the fault.
panel_wake_read_verdict() {
  case "$1:$2" in *[!0-9:]* | :* | *:) echo "the reads of To do were not read (before '${1}', after '${2}')"; return 1 ;; esac
  if [ "$3" -ge "$4" ]; then echo "the real minute came before the check ended, so the read proves nothing"; return 1; fi
  if [ "$2" -le "$1" ]; then
    echo "no read of To do began within 3 s of the wall clock passing its minute (last read at $2)"
    return 1
  fi
}
# panel_last_read: when the newest read of To do began (/rig/marks' `todo_reads`, the app's Unix
# ms); empty when the rig gave none.
panel_last_read() { rig_get /rig/marks | jq -r '.todo_reads | max // empty' 2> /dev/null; }
# #1142, AC-7: a Mac that slept past To do's next re-read reads it on waking, not as late as it
# slept. The rig sets the app's wall clock 2 s past the next minute (`POST /rig/clock-ahead`) while
# the timers' own clock stays, as waking from a sleep does; the real minute is at least 20 s away,
# and the verdict is red if it came before the check ended.
panel_rereads_after_a_sleep() {
  local t=panel_rereads_after_a_sleep why now minute before after checked
  if why=$(panel_open); then
    panel_keep "$t"
    if [ -z "$(panel_text "$work/panel/tree.jsonl" soon:event:next)" ]; then
      why="no 'in …' line on the event row, so To do has no minute to read again at"
    else
      now=$(now_ms)
      minute=$(((now / 60000 + 1) * 60000))
      # A real minute under 20 s away would fire the app's own timer inside the check and pass it
      # on a build without the fix: wait until it has passed and its read is done, then take the
      # next one (review of #1175).
      if [ $((minute - now)) -lt 20000 ]; then
        sleep "$(awk -v ms=$((minute - now + 1500)) 'BEGIN { printf "%.3f", ms / 1000 }')"
        minute=$((minute + 60000))
      fi
      sleep 1
      before=$(panel_last_read)
      if ! rig_post "/rig/clock-ahead/$((minute - $(now_ms) + 2000))" | jq -e '.ahead > 0' > /dev/null 2>&1; then
        why="the rig did not set the wall clock ahead"
      else
        sleep 3
        after=$(panel_last_read)
        checked=$(now_ms)
        why=$(panel_wake_read_verdict "$before" "$after" "$checked" "$minute")
      fi
      rig_post /rig/clock-ahead/0 > /dev/null 2>&1
    fi
  fi
  panel_close
  report "$t" "$why"
}

# panel_long_day <unix seconds>: that moment's local date as the header writes it.
panel_long_day() { python3 -c 'import sys, time; t = time.localtime(int(sys.argv[1])); print(time.strftime("%A ", t) + str(t.tm_mday) + time.strftime(" %B", t))' "$1"; }
# panel_date_turn_verdict <date before> <date after> <reads> <turn ms> <day before> <day after>:
# AC-7 (frames A and C): before the day's turn the header says the day before, after it the new
# day, and a read of To do began within 3 s after the turn (/rig/marks' `todo_reads`). Says each
# fault.
panel_date_turn_verdict() {
  local bad=0
  if [ "$1" != "$5" ]; then echo "before the day's turn the header says '${1}', not '$5'"; bad=1; fi
  if [ "$2" != "$6" ]; then echo "after the day's turn the header says '${2}', not '$6'"; bad=1; fi
  if ! jq -e --argjson m "$4" 'type == "array" and any(.[]; . >= $m and . <= $m + 3000)' <<< "$3" > /dev/null 2>&1; then
    echo "no read of To do began within 3 s after the day's turn ($4); the reads began at: ${3:-none}"
    bad=1
  fi
  return "$bad"
}
# AC-7 (frames A and C): `dayturn` starts the day a few minutes after the app starts (its config's
# day start, rig.rs `day_start`; the header follows HyperMe's day, not midnight). The panel opens a
# minute before the turn (a quiet sheet closes itself after two minutes, spec 391 R-26) and stays
# open with nothing done: its header says the day before, then, 3 s after the turn, the new day,
# read again by itself.
panel_date_turns() {
  local t=panel_date_turns why turn now before after
  turn=$(cat "$work/dayturn/turn.at" 2> /dev/null)
  if [ -z "$turn" ]; then
    report "$t" "no day's turn written for the start (dayturn/turn.at)"
    return
  fi
  now=$(now_ms)
  if [ $((turn * 1000 - now)) -gt 60000 ]; then
    sleep "$(awk -v ms=$((turn * 1000 - now - 60000)) 'BEGIN { printf "%.3f", ms / 1000 }')"
  fi
  if why=$(panel_open); then
    before=$(panel_text "$work/panel/tree.jsonl" date)
    panel_keep "$t-before"
    now=$(now_ms)
    if [ $((turn * 1000 - now)) -lt 5000 ]; then
      why="the panel was open only $(((turn * 1000 - now) / 1000)) s before the day's turn, too late to see it"
    else
      sleep "$(awk -v ms=$((turn * 1000 - now + 3000)) 'BEGIN { printf "%.3f", ms / 1000 }')"
      if ! panel_read; then
        why="the panel was gone 3 s after the day's turn: $(head -c 200 "$work/panel/tree.jsonl" 2> /dev/null)"
      else
        panel_keep "$t-after"
        after=$(panel_text "$work/panel/tree.jsonl" date)
        why=$(panel_date_turn_verdict "$before" "$after" "$(rig_get /rig/marks | jq -c '.todo_reads' 2> /dev/null)" \
          "$((turn * 1000))" "$(panel_long_day $((turn - 86400)))" "$(panel_long_day "$turn")")
      fi
    fi
  fi
  panel_close
  report "$t" "$why"
}

# panel_opening_tab <name>: a click on Hyper with the panel closed; the tab it opened on, as
# panel_shown_tab reads it, or `none` when no panel showed within 10 s. The tree is kept as <name>.
# With the panel still open it clicks nothing (the click would close it): prints `still open` and
# fails.
panel_opening_tab() {
  if panel_read; then
    panel_keep "$1"
    echo "still open"
    return 1
  fi
  rig_post /rig/bubble-click > /dev/null
  if until_n 10 panel_read; then panel_shown_tab "$work/panel/tree.jsonl"; else echo none; fi
  panel_keep "$1"
}
chat_is_shown() { panel_read && [ "$(panel_shown_tab "$work/panel/tree.jsonl")" = tab:chat ]; }
# panel_close_on_chat: the open panel shows Chat (its tab event, delivered, and the tree says so)
# and closes with a click on Hyper. Prints why and fails at the first step that did not happen.
panel_close_on_chat() {
  if ! panel_event 2 '{"n":1}'; then
    echo "Chat's tab event reached no panel"
    return 1
  fi
  if ! until_n 5 chat_is_shown; then
    echo "after Chat's tab event the panel shows '$(panel_shown_tab "$work/panel/tree.jsonl")', not Chat"
    return 1
  fi
  rig_post /rig/bubble-click > /dev/null
  if ! until_n 5 panel_gone; then
    echo "a click on Hyper left the panel open on Chat"
    return 1
  fi
}
# panel_opening_tab_verdict <ring before (a)> <tab (a)> <ring after the typed task> <tab (b)> <ring
# before (c)> <tab (c)>: AC-7 (5.7, spec 391 R-14): closed on Chat with the ring off, the panel
# opened on Chat (a); closed on Chat with the ring lit by a typed task, on To do (b); closed on Chat
# the day before, its first opening of the new day with the ring off was on To do (c). A ring that
# was not off before (a) or (c) proves nothing there. Says each fault.
panel_opening_tab_verdict() {
  local bad=0
  if [ "$1" != false ]; then
    echo "the ring was not off before the opening with Chat the last tab (lit: '${1}')"; bad=1
  elif [ "$2" != tab:chat ]; then
    echo "closed on Chat with the ring off, the panel opened on '${2}', not Chat"; bad=1
  fi
  if [ "$3" != true ]; then
    echo "the typed task did not light the ring (lit: '${3}')"; bad=1
  elif [ "$4" != tab:todo ]; then
    echo "closed on Chat with the ring on, the panel opened on '${4}', not To do"; bad=1
  fi
  if [ "$5" != false ]; then
    echo "the ring was not off after the day's turn (lit: '${5}'), so the new day's opening proves nothing"; bad=1
  elif [ "$6" != tab:todo ]; then
    echo "closed on Chat the day before, the first opening of the new day was on '${6}', not To do"; bad=1
  fi
  return "$bad"
}
# AC-7 (5.7, spec 391 R-14; `tabturn`, whose day starts 2 to 3 minutes after its scenario is
# written, as `dayturn`'s): the panel opens on To do while the ring is on and the first time each
# day, otherwise on the last tab. (a) Closed on Chat with the ring off, it opens on Chat. (b) A task
# typed in the ask box (the scenario's scripted add_tasks call, which calls tasks::today_changed)
# lights the ring; closed on Chat, it opens on To do. The task then leaves the store, so the day's
# turn finds nothing new. (c) Closed on Chat before the day's turn, the first opening 3 s after it
# is on To do. The ring is read before (a) and (c), so a ring lit by anything else never passes.
panel_opens_on_the_right_tab() {
  local t=panel_opens_on_the_right_tab why="" turn now ring_a="" tab_a=none lit_b="" tab_b=none ring_c="" tab_c=none
  turn=$(cat "$work/tabturn/turn.at" 2> /dev/null)
  if [ -z "$turn" ]; then
    report "$t" "no day's turn written for the start (tabturn/turn.at)"
    return
  fi
  if ! why=$(panel_open); then
    :
  elif ! why=$(panel_close_on_chat); then
    why="before (a): $why"
  else
    ring_a=$(ring_lit)
    tab_a=$(panel_opening_tab "$t-ring-off")
    # Closed with no tab event: Chat is still its tab.
    rig_post /rig/bubble-click > /dev/null
    until_n 5 panel_gone
    unseed_task "Call the bank"
    invoke tabturn_task sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$PANEL_ASK_COMMAND" '$t')}"
    answer tabturn_task > /dev/null
    until_n 15 task_titled "Call the bank"
    until_n 10 ring_is_lit
    lit_b=$(ring_lit)
    clear_pill
    tab_b=$(panel_opening_tab "$t-ring-on")
    unseed_task "Call the bank"
    if [ "$tab_b" = "still open" ]; then
      why="the panel was still open before (b)'s opening, so (b) proves nothing"
    elif ! why=$(panel_close_on_chat); then
      why="before (c): $why"
    else
      now=$(now_ms)
      if [ $((turn * 1000 - now)) -lt 2000 ]; then
        why="the panel closed on Chat only $(((turn * 1000 - now) / 1000)) s before the day's turn, too late to see it"
      else
        sleep "$(awk -v ms=$((turn * 1000 - now + 3000)) 'BEGIN { printf "%.3f", ms / 1000 }')"
        ring_c=$(ring_lit)
        tab_c=$(panel_opening_tab "$t-new-day")
        why=$(panel_opening_tab_verdict "$ring_a" "$tab_a" "$lit_b" "$tab_b" "$ring_c" "$tab_c")
      fi
    fi
  fi
  panel_close
  report "$t" "$why"
}

# The red line when To do could not be read (panel_todo::READ_FAILED).
PANEL_READ_FAILED="Couldn't read your to-do list."
# todo_read_fault <on|off>: the rig's To do read fault (rig.rs `TODO_READ_FAULT`); fails when the
# rig did not take it.
todo_read_fault() {
  [ "$(rig_post "/rig/todo-read-fault/$1" | jq -r '.todo_read_fails | tostring' 2> /dev/null)" = "$([ "$1" = on ] && echo true || echo false)" ]
}
# panel_read_failed_verdict <tree>: AC-7 (7.6, frame C): the red line says To do could not be
# read and Retry is beside it. Says each fault.
panel_read_failed_verdict() {
  local said bad=0
  said=$(panel_text "$1" note)
  if [ "$said" != "$PANEL_READ_FAILED" ]; then echo "the red line says '${said}', not $PANEL_READ_FAILED"; bad=1; fi
  if ! panel_has "$1" retry; then echo "no Retry beside the red line"; bad=1; fi
  return "$bad"
}
# panel_read_back_verdict <tree>: AC-7 (7.6): after Retry the red line and Retry are gone and To
# do's tasks are back. Says each fault.
panel_read_back_verdict() {
  local bad=0
  if [ -n "$(panel_text "$1" note)" ]; then echo "the red line still says '$(panel_text "$1" note)'"; bad=1; fi
  if panel_has "$1" retry; then echo "Retry still shows"; bad=1; fi
  if ! panel_row "$1" task > /dev/null; then echo "no task row came back (rows: $(panel_rows "$1" | tr '
' ' '))"; bad=1; fi
  return "$bad"
}
read_back() { panel_read && panel_read_back_verdict "$work/panel/tree.jsonl" > /dev/null; }
# AC-7 (7.6, frame C; review of slice 3): with the rig's fault on, the panel's read of To do
# fails: the red line says so, with Retry. With the fault cleared, Retry (its intent) reads To do
# again: the tasks come back and the line and Retry go. The fault is cleared whatever happens.
panel_retry_after_a_failed_read() {
  local t=panel_retry_after_a_failed_read why
  panel_close
  if ! todo_read_fault on; then
    why="the rig took no To do read fault"
  elif why=$(panel_open); then
    panel_keep "$t-failed"
    if ! why=$(panel_read_failed_verdict "$work/panel/tree.jsonl"); then
      :
    elif ! todo_read_fault off; then
      why="the rig did not clear its To do read fault"
    elif ! panel_intent note retry; then
      why="Retry reached no panel"
    elif ! until_n 5 read_back; then
      panel_keep "$t"
      why="after Retry: $(panel_read_back_verdict "$work/panel/tree.jsonl")"
    else
      panel_keep "$t"
    fi
  fi
  todo_read_fault off > /dev/null
  panel_close
  report "$t" "$why"
}

# AC-8: Join on the event line opens its meeting address (the rig records it); Review on the
# `work` account's "Needs your OK" opens its place in Settings, and the stand-in connector got no
# approval from `work` (approvals_sent, 0).
panel_join_and_review() {
  local t=panel_join_and_review why event waiting sent
  if why=$(panel_open); then
    panel_keep "$t"
    event=$(panel_row "$work/panel/tree.jsonl" event)
    waiting=$(panel_row "$work/panel/tree.jsonl" waiting)
    if [ -z "$event" ] || [ -z "$waiting" ]; then
      why="no event or waiting row (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    elif ! panel_intent "$event" join; then
      why="Join on $event reached no panel"
    elif ! until_n 10 joined; then
      why="Join on $event opened no $PANEL_EVENT_LINK (opened: $(rig_opened | tr '\n' ' '))"
    elif ! panel_intent "$waiting" review; then
      why="Review on $waiting reached no panel"
    elif ! until_n 10 home_is_open || ! until_n 10 review_shows_connectors; then
      why="Review on $waiting did not open its place: $(js home 'return location.hash' 2> /dev/null)"
    else
      sent=$(approvals_sent work)
      [ "$sent" = 0 ] || why="the stand-in connector got ${sent:-an unread count of} approvals from work"
    fi
  fi
  if home_is_open; then gone_home; fi
  panel_close
  report "$t" "$why"
}
# Review on a connector's item opens Settings at that account's page, inside Home (sheet.rs
# `opening`, spec 257): the Settings sheet is up with the account's tool switches; the address
# stays Home's.
review_shows_connectors() {
  [ "$(js home "return !!document.querySelector('.settings') && !!document.querySelector('select[aria-label=\"search_threads\"]')")" = true ]
}

# The words a failed ⌘Z of a tick says when the task is no longer done (tasks::NOT_DONE).
PANEL_NOT_DONE="Only a done task can be undone"
# panel_undo_gone_verdict <note after ⌘Z> <status after the second ⌘Z>: AC-8 (5.6, 7.6): a tick
# whose task was opened again elsewhere cannot be undone; ⌘Z says so, and its entry leaves the
# undo stack, so once the task is done again elsewhere a second ⌘Z leaves it done. Says each fault.
panel_undo_gone_verdict() {
  local bad=0
  if [ "$1" != "$PANEL_NOT_DONE" ]; then echo "after ⌘Z on a reopened task the note says '${1}', not $PANEL_NOT_DONE"; bad=1; fi
  if [ "$2" != "done" ]; then echo "a second ⌘Z undid the tick again: the task is '${2}', not done"; bad=1; fi
  return "$bad"
}
# task_act <task id> <action>: Home's own command on that task (tasks_act), as Today's row does.
task_act() { invoke act tasks_act "{\"id\":$1,\"action\":\"$2\",\"value\":null}"; answer act > /dev/null; }
# AC-8 (5.6, 7.6): the overdue task ticked in the panel, opened again through Home's command, then
# ⌘Z in the panel: the note says only a done task can be undone; done again through Home, a
# second ⌘Z leaves it done (the failed entry left the stack). The task is open again after.
panel_undo_after_a_reopen() {
  local t=panel_undo_after_a_reopen why id note=none
  id=$(task_db "SELECT id FROM task WHERE title = 'Renew the passport' ORDER BY id LIMIT 1")
  if why=$(panel_open); then
    if [ -z "$id" ] || ! panel_has "$work/panel/tree.jsonl" "done:task:$id"; then
      why="no done circle for the overdue task ${id:-(none in the store)}"
    elif ! panel_intent "task:$id" "done" || ! until_n 5 task_is "$id" "done"; then
      why="the tick on task:$id left it $(task_status "$id")"
    elif ! task_act "$id" undone || ! until_n 5 task_is "$id" open; then
      why="Home's undone left task:$id $(task_status "$id")"
    elif ! panel_keys cmd-z; then
      why="⌘Z reached no panel"
    else
      until_n 5 panel_note_is "$PANEL_NOT_DONE"
      note=$(panel_text "$work/panel/tree.jsonl" note)
      panel_keep "$t"
      if ! task_act "$id" "done" || ! until_n 5 task_is "$id" "done"; then
        why="Home's done left task:$id $(task_status "$id")"
      elif ! panel_keys cmd-z; then
        why="the second ⌘Z reached no panel"
      else
        sleep 1.5
        why=$(panel_undo_gone_verdict "$note" "$(task_status "$id")")
      fi
    fi
  fi
  [ -z "$id" ] || task_is "$id" open || task_act "$id" undone
  panel_close
  report "$t" "$why"
}

# AC-8 (5.6): a click on the overdue task's circle marks it done in the store, ⌘Z opens it again;
# ticked again, its row folds after 600 ms into "1 done".
panel_tick_and_undo() {
  local t=panel_tick_and_undo why id
  id=$(task_db "SELECT id FROM task WHERE title = 'Renew the passport' ORDER BY id LIMIT 1")
  if why=$(panel_open); then
    if [ -z "$id" ] || ! panel_has "$work/panel/tree.jsonl" "done:task:$id"; then
      why="no done circle for the overdue task ${id:-(none in the store)}"
    elif ! panel_intent "task:$id" "done" || ! until_n 5 task_is "$id" "done"; then
      why="the tick on task:$id left it $(task_status "$id")"
    elif ! panel_keys cmd-z || ! until_n 5 task_is "$id" open; then
      why="⌘Z after the tick left task:$id $(task_status "$id")"
    elif ! panel_intent "task:$id" "done" || ! until_n 5 task_is "$id" "done"; then
      why="the second tick on task:$id left it $(task_status "$id")"
    else
      sleep 1.5
      panel_read
      panel_keep "$t"
      why=$(panel_folded_verdict "$work/panel/tree.jsonl" "task:$id")
    fi
  fi
  panel_close
  report "$t" "$why"
}
# panel_folded_verdict <tree> <row id>: the ticked row has left To do and the done line says
# "1 done". Says the fault.
panel_folded_verdict() {
  local line
  line=$(panel_text "$1" done-line)
  if panel_has "$1" "row:$2"; then echo "row:$2 is still in To do after 600 ms"; return 1; fi
  if [ "$line" != "1 done" ]; then echo "the done line says '${line}', not 1 done"; return 1; fi
}

# panel_offer_state <tree> <row id>: the GitHub offer under that row: `keys` when ↵ may answer it
# (its ⏎ shows), `click` when only a click may, `none` when it is not shown.
panel_offer_state() {
  if ! panel_has "$1" "offer:$2"; then echo none
  elif panel_has "$1" "offer-keys:$2"; then echo keys
  else echo click; fi
}
offer_is() { panel_read && [ "$(panel_offer_state "$work/panel/tree.jsonl" "$2")" = "$1" ]; }
# closes_of_the_issue: how many times the stand-in GitHub server closed the seeded issue.
closes_of_the_issue() { github_closed | grep -cxF "$PANEL_GITHUB_CLOSED"; }

# The line To do shows after ⌘Z took back a tick whose GitHub issue the offer's Yes closed
# (panel_todo::STILL_CLOSED; owner, 19 December 2026).
PANEL_STILL_CLOSED="The GitHub issue is still closed."
# panel_still_closed_verdict <tree> <task status> <closed before ⌘Z> <closed after ⌘Z>: ⌘Z after the
# Yes opened the task again in the store and To do says the GitHub issue is still closed, while the
# stand-in GitHub server's closes are the same before and after (the issue closed once, nothing
# new sent). Says each fault.
panel_still_closed_verdict() {
  local info bad=0
  info=$(panel_text "$1" info)
  if [ "$2" != open ]; then echo "⌘Z after the Yes left the task ${2:-(unread)}, not open"; bad=1; fi
  if [ "$info" != "$PANEL_STILL_CLOSED" ]; then echo "the info line says '${info}', not $PANEL_STILL_CLOSED"; bad=1; fi
  if [ "$3" != "$4" ]; then echo "the GitHub stand-in's closes changed with ⌘Z ('$3' then '$4')"; bad=1; fi
  if [ "$(printf '%s\n' "$4" | grep -cxF "$PANEL_GITHUB_CLOSED")" != 1 ]; then
    echo "$PANEL_GITHUB_CLOSED was closed $(printf '%s\n' "$4" | grep -cxF "$PANEL_GITHUB_CLOSED") times, not once"; bad=1
  fi
  return "$bad"
}

# AC-8 (5.6, R-14a, spec 391 R-18): the GitHub task's offer. A double ↵ on the selected row (the
# second ↵ while the tick runs) leaves an offer only a click answers: no ⏎ on it, and a later ↵
# closes nothing; its Not now (a click) answers it without closing. ⌘Z opens the task again.
# Ticked again by a click, a ↵ well within 400 ms of the offer closes nothing; a ↵ after it closes
# rig-example/demo#7, exactly once. Then ⌘Z opens the task again and To do says the issue is still
# closed, and nothing more reaches the GitHub stand-in (owner, 19 December 2026).
panel_github_close_needs_yes() {
  local t=panel_github_close_needs_yes why id row downs seen sent closed
  id=$(github_task)
  row="task:$id"
  if why=$(panel_open); then
    panel_keep "$t-open"
    if [ -z "$id" ] || ! downs=$(panel_downs "$work/panel/tree.jsonl" "$row"); then
      why="no row for the GitHub task ${id:-(none open in the store)}"
    elif ! panel_keys "$downs,return,return" || ! until_n 5 task_is "$id" "done"; then
      why="↵ on the selected $row left it $(task_status "$id")"
    elif ! until_n 5 offer_is click "$row"; then
      panel_keep "$t-held"
      why="after a double ↵ the offer is $(panel_offer_state "$work/panel/tree.jsonl" "$row"), not click only"
    elif ! panel_keys return; then
      why="the later ↵ reached no panel"
    elif sleep 1 && issue_closed; then
      why="a ↵ answered the offer that came while a key was held: the issue was closed"
    elif ! panel_intent "$row" offer_no || ! until_n 5 offer_is none "$row" || issue_closed; then
      why="Not now did not answer the offer, or closed the issue (closed: $(github_closed | tr '\n' ' '))"
    elif ! panel_keys cmd-z || ! until_n 5 task_is "$id" open; then
      why="⌘Z left $row $(task_status "$id")"
    elif ! panel_intent "$row" "done"; then
      why="the second tick reached no panel"
    else
      until_fast 50 task_is "$id" "done"
      seen=$(now_ms)
      sleep 0.1
      panel_keys return
      sent=$(($(now_ms) - seen))
      sleep 1
      if [ "$sent" -gt 300 ]; then
        why="the early ↵ came $sent ms after the tick, too late to show the 400 ms rule"
      elif issue_closed; then
        why="a ↵ $sent ms after the tick closed the issue"
      elif ! panel_keys return || ! until_n 10 issue_closed; then
        why="a ↵ after 400 ms did not close $PANEL_GITHUB_CLOSED (closed: $(github_closed | tr '\n' ' '))"
      else
        panel_intent "$row" offer_yes
        sleep 1
        if [ "$(closes_of_the_issue)" != 1 ]; then
          why="$PANEL_GITHUB_CLOSED was closed $(closes_of_the_issue) times, not once"
        else
          closed=$(github_closed)
          if ! panel_keys cmd-z || ! until_n 5 task_is "$id" open; then
            why="⌘Z after the Yes left $row $(task_status "$id")"
          else
            until_n 5 info_shown
            panel_keep "$t-undone"
            sleep 1
            why=$(panel_still_closed_verdict "$work/panel/tree.jsonl" "$(task_status "$id")" "$closed" "$(github_closed)")
          fi
        fi
      fi
    fi
  fi
  panel_close
  report "$t" "$why"
}
info_shown() { panel_read && [ "$(panel_text "$work/panel/tree.jsonl" info)" = "$PANEL_STILL_CLOSED" ]; }
# panel_yes_click_verdict <closes before> <closes after>: AC-8: the offer's Yes, sent as Swift sends
# a click on it, closed the seeded issue at the stand-in exactly once more. Says the fault.
panel_yes_click_verdict() {
  if [ -z "$1" ] || [ -z "$2" ]; then echo "the GitHub stand-in's closes were not read ('${1}', '${2}')"; return 1; fi
  if [ "$2" != $(($1 + 1)) ]; then
    echo "a click on the offer's Yes closed $PANEL_GITHUB_CLOSED $(($2 - $1)) times, not once"
    return 1
  fi
}
closes_changed() { [ "$(closes_of_the_issue)" != "$1" ]; }
offer_shown() { panel_read && [ "$(panel_offer_state "$work/panel/tree.jsonl" "$1")" != none ]; }
# panel_closed_offer_verdict <tree> <row id> <task status> <closes before> <closes after>: issue
# #1138: the GitHub task ticked while its issue is closed at the stand-in is done, and nothing is
# offered under its row, and nothing new was sent to GitHub. Says each fault.
panel_closed_offer_verdict() {
  local bad=0 state
  state=$(panel_offer_state "$1" "$2")
  if [ "$3" != "done" ]; then echo "the tick left $2 ${3:-(unread)}, not done"; bad=1; fi
  if [ "$state" != none ]; then echo "an offer ($state) shows under $2 for an issue already closed"; bad=1; fi
  if [ "$4" != "$5" ]; then echo "the GitHub stand-in's closes changed with the tick ('$4' then '$5')"; bad=1; fi
  return "$bad"
}
# Issue #1138, after panel_github_close_needs_yes left rig-example/demo#7 closed at the stand-in and
# its task open: ticked again, the task is done and no offer shows, which is a read of the issue
# before the offer, not the task alone. ⌘Z opens the task again, as before.
panel_closed_issue_offers_nothing() {
  local t=panel_closed_issue_offers_nothing why id row before
  id=$(github_task)
  row="task:$id"
  if why=$(panel_open); then
    before=$(github_closed)
    if [ -z "$id" ] || ! issue_closed; then
      why="no GitHub task open (${id:-none}) or its issue not closed at the stand-in (closed: $(github_closed | tr '\n' ' '))"
    elif ! panel_intent "$row" "done" || ! until_n 5 task_is "$id" "done"; then
      why="the tick on $row left it $(task_status "$id")"
    else
      sleep 2
      panel_read
      panel_keep "$t"
      why=$(panel_closed_offer_verdict "$work/panel/tree.jsonl" "$row" "$(task_status "$id")" "$before" "$(github_closed)")
    fi
    if [ -n "$id" ] && ! task_is "$id" open; then
      if ! panel_keys cmd-z || ! until_n 5 task_is "$id" open; then task_act "$id" undone; fi
    fi
  fi
  panel_close
  report "$t" "$why"
}
# AC-8 (5.6), after panel_github_close_needs_yes left the GitHub task open: the issue is opened
# again at the stand-in (someone reopened it at GitHub, #1138), and ticked again, its offer
# shows; a click on Yes (the `offer_yes` intent, as Swift sends it) closes the issue at the stand-in
# once more, and only once. ⌘Z then opens the task again, so it is left open as before.
panel_github_yes_click_closes() {
  local t=panel_github_yes_click_closes why id row before
  id=$(github_task)
  row="task:$id"
  if why=$(panel_open); then
    before=$(closes_of_the_issue)
    if [ -z "$id" ] || ! panel_has "$work/panel/tree.jsonl" "row:$row"; then
      why="no row for the GitHub task ${id:-(none open in the store)}"
    elif ! github_reopen; then
      why="the stand-in did not open $PANEL_GITHUB_CLOSED again"
    elif ! panel_intent "$row" "done" || ! until_n 5 task_is "$id" "done"; then
      why="the tick on $row left it $(task_status "$id")"
    elif ! until_n 5 offer_shown "$row"; then
      panel_keep "$t-no-offer"
      why="no offer under $row after the tick"
    elif ! panel_intent "$row" offer_yes; then
      why="the offer's Yes reached no panel"
    else
      until_n 10 closes_changed "$before"
      sleep 1
      panel_keep "$t"
      why=$(panel_yes_click_verdict "$before" "$(closes_of_the_issue)")
    fi
    if [ -n "$id" ] && ! task_is "$id" open; then
      if ! panel_keys cmd-z || ! until_n 5 task_is "$id" open; then task_act "$id" undone; fi
    fi
  fi
  panel_close
  report "$t" "$why"
}
# until_fast <tenths of a second> <command...>: as until_n, every 0.05 s for the 400 ms rule.
until_fast() {
  local limit=$(($1 * 2))
  shift
  for _ in $(seq 1 "$limit"); do
    "$@" && return 0
    sleep 0.05
  done
  return 1
}

# panel_mail_buttons_verdict <tree> <mail row id>: AC-8 (R-10): the selected mail row is grown and
# shows Reply, Draft and ⋯. Says the fault.
panel_mail_buttons_verdict() {
  local a missing=""
  for a in reply draft more; do panel_has "$1" "$a:$2" || missing="$missing $a"; done
  if [ -n "$missing" ]; then echo "the selected $2 does not show:$missing"; return 1; fi
}
# panel_selection: the open panel's selected row as the rig answers it (`GET /rig/panel-selection`,
# the row ⌘↑ acts on); empty with none selected, "<no panel>" when none shows, "<unread>" when the
# rig gave no answer. The rig's keys go around the key holder (rig.rs, `POST /rig/key`), so the
# row is never drawn selected here (the model's `held` is false): the highlight is the live job's.
panel_selection() {
  local body
  body=$(rig_get /rig/panel-selection)
  [ -n "$body" ] || { echo "<unread>"; return; }
  printf '%s' "$body" | jq -r 'if .open == true then (.selected // "") elif .open == false then "<no panel>" else "<unread>" end' 2> /dev/null \
    || echo "<unread>"
}
# panel_select_sure <row id>: panel_select, then the panel's selection is that row; prints why and
# fails otherwise (AC-10a, Q-8: ⌘↑ acts on the row selected).
panel_select_sure() {
  local sel
  panel_select "$1" || return 1
  sel=$(panel_selection)
  if [ "$sel" != "$1" ]; then
    echo "after ↓ the panel's selection is '${sel}', not $1"
    return 1
  fi
}
# panel_select <row id>: the panel's rows read and that row selected with ↓ from no selection, read
# again; prints why and fails when it cannot be.
panel_select() {
  local downs
  if ! downs=$(panel_downs "$work/panel/tree.jsonl" "$1"); then
    echo "no row $1 (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    return 1
  fi
  panel_keys "$downs" || { echo "the ↓ keys reached no panel"; return 1; }
  sleep 0.5
  panel_read
}

# AC-8 (R-10, R-11): a mail row selected with ↓ grows and shows Reply, Draft and ⋯; Reply opens the
# thread's Gmail address (the rig records it); and through all this the stand-in model got none of
# the thread's words, and the stand-in Google connector nothing but reads.
panel_mail_row_actions() {
  local t=panel_mail_row_actions why mail said writes
  if why=$(panel_open); then
    mail=$(panel_row "$work/panel/tree.jsonl" mail)
    if [ -z "$mail" ]; then
      why="no mail row (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    elif why=$(panel_select "$mail"); then
      panel_keep "$t"
      if why=$(panel_mail_buttons_verdict "$work/panel/tree.jsonl" "$mail"); then
        if ! panel_intent "$mail" reply || ! until_n 10 reply_opened thread-t1; then
          why="Reply on $mail opened no Gmail address of thread-t1 (opened: $(rig_opened | tr '\n' ' '))"
        else
          said=$(thread_said)
          writes=$(google_writes)
          if [ "$said" != 0 ]; then
            why="the stand-in model got the thread's words ${said:-(unread)} times before any Draft"
          elif [ "$writes" != 0 ]; then
            why="the stand-in Google connector got ${writes:-an unread count of} calls that are not reads"
          fi
        fi
      fi
    fi
  fi
  panel_close
  report "$t" "$why"
}

# panel_menu_verdict <menu lines>: AC-8 (5.6): the open ⋯ menu, as `reader menu` prints it, holds
# Summarise in Chat, Open in HyperMe, Remind me later and Not now, in that order. Says the fault.
panel_menu_verdict() {
  local items
  items=$(jq -rs '[.[] | select(.role == "AXMenuItem") | .title // ""] | join("|")' "$1" 2> /dev/null)
  if [ "$items" != "$PANEL_MENU_ITEMS" ]; then
    echo "the ⋯ menu holds '${items}', not '$PANEL_MENU_ITEMS'"
    return 1
  fi
}
# menu_read: the ⋯ menu the app shows now, into <work>/panel/menu.jsonl.
menu_read() { [ -n "${RIG_READER:-}" ] && [ -n "$pid" ] && "$RIG_READER" menu "$pid" > "$work/panel/menu.jsonl" 2>&1; }
# menu_choose <title>: that item of the open ⋯ menu pressed, as a click on it.
menu_choose() { [ -n "${RIG_READER:-}" ] && "$RIG_READER" menu "$pid" --choose "$1" > "$work/panel/chose.json" 2>&1; }
# mail_row_shown / mail_row_hidden: To do shows a mail row of thread-t1's task, or none.
mail_row_shown() { panel_read && [ -n "$(panel_row "$work/panel/tree.jsonl" mail)" ]; }
mail_row_hidden() { panel_read && [ -z "$(panel_row "$work/panel/tree.jsonl" mail)" ]; }
today_shows_the_thread() {
  [ "$(js home "return location.hash.startsWith('#today') || location.hash.startsWith('#home')")" = true ] \
    && page_has home "Lunch on Thursday?"
}
# panel_menu_on_mail: the panel opened afresh, its mail row selected, ⇧↵, and the ⋯ menu read
# through accessibility. Prints why and fails when any step does not happen.
panel_menu_on_mail() {
  local mail
  panel_close
  panel_open || return 1
  mail=$(panel_row "$work/panel/tree.jsonl" mail) || { echo "no mail row"; return 1; }
  panel_select "$mail" || return 1
  panel_keys shift-return || { echo "⇧↵ reached no panel"; return 1; }
  if ! until_n 5 menu_read; then
    echo "no ⋯ menu 5 s after ⇧↵ on $mail: $(head -c 300 "$work/panel/menu.jsonl" 2> /dev/null)"
    return 1
  fi
  panel_menu_verdict "$work/panel/menu.jsonl"
}

# AC-8 (5.6): ⇧↵ on the selected mail row opens ⋯ with its four items; Not now chosen from it
# hides the row and ⌘Z brings it back; hidden again (Not now's intent), a new reply on the thread,
# once pulled, shows it again; and Open in HyperMe chosen from ⋯ opens Home's Today with the thread.
panel_mail_more_menu() {
  local t=panel_mail_more_menu why mail
  if why=$(panel_menu_on_mail); then
    cp "$work/panel/menu.jsonl" "$work/panel/$t-menu.jsonl"
    if ! menu_choose "Not now" || ! until_n 5 mail_row_hidden; then
      why="Not now from ⋯ did not hide the mail row: $(cat "$work/panel/chose.json" 2> /dev/null)"
    elif ! panel_keys cmd-z || ! until_n 5 mail_row_shown; then
      why="⌘Z did not bring the mail row back"
    elif ! mail=$(panel_row "$work/panel/tree.jsonl" mail) || ! panel_intent "$mail" not_now \
      || ! until_n 5 mail_row_hidden; then
      why="Not now on $mail did not hide it again"
    elif ! google_reply thread-t1; then
      why="the stand-in took no new reply on thread-t1"
    else
      review gmail > /dev/null
      if ! until_n 15 mail_row_shown; then
        why="a new reply on thread-t1, pulled, did not show its row again"
      elif ! why=$(panel_menu_on_mail); then
        why="the second ⋯: $why"
      elif ! menu_choose "Open in HyperMe" || ! until_n 10 home_is_open || ! until_n 10 today_shows_the_thread; then
        why="Open in HyperMe did not open Home on the thread: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 200)' 2> /dev/null)"
      fi
    fi
  fi
  # A ⋯ menu a failed step left open tracks until a choice: the harmless one ends it.
  if menu_read; then
    menu_choose "Open in HyperMe"
    until_n 5 home_is_open
  fi
  if home_is_open; then gone_home; fi
  panel_close
  report "$t" "$why"
}

# panel_summarise_verdict <said before> <said after> <writes> <card before> <card after>: AC-8
# (5.6; review of slice 3, critic 2): Summarise in Chat from ⋯. The stand-in model got the
# thread's words more times after than before (it runs after panel_draft_takes_the_frame, in the
# same start, which proves they reach the model only on the user's own action, so "before" is the
# Draft's); the answer card for "Lunch on Thursday?" was not on the pill's page before and is
# after; the stand-in Google connector got nothing but reads. Says each fault.
panel_summarise_verdict() {
  local bad=0
  if ! [ "$1" -ge 0 ] 2> /dev/null; then echo "the model's requests could not be read before Summarise ('$1')"; bad=1
  elif ! [ "${2:-0}" -gt "$1" ] 2> /dev/null; then echo "the stand-in model got no request with the thread's words for the summary (${1} then ${2:-unread})"; bad=1; fi
  if [ "$3" != 0 ]; then echo "the stand-in Google connector got ${3:-an unread count of} calls that are not reads"; bad=1; fi
  if [ "$4" != false ]; then echo "the pill's page showed a summary card before Summarise"; bad=1; fi
  if [ "$5" != true ]; then echo "no summary card 20 s after Summarise on Lunch on Thursday?"; bad=1; fi
  return "$bad"
}
# The summary's card: its heading, under which the stand-in model's summary shows.
summary_shown() { page_has pill "Summarise in Chat"; }

# AC-8 (5.6; review of slice 3, critic 2): Summarise in Chat chosen from ⋯ on the mail row (⇧↵,
# then the reader's menu choice): the summary command for that thread runs, its card shows the
# thread's title on the pill's page, the model gets the thread's words only now, and the stand-in
# Google connector gets nothing but reads.
panel_mail_summarise() {
  local t=panel_mail_summarise why before after writes card_before card_after=false
  before=$(thread_said)
  if summary_shown; then card_before=true; else card_before=false; fi
  if why=$(panel_menu_on_mail); then
    if ! menu_choose "Summarise in Chat"; then
      why="Summarise in Chat could not be chosen: $(cat "$work/panel/chose.json" 2> /dev/null)"
    else
      if until_n 20 summary_shown; then card_after=true; fi
      pill_text > "$work/panel/$t-pill.txt"
      after=$(thread_said)
      writes=$(google_writes)
      why=$(panel_summarise_verdict "$before" "$after" "$writes" "$card_before" "$card_after")
    fi
  fi
  if menu_read; then
    menu_choose "Open in HyperMe"
    until_n 5 home_is_open
  fi
  if home_is_open; then gone_home; fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# panel_frame_verdict <panel tree> <window list>: AC-8 (R-11): the Draft panel is at the native
# panel's frame. The panel's frame is its window's in the reader's lines (global, top-left
# points); the window list is the window server's (`rig-windows list`, the app's pid in $pid): a
# window of the app on screen, not the panel, at that frame within 2 points, and no window titled
# "Quick panel" on screen. Says each fault.
panel_frame_verdict() {
  local frame bad=0 at panels
  frame=$(jq -r 'select(.depth == 0 and .role == "AXWindow") | .frame | select(type == "array" and length == 4) | map(round) | join(" ")' "$1" 2> /dev/null | head -1)
  if [ -z "$frame" ]; then echo "no frame of $PANEL_TITLE was read before Draft"; return 1; fi
  # shellcheck disable=SC2086 # four numbers
  set -- "$2" $frame
  at=$(awk -F'\t' -v pid="$pid" -v x="$2" -v y="$3" -v w="$4" -v h="$5" -v t="$PANEL_TITLE" '
    function d(a, b) { return a > b ? a - b : b - a }
    $2 == pid && $5 == 1 && $10 != t && d($6, x) <= 2 && d($7, y) <= 2 && d($8, w) <= 2 && d($9, h) <= 2' "$1" 2> /dev/null | grep -c .)
  panels=$(awk -F'\t' -v pid="$pid" -v t="$PANEL_TITLE" '$2 == pid && $5 ~ /^[1?]$/ && $10 == t' "$1" 2> /dev/null | grep -c .)
  if [ ! -s "$1" ]; then echo "no window list to look for the Draft panel in"; bad=1
  elif [ "${at:-0}" -lt 1 ]; then echo "no window of the app on screen at the panel's frame ($2 $3 $4 $5)"; bad=1; fi
  if [ "${panels:-0}" -ne 0 ]; then echo "the panel's window is still on screen"; bad=1; fi
  return "$bad"
}

# AC-8 (R-11): Draft on the mail row closes the panel and opens the Draft panel, with the stand-in
# model's draft, at the frame the reader read for the panel; the model got the thread's words only
# after Draft; the stand-in Google connector got nothing but reads (Draft saves nothing).
panel_draft_takes_the_frame() {
  local t=panel_draft_takes_the_frame why mail before after writes from left
  if why=$(panel_open); then
    panel_keep "$t-panel"
    mail=$(panel_row "$work/panel/tree.jsonl" mail)
    before=$(thread_said)
    from=$(perf_lines)
    if [ -z "$mail" ]; then
      why="no mail row (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    elif [ "$before" != 0 ]; then
      why="the stand-in model got the thread's words ${before:-(unread)} times before Draft"
    elif ! panel_intent "$mail" draft; then
      why="Draft on $mail reached no panel"
    elif ! until_n 20 draft_shown; then
      why="no Draft panel 20 s after Draft: $(pill_text)"
    elif ! until_n 5 panel_gone; then
      why="the panel is still open with the Draft panel shown"
    else
      rw list > "$work/panel/$t-windows.tsv" 2> /dev/null
      why=$(panel_frame_verdict "$work/panel/$t-panel.jsonl" "$work/panel/$t-windows.tsv")
      after=$(thread_said)
      writes=$(google_writes)
      if ! [ "${after:-0}" -gt 0 ] 2> /dev/null; then
        why="${why:+$why; }the stand-in model never got the thread's words for the Draft"
      fi
      if [ "$writes" != 0 ]; then
        why="${why:+$why; }the stand-in Google connector got ${writes:-an unread count of} calls that are not reads"
      fi
      # Past DRAFT_DRAWN_WAIT (250 ms) since the close, so a fallback that fired as well has its mark.
      sleep 0.5
      tail -n +$((from + 1)) "$work/perf.log" > "$work/panel/$t-marks.tsv" 2> /dev/null
      panel_left_times "$work/panel/$t-marks.tsv"
      if ! left=$(panel_left_verdict "$work/panel/$t-marks.tsv"); then
        why="${why:+$why; }$left"
      fi
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# The app's perf marks, `<mark>\t<ns>` in $work/perf.log (HYPERME_PERF_LOG, scripts/rig-e2e.sh's
# launch).
# perf_lines: how many marks the app wrote so far (0 with none).
perf_lines() { if [ -r "$work/perf.log" ]; then grep -c . "$work/perf.log"; else echo 0; fi; }
# panel_left_verdict <marks>: R-11 with the perf marks written since Draft: the panel left
# because the page drew the Draft ("drawn draft", then "panel left drawn"), never by the
# fallback ("panel left timeout", DRAFT_DRAWN_WAIT's 250 ms). The drawn and the leaving marks are
# written in one call (runtime::pill_drawn), so no time between them is measured; each fault
# names the Draft asked → drawn draft time (panel_left_times). Says the fault.
panel_left_verdict() {
  local asked
  [ -r "$1" ] || { echo "no perf marks at '$1'"; return 1; }
  asked=$(panel_left_times "$1" | sed -n 's/.*Draft to drawn draft \([^ ]*\) ms.*/\1/p')
  awk -F'\t' -v asked="$asked" '
    $1 == "drawn draft" && drawn == "" { drawn = $2 }
    $1 == "panel left drawn" && left == "" { left = $2 }
    $1 == "panel left timeout" { timeout = 1 }
    END {
      if (timeout) { printf "the panel left by the 250 ms fallback, not the Draft'"'"'s first frame (Draft to drawn draft %s ms)\n", asked; exit 1 }
      if (drawn == "") { printf "no \"drawn draft\" mark after Draft (Draft to drawn draft %s ms)\n", asked; exit 1 }
      if (left == "") { printf "no \"panel left drawn\" mark after Draft (Draft to drawn draft %s ms)\n", asked; exit 1 }
    }' "$1"
}

# panel_left_times <marks>: R-11, what the marks measured, as one TAP comment line whether the
# check passes or fails (the coordinator reads hosted runs to set the 100 ms bound): Draft asked
# to "drawn draft", "drawn draft" to the panel's leaving, in ms ("none" when a mark is missing),
# and which leaving mark came first (drawn, timeout or none).
panel_left_times() {
  awk -F'\t' '
    function ms(a, b) { return (a == "" || b == "") ? "none" : sprintf("%.1f", (b - a) / 1e6) }
    $1 == "panel draft asked" && asked == "" { asked = $2 }
    $1 == "drawn draft" && drawn == "" { drawn = $2 }
    ($1 == "panel left drawn" || $1 == "panel left timeout") && left == "" { left = $2; how = substr($1, 12) }
    END {
      printf "# R-11 measured: Draft to drawn draft %s ms, drawn draft to panel left %s ms, mark %s\n",
        ms(asked, drawn), ms(drawn, left), (how == "" ? "none" : how)
    }' "$1" 2> /dev/null || echo "# R-11 measured: no perf marks at '$1'"
}

# panel_ten_rows_verdict <tree>: AC-7 with twelve rows that need doing: ten of them and the event
# line (eleven rows, the event first), and the line "2 more in HyperMe". Says each fault.
panel_ten_rows_verdict() {
  local rows first more bad=0
  rows=$(panel_rows "$1" | grep -c .)
  first=$(panel_rows "$1" | head -1)
  more=$(jq -r 'select(.id == "more") | (.title // .label // .value // "") | tostring' "$1" 2> /dev/null | head -1)
  if [ "$rows" != 11 ]; then echo "To do shows $rows rows, not ten and the event line"; bad=1; fi
  case "$first" in event:*) ;; *) echo "the first row is '${first}', not the event line"; bad=1 ;; esac
  if [ "$more" != "$PANEL_MORE_LINE" ]; then echo "the more line says '${more}', not $PANEL_MORE_LINE"; bad=1; fi
  return "$bad"
}

# The words tasks_open_meeting refuses a link that is not https:// with.
PANEL_JOIN_REFUSED="Only web links open from Home"
# panel_failed_note_verdict <tree> <opened>: AC-7 (7.6: "a red error on up to two lines", the
# model's note): after Join on an event whose link is plain http://, the panel's note says why it
# failed, and the app opened nothing. Says each fault.
panel_failed_note_verdict() {
  local said bad=0
  said=$(panel_text "$1" note)
  if [ "$said" != "$PANEL_JOIN_REFUSED" ]; then echo "the panel's note says '${said}', not $PANEL_JOIN_REFUSED"; bad=1; fi
  if [ -n "$2" ]; then echo "Join on a plain http:// link opened: $2"; bad=1; fi
  return "$bad"
}
panel_note_is() { panel_read && [ "$(panel_text "$work/panel/tree.jsonl" note)" = "$1" ]; }
# AC-7 (7.6), in its own start `panel-http`: the panel's event row, its link on plain http://;
# Join on it is refused by tasks_open_meeting, and To do's note shows the refusal (mac::failed).
panel_join_refused_says_why() {
  local t=panel_join_refused_says_why why event
  if why=$(panel_seed_ready) && why=$(panel_open); then
    event=$(panel_row "$work/panel/tree.jsonl" event)
    if [ -z "$event" ]; then
      why="no event row (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    elif ! panel_intent "$event" join; then
      why="Join on $event reached no panel"
    else
      until_n 5 panel_note_is "$PANEL_JOIN_REFUSED"
      panel_keep "$t"
      why=$(panel_failed_note_verdict "$work/panel/tree.jsonl" "$(rig_opened | tr '\n' ' ')")
    fi
  fi
  panel_close
  report "$t" "$why"
}

# web_sheet_verdict <waiting rows' text> <tab shown on reopening>: spec 391 R-17 and R-14 on the
# web sheet: its Waiting tab, shown again (`home_waiting`), lists the row of `work`'s calendar that
# wants an OK; closed on Chat (`sheet_closed`), it opens on Chat again. Says each fault.
web_sheet_verdict() {
  local bad=0
  case "$1" in
    *"wants your OK before HyperMe reads it for ${PANEL_OK_ACCOUNT#*:}"*) ;;
    *) echo "the web sheet's Waiting tab shows no row for ${PANEL_OK_ACCOUNT#*:}'s OK (rows: '${1}')"; bad=1 ;;
  esac
  if [ "$2" != Chat ]; then echo "closed on Chat, the web sheet opened again on '${2}', not Chat"; bad=1; fi
  return "$bad"
}
# web_tab <label>: a click on the web sheet's tab of that label (Today, Waiting, Chat, Dictations).
web_tab() {
  js pill "const b = [...document.querySelectorAll('#sheet [role=tab]')].find(b => b.textContent.trim().startsWith('$1'));
    if (b) b.click(); return !!b" | grep -q true
}
# web_tab_shown: the label of the web sheet's selected tab, its count left out.
web_tab_shown() {
  js pill "const b = document.querySelector('#sheet [role=tab][aria-selected=true]');
    return b ? b.textContent.trim().replace(/[0-9]+\$/, '') : null" | jq -r '. // empty' 2> /dev/null
}
web_sheet_shown() { [ "$(sheet_drawn)" = true ]; }
web_sheet_gone() { [ "$(sheet_drawn)" = false ]; }
# web_sheet_moved <marks before>: since then the app closed the web sheet because Hyper moved: the
# screen's usable area changed (R-9), and `native_bubble::place` closes the web sheet then, not the
# native panel.
web_sheet_moved() { tail -n +$(($1 + 1)) "$work/perf.log" 2> /dev/null | grep '^closed Moved' > /dev/null; }
web_sheet_shown_or_moved() { web_sheet_shown || web_sheet_moved "$1"; }
# web_sheet_open: a click on Hyper opens the web sheet and it stays. The usable area changes in the
# first seconds of a start, and closed the sheet about 0.5 s after the click (issue 1595), so a
# sheet the app says it closed for that is clicked again, twice at most. One that never came, with
# no such mark, fails at the first click.
web_sheet_open() {
  local from _
  for _ in 1 2 3; do
    from=$(perf_lines)
    rig_post /rig/bubble-click > /dev/null
    until_n 10 web_sheet_shown_or_moved "$from" || return 1
    if ! until_n 2 web_sheet_moved "$from"; then
      web_sheet_shown
      return
    fi
    say "#   the screen changed after the click and closed the web sheet (R-9): clicked again"
  done
  return 1
}
# Spec 391 R-14, R-17 (start `websheet`: the panel seed with the web sheet, the way back): a click on
# Hyper opens the web sheet, and no native panel (spec 1049 R-17a); Today shown (its new items seen), then
# Waiting shown again lists `work`'s calendar OK (home_waiting; read 1.5 s after the click, past
# the reply that replaces what the opening read); Chat shown, a click on Hyper closes it, ⌥Space
# (`/rig/shortcut`) opens it again, still with no native panel, and Chat is the tab selected
# (sheet_closed).
web_sheet_keeps_its_tab_and_waiting() {
  local t=web_sheet_keeps_its_tab_and_waiting why rows="" shown=""
  mkdir -p "$work/panel"
  if why=$(panel_seed_ready); then
    if ! web_sheet_open; then
      why="no web sheet after a click on Hyper"
      pill_view_now > "$work/panel/$t-view.json"
      shot pill "$t-failed"
      cp "$work/perf.log" "$work/panel/$t-perf.log" 2> /dev/null
    elif [ -z "${RIG_READER:-}" ]; then
      why="no accessibility reader (RIG_READER is not set), so a second panel would not be seen"
    elif panel_read; then
      why="the native panel shows beside the web sheet"
    elif ! web_tab Today || ! web_tab Waiting; then
      why="the web sheet has no Today or Waiting tab"
    else
      sleep 1.5
      rows=$(js pill "return [...document.querySelectorAll('#sheet [data-piece=waiting-row]')].map(r => r.textContent.replace(/\\s+/g, ' ').trim()).join(' | ')" | jq -r '. // empty' 2> /dev/null)
      shot pill "$t-waiting"
      if ! web_tab Chat; then
        why="the web sheet has no Chat tab"
      else
        sleep 0.5
        rig_post /rig/bubble-click > /dev/null
        until_n 5 web_sheet_gone
        rig_post /rig/shortcut > /dev/null
        until_n 10 web_sheet_shown
        sleep 1
        shown=$(web_tab_shown)
        why=$(web_sheet_verdict "$rows" "$shown")
        if panel_read; then why="${why:+$why; }the native panel shows after ⌥Space, beside the web sheet"; fi
      fi
    fi
  fi
  if web_sheet_shown; then rig_post /rig/bubble-click > /dev/null; until_n 5 web_sheet_gone; fi
  report "$t" "$why"
}

# Issue 639: a ticket's card up while its account is switched off in Settings: Create makes nothing and says
# why. With the account on, Retry on the Commands page brings the card again (#231, AC-6), and Create sends one
# call to GitHub, which the stand-in refuses.
TICKET_TITLE="The search page is slow"
issues_asked() {
  jq -c 'select(.rpc == "tools/call" and .tool == "issue_write" and .arguments.method == "create")' \
    "${data_dir:-$work/data}/github-calls.jsonl" 2> /dev/null | grep -c .
}
issue_was_asked() { [ "$(issues_asked)" = "$1" ]; }
github_is() { # on or off
  local enabled=false
  if [ "$1" = on ]; then enabled=true; fi
  invoke github_now connectors_set_enabled "{\"account\":\"$PANEL_GITHUB_ACCOUNT\",\"enabled\":$enabled}"
  [ "$(answer github_now | jq -r 'has("ok")' 2> /dev/null)" = true ]
}
ticket_card_up() { until_n 15 page_has pill "$TICKET_TITLE" && until_n 5 pill_button "Create issue" && sleep 1; }
a_ticket_waits_for_its_account() {
  local before why=""
  invoke repos connectors_set_repos "{\"account\":\"$PANEL_GITHUB_ACCOUNT\",\"defaultRepo\":\"rig-example/demo\",\"repos\":[]}"
  [ "$(answer repos | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the repository was not set: $(answer repos)"
  before=$(issues_asked)
  # Alone in a new start, the morning card may still come: it takes a command's card away.
  until_n 10 page_has pill "Good morning"
  clear_pill
  chat_asks ticket null "Hyper, create a ticket: the search page is slow" > /dev/null
  if [ -n "$why" ]; then
    :
  elif ! ticket_card_up; then
    bad "no card for the ticket: $(pill_text), $(answer ticket)"
  elif ! github_is off; then
    bad "the account was not switched off: $(answer github_now)"
  else
    press_pill "Create issue"
    until_n 10 page_has pill "Ticket not created"
    sleep 1
    issue_was_asked "$before" || bad "GitHub was asked to create the issue with its account off"
    page_has pill "Nothing was created: $PANEL_GITHUB_ACCOUNT is no longer connected" || bad "the card does not say why: $(pill_text)"
  fi
  github_is on || bad "the account was not switched on again: $(answer github_now)"
  clear_pill
  if [ -z "$why" ]; then
    if ! open_home home || ! until_n 15 retry_on_page "search page is slow"; then
      bad "the Commands page offers no Retry on the ticket: $(home_words)"
    elif ! ticket_card_up; then
      bad "Retry brought no card for the ticket: $(pill_text)"
    elif ! page_has pill "This ticket may already exist"; then
      bad "the retried card does not say that the ticket may exist: $(pill_text)"
    else
      press_pill "Create issue"
      until_n 10 page_has pill "Ticket not created"
      sleep 1
      issue_was_asked $((before + 1)) || bad "with the account on, GitHub was asked $(issues_asked) times after $before, not once"
    fi
    if home_is_open; then gone_home; fi
  fi
  clear_pill
  report a_ticket_waits_for_its_account "$why"
}

# AC-7 (twelve rows, in its own start `panel-twelve`): the seed and eight more tasks for today;
# To do shows ten rows, the event line and "2 more in HyperMe".
panel_todo_ten_rows() {
  local t=panel_todo_ten_rows why
  if [ -z "${RIG_READER:-}" ]; then
    not_ok "$t" "no accessibility reader (RIG_READER is not set)"
    return
  fi
  if why=$(panel_seed_ready) && why=$(panel_open); then
    panel_keep "$t"
    why=$(panel_ten_rows_verdict "$work/panel/tree.jsonl")
  fi
  panel_close
  report "$t" "$why"
}

# The line To do says with nothing (5.7, panel_todo::EMPTY).
PANEL_EMPTY_LINE='Nothing to do yet. Ask "Hyper, add a task …"'
# panel_empty_verdict <tree>: AC-7: To do with nothing says its one line, shows no count (5.7:
# "only when there is a number": no `count:todo`, or one with no value), and has no row, no "n
# more" and no "n done" line. Says each fault.
panel_empty_verdict() {
  local rows count said bad=0
  rows=$(panel_rows "$1" | grep -c .)
  count=$(panel_text "$1" count:todo)
  said=$(jq -r --arg w "$PANEL_EMPTY_LINE" 'select([.value, .title, .label] | index($w)) | "yes"' "$1" 2> /dev/null | head -1)
  if [ "$said" != yes ]; then echo "To do does not say '$PANEL_EMPTY_LINE'"; bad=1; fi
  if [ -n "$count" ]; then echo "To do shows the count '${count}', not none"; bad=1; fi
  if [ "$rows" != 0 ]; then echo "To do has $rows rows: $(panel_rows "$1" | tr '\n' ' ')"; bad=1; fi
  if [ -n "$(panel_text "$1" more)" ] || [ -n "$(panel_text "$1" done-line)" ]; then
    echo "To do shows a more or done line"; bad=1
  fi
  return "$bad"
}
# AC-7 (in its own start `empty`): a click on Hyper opens the panel on To do, which has nothing:
# it says "Nothing to do yet. Ask "Hyper, add a task …"", it shows no count, and it has no row.
panel_todo_empty() {
  local t=panel_todo_empty why
  if why=$(panel_open); then
    panel_keep "$t"
    why=$(panel_empty_verdict "$work/panel/tree.jsonl")
  fi
  panel_close
  report "$t" "$why"
}

# --- Spec 1049 slice 4: Dictations (AC-7, R-12, R-13) ----------------------------------------------
#
# The `dictations` start has no timed press: panel_dictation_actions dictates through /rig/press
# itself (dictations_seed). The speech stand-in answers its first two sessions with the short and
# the long words, then the retried words (rig.rs, Speech `transcripts`), and the cleanup stand-in
# cleans each by its words (`said_has`, scripts/rig-e2e.sh); the third press fails while the rig's
# speech fault is on (`POST /rig/speech-fault/on`), with its audio kept for Retry.
DICTATION_SHORT="The lighthouse keeper waved."
DICTATION_LONG="The quarterly review ran long because every team brought a slide deck, three charts and a story about the migration, and by the time we reached the budget the room had gone quiet and the coffee had gone cold."
DICTATION_RETRIED="Meet me at the harbour at six."
# The quiet line after a copy and after ⌘↵ (the slice's behaviour default 1); a ⌘↵ with no app to
# paste into says home_paste's own notice, which starts "Copied: ".
PANEL_COPIED="Copied"
PANEL_PASTED="Pasted"
# A failed dictation's note while its Retry runs (default 4).
PANEL_RETRYING="Retrying…"

# speech_fault <on|off>: the rig's speech fault (rig.rs `SPEECH_FAULT`); fails when the rig did
# not take it.
speech_fault() {
  [ "$(rig_post "/rig/speech-fault/$1" | jq -r '.speech_fails | tostring' 2> /dev/null)" = "$([ "$1" = on ] && echo true || echo false)" ]
}
# dictation_id <state> [text]: the newest dictation in that state (with that text), from the store.
dictation_id() {
  local text=""
  [ -z "${2:-}" ] || text=" AND text = '$2'"
  sql "SELECT id FROM dictations WHERE state = '$1'$text ORDER BY id DESC LIMIT 1"
}
dictation_in() { [ -n "$(dictation_id "$@")" ]; }
# press: one press of the dictation key (/rig/press); fails when the rig sent none.
press() { [ "$(rig_post /rig/press | jq -r '.sent // empty' 2> /dev/null)" = press ]; }
# dictations_seed: two done dictations, the short then the long, then one failed under the
# speech fault, each waited for in the store; the fault is cleared and the failed card dismissed.
# Prints why and fails when one did not come.
dictations_seed() {
  local said=""
  if ! press || ! until_n 60 dictation_in "done" "$DICTATION_SHORT"; then
    said="the first press left no done dictation saying '$DICTATION_SHORT'"
  elif ! press || ! until_n 60 dictation_in "done" "$DICTATION_LONG"; then
    said="the second press left no done dictation with the long words"
  elif ! speech_fault on; then
    said="the rig took no speech fault"
  elif ! press || ! until_n 60 dictation_in failed; then
    said="the press under the speech fault left no failed dictation"
  fi
  speech_fault off > /dev/null
  clear_pill
  [ -z "$said" ] || { echo "$said"; return 1; }
}
dictations_shown() { panel_read && [ "$(panel_shown_tab "$work/panel/tree.jsonl")" = tab:dictations ]; }
# panel_dictations: the panel open (panel_open, nothing selected), then Dictations' tab event; read
# into <work>/panel/tree.jsonl. Prints why and fails when it did not show.
panel_dictations() {
  panel_open || return 1
  if ! rig_post /rig/panel/2 '{"n":2}' | jq -e '.delivered == true' > /dev/null 2>&1; then
    echo "the Dictations tab's event reached no panel"
    return 1
  fi
  until_n 5 dictations_shown || { echo "the tab shown is '$(panel_shown_tab "$work/panel/tree.jsonl")', not Dictations"; return 1; }
}
# newest_done: the id of the newest done dictation in the store; empty when none.
newest_done() { sql "SELECT max(id) FROM dictations WHERE state = 'done'"; }
# newer_done <id>: a done dictation newer than <id> is in the store.
newer_done() { [ "$(newest_done)" -gt "$1" ] 2> /dev/null; }
# panel_first_dictation_verdict <tree> <id> <when>: AC-7 (5.7): Dictations is shown and its first
# row is dictation:<id>, the newest. Says each fault, naming <when>.
panel_first_dictation_verdict() {
  local shown first bad=0
  shown=$(panel_shown_tab "$1")
  first=$(panel_rows "$1" | head -1)
  if [ "$shown" != tab:dictations ]; then echo "$3: the tab shown is '${shown}', not Dictations"; bad=1; fi
  if [ "$first" != "dictation:$2" ]; then echo "$3: the first row is '${first}', not dictation:$2"; bad=1; fi
  return "$bad"
}
# pill_settled: the pill no longer records or works, so the press's last status (Done) has been
# shown, not only stored (review of PR 1143: the store is written a moment before Done is sent).
pill_settled() {
  local kind
  kind=$(pill_view_now | jq -r '.ok.kind // empty' 2> /dev/null)
  [ -n "$kind" ] && [ "$kind" != recording ] && [ "$kind" != locked ] && [ "$kind" != working ]
}
first_dictation_is() { panel_read && [ "$(panel_rows "$work/panel/tree.jsonl" | head -1)" = "dictation:$1" ]; }
# AC-7 (5.7, R-9), after panel_dictation_actions in the `dictations` start (its scripted
# transcripts used up, so a press says the scenario's own words):
# 1. Dictations shown, a dictation ends: its row comes first with no tab event (the history's
#    change reaches the open panel, dictations_changed).
# 2. Closed on Dictations, another dictation ends, then a click on Hyper alone: the panel opens on
#    Dictations with that one first (an opening on Dictations reads before it draws, mac::open).
panel_dictations_follow_new_ones() {
  local t=panel_dictations_follow_new_ones why was new
  if why=$(panel_dictations); then
    was=$(newest_done)
    if [ -z "$was" ]; then
      why="the start has no done dictation to begin from"
    elif ! press || ! until_n 60 newer_done "$was"; then
      why="a press with Dictations shown left no new done dictation"
    else
      new=$(newest_done)
      # Not pill_settled: an open panel holds the pill's view, so that one waits its 20 s.
      until_n 20 not_busy
      until_n 5 first_dictation_is "$new"
      panel_keep "$t-while-shown"
      if why=$(panel_first_dictation_verdict "$work/panel/tree.jsonl" "$new" "while Dictations showed"); then
        # No clear_pill here: it would close the panel itself, and the click is what is checked.
        was=$new
        if ! panel_close; then
          panel_keep "$t-not-closed"
          rig_get /rig/panel-log > "$work/panel/$t-not-closed-log.json"
          why="the panel did not close"
        elif ! press || ! until_n 60 newer_done "$was"; then
          why="a press with the panel closed left no new done dictation"
        else
          new=$(newest_done)
          until_n 20 pill_settled
          clear_pill
          rig_post /rig/bubble-click > "$work/panel/click.json"
          until_n 10 panel_read
          sleep 0.5
          panel_read
          panel_keep "$t-reopened"
          why=$(panel_first_dictation_verdict "$work/panel/tree.jsonl" "$new" "opened again")
        fi
      fi
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# --- Issue 1261: Retry in the menu-bar menu ---------------------------------------------------------
#
# The app's own menu (main.rs, `tray`): its top line is the status, and "Retry last dictation" is
# offered only after a failure that can be retried (runtime.rs). Tauri attaches the menu to
# its icon only while a click has it open, so it is opened with a real click before each reading.
TRAY_RETRY="Retry last dictation"
# tray_read: the menu-bar icon, with its menu when open, into <work>/panel/tray.jsonl.
tray_read() { [ -n "${RIG_READER:-}" ] && [ -n "$pid" ] && "$RIG_READER" tray "$pid" > "$work/panel/tray.jsonl" 2>&1; }
# tray_choose <title>: that item of the open menu pressed, as a click on it.
tray_choose() { [ -n "${RIG_READER:-}" ] && "$RIG_READER" tray "$pid" --choose "$1" > "$work/panel/chose.json" 2>&1; }
# tray_opened: the menu is on screen. Once opened, a closed one is still listed with its items, at
# a size of 0 (macOS 26, run 51188668284), so items alone do not say it is open.
tray_opened() { tray_read && tray_has_menu; }
tray_closed() { tray_read && ! tray_has_menu; }
tray_has_menu() { jq -se 'any(.[]; .role == "AXMenu" and (.frame[2] // 0) > 0)' "$work/panel/tray.jsonl" > /dev/null 2>&1; }
# tray_point <lines>: the middle of the icon, `x y`; fails when none was read.
tray_point() {
  jq -se -r '[.[] | select(.role == "AXMenuBarItem" and (.frame | length) == 4)][0].frame
    | "\(.[0] + .[2] / 2 | floor) \(.[1] + .[3] / 2 | floor)"' "$1" 2> /dev/null
}
# tray_verdict <lines> <Retry enabled> <the top line's start>: says each fault.
tray_verdict() {
  local retry top bad=0
  retry=$(jq -s -r --arg t "$TRAY_RETRY" '[.[] | select(.role == "AXMenuItem" and .title == $t) | .enabled | tostring] | join(",")' "$1" 2> /dev/null)
  top=$(jq -s -r '[.[] | select(.role == "AXMenuItem")][0].title // ""' "$1" 2> /dev/null)
  if [ "$retry" != "$2" ]; then echo "'$TRAY_RETRY' enabled reads '$retry', not $2"; bad=1; fi
  case "$top" in "$3"*) ;; *) echo "the menu's top line is '$top', not '$3'"; bad=1 ;; esac
  return "$bad"
}
# AC-1: after a dictation whose speech failed, its audio kept. AC-2: after its retry.
tray_failed_verdict() { tray_verdict "$1" true "Speech:"; }
tray_done_verdict() { tray_verdict "$1" false "Ready"; }
# tray_open <name>: a real click on the icon opens its menu, kept as <name>-tray.jsonl. Prints why
# and fails when it did not open.
tray_open() {
  local at
  mkdir -p "$work/panel"
  if ! until_n 5 tray_read || ! at=$(tray_point "$work/panel/tray.jsonl"); then
    echo "no menu-bar icon with a frame to click: $(head -c 300 "$work/panel/tray.jsonl" 2> /dev/null)"
    return 1
  fi
  if ! real_gesture click "${at% *}" "${at#* }"; then
    echo "no real click on the menu-bar icon ($(gesture_why))"
    return 1
  fi
  until_n 5 tray_opened
  cp "$work/panel/tray.jsonl" "$work/panel/$1-tray.jsonl" 2> /dev/null
  if ! tray_opened; then
    # The icon is drawn by the system, not by the app: the picture shows what the click was on.
    screencapture -x "$work/panel/$1-screen.png" 2> /dev/null
    echo "a click at $at opened no menu ($1-screen.png): $(head -c 300 "$work/panel/tray.jsonl")"
    return 1
  fi
}
# newest_failed: the id of the newest failed dictation; 0 when none.
newest_failed() { sql "SELECT coalesce(max(id), 0) FROM dictations WHERE state = 'failed'"; }
newer_failed() { [ "$(newest_failed)" -gt "$1" ] 2> /dev/null; }
dictation_state() { sql "SELECT state FROM dictations WHERE id = $1"; }
dictation_done() { [ "$(dictation_state "$1")" = "done" ]; }
# Speech fails once the words are said, with the audio kept: the menu offers Retry and its top line
# says why. Speech back, Retry chosen from the menu runs that dictation again; then the menu greys
# Retry out and says Ready.
a_failed_dictation_offers_retry_in_the_menu() {
  local t=a_failed_dictation_offers_retry_in_the_menu why="" was failed
  clear_pill
  was=$(newest_failed)
  if ! speech_fault on; then
    why="the rig took no speech fault"
  elif ! press || ! until_n 60 newer_failed "${was:-0}"; then
    why="the press under the speech fault left no failed dictation"
  else
    failed=$(newest_failed)
    until_n 20 pill_settled
    if ! speech_fault off; then
      why="the rig's speech fault did not clear"
    elif why=$(tray_open "$t-failed") && why=$(tray_failed_verdict "$work/panel/tray.jsonl"); then
      if ! tray_choose "$TRAY_RETRY"; then
        why="'$TRAY_RETRY' could not be chosen: $(cat "$work/panel/chose.json" 2> /dev/null)"
      elif ! until_n 60 dictation_done "$failed"; then
        why="after '$TRAY_RETRY' dictation $failed is '$(dictation_state "$failed")', not done"
      else
        until_n 20 pill_settled
        if why=$(tray_open "$t-retried"); then why=$(tray_done_verdict "$work/panel/tray.jsonl"); fi
      fi
    fi
  fi
  speech_fault off > /dev/null
  # An open menu holds the app's main thread: Escape closes it, as a hand does.
  if tray_opened; then
    real_gesture key escape hid
    if ! until_n 5 tray_closed; then why="${why:+$why; }the menu did not close on Escape"; fi
  fi
  real_gesture move 5 5
  clear_pill
  report "$t" "$why"
}

# --- Issue 1486: Esc once the key is released can be undone ------------------------------------------
UNDO_LABEL="Cancelled · Undo"
# speech_hold <on|off>: the rig's speech answers wait, or come (rig.rs `SPEECH_HOLD`).
speech_hold() { rig_post "/rig/speech-hold/$1" | jq -e 'has("speech_held")' > /dev/null 2>&1; }
speech_waits() { rig_get /rig/speech-hold | jq -e '.speech_held > 0' > /dev/null 2>&1; }
# cancel_after_release: a press, and Esc once its words are on their way. Prints why and fails when
# it did not come to that. The words stay held.
cancel_after_release() {
  if ! speech_hold on; then
    echo "the rig did not hold speech"
  elif ! press || ! until_n 30 speech_waits; then
    echo "after a press no speech answer was waited for"
  elif [ "$(rig_post /rig/esc | jq -r '.sent // empty' 2> /dev/null)" != esc ]; then
    echo "the rig sent no Esc"
  else
    return 0
  fi
  return 1
}
# undo_shown, undo_clicked: the pill's page says Undo; the second clicks it in the same call, as the
# offer is up for 3 s only. The state is asked for too: a hidden pill keeps its last words.
undo_shown() { [ "$(js pill "return document.querySelector('#pill.undo .label')?.textContent === '$UNDO_LABEL'")" = true ]; }
undo_clicked() {
  [ "$(js pill "const label = document.querySelector('#pill.undo .label');
    if (label?.textContent !== '$UNDO_LABEL') return false;
    label.click(); return true")" = true ]
}
# cancelled_verdict <row>: AC-3: `state|message|has sound|has words` of a dictation cancelled and
# not undone. Says the fault.
cancelled_verdict() {
  [ "$1" = "failed|Cancelled|1|0" ] || { echo "the cancelled dictation is '$1' (state, message, sound, words), not kept as cancelled with its sound"; return 1; }
}
cancelled_row() { sql "SELECT state || '|' || coalesce(message, '') || '|' || (audio_bytes > 44) || '|' || (text IS NOT NULL) FROM dictations WHERE id = $1"; }
# AC-1, AC-2: Esc while the words are on their way: the pill offers Undo, and a click on it brings
# that dictation back, pasted with its words (the start says the same words each time). AC-3,
# #1539: with no click the offer goes, and the dictation stays in the history as cancelled, with
# its sound, also once the words would have come; History shows it, with Retry.
esc_after_the_release_can_be_undone() {
  local t=esc_after_the_release_can_be_undone why="" was id words nth
  clear_pill
  # Undo pastes only into the app the words were said in; Finder ignores what is pasted.
  open -a Finder 2> /dev/null
  sleep 1
  words=$(newest_done_text)
  nth=$(($(insert_times | grep -c .) + 1))
  was=$(sql "SELECT coalesce(max(id), 0) FROM dictations")
  if why=$(cancel_after_release); then
    if ! until_n 3 undo_clicked; then
      why="after Esc the pill did not offer '$UNDO_LABEL': $(pill_view_now)"
    elif ! speech_hold off; then
      why="the rig did not let speech go"
    else
      id=$(sql "SELECT max(id) FROM dictations")
      if [ "${id:-0}" -le "${was:-0}" ]; then
        why="the cancelled dictation left no row"
      elif ! until_n 60 dictation_done "$id"; then
        why="after Undo dictation $id is '$(dictation_state "$id")', not done"
      elif [ "$(sql "SELECT app FROM dictations WHERE id = $id")" != Finder ]; then
        why="the dictation was said in '$(sql "SELECT app FROM dictations WHERE id = $id")', not Finder"
      elif [ -z "$words" ] || [ "$(newest_done_text)" != "$words" ]; then
        why="after Undo the words are '$(newest_done_text)', not '$words'"
      elif ! until_n 10 inserts_kept "$nth" || ! why=$(insert_verdict "$nth"); then
        why=${why:-"after Undo dictation $id left no trace of its insert"}
      else
        until_n 20 pill_settled
        clear_pill
        if why=$(cancel_after_release); then
          if ! until_n 3 undo_shown; then
            why="after the second Esc the pill did not offer '$UNDO_LABEL': $(pill_view_now)"
          else
            speech_hold off
            sleep 5
            if undo_shown; then
              why="the pill still offers Undo after 5 s"
            elif [ "$(sql "SELECT max(id) FROM dictations")" -le "$id" ]; then
              why="the second cancelled dictation left no row"
            else
              id=$(sql "SELECT max(id) FROM dictations")
              if why=$(cancelled_verdict "$(cancelled_row "$id")"); then
                open_home history
                if ! until_n 15 cancelled_on_page "$id"; then
                  why="History does not show the cancelled dictation with Retry: $(js home 'return document.body.innerText.slice(0, 300)')"
                fi
                shot home history-cancelled
                gone_home
              fi
            fi
          fi
        fi
      fi
    fi
  fi
  speech_hold off
  clear_pill
  report "$t" "$why"
}

# cancelled_on_page <id>: History lists that dictation as cancelled, with Retry.
cancelled_on_page() {
  [ "$(js home "const row = document.querySelector('#page-history .row[data-id=\"$1\"]');
    return !!row && row.innerText.includes('Cancelled') && row.querySelector('.retry')?.textContent === 'Retry'")" = true ]
}
# left_of <id>: what the store holds of a dictation: `<rows>|<sound files>`.
left_of() {
  local files=0
  if [ -e "$data_dir/history/audio/$1.wav" ]; then files=1; fi
  echo "$(sql "SELECT count(*) FROM dictations WHERE id = $1")|$files"
}
left_is() { [ "$(left_of "$1")" = "$2" ]; }
# AC-3, #1539: with history off, a cancelled dictation is kept only while Undo is offered: then
# its row and its sound file are gone, and stay gone once the words would have come.
a_cancelled_dictation_leaves_nothing_with_history_off() {
  local t=a_cancelled_dictation_leaves_nothing_with_history_off why="" was id
  clear_pill
  was=$(sql "SELECT coalesce(max(id), 0) FROM dictations")
  if why=$(cancel_after_release); then
    if ! until_n 3 undo_shown; then
      why="after Esc the pill did not offer '$UNDO_LABEL': $(pill_view_now)"
    else
      id=$(sql "SELECT max(id) FROM dictations")
      if [ "${id:-0}" -le "${was:-0}" ] || ! left_is "$id" "1|1"; then
        why="while Undo is offered the store holds '$(left_of "${id:-0}")' (rows, sound files) of dictation ${id:-none}, not 1|1"
      elif ! until_n 8 left_is "$id" "0|0"; then
        why="8 s after Esc the store still holds '$(left_of "$id")' (rows, sound files) of the cancelled dictation"
      else
        speech_hold off
        sleep 3
        if ! left_is "$id" "0|0"; then why="once its words came the store holds '$(left_of "$id")' (rows, sound files) of the cancelled dictation"; fi
      fi
    fi
  fi
  speech_hold off
  clear_pill
  report "$t" "$why"
}

# undo_despite <words of a card> <what brings it, a command>: a dictation cancelled, then that command
# while Undo is offered. A second later Undo is still there, a click on it pastes the words, and only
# then the card shows. Leaves the fault in `fault`, empty with none. Not in a subshell: the command may
# move the clock.
undo_despite() {
  local words=$1 nth
  shift
  nth=$(($(insert_times | grep -c .) + 1))
  if ! fault=$(cancel_after_release); then
    :
  elif ! until_n 3 undo_shown; then
    fault="after Esc the pill did not offer '$UNDO_LABEL': $(pill_view_now)"
  elif ! "$@"; then
    fault="the rig did not bring '$words'"
  else
    sleep 1
    if ! undo_clicked; then
      fault="'$words' came, and the pill no longer offers '$UNDO_LABEL': $(pill_view_now)"
    elif ! speech_hold off; then
      fault="the rig did not let speech go"
    elif ! until_n 60 inserts_kept "$nth"; then
      fault="with '$words' waiting, Undo gave no words back"
    elif ! fault=$(insert_verdict "$nth"); then
      :
    elif ! until_n 15 alert_up "$words"; then
      fault="'$words' did not show once Undo was over: $(pill_text)"
    fi
  fi
  speech_hold off
}
# morning_comes <day>: the user is back, and the app has that day's morning card, which it notes just
# before the card rises. So a late card is a red, never a green that proves nothing.
morning_comes() { presence unlocked && until_n 2 morning_noted "$1"; }
morning_noted() { [ "$(task_db "SELECT count(*) FROM day_log WHERE day = '$1' AND morning_at IS NOT NULL")" = 1 ]; }
# #1583 AC-1, AC-3, with history off, where the words are gone for good once Undo is: a to-do's alert
# that falls due in those 3 s, and then the morning card, each wait; Undo gives the words back.
undo_outlasts_what_rises() {
  local t=undo_outlasts_what_rises why due day fault=""
  # Undo pastes only into the app the words were said in; Finder ignores what is pasted.
  open -a Finder 2> /dev/null
  sleep 1
  alert_begin
  due=$(alert_due 15)
  why=$(alert_task "Water the fern" "$due")
  if [ -z "$why" ] && ! alert_go $((due - 660)); then why="the clock did not move"; fi
  if [ -z "$why" ]; then
    undo_despite "Water the fern" alert_go $((due - 598))
    why=$fault
  fi
  clear_pill
  if [ -z "$why" ]; then
    # No to-do with a time is left, so the morning card is all that comes.
    task_act "$(task_id "Water the fern")" drop
    why=$(remind_add "Sort the post")
    day=$(next_workday "$(alert_now)" 08:00)
    if [ -z "$why" ] && ! alert_go "${day:-0}"; then why="the clock did not move to the next workday"; fi
  fi
  if [ -z "$why" ]; then
    undo_despite "Good morning" morning_comes "$(date -r "$day" +%F)"
    why=$fault
  fi
  clear_pill
  report "$t" "$why"
}

# The line Dictations says with none (5.7, panel_dictations::EMPTY).
PANEL_NO_DICTATIONS="No dictations yet"
# panel_dictations_empty_verdict <tree> <dictations in the store>: AC-7 (5.7): with an empty
# history Dictations says its one line and has no row. Says each fault.
panel_dictations_empty_verdict() {
  local rows said bad=0
  if [ "$2" != 0 ]; then echo "the start's history is not empty: ${2:-no answer} dictations"; bad=1; fi
  rows=$(panel_rows "$1" | grep -c .)
  said=$(jq -r --arg w "$PANEL_NO_DICTATIONS" 'select([.value, .title, .label] | index($w)) | "yes"' "$1" 2> /dev/null | head -1)
  if [ "$said" != yes ]; then echo "Dictations does not say '$PANEL_NO_DICTATIONS'"; bad=1; fi
  if [ "$rows" != 0 ]; then echo "Dictations has $rows rows: $(panel_rows "$1" | tr '\n' ' ')"; bad=1; fi
  return "$bad"
}
# AC-7 (in the start `empty`, no dictation made): the panel opened on Dictations says "No
# dictations yet" and has no row.
panel_dictations_empty() {
  local t=panel_dictations_empty why
  if why=$(panel_dictations); then
    panel_keep "$t"
    why=$(panel_dictations_empty_verdict "$work/panel/tree.jsonl" "$(sql 'SELECT count(*) FROM dictations')")
  fi
  panel_close
  report "$t" "$why"
}
# panel_dictations_verdict <tree> <failed id> <long id> <short id>: AC-7 (5.7, R-12): Dictations
# shown, its rows the store's dictations newest first (the failed, the long, the short), each done
# row's accessibility title its whole text, Retry on the failed row and on no done row. Says each
# fault. Rows are a fixed 28 pt, so their frames prove nothing about lines: the one-line rule (the
# long text cut at the tail) is proven by Swift's testADictationIsOneLine.
panel_dictations_verdict() {
  local rows want bad=0
  rows=$(panel_rows "$1" | tr '\n' ' ' | sed 's/ $//')
  want="dictation:$2 dictation:$3 dictation:$4"
  if [ "$(panel_shown_tab "$1")" != tab:dictations ]; then echo "the tab shown is '$(panel_shown_tab "$1")', not Dictations"; bad=1; fi
  if [ "$rows" != "$want" ]; then echo "the rows are '${rows}', not the store's newest first '$want'"; bad=1; fi
  if [ "$(panel_text "$1" "row:dictation:$3")" != "$DICTATION_LONG" ]; then echo "row:dictation:$3 says '$(panel_text "$1" "row:dictation:$3")', not the long dictation's whole text"; bad=1; fi
  if [ "$(panel_text "$1" "row:dictation:$4")" != "$DICTATION_SHORT" ]; then echo "row:dictation:$4 says '$(panel_text "$1" "row:dictation:$4")', not '$DICTATION_SHORT'"; bad=1; fi
  if ! panel_has "$1" "retry:dictation:$2"; then echo "no Retry on the failed row dictation:$2"; bad=1; fi
  if panel_has "$1" "retry:dictation:$3" || panel_has "$1" "retry:dictation:$4"; then echo "Retry on a done row"; bad=1; fi
  return "$bad"
}
# panel_copy_verdict <clipboard> <want> <info>: a copy put <want> on the clipboard and the quiet
# line says "Copied". Says each fault.
panel_copy_verdict() {
  local bad=0
  if [ "$1" != "$2" ]; then echo "the clipboard holds '${1}', not '$2'"; bad=1; fi
  if [ "$3" != "$PANEL_COPIED" ]; then echo "the info line says '${3}', not $PANEL_COPIED"; bad=1; fi
  return "$bad"
}
# panel_paste_verdict <info>: after ⌘↵ the quiet line says "Pasted", or home_paste's notice when
# there was no app to paste into ("Copied: …"); a plain "Copied" is a copy's, not a paste's.
panel_paste_verdict() {
  case "$1" in "$PANEL_PASTED" | "Copied: "?*) return 0 ;; esac
  echo "after ⌘↵ the info line says '${1}', not $PANEL_PASTED or a paste's notice"
  return 1
}
# panel_retried_verdict <tree> <id> <text in the store>: after Retry the row is done: the store's
# text is the stand-in's retried words, the row says them, and has no Retry and no "Retrying…".
# Says each fault.
panel_retried_verdict() {
  local bad=0
  if [ "$3" != "$DICTATION_RETRIED" ]; then echo "the store's text for dictation:$2 is '${3}', not '$DICTATION_RETRIED'"; bad=1; fi
  if [ "$(panel_text "$1" "row:dictation:$2")" != "$DICTATION_RETRIED" ]; then echo "row:dictation:$2 says '$(panel_text "$1" "row:dictation:$2")', not '$DICTATION_RETRIED'"; bad=1; fi
  if panel_has "$1" "retry:dictation:$2"; then echo "Retry still on dictation:$2"; bad=1; fi
  if [ "$(panel_row_note "$1" "row:dictation:$2")" = "$PANEL_RETRYING" ]; then echo "dictation:$2 still says $PANEL_RETRYING"; bad=1; fi
  return "$bad"
}
# panel_history_verdict <hash> <id> <panel gone, yes or no>: a double-click's second click opened
# Home at History's item (`#history/<id>`) and closed the panel. Says each fault.
panel_history_verdict() {
  local bad=0
  if [ "$1" != "#history/$2" ]; then echo "Home's address is '${1}', not #history/$2"; bad=1; fi
  if [ "$3" != yes ]; then echo "the panel is still open after History opened"; bad=1; fi
  return "$bad"
}
clip() { pbpaste 2> /dev/null; }
clip_is() { [ "$(clip)" = "$1" ]; }
info_is() { panel_read && [ "$(panel_text "$work/panel/tree.jsonl" info)" = "$1" ]; }
paste_said() { panel_read && panel_paste_verdict "$(panel_text "$work/panel/tree.jsonl" info)" > /dev/null; }
note_is() { panel_read && [ "$(panel_row_note "$work/panel/tree.jsonl" "row:$1")" = "$2" ]; }
retried() { panel_read && panel_retried_verdict "$work/panel/tree.jsonl" "$1" "$(sql "SELECT text FROM dictations WHERE id = $1")" > /dev/null; }
home_hash() { js home "return location.hash" | jq -r '. // empty' 2> /dev/null; }
home_at() { [ "$(home_hash)" = "$1" ]; }
# AC-7, R-12 (`dictations`): three dictations through the stand-ins, the third failed. Dictations
# shows them newest first with their whole text, Retry on the failed one (one line each: Swift).
# A click (intent `copy`) puts a row's text on the clipboard at once and says "Copied"; one on
# the failed row copies nothing. Opened again, ↓ selects the failed row and ↵ copies nothing; ↓
# ↵ on the long row copies it; ⌘↵ pastes it again ("Pasted", or the notice when no app took it).
# Retry, the fault cleared, says "Retrying…" and the row becomes done with the stand-in's words.
# A double-click's second click (intent `history`) opens Home at History's item and closes the
# panel. The clipboard is put back after; the fault is cleared whatever happens.
panel_dictation_actions() {
  local t=panel_dictation_actions why failed="" long="" short="" was="" kept=no marker
  marker="rig clipboard $RANDOM$RANDOM"
  if why=$(dictations_seed) && why=$(panel_dictations); then
    failed=$(dictation_id failed)
    long=$(dictation_id "done" "$DICTATION_LONG")
    short=$(dictation_id "done" "$DICTATION_SHORT")
    panel_keep "$t-rows"
    if ! why=$(panel_dictations_verdict "$work/panel/tree.jsonl" "$failed" "$long" "$short"); then
      :
    else
      was=$(clip)
      kept=yes
      printf '%s' "$marker" | pbcopy
      if ! panel_intent "dictation:$short" copy; then
        why="a click on dictation:$short reached no panel"
      elif ! until_n 2 clip_is "$DICTATION_SHORT" || ! until_n 3 info_is "$PANEL_COPIED"; then
        panel_keep "$t-copy"
        why="a click on dictation:$short: $(panel_copy_verdict "$(clip)" "$DICTATION_SHORT" "$(panel_text "$work/panel/tree.jsonl" info)")"
      elif ! printf '%s' "$marker" | pbcopy || ! panel_intent "dictation:$failed" copy; then
        why="a click on the failed dictation:$failed reached no panel"
      elif sleep 1 && ! clip_is "$marker"; then
        why="a click on the failed dictation:$failed copied '$(clip)'"
      elif ! panel_close || ! why=$(panel_dictations); then
        why="opened again: ${why:-the panel did not close}"
      elif ! panel_keys down || ! panel_keys return; then
        why="↓ ↵ reached no panel"
      elif sleep 1 && ! clip_is "$marker"; then
        why="↵ on the failed dictation (the first ↓) copied '$(clip)'"
      elif ! panel_keys down || ! panel_keys return || ! until_n 4 clip_is "$DICTATION_LONG"; then
        why="↓ ↵ on dictation:$long left '$(clip)' on the clipboard"
      # e2e accepts "Pasted" or home_paste's "Copied: …" notice (no app may be in front here);
      # live::panel_paste_again proves the paste into the app in front.
      elif ! panel_keys cmd-return; then
        why="⌘↵ reached no panel"
      elif ! until_n 6 paste_said; then
        panel_keep "$t-paste"
        why=$(panel_paste_verdict "$(panel_text "$work/panel/tree.jsonl" info)")
      elif ! panel_intent "dictation:$failed" retry; then
        why="Retry on dictation:$failed reached no panel"
      elif ! until_n 6 note_is "dictation:$failed" "$PANEL_RETRYING"; then
        panel_keep "$t-retrying"
        why="after Retry dictation:$failed says '$(panel_row_note "$work/panel/tree.jsonl" "row:dictation:$failed")', not $PANEL_RETRYING"
      elif ! until_n 60 retried "$failed"; then
        panel_keep "$t-retried"
        why="after Retry: $(panel_retried_verdict "$work/panel/tree.jsonl" "$failed" "$(sql "SELECT text FROM dictations WHERE id = $failed")")"
      elif ! panel_intent "dictation:$short" history; then
        panel_keep "$t-retried"
        why="a double-click on dictation:$short reached no panel"
      else
        panel_keep "$t-retried"
        until_n 10 home_is_open && until_n 10 home_at "#history/$short"
        until_n 5 panel_gone
        why=$(panel_history_verdict "$(home_hash)" "$short" "$(panel_gone && echo yes || echo no)")
      fi
    fi
  fi
  speech_fault off > /dev/null
  if [ "$kept" = yes ]; then printf '%s' "$was" | pbcopy; fi
  if home_is_open; then gone_home; fi
  panel_close
  report "$t" "$why"
}

# --- Spec 1049 slice 5: Chat and the ask box (AC-7's Chat part, AC-10, AC-10a, #1107) ----------
#
# The `chat` start (scripts/rig-e2e.sh), no Google account: its first test asks five questions in
# one thread through the box's own command (`sheet_ask`, chat_seed), so Chat has a thread longer
# than the panel whose newest answer holds a link; the cleanup stand-in answers each by its words,
# newest first, and streams another question's answer a word at a time, CHAT_PIECE_MS apart (rig.rs, `piece_ms`). Its speech
# stand-in says BOX_SAID 1.5 s after each end of speech, so "Writing…" stays long enough to read.
# The `cards` start has one task due a few minutes after it starts (rig.rs, `due_at`), whose nudge
# rises ten minutes ahead of it, at the time in <work>/cards/nudge.at.
#
# The panel's elements these tests read, as slice 5's Swift half names them (the coordinator's
# contract of 20 December 2026):
#   turn:<id>                 a turn's answer, its words as label and value ("Thinking…" while
#                             it waits); the pending turn is turn:pending
#   turn:<id>:question        its question
#   chat:new, chat:older      New and "Older chats in HyperMe"
#   ask                       the ask box (an AXTextField), its text as value, `focused` when it
#                             has the cursor
#   ask-line                  the line under it: "Listening…", "Writing…" or empty
CHAT_Q1="which lighthouse is the tallest in the world"
# shellcheck disable=SC2034 # the cleanup stand-in's scripted answer (scripts/rig-e2e.sh)
CHAT_A1="The tallest lighthouse in the world is the Jeddah Light in Saudi Arabia, a steel tower about one hundred and thirty three metres tall that stands at the entrance of the port and also serves as a control tower for the ships that come and go."
CHAT_Q2="when do the tides turn each day"
# shellcheck disable=SC2034 # the cleanup stand-in's scripted answer (scripts/rig-e2e.sh)
CHAT_A2="Most coasts see two high tides and two low tides every day, about twelve hours and twenty five minutes apart, so the tide turns roughly every six hours and the times move a little less than an hour later from one day to the next."
CHAT_Q3="how far away is the moon from the earth"
# shellcheck disable=SC2034 # the cleanup stand-in's scripted answer (scripts/rig-e2e.sh)
CHAT_A3="The moon is about three hundred and eighty four thousand kilometres from the earth on average, a little closer at its nearest point and a little farther at its farthest, so its light takes a bit more than one second to reach us."
CHAT_Q4="what is the longest river in europe"
# shellcheck disable=SC2034 # the cleanup stand-in's scripted answer (scripts/rig-e2e.sh)
CHAT_A4="The longest river in Europe is the Volga, which runs for about three thousand five hundred kilometres through Russia from the hills north west of Moscow down to the Caspian Sea, and carries more water than any other river on the continent."
CHAT_Q5="where can I read about leap years"
CHAT_LINK="https://docs.example.com/leap-years"
# #1161: the link ends a sentence, so its full stop is never part of the link the click opens.
CHAT_A5="You can read about leap years at $CHAT_LINK. Any good almanac has them too."
CHAT_STREAM_Q="how many days are in a leap year"
CHAT_STREAM_A="A leap year has three hundred and sixty six days, one more than a common year, because February gets a twenty ninth day to keep the calendar in step with the seasons."
# shellcheck disable=SC2034 # the cleanup stand-in's scripted answer (scripts/rig-e2e.sh)
CHAT_PIECE_MS=300
# Chat's line with no thread (spec 391 R-22, as interface.md has it).
PANEL_NO_CHATS="No chats yet"
PANEL_OLDER_CHATS="Older chats in HyperMe"
# A typed command (AC-10): the scenario's scripted add_tasks call for "call the bank".
PANEL_ASK_COMMAND="Hyper, add a task to call the bank"
# A dictation into the box (AC-10): the speech stand-in's words and the cleanup stand-in's answer.
# shellcheck disable=SC2034 # the speech stand-in's words (scripts/rig-e2e.sh)
BOX_SAID="the meeting moved to friday"
BOX_WORDS="The meeting moved to Friday."
BOX_LISTENING="Listening…"
BOX_WRITING="Writing…"
# Chat's red line when its read failed (panel_chat::READ_FAILED, 7.6).
CHAT_READ_FAILED="Couldn't read your chats."
# A question typed into the box while a dictation for the app runs (7.6, R-14a): ↵ waits.
CHAT_WAIT_Q="what is the capital of portugal"
# The task whose nudge rises while the panel is open (`cards`, AC-10a).
CARD_TASK="Send the invoice"
# The `idle` start's quiet time, in seconds, in place of two minutes (spec 1049 AC-10a, "with the
# rig's clock"): scripts/rig-e2e.sh hands it to the app as HYPERME_RIG_SHEET_IDLE_MS, which a rig
# build reads once at start. The app looks at the quiet time every PANEL_IDLE_POLL_S seconds
# (runtime::watch_sheet_idle, POINTER_POLL), so a close comes up to that much after it.
PANEL_IDLE_S=10
PANEL_IDLE_POLL_S=5
# sheet_idle_ms_of <start>: the quiet time that start's app gets, in ms; empty for the default.
sheet_idle_ms_of() { if [ "$1" = idle ]; then echo $((PANEL_IDLE_S * 1000)); fi; }

# real_gesture <args…>: a real pointer or key event from the gesture helper
# (rig/fixture/Gesture.swift, built by scripts/rig-e2e.sh as RIG_GESTURE); fails without it, and
# when the system did not take the button's press or release (#1221). gesture_why says which.
real_gesture() {
  : > "$work/gesture-said.txt"
  [ -n "${RIG_GESTURE:-}" ] && "$RIG_GESTURE" "$@" > /dev/null 2> "$work/gesture-said.txt"
}
gesture_why() { tail -1 "$work/gesture-said.txt" 2> /dev/null | grep . || echo "RIG_GESTURE: ${RIG_GESTURE:-not set}"; }
# panel_event <kind> [json]: one event of 7.2 to the open panel (`POST /rig/panel/<kind>`); fails
# when no panel took it.
panel_event() { rig_post "/rig/panel/$1" "${2:-}" | jq -e '.delivered == true' > /dev/null 2>&1; }
# ask_edit <text> <caret>: the box's text and caret as Swift reports an edit (`ask_edited`).
ask_edit() { panel_event 3 "$(jq -cn --arg t "$1" --argjson c "$2" '{text: $t, caret: $c}')"; }
# box_type <text> [lefts]: <text> typed into the box that has the cursor with real keys (the
# gesture helper's `type`), then the caret moved <lefts> characters back with ←, as a hand does;
# Swift reports each edit and move itself. `ask_edit` only tells Rust, which redraws nothing for
# an edit Swift would already show (run 50668125428: the box stayed empty). Fails without the
# helper.
box_type() {
  local n
  real_gesture type "$1" hid || return 1
  for ((n = 0; n < ${2:-0}; n++)); do real_gesture key left hid || return 1; done
}
# box_retype <text>: the box's whole text replaced by <text>, typed with real keys (⌘A, then
# `type`), the caret at its end.
box_retype() { real_gesture key cmd_a hid && real_gesture type "$1" hid; }
# ask_submit <text>: ↵ in the box (`ask_submit`), not a held key's repeat.
ask_submit() { panel_event 4 "$(jq -cn --arg t "$1" '{text: $t, repeat: false}')"; }
# box_text: the box's text in the last tree read.
box_text() { panel_text "$work/panel/tree.jsonl" ask; }
box_focused() { panel_read && jq -e 'select(.id == "ask" and .focused == true)' "$work/panel/tree.jsonl" > /dev/null 2>&1; }
box_text_is() { panel_read && [ "$(box_text)" = "$1" ]; }
box_has() { panel_read && [[ "$(box_text)" == *"$1"* ]]; }
box_line_is() { panel_read && [ "$(panel_text "$work/panel/tree.jsonl" ask-line)" = "$1" ]; }
chat_shown() { panel_read && [ "$(panel_shown_tab "$work/panel/tree.jsonl")" = tab:chat ]; }
# panel_chat: the panel open (panel_open), then Chat's tab event; read into <work>/panel/tree.jsonl.
# Prints why and fails when it did not show.
panel_chat() {
  panel_open || return 1
  if ! panel_event 2 '{"n":1}'; then
    echo "the Chat tab's event reached no panel"
    return 1
  fi
  until_n 5 chat_shown || { echo "the tab shown is '$(panel_shown_tab "$work/panel/tree.jsonl")', not Chat"; return 1; }
}
# chat_turn_of <question>: the id of the newest turn that asked exactly it; empty when none.
chat_turn_of() { sql "SELECT max(id) FROM chat_turns WHERE question = '$1'"; }
chat_turns_now() { sql "SELECT count(*) FROM chat_turns"; }
turn_answered() { [ "$(sql "SELECT count(*) FROM chat_turns WHERE thread_id = $1 AND question = '$2' AND state = 'answered'")" -ge 1 ] 2> /dev/null; }
answered_count() { sql "SELECT count(*) FROM chat_turns WHERE question = '$1' AND state = 'answered'"; }
answered_since() { [ "$(answered_count "$1")" -gt "$2" ] 2> /dev/null; }
# asked_count <words>: how many model requests, on any of the stand-in's ports, carried those words;
# empty when the rig gave no JSON answer.
asked_count() {
  local body
  body=$(rig_get /rig/said)
  [ -n "$body" ] && printf '%s' "$body" | jq -er --arg w "$1" '[.[] | .[] | .[] | select(contains($w))] | length' 2> /dev/null
}
# chat_seed: CHAT_Q1 to CHAT_Q5 asked in one thread through the box's command, each waited for
# answered in the store. Prints why and fails when one was not. Five turns are more than the
# 420x520 panel shows at once (run 50668125428: three fitted whole), so a Chat opened at its
# newest turn has the oldest scrolled out of view.
chat_seed() {
  local thread=null q got
  for q in "$CHAT_Q1" "$CHAT_Q2" "$CHAT_Q3" "$CHAT_Q4" "$CHAT_Q5"; do
    invoke seed sheet_ask "{\"thread\":$thread,\"text\":$(jq -n --arg t "$q" '$t')}"
    got=$(answer seed)
    thread=$(echo "$got" | jq -r '.ok.thread // empty' 2> /dev/null)
    if ! [[ "$thread" =~ ^[0-9]+$ ]]; then echo "asking '$q' answered: $got"; return 1; fi
    until_n 30 turn_answered "$thread" "$q" || { echo "'$q' was not answered in the store in 30 s"; return 1; }
  done
}
# panel_frame <tree> <accessibility id>: that element's frame, "x y w h" rounded; fails when none.
panel_frame() {
  jq -er --arg id "$2" 'select(.id == $id) | .frame | select(type == "array" and length == 4)
    | map(round) | join(" ")' "$1" 2> /dev/null | head -1 | grep .
}

# panel_chat_thread_verdict <tree> <newest turn> <oldest turn> <newest answer>: AC-7 (5.7): Chat is
# shown, scrolled to its newest turn: the newest answer is whole and drawn between the tabs and the
# box, the oldest is scrolled above the tabs or not drawn, and New and "Older chats in HyperMe"
# show. Says each fault.
panel_chat_thread_verdict() {
  local bad=0 tabs box frame top bottom
  if [ "$(panel_shown_tab "$1")" != tab:chat ]; then echo "the tab shown is '$(panel_shown_tab "$1")', not Chat"; bad=1; fi
  if [ "$(panel_text "$1" "turn:$2")" != "$4" ]; then echo "turn:$2 says '$(panel_text "$1" "turn:$2")', not the newest answer"; bad=1; fi
  tabs=$(panel_frame "$1" tab:chat)
  box=$(panel_frame "$1" ask)
  frame=$(panel_frame "$1" "turn:$2")
  if [ -z "$tabs" ] || [ -z "$box" ] || [ -z "$frame" ]; then
    echo "no frame for the Chat tab, the box or turn:$2"
    bad=1
  else
    # shellcheck disable=SC2086 # four numbers each
    top=$(set -- $tabs; echo $(($2 + $4)))
    # shellcheck disable=SC2086
    bottom=$(set -- $box; echo "$2")
    # shellcheck disable=SC2086
    set -- "$1" "$2" "$3" $frame
    if [ "$5" -lt $((top - 1)) ] || [ $(($5 + $7)) -gt $((bottom + 1)) ]; then
      echo "turn:$2 is drawn at y $5 to $(($5 + $7)), outside the view between the tabs ($top) and the box ($bottom)"
      bad=1
    fi
    if frame=$(panel_frame "$1" "turn:$3"); then
      # shellcheck disable=SC2086
      set -- "$1" "$2" "$3" $frame
      if [ $(($5 + $7)) -gt $((top + 1)) ]; then echo "the oldest answer, turn:$3, is still in view: Chat is not scrolled to its newest turn"; bad=1; fi
    fi
  fi
  if ! panel_has "$1" chat:new; then echo "no New (chat:new)"; bad=1; fi
  if [ "$(panel_text "$1" chat:older)" != "$PANEL_OLDER_CHATS" ]; then echo "no '$PANEL_OLDER_CHATS' (chat:older says '$(panel_text "$1" chat:older)')"; bad=1; fi
  return "$bad"
}
# panel_chat_empty_verdict <tree>: AC-7 (spec 391 R-22): with no thread, Chat is shown and says
# "No chats yet", with no turn, no New and no "Older chats in HyperMe". Says each fault.
panel_chat_empty_verdict() {
  local said turns bad=0
  if [ "$(panel_shown_tab "$1")" != tab:chat ]; then echo "the tab shown is '$(panel_shown_tab "$1")', not Chat"; bad=1; fi
  said=$(jq -r --arg w "$PANEL_NO_CHATS" 'select([.value, .title, .label] | index($w)) | "yes"' "$1" 2> /dev/null | head -1)
  if [ "$said" != yes ]; then echo "Chat does not say '$PANEL_NO_CHATS'"; bad=1; fi
  turns=$(jq -r 'select((.id // "") | test("^turn:")) | .id' "$1" 2> /dev/null | grep -c .)
  if [ "$turns" != 0 ]; then echo "Chat shows $turns turn elements"; bad=1; fi
  if panel_has "$1" chat:new; then echo "New shows with no thread"; bad=1; fi
  if panel_has "$1" chat:older; then echo "'$PANEL_OLDER_CHATS' shows with no thread"; bad=1; fi
  return "$bad"
}
# AC-7 (the empty line, start `empty`): Chat with no thread says its one line.
panel_chat_empty() {
  local t=panel_chat_empty why
  if why=$(panel_chat); then
    panel_keep "$t"
    why=$(panel_chat_empty_verdict "$work/panel/tree.jsonl")
  fi
  panel_close
  report "$t" "$why"
}
# AC-7 (5.7, the owner's answers of 20 December 2026; `chat`): a thread of five turns, longer than the panel, asked
# through the box's own command; the panel opened on Chat shows it scrolled to the newest turn,
# with New and "Older chats in HyperMe".
panel_chat_shows_the_thread() {
  local t=panel_chat_shows_the_thread why newest oldest
  if why=$(chat_seed) && why=$(panel_chat); then
    newest=$(chat_turn_of "$CHAT_Q5")
    oldest=$(chat_turn_of "$CHAT_Q1")
    sleep 0.5
    panel_read
    panel_keep "$t"
    why=$(panel_chat_thread_verdict "$work/panel/tree.jsonl" "$newest" "$oldest" "$CHAT_A5")
  fi
  panel_close
  report "$t" "$why"
}

# panel_link_verdict <opened> <clipboard> <marker> <still open>: AC-7, AC-10: a click on a link in
# an answer opened that link (the rig's record, `chat_open_link`), copied nothing, and left the
# panel open (5.7). Says each fault.
panel_link_verdict() {
  local bad=0
  if ! printf '%s\n' "$1" | grep -qxF "$CHAT_LINK"; then echo "the link did not open: the rig recorded '$(printf '%s' "$1" | tr '\n' ' ')'"; bad=1; fi
  if [ "$2" != "$3" ]; then echo "a click on the link copied '${2}'"; bad=1; fi
  if [ "$4" != yes ]; then echo "the panel closed when the link opened"; bad=1; fi
  return "$bad"
}
# AC-7 (5.7; `chat`, after the thread is seeded): a click on the newest, finished answer (the
# `copy` intent Swift sends) puts the whole answer on the clipboard at once and says "Copied"; a
# click on its link (`open`) opens the link through the rig's record, copies nothing and keeps the
# panel; a real click on the question, at its frame, copies nothing. The clipboard is put back.
panel_chat_click_copies() {
  local t=panel_chat_click_copies why turn was="" kept=no marker at still
  marker="rig clipboard $RANDOM$RANDOM"
  turn=$(chat_turn_of "$CHAT_Q5")
  if [ -z "$turn" ]; then
    why="no turn asked '$CHAT_Q5' in the store (panel_chat_shows_the_thread seeds it)"
  elif why=$(panel_chat); then
    was=$(clip)
    kept=yes
    printf '%s' "$marker" | pbcopy
    if ! panel_intent "turn:$turn" copy; then
      why="a click on turn:$turn's answer reached no panel"
    elif ! until_n 2 clip_is "$CHAT_A5" || ! until_n 3 info_is "$PANEL_COPIED"; then
      panel_keep "$t-copy"
      why="a click on turn:$turn's answer: $(panel_copy_verdict "$(clip)" "$CHAT_A5" "$(panel_text "$work/panel/tree.jsonl" info)")"
    elif ! printf '%s' "$marker" | pbcopy || ! panel_intent "turn:$turn/link:0" open; then
      why="a click on turn:$turn's link reached no panel"
    else
      until_n 5 opened "$CHAT_LINK"
      sleep 1
      still=$(panel_read && echo yes || echo no)
      panel_keep "$t-link"
      if ! why=$(panel_link_verdict "$(rig_opened)" "$(clip)" "$marker" "$still"); then
        :
      elif ! at=$(panel_point "$work/panel/tree.jsonl" "turn:$turn:question"); then
        why="no turn:$turn:question with a frame to click"
      elif ! real_gesture click "${at% *}" "${at#* }"; then
        why="no real click on the question ($(gesture_why))"
      elif sleep 1 && ! clip_is "$marker"; then
        why="a real click on the question copied '$(clip)'"
      fi
    fi
  fi
  real_gesture move 5 5
  if [ "$kept" = yes ]; then printf '%s' "$was" | pbcopy; fi
  panel_close
  report "$t" "$why"
}

# chat_read_fault <on|off>: the rig's Chat read fault (rig.rs `CHAT_READ_FAULT`); fails when the
# rig did not take it.
chat_read_fault() {
  [ "$(rig_post "/rig/chat-read-fault/$1" | jq -r '.chat_read_fails | tostring' 2> /dev/null)" = "$([ "$1" = on ] && echo true || echo false)" ]
}
# panel_chat_read_failed_verdict <tree>: AC-7 (7.6): Chat shows, its red line says the chats could
# not be read, and Retry is beside it. Says each fault.
panel_chat_read_failed_verdict() {
  local said bad=0
  if [ "$(panel_shown_tab "$1")" != tab:chat ]; then echo "the tab shown is '$(panel_shown_tab "$1")', not Chat"; bad=1; fi
  said=$(panel_text "$1" note)
  if [ "$said" != "$CHAT_READ_FAILED" ]; then echo "the red line says '${said}', not $CHAT_READ_FAILED"; bad=1; fi
  if ! panel_has "$1" retry; then echo "no Retry beside the red line"; bad=1; fi
  return "$bad"
}
# panel_chat_read_back_verdict <tree> <newest turn> <its answer>: AC-7 (7.6): after Retry the red
# line and Retry are gone and Chat shows the thread again, its newest answer whole. Says each fault.
panel_chat_read_back_verdict() {
  local bad=0
  if [ -n "$(panel_text "$1" note)" ]; then echo "the red line still says '$(panel_text "$1" note)'"; bad=1; fi
  if panel_has "$1" retry; then echo "Retry still shows"; bad=1; fi
  if [ "$(panel_text "$1" "turn:$2")" != "$3" ]; then echo "turn:$2 says '$(panel_text "$1" "turn:$2")', not its answer"; bad=1; fi
  return "$bad"
}
chat_read_back() { panel_read && panel_chat_read_back_verdict "$work/panel/tree.jsonl" "$1" "$CHAT_A5" > /dev/null; }
# AC-7 (7.6; `chat`, after the thread is seeded): with the rig's fault on, the panel's read of Chat
# fails: the red line says so, with Retry. With the fault cleared, Retry (its intent) reads Chat
# again (mac::chat_refresh): the thread comes back and the line and Retry go. The fault is cleared
# whatever happens.
panel_chat_retry_reads_again() {
  local t=panel_chat_retry_reads_again why newest
  newest=$(chat_turn_of "$CHAT_Q5")
  panel_close
  if [ -z "$newest" ]; then
    why="no turn asked '$CHAT_Q5' in the store (panel_chat_shows_the_thread seeds it)"
  elif ! chat_read_fault on; then
    why="the rig took no Chat read fault"
  elif why=$(panel_chat); then
    panel_keep "$t-failed"
    if ! why=$(panel_chat_read_failed_verdict "$work/panel/tree.jsonl"); then
      :
    elif ! chat_read_fault off; then
      why="the rig did not clear its Chat read fault"
    elif ! panel_intent note retry; then
      why="Retry reached no panel"
    elif ! until_n 5 chat_read_back "$newest"; then
      panel_keep "$t"
      why="after Retry: $(panel_chat_read_back_verdict "$work/panel/tree.jsonl" "$newest" "$CHAT_A5")"
    else
      panel_keep "$t"
    fi
  fi
  chat_read_fault off > /dev/null
  panel_close
  report "$t" "$why"
}

# panel_answer_to <tree> <question>: the answer drawn for the newest turn that asked exactly
# <question> ("turn:<id>:question" → "turn:<id>"), as a JSON string; empty while that turn has no
# answer element or only its "Thinking…".
panel_answer_to() {
  jq -sc --arg q "$2" '
    ([.[] | select((.id // "") | test("^turn:.*:question$")) | select((.value // .label // .title // "") == $q)
      | .id | rtrimstr(":question")] | last) as $turn
    | if $turn == null then empty else
        [.[] | select(.id == $turn) | (.value // .label // .title // "") | tostring
          | select(. != "" and . != "Thinking…")] | last // empty
      end' "$1" 2> /dev/null
}
# panel_stream_verdict <tree> <answers> <answer> <said>: AC-10: a typed question switched the panel
# to Chat and its answer streamed there: the answers read while it came (one JSON string a line)
# grew, each the start of the whole answer, at least two before the whole, the last the whole; and
# the stand-in model was asked it (<said> requests). Says each fault. That Swift gets at most one
# update a frame is the Rust test of the coalescing (quick_panel::tests), not read here.
panel_stream_verdict() {
  local bad=0 partial last
  if [ "$(panel_shown_tab "$1")" != tab:chat ]; then echo "after ↵ the tab shown is '$(panel_shown_tab "$1")', not Chat"; bad=1; fi
  if ! [ "${4:-0}" -ge 1 ] 2> /dev/null; then echo "the stand-in model was not asked the question (${4:-unread})"; bad=1; fi
  if jq -e -s --arg a "$3" 'any(.[]; type != "string" or (. as $p | $a | startswith($p) | not))' "$2" > /dev/null 2>&1; then
    echo "an answer read while it streamed is not the start of the whole answer: $(jq -r -s --arg a "$3" '[.[] | select(. as $p | $a | startswith($p) | not)] | first' "$2" 2> /dev/null)"
    bad=1
  fi
  partial=$(jq -s --arg a "$3" '[.[] | select(. != "" and . != $a)] | unique | length' "$2" 2> /dev/null)
  last=$(jq -r -s 'last // ""' "$2" 2> /dev/null)
  if ! [ "${partial:-0}" -ge 2 ] 2> /dev/null; then echo "the answer did not stream: ${partial:-no} partial answers read before the whole"; bad=1; fi
  if [ "$last" != "$3" ]; then echo "the answer ended as '${last}', not the stand-in's whole answer"; bad=1; fi
  return "$bad"
}
# AC-10 (`chat`): with the panel open on To do, a question typed in the box (`ask_edited`, then ↵,
# `ask_submit`) switches the panel to Chat, where the stand-in's answer streams a word at a time
# into the thread shown and ends whole. Every answer read on the way is kept (<test>-answers.jsonl).
panel_ask_reaches_chat() {
  local t=panel_ask_reaches_chat why answers="$work/panel/panel_ask_reaches_chat-answers.jsonl" got
  if why=$(panel_open); then
    : > "$answers"
    if ! ask_edit "$CHAT_STREAM_Q" "${#CHAT_STREAM_Q}" || ! ask_submit "$CHAT_STREAM_Q"; then
      why="the typed question reached no panel"
    else
      got=""
      for _ in $(seq 1 80); do
        if panel_read; then
          got=$(panel_answer_to "$work/panel/tree.jsonl" "$CHAT_STREAM_Q")
          [ -z "$got" ] || [ "$got" = "$(tail -1 "$answers" 2> /dev/null)" ] || echo "$got" >> "$answers"
        fi
        [ "$got" = "$(jq -cn --arg a "$CHAT_STREAM_A" '$a')" ] && break
        sleep 0.2
      done
      panel_keep "$t"
      why=$(panel_stream_verdict "$work/panel/tree.jsonl" "$answers" "$CHAT_STREAM_A" "$(asked_count "$CHAT_STREAM_Q")")
    fi
  fi
  panel_close
  report "$t" "$why"
}

# panel_command_card_verdict <panel gone> <card> <task>: AC-10 (R-53): a typed "Hyper, add a task
# …" closed the panel, its card took the panel's place (pill_view's kind `card`, with the task's
# title on the pill), and the task is in the store. Says each fault.
panel_command_card_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "the panel is still open after the command"; bad=1; fi
  if [ "$2" != yes ]; then echo "no card with the task shown after the command"; bad=1; fi
  if [ "$3" != yes ]; then echo "no task titled 'Call the bank' in the store"; bad=1; fi
  return "$bad"
}
command_card_shown() { card_view && page_has pill "Call the bank"; }
# AC-10 (R-53; `chat`): "Hyper, add a task to call the bank" typed in the box goes through the
# router (the scenario's scripted add_tasks call): the panel closes and the task's card shows.
panel_ask_command_card() {
  local t=panel_ask_command_card why gone card task
  if why=$(panel_open); then
    if ! ask_edit "$PANEL_ASK_COMMAND" "${#PANEL_ASK_COMMAND}" || ! ask_submit "$PANEL_ASK_COMMAND"; then
      why="the typed command reached no panel"
    else
      gone=$(until_n 10 panel_gone && echo yes || echo no)
      card=$(until_n 15 command_card_shown && echo yes || echo no)
      task=$(until_n 10 task_titled "Call the bank" && echo yes || echo no)
      why=$(panel_command_card_verdict "$gone" "$card" "$task")
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# panel_letter_verdict <text> <letter> <asked before> <asked after>: #1176: the box holds only the
# <letter> typed right after ↵, and the question went once. Says each fault.
panel_letter_verdict() {
  local bad=0
  if [ "$1" != "$2" ]; then echo "after ↵ and '$2' at once the box says '${1}'"; bad=1; fi
  if [ -z "$3" ] || [ "$4" != "$(($3 + 1))" ]; then echo "the question was asked ${3:-?} times before ↵ and ${4:-?} after"; bad=1; fi
  return "$bad"
}
# #1176 (`chat`): a question typed with real keys, then ↵ and a letter posted together, so the
# letter reaches the box before Rust has emptied it: it stays there alone, without the question,
# also once the answer is in the store, and the question is asked once. Rust notes the edit it left
# out (`ask_edit_left_out`); up to three questions, each checked, until one crossed so, else not
# measured. Each answer is waited for: one still coming would hold the next test's ↵ back.
panel_letter_after_return() {
  local t=panel_letter_after_return why at before answered from round crossed=no
  for round in 1 2 3; do
    why=$(panel_open) || break
    before=$(asked_count "$CHAT_STREAM_Q")
    answered=$(answered_count "$CHAT_STREAM_Q")
    from=$(perf_lines)
    if ! at=$(panel_point "$work/panel/tree.jsonl" ask) || ! real_gesture click "${at% *}" "${at#* }" || ! until_n 5 box_focused; then
      why="a real click on the ask box did not give it the cursor"
    elif ! real_gesture type "$CHAT_STREAM_Q"$'\nx' hid; then
      why="no real keys typed into the box (RIG_GESTURE: ${RIG_GESTURE:-not set})"
    else
      until_n 30 answered_since "$CHAT_STREAM_Q" "${answered:-0}" || why="the question was not answered in the store in 30 s; "
      panel_read
      panel_keep "$t-$round"
      why="$why$(panel_letter_verdict "$(box_text)" x "$before" "$(asked_count "$CHAT_STREAM_Q")")"
      tail -n +$((from + 1)) "$work/perf.log" 2> /dev/null | grep -q '^ask_edit_left_out' && crossed=yes
    fi
    panel_close
    if [ -n "$why" ] || [ "$crossed" = yes ]; then break; fi
  done
  panel_close
  if [ -z "$why" ] && [ "$crossed" = no ]; then why="not measured: in three questions the letter never reached the box before Rust had emptied it"; fi
  report "$t" "$why"
}

# panel_box_dictation_verdict <text> <before> <after> <words> <turns before> <turns after>: AC-10:
# a dictation with the box's caret between <before> and <after> put <words> there, and the ↵ sent
# while "Writing…" showed asked nothing (no new turn in Chat's store). Says each fault.
panel_box_dictation_verdict() {
  local bad=0
  case "$1" in
    "$2"*"$4"*"$3") ;;
    *) echo "the box says '${1}', not the dictated words between '$2' and '$3'"; bad=1 ;;
  esac
  if [ -z "$5" ] || [ "$5" != "$6" ]; then echo "the ↵ during Writing… asked Chat: ${5:-?} turns before, ${6:-?} after"; bad=1; fi
  return "$bad"
}
# panel_box_cancel_verdict <text> <kept> <line> <newest done before> <newest done after> <phase>:
# AC-10: Esc while the box was at <phase> (listening, writing) cancelled the dictation: the box
# still says <kept>, its line is empty again, and no dictation was done. Says each fault.
panel_box_cancel_verdict() {
  local bad=0
  if [ "$1" != "$2" ]; then echo "after Esc while $6 the box says '${1}', not '$2'"; bad=1; fi
  if [ -n "$3" ]; then echo "after Esc while $6 the box's line still says '$3'"; bad=1; fi
  if [ "$4" != "$5" ]; then echo "a dictation was done after Esc while $6 (newest done ${4:-none}, then ${5:-none})"; bad=1; fi
  return "$bad"
}
# AC-10 (`chat`): a real click on the box gives it the cursor (Swift's `ask_focus`, then Rust's
# `focus_box`; the live night of 21 December 2026: a first click on the box of a panel that is not
# key never reached it, and the rig's own `ask_focus` hid that), "Note:  end" is typed into it with real
# keys and the caret moved back after "Note: " with ←; a scripted dictation (/rig/press) says
# "Listening…" then "Writing…" under the box, a ↵ while "Writing…" shows sends nothing, and the
# cleaned words land at the caret. Then "Keep this" typed over the whole text (⌘A), a second press
# and Esc in the box (`ask_escape`) while listening: the dictation is cancelled and nothing lands.
# The same with a third press and Esc while "Writing…" shows, as the web box did: this copy listens
# to no global key, whose own Esc would cancel it too.
panel_dictation_into_box() {
  local t=panel_dictation_into_box why before was at text="Note:  end"
  if why=$(panel_open); then
    if ! at=$(panel_point "$work/panel/tree.jsonl" ask); then
      why="no ask box with a frame to click"
    elif ! real_gesture click "${at% *}" "${at#* }"; then
      why="no real click on the ask box ($(gesture_why))"
    elif ! until_n 5 box_focused; then
      panel_keep "$t-clicked"
      rw list > "$work/panel/$t-windows.tsv" 2> /dev/null
      cp "$work/perf.log" "$work/panel/$t-perf.log" 2> /dev/null
      why="a real click on the ask box at $at did not give it the cursor (Rust: $(grep -o -E 'ask_focus_[a-z]*|panel_event_5' "$work/perf.log" 2> /dev/null | tail -1 | grep . || echo 'no ask_focus'); windows on screen at that point, highest layer first: $(awk -F'\t' -v x="${at% *}" -v y="${at#* }" '$5 == 1 && x >= $6 && x < $6 + $8 && y >= $7 && y < $7 + $9 { print $4 "\t" $3 " layer " $4 " " $6 "," $7 " " $8 "x" $9 " " $10 }' "$work/panel/$t-windows.tsv" 2> /dev/null | sort -t "$(printf '\t')" -k1,1nr | cut -f2 | paste -sd ';' - | grep . || echo unknown))"
    elif ! box_type "$text" 4; then
      why="no real keys typed '$text' into the box ($(gesture_why))"
    elif ! until_n 3 box_text_is "$text"; then
      panel_keep "$t-typed"
      why="the box says '$(box_text)', not the typed '$text'"
    elif ! press; then
      why="the rig sent no press"
    elif ! until_fast 15 box_line_is "$BOX_LISTENING"; then
      panel_keep "$t-listening"
      why="the box's line never said $BOX_LISTENING during the press (it says '$(panel_text "$work/panel/tree.jsonl" ask-line)')"
    elif ! until_n 10 box_line_is "$BOX_WRITING"; then
      panel_keep "$t-writing"
      why="the box's line never said $BOX_WRITING after the press (it says '$(panel_text "$work/panel/tree.jsonl" ask-line)')"
    else
      before=$(chat_turns_now)
      ask_submit "$text"
      until_n 20 box_has "$BOX_WORDS"
      sleep 2
      panel_read
      panel_keep "$t-landed"
      why=$(panel_box_dictation_verdict "$(box_text)" "Note: " " end" "$BOX_WORDS" "$before" "$(chat_turns_now)")
    fi
    if [ -z "$why" ]; then
      until_n 20 pill_settled
      was=$(newest_done)
      if ! box_retype "Keep this"; then
        why="no real keys typed 'Keep this' into the box ($(gesture_why))"
      elif ! until_n 3 box_text_is "Keep this"; then
        why="the box says '$(box_text)', not the typed 'Keep this'"
      elif ! press || ! until_fast 15 box_line_is "$BOX_LISTENING"; then
        why="the second press never said $BOX_LISTENING"
      elif ! panel_event 12; then
        why="Esc in the box (ask_escape) reached no panel"
      else
        sleep 6
        panel_read
        panel_keep "$t-cancelled"
        why=$(panel_box_cancel_verdict "$(box_text)" "Keep this" "$(panel_text "$work/panel/tree.jsonl" ask-line)" "$was" "$(newest_done)" listening)
      fi
    fi
    if [ -z "$why" ]; then
      until_n 20 pill_settled
      # Esc let the box go: a click gives it the cursor again.
      if ! real_gesture click "${at% *}" "${at#* }" || ! until_n 5 box_focused; then
        why="a second click on the ask box did not give it the cursor"
      elif ! press || ! until_fast 60 box_line_is "$BOX_WRITING"; then
        why="the third press never said $BOX_WRITING"
      elif ! panel_event 12; then
        why="Esc in the box (ask_escape) reached no panel while it was writing"
      else
        sleep 6
        panel_read
        panel_keep "$t-cancelled-writing"
        why=$(panel_box_cancel_verdict "$(box_text)" "Keep this" "$(panel_text "$work/panel/tree.jsonl" ask-line)" "$was" "$(newest_done)" writing)
      fi
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# microphone_says <0|1>: whether the box's microphone says it is off or on.
microphone_says() { panel_read && [ "$(panel_text "$work/panel/tree.jsonl" ask-microphone)" = "$1" ]; }
# panel_microphone_verdict <text> <words> <on while listening> <on after> <turns before> <turns
# after>: #1329, AC-1, AC-2: the two clicks on the microphone put <words> in the box and nothing
# else, it said it was on (1) while the box listened and off (0) after, and Chat was asked nothing.
# Says each fault.
panel_microphone_verdict() {
  local bad=0
  if [ "$1" != "$2" ]; then echo "the box says '${1}', not the dictated '$2'"; bad=1; fi
  if [ "$3" != 1 ]; then echo "the microphone said '${3}', not on, while the box listened"; bad=1; fi
  if [ "$4" != 0 ]; then echo "the microphone said '${4}', not off, after the dictation"; bad=1; fi
  if [ -z "$5" ] || [ "$5" != "$6" ]; then echo "the dictation asked Chat: ${5:-?} turns before, ${6:-?} after"; bad=1; fi
  return "$bad"
}
# panel_margin_verdict <text> <expected> <cursor: yes or empty>: a letter typed after a click left
# of the box's first letter is before the words, none of them lost, and the box has the cursor.
# Says each fault.
panel_margin_verdict() {
  local bad=0
  if [ "$1" != "$2" ]; then echo "after a click left of its text and a letter the box says '${1}', not '$2'"; bad=1; fi
  if [ "$3" != yes ]; then echo "a click in the box's margin took its cursor away"; bad=1; fi
  return "$bad"
}
# #1329, AC-1, AC-2 (`chat`): on To do, with the cursor in no box, a real click on the box's
# microphone gives the box the cursor and starts a dictation into it ("Listening…"); a second one
# in the same place, as a hand that did not move, ends it ("Writing…"), and its words land in the
# box, unsent. Then a real click in the box's margin, left of the first letter, puts the caret
# there: AppKit's own path for a click beside the text, not the editor's.
panel_microphone_dictates() {
  local t=panel_microphone_dictates why at before listening x y h
  if why=$(panel_open); then
    before=$(chat_turns_now)
    if ! at=$(panel_point "$work/panel/tree.jsonl" ask-microphone); then
      why="no microphone with a frame to click"
    elif ! real_gesture click "${at% *}" "${at#* }"; then
      why="no real click on the microphone (RIG_GESTURE: ${RIG_GESTURE:-not set})"
    elif ! until_fast 15 box_line_is "$BOX_LISTENING"; then
      panel_keep "$t-listening"
      why="a click on the microphone at $at started no dictation into the box: its line says '$(panel_text "$work/panel/tree.jsonl" ask-line)', its note '$(panel_text "$work/panel/tree.jsonl" note)'"
    else
      # Rust draws the line, then the phase.
      until_fast 2 microphone_says 1
      listening=$(panel_text "$work/panel/tree.jsonl" ask-microphone)
      if ! box_focused; then
        why="the box has no cursor while its dictation listens"
      else
        # As long as the rig's own press holds the key (PRESS_HOLD).
        sleep 1.6
        if ! real_gesture click "${at% *}" "${at#* }" || ! until_n 10 box_line_is "$BOX_WRITING"; then
          why="the second click never said $BOX_WRITING"
        else
          until_n 20 box_has "$BOX_WORDS"
          until_n 10 microphone_says 0
          panel_keep "$t-landed"
          why=$(panel_microphone_verdict "$(box_text)" "$BOX_WORDS" "$listening" "$(panel_text "$work/panel/tree.jsonl" ask-microphone)" "$before" "$(chat_turns_now)")
          if [ -z "$why" ]; then
            read -r x y _ h <<< "$(panel_frame "$work/panel/tree.jsonl" ask)"
            if [ -z "$h" ] || ! real_gesture click $((x + 3)) $((y + h / 2)) || ! real_gesture type x hid; then
              why="no real click in the box's margin, or no real key after it (RIG_GESTURE: ${RIG_GESTURE:-not set})"
            else
              until_n 5 box_text_is "x$BOX_WORDS"
              panel_keep "$t-margin"
              why=$(panel_margin_verdict "$(box_text)" "x$BOX_WORDS" "$(box_focused && echo yes)")
            fi
          fi
        fi
      fi
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# panel_box_wait_verdict <turns before> <turns after the dictation> <turns after the idle ↵> <box
# after the dictation> <its trace outcome>: 7.6, R-14a: ↵ in the box while a dictation for the app
# ran asked Chat nothing (no new turn), and the same ↵ once it was over asked (a new turn), so the
# wait came from the dictation; the dictation went to the app, not the box (its words are not in
# the box, and it ended pasted or copied; a dictation into the box ends `pasted` too, so the box's
# text is what tells them apart, and a box that could not be read, `<unread>`, is a fault). Says
# each fault.
panel_box_wait_verdict() {
  local bad=0
  if ! [ "${1:-x}" -ge 0 ] 2> /dev/null || ! [ "${2:-x}" -ge 0 ] 2> /dev/null || ! [ "${3:-x}" -ge 0 ] 2> /dev/null; then
    echo "Chat's turns could not be read (${1:-unread}, ${2:-unread}, ${3:-unread})"
    return 1
  fi
  if [ "$2" != "$1" ]; then echo "↵ while a dictation ran asked Chat: $1 turns before, $2 after"; bad=1; fi
  if ! [ "$3" -gt "$2" ]; then echo "↵ once the dictation was over asked nothing ($2 turns, then $3), so the wait proves nothing"; bad=1; fi
  if [ "$4" = "<unread>" ]; then
    echo "the panel could not be read after the dictation, so where its words went is not known"
    bad=1
  elif [[ "$4" == *"$BOX_WORDS"* ]]; then echo "the dictation's words landed in the box ('$4'), not in the app"; bad=1; fi
  case "$5" in pasted | copied) ;; *) echo "the dictation ended '${5}', not pasted or copied"; bad=1 ;; esac
  return "$bad"
}
# outcome_of <dictation id>: the outcome of that dictation's own trace, empty until it is written
# (the trace store writes on a thread of its own, so the newest trace can still be an older one's).
outcome_of() { sql "SELECT outcome FROM trace WHERE kind = 'dictation' AND history_id = ${1:-0} ORDER BY id DESC LIMIT 1"; }
# traced <dictation id>: that dictation's trace is written.
traced() { [ -n "$(outcome_of "$1")" ]; }
# dictating: /rig/marks says a dictation runs (the runtime's `busy`).
dictating() { rig_get /rig/marks | jq -e '.busy == true' > /dev/null 2>&1; }
# 7.6, R-14a (`chat`, last): with the panel open and the box not holding the cursor, a press of the
# dictation key dictates for the app in front; ↵ in the box while it runs (`dictation_busy`: the
# box has no phase of its own then) asks nothing. Once the dictation is over, the same ↵ asks Chat.
# The ↵ waits until /rig/marks says the dictation runs (the pill's view stays the sheet while the
# native panel is open, so no pill view says "recording"); when that is never seen the test is not
# measured, which the end to end report can only say as `not ok` with "not measured".
panel_box_waits_for_a_dictation() {
  local t=panel_box_waits_for_a_dictation why was before during after box outcome id
  was=$(newest_done)
  before=$(chat_turns_now)
  if why=$(panel_open); then
    if ! press; then
      why="the rig sent no press"
    elif ! until_fast 30 dictating; then
      why="not measured: /rig/marks never said a dictation runs within 3 s of the press"
    elif ! ask_submit "$CHAT_WAIT_Q"; then
      why="↵ in the box (ask_submit) reached no panel"
    elif ! until_n 20 newer_done "${was:-0}"; then
      why="the dictation was not done 20 s after the press"
    else
      until_n 20 pill_settled
      sleep 2
      during=$(chat_turns_now)
      if panel_read; then box=$(box_text); else box="<unread>"; fi
      id=$(newest_done)
      until_n 5 traced "$id"
      outcome=$(outcome_of "$id")
      ask_submit "$CHAT_WAIT_Q"
      until_n 30 turn_answered "$(sql "SELECT max(thread_id) FROM chat_turns")" "$CHAT_WAIT_Q"
      after=$(chat_turns_now)
      panel_read
      panel_keep "$t"
      why=$(panel_box_wait_verdict "$before" "$during" "$after" "$box" "$outcome")
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# panel_box_claim_verdict <answer with the panel closed> <open after> <text> <words>: #1107
# (`claim_ask_cursor`): the box's claim is refused while the panel is closed (the command answers
# an error); with the panel open the claim restarts its quiet time (still open later than the
# quiet time and a poll after it opened, less than the quiet time after the claim), and a
# dictation then lands in the box. Says each fault.
panel_box_claim_verdict() {
  local bad=0
  if ! echo "$1" | jq -e 'has("err")' > /dev/null 2>&1; then echo "with the panel closed the box's claim answered ${1:-nothing}, not an error"; bad=1; fi
  if [ "$2" != yes ]; then echo "the panel closed within two minutes of the box's claim: the claim did not restart its quiet minutes"; bad=1; fi
  case "$3" in *"$4"*) ;; *) echo "after the claim a dictation did not land in the box (it says '${3}')"; bad=1 ;; esac
  return "$bad"
}
# #1107 (`claim_ask_cursor` → `Ok(())`; `idle`): sheet_ask_focus with the panel closed is refused
# (the panel's own events cannot reach the claim then: /rig/panel/5 is delivered to no panel);
# then the panel opened, the box claimed (`ask_focus`) PANEL_IDLE_S − 2 s later, and the panel
# still shows PANEL_IDLE_S + PANEL_IDLE_POLL_S + 1 s after it opened, by when it would have closed
# without the claim; claimed again, a scripted dictation lands in the box.
panel_box_takes_a_dictation() {
  local t=panel_box_takes_a_dictation why refused late=no
  panel_close
  real_gesture move 5 5
  invoke focus sheet_ask_focus '{}'
  refused=$(answer focus)
  if why=$(panel_open); then
    sleep $((PANEL_IDLE_S - 2))
    if ! panel_event 5; then
      why="ask_focus reached no panel"
    else
      sleep $((PANEL_IDLE_POLL_S + 3))
      if panel_read; then
        late=yes
        panel_event 5
        press && until_n 20 box_has "$BOX_WORDS"
      fi
      panel_keep "$t"
      why=$(panel_box_claim_verdict "$refused" "$late" "$(box_text)" "$BOX_WORDS")
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# panel_pop_out_verdict <"hash gone|" for To do, Dictations and Chat> <thread>: AC-10a (R-27): ⌘↑
# opens Home at the tab's place, To do at Home's Today, Dictations at History and Chat at the
# thread shown, and the panel closes each time. Says each fault.
panel_pop_out_verdict() {
  local want="#home yes|#history yes|#chat/$2 yes|"
  if [ -z "$2" ] || [ "$1" != "$want" ]; then
    echo "⌘↑ on To do, Dictations and Chat opened '${1}' (address, panel gone), not '$want'"
    return 1
  fi
}
# AC-10a (R-27; `chat`): ⌘↑ on each tab opens Home at its place and closes the panel. Chat shows
# the newest thread (panel_ask_reaches_chat's: asked from To do, so a new one).
panel_pop_out() {
  local t=panel_pop_out why="" got="" n want thread
  thread=$(sql "SELECT thread_id FROM chat_turns ORDER BY id DESC LIMIT 1")
  for n in 0 2 1; do
    case "$n" in 0) want="#home" ;; 2) want="#history" ;; *) want="#chat/$thread" ;; esac
    why=$(panel_open) || break
    if [ "$n" != 0 ] && ! panel_event 2 "{\"n\":$n}"; then why="tab $n's event reached no panel"; break; fi
    sleep 0.5
    if ! panel_keys cmd-up; then why="⌘↑ reached no panel"; break; fi
    until_n 10 home_is_open && until_n 5 home_at "$want"
    got="$got$(home_hash) $(until_n 5 panel_gone && echo yes || echo no)|"
    if home_is_open; then gone_home; fi
    panel_close
  done
  [ -n "$why" ] || why=$(panel_pop_out_verdict "$got" "$thread")
  panel_close
  report "$t" "$why"
}

# panel_pop_out_row_verdict <"hash gone|" for a task, then a dictation> <dictation id>: AC-10a,
# Q-8: ⌘↑ with a task selected opens Home at that task's place, as its Open in HyperMe does (Home's
# Today, `#home`: Home has no place of one task), and with a dictation selected opens History at it
# (`#history/<id>`, not History's list, which ⌘↑ with nothing selected opens); the panel closes each
# time. Says each fault.
panel_pop_out_row_verdict() {
  local want="#home yes|#history/$2 yes|"
  if [ -z "$2" ] || [ "$1" != "$want" ]; then
    echo "⌘↑ with a task, then a dictation selected opened '${1}' (address, panel gone), not '$want'"
    return 1
  fi
}
# AC-10a, Q-8 (`chat`, after panel_pop_out): ⌘↑ with a row selected opens that row: the task
# panel_ask_command_card typed ("Call the bank") selected with ↓ on To do, then the newest
# dictation selected with ↓ on Dictations.
panel_pop_out_opens_the_row() {
  local t=panel_pop_out_opens_the_row why="" got="" task dictation=""
  task=$(task_id "Call the bank")
  if [ -z "$task" ]; then
    report "$t" "no task titled Call the bank in the store (panel_ask_command_card's)"
    return
  fi
  # The task half proves only that ⌘↑ lands on Home's Today and closes the panel: Home has no
  # place of one task (#1174), so the row's place and the page's are the same address here. The
  # unit test (quick_panel::tests::the_pop_out_key_opens_the_selected_row) tells the row from the page.
  if why=$(panel_open) && why=$(panel_select_sure "task:$task"); then
    if ! panel_keys cmd-up; then
      why="⌘↑ reached no panel with the task selected"
    else
      until_n 10 home_is_open && until_n 5 home_at "#home"
      got="$(home_hash) $(until_n 5 panel_gone && echo yes || echo no)|"
    fi
  fi
  if home_is_open; then gone_home; fi
  panel_close
  if [ -z "$why" ] && why=$(panel_open); then
    if ! panel_event 2 '{"n":2}'; then
      why="Dictations' tab event reached no panel"
    else
      sleep 0.5
      panel_read
      if ! dictation=$(panel_row "$work/panel/tree.jsonl" dictation); then
        why="no dictation row on Dictations (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
      elif ! why=$(panel_select "$dictation"); then
        :
      elif ! panel_keys cmd-up; then
        why="⌘↑ reached no panel with the dictation selected"
      else
        dictation=${dictation#dictation:}
        until_n 10 home_is_open && until_n 5 home_at "#history/$dictation"
        got="$got$(home_hash) $(until_n 5 panel_gone && echo yes || echo no)|"
      fi
    fi
  fi
  if home_is_open; then gone_home; fi
  panel_close
  [ -n "$why" ] || why=$(panel_pop_out_row_verdict "$got" "$dictation")
  report "$t" "$why"
}

# panel_pop_out_waiting_mail_verdict <waiting: "<Settings at the account> <address> <gone>"> <mail:
# "<Settings at the account> <address> <gone>">: AC-10a, Q-8 (4.3's table): ⌘↑ with the waiting
# item selected opens its own place, Settings at its account's page (review_shows_connectors), not
# To do's page alone (`#home` with no Settings), and closes the panel; with the mail thread selected
# it opens Home's Today (`#home`, as its Open in HyperMe), not Settings, and closes the panel. Home
# has no place for one thread yet (#1174), so the row and the page both read `#home` here; the unit
# test `the_pop_out_key_opens_the_selected_row` tells them apart. Says each fault.
panel_pop_out_waiting_mail_verdict() {
  local settings hash gone bad=0
  read -r settings hash gone <<< "$1"
  if [ -z "$1" ]; then
    echo "the waiting item's ⌘↑ was not read"; bad=1
  elif [ "$settings" != yes ] && [ "$hash" = "#home" ]; then
    echo "⌘↑ on the waiting item opened To do's page (#home), not its account's page in Settings"; bad=1
  elif [ "$settings" != yes ]; then
    echo "⌘↑ on the waiting item opened '${hash}', not its account's page in Settings"; bad=1
  fi
  if [ -n "$1" ] && [ "$gone" != yes ]; then echo "the panel still open after ⌘↑ on the waiting item"; bad=1; fi
  read -r settings hash gone <<< "$2"
  if [ -z "$2" ]; then
    echo "the mail row's ⌘↑ was not read"; bad=1
  else
    if [ "$settings" != no ]; then echo "⌘↑ on the mail row opened Settings ('${settings}'), not Home's Today"; bad=1; fi
    if [ "$hash" != "#home" ]; then echo "⌘↑ on the mail row opened '${hash}', not Home's Today (#home)"; bad=1; fi
    if [ "$gone" != yes ]; then echo "the panel still open after ⌘↑ on the mail row"; bad=1; fi
  fi
  return "$bad"
}
# AC-10a, Q-8 (`panel`, after panel_join_and_review): ⌘↑ with a row selected opens that row's own
# place: the `work` account's "Needs your OK" selected with ↓ opens Settings at that account's page,
# as its Review does; the mail thread T-1 selected opens Home's Today, as its Open in HyperMe does.
# The tree shows each row selected before ⌘↑; the panel closes each time. Home is closed before
# each ⌘↑ (the step before leaves Settings open), so what shows after it is what ⌘↑ opened.
panel_pop_out_opens_waiting_and_mail() {
  local t=panel_pop_out_opens_waiting_and_mail why="" waiting="" mail="" got_waiting="" got_mail=""
  if home_is_open; then gone_home; fi
  if home_is_open; then
    why="Home was still open before ⌘↑ on the waiting item, so its Settings would prove nothing"
  elif why=$(panel_open); then
    waiting=$(panel_row "$work/panel/tree.jsonl" waiting)
    if [ "$waiting" != "waiting:connector:$PANEL_OK_ACCOUNT" ]; then
      why="the waiting row is '${waiting}', not $PANEL_OK_ACCOUNT's (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    elif ! why=$(panel_select_sure "$waiting"); then
      :
    elif ! panel_keep "$t-waiting" || ! panel_keys cmd-up; then
      why="⌘↑ reached no panel with the waiting item selected"
    else
      until_n 10 home_is_open && until_n 10 review_shows_connectors
      got_waiting="$(review_shows_connectors && echo yes || echo no) $(home_hash | grep . || echo none) $(until_n 5 panel_gone && echo yes || echo no)"
    fi
  fi
  if home_is_open; then gone_home; fi
  panel_close
  if [ -z "$why" ] && home_is_open; then
    why="Home was still open before ⌘↑ on the mail row, so its address would prove nothing"
  elif [ -z "$why" ] && why=$(panel_open); then
    mail=$(panel_row "$work/panel/tree.jsonl" mail)
    if [ -z "$mail" ]; then
      why="no mail row (rows: $(panel_rows "$work/panel/tree.jsonl" | tr '\n' ' '))"
    elif ! why=$(panel_select_sure "$mail"); then
      :
    elif ! panel_keep "$t-mail" || ! panel_keys cmd-up; then
      why="⌘↑ reached no panel with the mail row selected"
    else
      until_n 10 home_is_open && until_n 5 home_at "#home"
      got_mail="$(review_shows_connectors && echo yes || echo no) $(home_hash | grep . || echo none) $(until_n 5 panel_gone && echo yes || echo no)"
    fi
  fi
  if home_is_open; then gone_home; fi
  panel_close
  [ -n "$why" ] || why=$(panel_pop_out_waiting_mail_verdict "$got_waiting" "$got_mail")
  report "$t" "$why"
}

# panel_idle_verdict <open before the quiet time> <gone after it> <open with the pointer over it>
# <gone after it left>: AC-10a (R-26): a panel left alone is still open short of its quiet time
# and has closed by itself after it; with the pointer over it it stays open past its quiet time,
# and once the pointer leaves it closes (piece A: within a poll of the leaving, as the quiet time
# has passed; the wait allows the quiet time and a poll). Says each fault.
panel_idle_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "the panel closed before its quiet time"; bad=1; fi
  if [ "$2" != yes ]; then echo "the panel still open after its quiet time with nothing done"; bad=1; fi
  if [ "$3" != yes ]; then echo "the panel closed past its quiet time with the pointer over it"; bad=1; fi
  if [ "$4" != yes ]; then echo "the panel still open its quiet time and a poll after the pointer left"; bad=1; fi
  return "$bad"
}
# pointer_over <true|false>: the pointer over the panel or not, both ways: the panel's own event
# (`pointer_over`, kind 7) and the real pointer, on the To do tab or at the screen's corner, as
# the app may read either.
pointer_over() {
  local at
  if [ "$1" = true ] && at=$(panel_point "$work/panel/tree.jsonl" tab:todo); then
    real_gesture move "${at% *}" "${at#* }"
  else
    real_gesture move 5 5
  fi
  panel_event 7 "{\"over\":$1}"
}
# AC-10a (R-26; `idle`, whose quiet time is PANEL_IDLE_S): the pointer away, the panel opened and
# left alone closes itself after its quiet time; opened again with the pointer over it, it stays
# open past twice that, and closes once the pointer leaves. A drag delaying it, and
# the count from the drop, is slice 6's live::panel_idle_waits_for_the_pointer.
panel_idle_close() {
  local t=panel_idle_close why open=no gone=no held=no closed=no
  real_gesture move 5 5
  if why=$(panel_open); then
    sleep $((PANEL_IDLE_S - 3))
    if panel_read; then
      open=yes
      until_n $((PANEL_IDLE_POLL_S + 6)) panel_gone && gone=yes
    fi
    panel_close
    if why=$(panel_open); then
      if ! pointer_over true; then
        why="pointer_over reached no panel"
      else
        sleep $((PANEL_IDLE_S * 2 + PANEL_IDLE_POLL_S))
        panel_read && held=yes
        panel_keep "$t-over"
        pointer_over false
        until_n $((PANEL_IDLE_S + PANEL_IDLE_POLL_S + 6)) panel_gone && closed=yes
        why=$(panel_idle_verdict "$open" "$gone" "$held" "$closed")
      fi
    fi
  fi
  real_gesture move 5 5
  panel_close
  report "$t" "$why"
}

# Spec 1049 slice 6 (R-15, R-40): the size the grip leaves is the one the panel opens at, after
# the app starts again. <first> is the reader's tree of the first opening in a fresh data folder,
# <again> the tree after the size <w> <h> was saved and the app started again on the same folder.
# Green when the first opened at 420 by 520 and the second at <w> by <h>, each within 1 pt. Says
# each fault.
panel_size_verdict() { # <first> <again> <w> <h>
  local first again bad=0
  if ! first=$(panel_window_frame "$1"); then
    echo "no window frame in the first opening's tree"
    bad=1
  elif ! awk -v f="$first" 'BEGIN { split(f, a, " "); d = a[3] - 420; e = a[4] - 520; exit !(d * d <= 1 && e * e <= 1) }'; then
    echo "the first opening in a fresh data folder was ${first#* * } (w h), not 420 520"
    bad=1
  fi
  if ! again=$(panel_window_frame "$2"); then
    echo "no window frame in the tree read after the restart"
    bad=1
  elif ! awk -v f="$again" -v w="$3" -v h="$4" 'BEGIN { split(f, a, " "); d = a[3] - w; e = a[4] - h; exit !(d * d <= 1 && e * e <= 1) }'; then
    echo "after a restart the panel opened at ${again#* * } (w h), not at the remembered $3 $4"
    bad=1
  fi
  return "$bad"
}
PANEL_SIZE_W=380
PANEL_SIZE_H=460
# R-15, R-40 (`size`): the panel opened by the rig's click on Hyper; the size saved through the
# grip's own event, `resized` with `done` (7.2, kind 8: Swift's mouse-up, the one Rust saves on);
# the app stopped and started again on the same data folder (as `auto`'s restart is); the panel
# opened again, its frame read by the accessibility reader.
panel_opens_at_the_remembered_size() {
  local t=panel_opens_at_the_remembered_size why
  if why=$(panel_open); then
    panel_keep "$t-first"
    if ! panel_event 8 "{\"w\":$PANEL_SIZE_W,\"h\":$PANEL_SIZE_H,\"done\":true}"; then
      why="the grip's resized event (done) reached no panel"
    else
      sleep 1
      panel_close
      keep_keychain size
      stop
      if ! launch "$work/size/scenario.toml"; then
        why="the app did not start again on the size start's folder"
      elif why=$(panel_open); then
        panel_keep "$t-again"
        why=$(panel_size_verdict "$work/panel/$t-first.jsonl" "$work/panel/$t-again.jsonl" "$PANEL_SIZE_W" "$PANEL_SIZE_H")
      fi
    fi
  fi
  panel_close
  report "$t" "$why"
}

# #1235 (R-41): panel_room_verdict <tree> <file> <w> <h>: the panel, remembered <h> high, opened
# shorter for lack of room (<tree>); after the grip changed only its width to <w>, quick-panel.json
# (<file>) holds <w> by <h>. Says the fault.
panel_room_verdict() {
  local shown saved
  if ! shown=$(panel_window_frame "$1"); then echo "no window frame in the panel's tree"; return 1; fi
  if ! awk -v f="$shown" -v h="$4" 'BEGIN { split(f, a, " "); exit !(a[4] < h - 1) }'; then
    echo "the panel opened ${shown##* } high, so it was not short of room"
    return 1
  fi
  saved=$(jq -r '.quick_panel_size | "\(.w | round) \(.h | round)"' "$2" 2> /dev/null)
  if [ "$saved" != "$3 $4" ]; then echo "the size remembered is ${saved:-unread} (w h), not $3 $4"; return 1; fi
}
# (`size`, after the one above): a height no screen has is remembered; the panel opens as high as
# there is room for; the grip's own event then changes only the width.
panel_keeps_the_size_short_of_room() {
  local t=panel_keeps_the_size_short_of_room why shown file="$work/size/data/quick-panel.json"
  panel_close
  echo '{"quick_panel_size":{"w":420.0,"h":5000.0}}' > "$file"
  if why=$(panel_open); then
    panel_keep "$t"
    shown=$(panel_window_frame "$work/panel/$t.jsonl")
    if ! panel_event 8 "{\"w\":$PANEL_SIZE_W,\"h\":${shown##* },\"done\":true}"; then
      why="the grip's resized event (done) reached no panel"
    else
      sleep 1
      why=$(panel_room_verdict "$work/panel/$t.jsonl" "$file" "$PANEL_SIZE_W" 5000)
    fi
  fi
  panel_close
  report "$t" "$why"
}

# hyper_at: Hyper's place on screen, `x y` of the app's square window (panel_hidden_verdict's rule);
# fails when it is not on screen.
hyper_at() {
  rw list 2> /dev/null | awk -F'\t' -v pid="$pid" \
    '$2 == pid && $5 == 1 && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128 { print $6, $7; exit }' | grep .
}
# hyper_is_at <x y>: Hyper is there, within 1 pt.
hyper_is_at() { hyper_at | awk -v at="$1" '{ split(at, a, " "); d = $1 - a[1]; e = $2 - a[2]; exit !(d * d <= 1 && e * e <= 1) }'; }
# panel_update_verdict <saved x y> <Hyper after the update> <with 0> <again> <web sheet after the
# update> <web sheet with 0> <native panel with 0>: AC-16: Hyper stays where 0.3.4 left it in all
# three starts; the update draws no web sheet; with HYPERME_NATIVE_PANEL=0 the web sheet shows, and
# no native panel. Each place is `x y`, or empty when Hyper was not seen. Says each fault.
panel_update_verdict() {
  local bad=0 when at
  for when in "after the update" "with the web panel" "back on the native panel"; do
    case "$when" in after*) at=$2 ;; with*) at=$3 ;; *) at=$4 ;; esac
    if ! echo "$at" | awk -v s="$1" '{ split(s, a, " "); d = $1 - a[1]; e = $2 - a[2]; exit !(NF == 2 && d * d <= 1 && e * e <= 1) }'; then
      echo "$when Hyper is at '${at}', not at the saved '$1'"
      bad=1
    fi
  done
  if [ "$5" != false ]; then echo "the pill's page drew a web sheet after the update (${5:-unread})"; bad=1; fi
  if [ "$6" != true ]; then echo "HYPERME_NATIVE_PANEL=0 showed no web sheet (${6:-unread})"; bad=1; fi
  if [ "$7" != no ]; then echo "HYPERME_NATIVE_PANEL=0 showed the native panel too"; bad=1; fi
  return "$bad"
}
# AC-16 (R-17a; `update`): the data folder as 0.3.4 leaves it, Hyper's place in its file's format
# and no panel size (0.3.4 kept none), then the app started with nothing set, as an update starts
# it: Hyper where it was, the native panel at 420 by 520. The grip saves a size; a start on the web
# panel and one back on the native panel keep both. Hyper's saved row is where it rests here, so
# the panel has room.
panel_after_an_update_from_0_3_4() {
  # shellcheck disable=SC2034 # web_panel is read by scripts/rig-e2e.sh (launch)
  local t=panel_after_an_update_from_0_3_4 why="" web_panel="" folder="$work/update/data" file="$work/update/scenario.toml"
  local screens rest saved after="" back="" again="" drawn="" web="" native=no
  mkdir -p "$work/panel"
  until_n 30 hyper_at > /dev/null
  rest=$(hyper_at)
  screens=$(rw screens | paste -sd ';' -)
  saved="150 ${rest#* }"
  keep_keychain update
  stop
  rm -f "$folder/quick-panel.json"
  printf '{"%s":{"screen":0,"edge":"bottom","x":%s.0,"y":%s.0}}' "$screens" 150 "${rest#* }" > "$folder/bubble-place.json"
  if [ -z "$rest" ] || [ -z "$screens" ]; then
    why="Hyper or the screens could not be read before the update"
  elif ! launch "$file"; then
    why="the app did not start on 0.3.4's folder"
  else
    until_n 30 hyper_is_at "$saved"
    after=$(hyper_at)
    if why=$(panel_open); then
      panel_keep "$t-first"
      drawn=$(sheet_drawn)
      if ! panel_event 8 "{\"w\":$PANEL_SIZE_W,\"h\":$PANEL_SIZE_H,\"done\":true}"; then
        why="the grip's resized event (done) reached no panel"
      else
        sleep 1
        panel_close
        keep_keychain update
        stop
        web_panel=1
        if ! launch "$file"; then
          why="the app did not start with the web panel"
        else
          until_n 30 hyper_is_at "$saved"
          back=$(hyper_at)
          web_sheet_open
          web=$(sheet_drawn)
          sleep 1
          if panel_read; then native=yes; fi
          shot pill "$t-web"
          rig_post /rig/bubble-click > /dev/null
          until_n 5 web_sheet_gone
          keep_keychain update
          stop
          # shellcheck disable=SC2034 # as above
          web_panel=""
          if ! launch "$file"; then
            why="the app did not start again on the native panel"
          else
            until_n 30 hyper_is_at "$saved"
            again=$(hyper_at)
            if why=$(panel_open); then
              panel_keep "$t-again"
              why=$(
                panel_update_verdict "$saved" "$after" "$back" "$again" "$drawn" "$web" "$native"
                panel_size_verdict "$work/panel/$t-first.jsonl" "$work/panel/$t-again.jsonl" "$PANEL_SIZE_W" "$PANEL_SIZE_H"
              )
            fi
          fi
        fi
      fi
    fi
  fi
  panel_close
  report "$t" "$why"
}

# panel_holds_verdict <open> <lit> <card while open> <card after> <its words>: AC-10a (R-53): a
# card that rose on its own while the panel was open (the task's nudge) did not show, rang Hyper
# (the mark lit), and rose with its words once the panel closed. Says each fault.
panel_holds_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "the panel was not open when the nudge came"; bad=1; fi
  if [ "$2" != true ]; then echo "Hyper's mark was not lit while the nudge waited (${2:-unread})"; bad=1; fi
  if [ "$3" = card ]; then echo "a card showed while the panel was open"; bad=1; fi
  if [ "$4" != card ]; then echo "no card rose after the panel closed (pill_view: ${4:-nothing})"; bad=1; fi
  if [ "$5" != yes ]; then echo "the card that rose does not say '$CARD_TASK'"; bad=1; fi
  return "$bad"
}
# AC-10a (R-53; `cards`): the panel opened 40 s before the task's nudge and left open past it; the
# nudge's card is held (no card, the mark lit) and rises when the panel closes.
panel_holds_cards() {
  local t=panel_holds_cards why at now open=no lit card_open card_after words
  at=$(cat "$work/cards/nudge.at" 2> /dev/null)
  if [ -z "$at" ]; then
    report "$t" "no nudge time written for the start (cards/nudge.at)"
    return
  fi
  now=$(date +%s)
  if [ $((at - now)) -gt 40 ]; then sleep $((at - now - 40)); fi
  clear_pill
  real_gesture move 5 5
  if why=$(panel_open); then
    now=$(date +%s)
    if [ $((at - now)) -lt 10 ]; then
      why="the panel was open only $((at - now)) s before the nudge, too late to see it held"
    else
      sleep $((at - now + 15))
      panel_read && open=yes
      panel_keep "$t-open"
      lit=$(ring_lit)
      card_open=$(pill_view_now | jq -r '.ok.kind // "none"' 2> /dev/null)
      panel_close
      until_n 15 card_view
      card_after=$(pill_view_now | jq -r '.ok.kind // "none"' 2> /dev/null)
      words=$(page_has pill "$CARD_TASK" && echo yes || echo no)
      why=$(panel_holds_verdict "$open" "$lit" "$card_open" "$card_after" "$words")
    fi
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# Spec 1291 slice 1a: the task the rig's two routes are checked with.
CLOCK_TASK="Water the plants"
# rig_clock_verdict <moved> <early> <rose> <real s when read> <the nudge's real s>: the clock moved
# past a nudge raises its card, and not before; read before the real time came, else it proves
# nothing. Says each fault.
rig_clock_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "the rig did not move the clock"; bad=1; fi
  if [ "$2" != no ]; then echo "the nudge's card showed before the clock moved"; bad=1; fi
  if [ "$3" != yes ]; then echo "no card of '$CLOCK_TASK' within 10 s of the clock passing its nudge"; bad=1; fi
  if [ "$4" -ge "$5" ]; then echo "the nudge's real time came before the check ended, so the card proves nothing"; bad=1; fi
  return "$bad"
}
clock_card() { card_view && page_has pill "$CLOCK_TASK"; }
# `cards`, after panel_holds_cards: a task due on a whole minute 14 to 15 minutes from now, whose
# nudge is ten minutes before; a task added by the app's own command plans it. The clock moved 5 s
# past the nudge raises the card within 10 s, 4 to 5 minutes early.
the_rig_moves_the_clock() {
  local t=the_rig_moves_the_clock why due nudge moved=no early=no rose=no checked
  panel_close
  clear_pill
  due=$((($(date +%s) + 900) / 60 * 60))
  nudge=$((due - 600))
  why=$(sqlite3 "$data_dir/hyperme.sqlite3" ".timeout 5000" "INSERT INTO task (title, due_date, due_time, created_at, arrived_day)
    VALUES ('$CLOCK_TASK', '$(date -r "$due" +%F)', '$(date -r "$due" +%H:%M)', $(($(date +%s) * 1000)), '$(date +%F)')" 2>&1)
  if [ -z "$why" ]; then
    invoke plan tasks_add '{"title":"Buy oat milk"}'
    why=$(answer plan | jq -r 'if has("ok") then empty else "tasks_add: \(.)" end' 2>&1)
  fi
  if [ -z "$why" ]; then
    sleep 5
    clock_card && early=yes
    rig_post "/rig/clock/$(((nudge + 5) * 1000 - $(now_ms)))" | jq -e '.clock_ahead > 0' > /dev/null 2>&1 && moved=yes
    until_n 10 clock_card && rose=yes
    checked=$(date +%s)
    why=$(rig_clock_verdict "$moved" "$early" "$rose" "$checked" "$nudge")
  fi
  rig_post /rig/clock/0 > /dev/null
  clear_pill
  report "$t" "$why"
}
# rig_store_verdict <read while on> <write while on> <refused task stored> <read once off>: the
# task store fails for reads and writes, keeps nothing it refused, and works again. Says each fault.
rig_store_verdict() {
  local bad=0
  if [ "$1" != failed ]; then echo "Home read Today with the store failing (${1:-unread})"; bad=1; fi
  if [ "$2" != failed ]; then echo "a task was added with the store failing (${2:-unread})"; bad=1; fi
  if [ "$3" != no ]; then echo "the task refused is in the store"; bad=1; fi
  if [ "$4" != yes ]; then echo "Today did not come back with '$CLOCK_TASK' once the store worked again"; bad=1; fi
  return "$bad"
}
# how_it_ended <slot>: `worked` or `failed`, once that command answered.
how_it_ended() { answer "$1" | jq -r 'if has("ok") then "worked" elif has("err") then "failed" else empty end' 2> /dev/null; }
# `cards`, after the test above, whose task it reads.
the_rig_fails_the_task_store() {
  local t=the_rig_fails_the_task_store why="" read_on write_on stored=no back=no
  if ! rig_post /rig/task-store-fault/on | jq -e '.task_store_fails == true' > /dev/null 2>&1; then
    why="the rig did not make the task store fail"
  else
    invoke read_on home_today '{}'
    read_on=$(how_it_ended read_on)
    invoke write_on tasks_add '{"title":"Never stored"}'
    write_on=$(how_it_ended write_on)
    rig_post /rig/task-store-fault/off > /dev/null
    task_titled "Never stored" && stored=yes
    invoke read_off home_today '{}'
    answer read_off | jq -e --arg t "$CLOCK_TASK" '.ok | tostring | contains($t)' > /dev/null 2>&1 && back=yes
    why=$(rig_store_verdict "$read_on" "$write_on" "$stored" "$back")
  fi
  rig_post /rig/task-store-fault/off > /dev/null
  report "$t" "$why"
}

# --- Spec 1291 slice 1b: a to-do speaks ten minutes ahead, and at its time ----------------------
# The app's clock, in real seconds ahead of the Mac's; only ever forward (rig/clock.rs).
alert_ahead=0
# alert_now: the app's time, in whole seconds.
alert_now() { echo $((($(now_ms) + alert_ahead) / 1000)); }
# alert_go <s>: the app's clock reads that time; fails when the rig did not take it. The rig says only
# that the Mac woke, and the morning card needs an unlock too: past 6:00 of another day use new_day, or
# that card is due, does not come, and holds the to-dos' alerts for a minute (R-12).
alert_go() {
  local to=$(($1 * 1000 - $(now_ms)))
  if [ "$to" -lt "$alert_ahead" ]; then to=$alert_ahead; fi
  rig_post "/rig/clock/$to" | jq -e --argjson to "$to" '.clock_ahead == $to' > /dev/null 2>&1 || return 1
  alert_ahead=$to
}
# presence <event>: tells the app that, as macOS would (rig/clock.rs); the Mac itself is left alone.
presence() { rig_post "/rig/presence/$1" | jq -e --arg e "$1" '.presence == $e' > /dev/null 2>&1; }
# new_day <s>: that time, past 6:00 of another day, with the user back: the day's morning card shows, on
# a workday, and is put away.
new_day() {
  alert_go "$1"
  presence unlocked
  morning_away
}
morning_up() { page_has pill "Good morning"; }
morning_gone() { ! morning_up; }
# morning_away: the morning card, if one comes, is put away. Nothing else is: an alert that is up stays.
morning_away() {
  if until_n 10 morning_up; then
    clear_pill
    until_n 5 morning_gone
  fi
}
# alert_begin: nothing on the screen, and neither the day's turn (4:00) nor its morning card (from
# 6:00) inside the hour and a half these tests move the clock: the clock passes both first when they
# would be.
alert_begin() {
  local now left hour minute
  panel_close
  # Somebody at an open Mac, whatever the test before left or the runner's own screen says.
  presence pointer && presence displays-on && presence unlocked
  now=$(alert_now)
  # Seconds until the next 6:00, from the local hour and minute. Read apart: the self-tests also
  # run on Linux, whose date reads -r as a file and prints nothing.
  hour=$(date -r "$now" +%H 2> /dev/null)
  minute=$(date -r "$now" +%M 2> /dev/null)
  left=$((((360 - 10#${hour:-0} * 60 - 10#${minute:-0} + 1440) % 1440) * 60))
  if [ "$left" -lt 13200 ]; then new_day $((now + left + 60)); fi
  clear_pill
}
# alert_due <minutes>: the app's time that many minutes from now, on the next whole minute.
alert_due() { echo $((($(alert_now) / 60 + $1 + 1) * 60)); }
# alert_task <title> <due s>: a to-do due then, put in the store and planned by the app's own
# rename of it. Prints why not.
alert_task() {
  sqlite3 "$data_dir/hyperme.sqlite3" ".timeout 5000" "INSERT INTO task (title, due_date, due_time, created_at, arrived_day)
    VALUES ('$1', '$(date -r "$2" +%F)', '$(date -r "$2" +%H:%M)', $(now_ms), '$(date -r "$(alert_now)" +%F)')" 2>&1
  invoke plan tasks_act "{\"id\":$(task_id "$1"),\"action\":\"rename\",\"value\":\"$1\"}"
  answer plan | jq -r 'if has("ok") then empty else "tasks_act: \(.)" end' 2>&1
}
# no_todos: the to-dos of the tests before are dropped, so that no alert of theirs joins this one's.
# Home is closed first: an open one would keep the old list (#1628).
no_todos() {
  local id
  gone_home
  for id in $(task_db "SELECT id FROM task WHERE status = 'open'"); do task_act "$id" drop; done
}
# alerts_of <title>: the moments the app keeps of that to-do and how each stands, and what the pill
# shows, for a test that saw nothing.
alerts_of() {
  echo "$1: $(task_db "SELECT key || ' ' || state FROM alert WHERE key LIKE 'task:$(task_id "$1"):%'" | tr '\n' ',') the pill: $(pill_view_now | jq -c '.ok | {kind, step: .command?.step?}' 2> /dev/null)"
}
alert_up() { card_view && page_has pill "$1"; }
# alert_down <title>: what the pill shows was read, and it is not that card.
alert_down() {
  pill_view_now | jq -e 'has("ok")' > /dev/null 2>&1 || return 1
  ! card_view || [ "$(js pill "return document.body.innerText.includes($(jq -n --arg t "$1" '$t'))")" = false ]
}
# alert_at <s> <title>: moves the clock there and leaves in `saw` the words of that to-do's card,
# up within 10 s, or `nothing`.
alert_at() {
  if ! alert_go "$1"; then
    saw="the clock did not move"
  elif until_n 10 alert_up "$2"; then
    saw=$(pill_text | tr '\n' ' ')
  else
    saw=nothing
  fi
}
# alert_verdict (<when> <words, or nothing> <what showed>)...: each moment showed its card with
# those words, or nothing. Says each fault.
alert_verdict() {
  local bad=0
  while [ $# -ge 3 ]; do
    if [ "$2" = nothing ]; then
      if [ "$3" != nothing ]; then echo "$1: '$3', not nothing"; bad=1; fi
    else
      case "$3" in *"$2"*) ;; *) echo "$1: '${3:-unread}', not a card saying '$2'"; bad=1 ;; esac
    fi
    shift 3
  done
  return "$bad"
}
# AC-1 (R-1, R-2), on one line of time: three to-dos due two minutes apart, so each has its own
# answer to the first card. One is left alone until its minute on screen ends, and speaks again at
# its time; one gets its button and one Close, the commands ↵ and Esc run, and are silent then.
todo_alerts_ahead_and_on_time() {
  local t=todo_alerts_ahead_and_on_time why a b c early ahead gone=no pressed later again b_then c_then after saw
  alert_begin
  no_todos
  a=$(alert_due 20)
  b=$((a + 120))
  c=$((a + 240))
  why=$(alert_task "Send the numbers" "$a" && alert_task "Order the cake" "$b" && alert_task "Return the keys" "$c")
  if [ -z "$why" ]; then
    alert_at $((a - 660)) "Send the numbers"; early=$saw
    alert_at $((a - 598)) "Send the numbers"; ahead=$saw
    until_n 75 alert_down "Send the numbers" && gone=yes
    alert_at $((b - 598)) "Order the cake"; pressed=$saw
    invoke act_card card_action '{}'
    answer act_card > /dev/null
    alert_at $((c - 598)) "Return the keys"; later=$saw
    [ "$later" != nothing ] || say "#   $(alerts_of "Return the keys")"
    clear_pill
    alert_at $((a + 2)) "Send the numbers"; again=$saw
    clear_pill
    alert_at $((b + 2)) "Order the cake"; b_then=$saw
    alert_at $((c + 2)) "Return the keys"; c_then=$saw
    alert_at $((a + 1200)) "Send the numbers"; after=$saw
    why=$(alert_verdict \
      "11 minutes before" nothing "$early" \
      "10 minutes before" "Due at $(date -r "$a" +%H:%M) · in 10 min" "$ahead" \
      "left alone for its minute" yes "$gone" \
      "the second to-do, 10 minutes before" "Order the cake" "$pressed" \
      "the third to-do, 10 minutes before" "Return the keys" "$later" \
      "at its time, left alone before" "Due at $(date -r "$a" +%H:%M) · now" "$again" \
      "at its time, its button pressed before" nothing "$b_then" \
      "at its time, put away with Close before" nothing "$c_then" \
      "20 minutes after" nothing "$after")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-2 (R-14): a to-do set when less than ten minutes are left says nothing at once, and speaks
# at its time.
todo_set_late_alerts_on_time() {
  local t=todo_set_late_alerts_on_time why due at_once at_time saw
  alert_begin
  due=$(alert_due 5)
  why=$(alert_task "Call the garage" "$due")
  if [ -z "$why" ]; then
    alert_at "$(alert_now)" "Call the garage"; at_once=$saw
    alert_at $((due + 2)) "Call the garage"; at_time=$saw
    why=$(alert_verdict \
      "just set, 5 minutes before" nothing "$at_once" \
      "at its time" "Due at $(date -r "$due" +%H:%M) · now" "$at_time")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-5 (R-16): a to-do ticked with its card up takes the card with it, and is silent at its time.
closed_todo_takes_its_alert() {
  local t=closed_todo_takes_its_alert why due up gone=no at_time saw
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "Print the tickets" "$due")
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Print the tickets"; up=$saw
    task_act "$(task_id "Print the tickets")" "done"
    until_n 5 alert_down "Print the tickets" && gone=yes
    alert_at $((due + 2)) "Print the tickets"; at_time=$saw
    why=$(alert_verdict \
      "10 minutes before" "Print the tickets" "$up" \
      "ticked: its card gone within 5 s" yes "$gone" \
      "at its time" nothing "$at_time")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-5 (section 5): planned, and then the task store fails: the card still rises with the to-do's
# title and time, and Diagnostics has the line.
alert_without_the_store() {
  local t=alert_without_the_store why due up line=no saw
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "Book the ferry" "$due")
  if [ -z "$why" ]; then
    # The app has read the plan, not only the store: it keeps the title in memory.
    alert_at $((due - 660)) "Book the ferry"
    if ! rig_post /rig/task-store-fault/on | jq -e '.task_store_fails == true' > /dev/null 2>&1; then
      why="the rig did not make the task store fail"
    else
      alert_at $((due - 598)) "Book the ferry"; up=$saw
      invoke diagnostics diagnostics_view '{}'
      answer diagnostics | jq -e '.ok.warnings | any(contains("alerts: planned from memory"))' > /dev/null 2>&1 && line=yes
      why=$(alert_verdict \
        "10 minutes before, its title" "Book the ferry" "$up" \
        "10 minutes before, its time" "Due at $(date -r "$due" +%H:%M) · in 10 min" "$up" \
        "the line in Diagnostics" yes "$line")
    fi
  fi
  rig_post /rig/task-store-fault/off > /dev/null
  clear_pill
  report "$t" "$why"
}
# alert_reads <title>: the alert's words now, or `nothing`.
alert_reads() { if until_n 10 alert_up "$1"; then pill_text | tr '\n' ' '; else echo nothing; fi; }
# AC-6 (R-11), the machine half of the lid: three to-dos come due with the screen locked, their two
# moments each. Nothing shows until the unlock; then one alert names them, once, and is gone after
# its minute. Another lock and unlock bring nothing back.
missed_alerts_come_back_as_one() {
  local t=missed_alerts_come_back_as_one why a locked back gone=no again lit saw
  alert_begin
  a=$(alert_due 12)
  why=$(alert_task "Pay the rent" "$a" && alert_task "Feed the cat" $((a + 60)) && alert_task "Buy the bread" $((a + 120)))
  if [ -z "$why" ] && ! presence locked; then why="the rig did not take the lock"; fi
  if [ -z "$why" ]; then
    alert_at $((a - 590)) "Pay the rent"
    alert_at $((a + 200)) "Pay the rent"; locked=$saw
    lit=$(ring_lit)
    presence unlocked
    back=$(alert_reads "Pay the rent")
    until_n 75 alert_down "Pay the rent" && gone=yes
    presence locked
    presence unlocked
    again=$(alert_reads "Pay the rent")
    why=$(alert_verdict \
      "locked, past all three" nothing "$locked" \
      "Hyper's mark then" true "$lit" \
      "on the unlock, one alert" "While you were away" "$back" \
      "on the unlock, the first by its time" "Pay the rent $(date -r "$a" +%H:%M)" "$back" \
      "on the unlock, the second" "Feed the cat" "$back" \
      "on the unlock, the third" "and 1 more" "$back" \
      "gone after its minute" yes "$gone" \
      "locked and unlocked again" nothing "$again")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-6 (R-4, R-11): a to-do put off, with no due time, whose reminder comes with the screen locked
# speaks on the unlock; with the screen open, one speaks when it comes. The row is written as Remind
# me later writes it; put_off_comes_back_once goes through its button.
a_missed_reminder_comes_back() {
  local t=a_missed_reminder_comes_back why at locked back open saw
  alert_begin
  at=$(alert_due 3)
  why=$(alert_put_off "Call the plumber" "$at" && alert_put_off "Water the ferns" $((at + 300)))
  if [ -z "$why" ] && ! presence locked; then why="the rig did not take the lock"; fi
  if [ -z "$why" ]; then
    alert_at $((at + 60)) "Call the plumber"; locked=$saw
    presence unlocked
    back=$(alert_reads "Call the plumber")
    clear_pill
    alert_at $((at + 302)) "Water the ferns"; open=$saw
    why=$(alert_verdict \
      "locked, past the reminder" nothing "$locked" \
      "on the unlock" "Back now" "$back" \
      "the second, with the screen open" "Back now" "$open")
  fi
  clear_pill
  report "$t" "$why"
}
# alert_put_off <title> <s>: a to-do that comes back then, put in the store and planned by the app's
# own rename of it. Prints why not.
alert_put_off() {
  sqlite3 "$data_dir/hyperme.sqlite3" ".timeout 5000" "INSERT INTO task (title, remind_at, created_at, arrived_day)
    VALUES ('$1', $(($2 * 1000)), $(now_ms), '$(date -r "$(alert_now)" +%F)')" 2>&1
  invoke plan tasks_act "{\"id\":$(task_id "$1"),\"action\":\"rename\",\"value\":\"$1\"}"
  answer plan | jq -r 'if has("ok") then empty else "tasks_act: \(.)" end' 2>&1
}
# AC-7 (R-13): with nobody at the Mac the alert is up well past its minute; it goes a minute after
# the first touch, not before.
alert_waits_for_someone() {
  local t=alert_waits_for_someone why due up waits soon gone=no saw
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "Sign the lease" "$due")
  if [ -z "$why" ] && ! presence nobody; then why="the rig did not empty the room"; fi
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Sign the lease"; up=$saw
    sleep 80
    waits=$(alert_reads "Sign the lease")
    presence pointer
    sleep 40
    soon=$(alert_reads "Sign the lease")
    until_n 45 alert_down "Sign the lease" && gone=yes
    why=$(alert_verdict \
      "10 minutes before, nobody there" "Sign the lease" "$up" \
      "80 s later, still nobody" "Sign the lease" "$waits" \
      "40 s after someone came" "Sign the lease" "$soon" \
      "85 s after someone came: gone" yes "$gone")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-11 (R-6): two to-dos come with the quick panel open: the mark and no card; then one alert with
# both once it closes, and one press of Close answers both.
everything_held_rises_as_one() {
  local t=everything_held_rises_as_one why due open lit both later saw shut=no
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "Book the dentist" "$due" && alert_task "Post the parcel" $((due + 60)))
  [ -n "$why" ] || why=$(panel_open)
  if [ -z "$why" ]; then
    alert_go $((due - 530))
    sleep 5
    # The native panel is no view of the pill's (R-14b of spec 391), so the pill says none.
    open=$(pill_view_now | jq -r '.ok.kind // "none"' 2> /dev/null)
    panel_read && shut=open
    lit=$(ring_lit)
    panel_close
    both=$(alert_reads "Book the dentist")
    clear_pill
    alert_at $((due + 62)) "Post the parcel"; later=$saw
    why=$(alert_verdict \
      "the panel" open "$shut" \
      "the panel open: what the pill shows" none "$open" \
      "the panel open: Hyper's mark" true "$lit" \
      "the panel closed: one alert" "2 to-dos" "$both" \
      "the panel closed: the second in it" "Post the parcel" "$both" \
      "both answered: at their times" nothing "$later")
  fi
  clear_panel
  report "$t" "$why"
}
# AC-11 (R-9): an alert up for 35 s when the screen locks is back on the unlock for what is left of
# its minute, not for another whole one.
alert_time_adds_up() {
  local t=alert_time_adds_up why due up cut=no back gone=no saw
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "Fix the gate" "$due")
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Fix the gate"; up=$saw
    sleep 35
    presence locked
    until_n 5 alert_down "Fix the gate" && cut=yes
    presence unlocked
    back=$(alert_reads "Fix the gate")
    until_n 40 alert_down "Fix the gate" && gone=yes
    why=$(alert_verdict \
      "10 minutes before" "Fix the gate" "$up" \
      "locked: its card gone" yes "$cut" \
      "on the unlock" "Fix the gate" "$back" \
      "40 s after the unlock: gone" yes "$gone")
  fi
  clear_pill
  report "$t" "$why"
}
# --- Spec 1291 slice 2c-ii: meetings, keys, the morning card, and a card that gives way ------------
# says <text> <words>: whether an alert's text, as alert_at and alert_reads give it, has those words:
# yes, no, or `no card`.
says() {
  case "$1" in
    "" | nothing | null | "the clock did not move") echo "no card" ;;
    *"$2"*) echo yes ;;
    *) echo no ;;
  esac
}
# What a card that holds no keys says (Card.svelte). No key is held in this run (`HYPERME_DEV_KEYS`),
# so one that would hold them says something else; the real ↵ is the live job's.
CLICK_ONLY="Click to confirm"
# times_in <text> <words>: how many times the text has them.
times_in() { printf '%s\n' "$1" | awk -v w="$2" '{ n += gsub(w, "") } END { print n + 0 }'; }
# listed_before <text> <first> <second>: yes when both are there and the first comes first.
listed_before() {
  case "$1" in *"$2"*"$3"*) echo yes ;; *) echo no ;; esac
}
# alert_meeting <title> <start s> [<reminder, minutes before>]: a meeting of half an hour with a
# link, in the calendar's cache of an invented account, and planned by the wake a move of the clock
# sends. Prints why not.
alert_meeting() {
  local id=${1// /-}
  sqlite3 "$data_dir/hyperme.sqlite3" ".timeout 5000" "INSERT INTO events (account, id, title, starts_at, ends_at, url, status, popups)
    VALUES ('google:alerts', '$id', '$1', $2, $(($2 + 1800)), '$(meeting_link "$1")', 'confirmed', '${3:-}')" 2>&1
  alert_go "$(alert_now)"
  # shellcheck disable=SC2329 # called through until_n
  meeting_planned() { [ -n "$(task_db "SELECT key FROM alert WHERE key LIKE 'meeting:%:join:google:alerts:$id'")" ]; }
  until_n 10 meeting_planned || echo "no alert planned for the meeting '$1'"
}
meeting_link() { echo "https://meet.example.com/${1// /-}"; }
# links_opened <title>: how many times that meeting's link was opened.
links_opened() { rig_opened | grep -cFx "$(meeting_link "$1")"; }
joined_once() { [ "$(links_opened "$1")" = 1 ]; }
# press_card: the card's main button, the command a click runs.
press_card() { invoke act_card card_action '{}'; answer act_card > /dev/null; }
# card_return <keep|send>: remembers the card on screen, or presses ↵ for the one remembered.
card_return() { rig_post "/rig/card-return/$1" | jq -e --arg w "$1" '.card_return == $w' > /dev/null 2>&1; }
# untouched <s>: the card on screen was last touched that much longer ago.
untouched() { rig_post "/rig/untouched/$1" | jq -e --argjson s "$1" '.untouched == $s' > /dev/null 2>&1; }
# up_now <words>: the pill's words when they hold those, or `nothing`, read once.
up_now() { if alert_up "$1"; then pill_text | tr '\n' ' '; else echo nothing; fi; }

# AC-6 (R-7, R-8, R-10): two to-dos, a meeting that runs and one that starts in a minute, all come
# with the screen locked. The button joins the one that starts; the other three stay, and it is then
# the running one's; Close, which Esc runs, ends the alert. Later on such an alert: later_on_several.
a_mixed_alert() {
  local t=a_mixed_alert why start all rest left first second gone=no after saw
  alert_begin
  no_todos
  start=$(alert_due 15)
  why=$(alert_put_off "Call Ana" $((start - 300)) && alert_put_off "Send budget" $((start - 240)) \
    && alert_meeting "Old sync" $((start - 600)) && alert_meeting "Planning" "$start")
  if [ -z "$why" ] && ! presence locked; then why="the rig did not take the lock"; fi
  if [ -z "$why" ]; then
    alert_go $((start - 55))
    presence unlocked
    all=$(alert_reads "Planning")
    press_card
    until_n 5 joined_once "Planning"
    first="$(links_opened "Planning") $(links_opened "Old sync")"
    until_n 10 alert_down "Planning"
    rest=$(alert_reads "Old sync")
    press_card
    until_n 5 joined_once "Old sync"
    second="$(links_opened "Planning") $(links_opened "Old sync")"
    until_n 10 alert_down "Old sync"
    left=$(alert_reads "Send budget")
    clear_pill
    until_n 5 alert_down "Call Ana" && gone=yes
    alert_at $((start + 30)) "Call Ana"; after=$saw
    why=$(alert_verdict \
        "on the unlock" "Planning in 1 min" "$all" \
        "on the unlock, the others" "Also: Old sync" "$all" \
        "on the unlock, how many more" "and 1 more" "$all" \
        "on the unlock, its button" "Join" "$all" \
        "Planning joined" "Old sync started at" "$rest" \
        "Planning joined, the to-dos" "Call Ana" "$rest" \
        "both joined" "Send budget" "$left" \
        "both joined, its button" "Open Today" "$left" \
        "after Close" nothing "$after"
      state_verdict "links opened by the first press" "1 0" "$first" \
        "links opened by the second" "1 1" "$second" \
        "Close ends it" yes "$gone")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-8 (R-6, R-8, R-9): a to-do due and a reminder rise together 30 s before the due time; at that
# time the to-do is still named once; each goes when its own minute has passed. Three reminders 20 s
# apart are one alert. Two meetings at one time are both named and the button is Today's; one at its
# time to join beside another's 30-minute reminder has Join.
alerts_at_once() {
  local t=alerts_at_once why due rose at_due one=no other three same beside opened last saw
  alert_begin
  due=$(alert_due 15)
  why=$(alert_task "Ring Ana" "$due" && alert_put_off "Check budget" $((due - 60)))
  if [ -z "$why" ] && ! presence locked; then why="the rig did not take the lock"; fi
  if [ -z "$why" ]; then
    alert_go $((due - 30))
    presence unlocked
    rose=$(alert_reads "Ring Ana")
    sleep 32
    at_due=$(alert_reads "Ring Ana")
    # A minute after the two rose the reminder goes, and the to-do has half of its own left.
    until_n 45 alert_down "Check budget" && one=yes
    other=$(up_now "Ring Ana")
    until_n 45 alert_down "Ring Ana" || one="Ana still up"
    why=$(alert_put_off "Buy bread" $((due + 300)) && alert_put_off "Feed cat" $((due + 320)) \
      && alert_put_off "Pay rent" $((due + 340)))
  fi
  if [ -z "$why" ]; then
    alert_at $((due + 301)) "Buy bread"
    alert_at $((due + 321)) "Feed cat"
    alert_at $((due + 341)) "3 to-dos"; three=$saw
    clear_pill
    why=$(alert_meeting "Design" $((due + 900)) && alert_meeting "Hiring" $((due + 900)) \
      && alert_meeting "Retro" $((due + 1800)) && alert_meeting "Offsite" $((due + 3480)) 30)
  fi
  if [ -z "$why" ]; then
    alert_at $((due + 782)) "Design"; same=$saw
    clear_pill
    alert_at $((due + 1682)) "Retro"; beside=$saw
    press_card
    until_n 5 joined_once "Retro"
    opened="$(links_opened "Retro") $(links_opened "Offsite")"
    # Offsite's own time to join is answered here, or it would rise in a later test.
    clear_pill
    alert_at $((due + 3362)) "Offsite in 2 min"; last=$saw
    clear_pill
    why=$(alert_verdict \
        "30 s before the due time" "Check budget" "$rose" \
        "30 s before the due time, one alert" "While you were away" "$rose" \
        "at the due time" "Check budget" "$at_due" \
        "the reminder gone, the to-do" "Ring Ana" "$other" \
        "three 20 s apart" "and 1 more" "$three" \
        "two meetings at once" "Hiring" "$same" \
        "two meetings at once, the button" "Open Today" "$same" \
        "a join beside a reminder" "Also: Offsite" "$beside" \
        "a join beside a reminder, the button" "Join" "$beside" \
        "the other's own time to join" "Offsite in 2 min" "$last"
      state_verdict "Ana named at the due time" 1 "$(times_in "$at_due" "Ring Ana")" \
        "the reminder gone after its minute, the to-do later" yes "$one" \
        "two meetings at once: a Join" no "$(says "$same" "Join")" \
        "links opened" "1 0" "$opened")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-8 (R-9): ↵ pressed for a to-do's alert as a meeting takes it over opens no meeting and answers
# nothing; pressed again for what is there now, it joins; and a second press of that one, late, leaves
# the to-do.
a_joining_moment_takes_no_old_press() {
  local t=a_joining_moment_takes_no_old_press why start first took old still new left late saw
  alert_begin
  start=$(alert_due 10)
  why=$(alert_put_off "Water ferns" $((start - 180)) && alert_meeting "Demo" "$start")
  if [ -z "$why" ]; then
    alert_at $((start - 178)) "Water ferns"; first=$saw
    # Its keys are asked for just after it shows.
    sleep 1
    card_return keep || why="the rig kept no card"
    alert_at $((start - 118)) "Demo"; took=$saw
    sleep 1
    card_return send || why="${why:-the rig sent no key}"
    sleep 2
    old=$(links_opened "Demo")
    still=$(up_now "Demo")
    card_return keep && card_return send
    until_n 5 joined_once "Demo"
    new=$(links_opened "Demo")
    until_n 10 alert_down "Demo"
    left=$(alert_reads "Water ferns")
    sleep 1
    card_return send
    sleep 2
    late=$(up_now "Water ferns")
    [ -n "$why" ] || why=$(alert_verdict \
        "the to-do's alert" "Open Today" "$first" \
        "the meeting joins it" "Join" "$took" \
        "after the old press" "Demo" "$still" \
        "joined" "Water ferns" "$left" \
        "after the late second press" "Water ferns" "$late"
      state_verdict "links opened by the old press" 0 "$old" "by the new one" 1 "$new")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-7 (R-13): an alert that rose with nobody there holds no keys; when the first thing touched is a
# key it holds none until it goes, whatever joins it. When it is the pointer, it takes its keys.
alert_answers_the_first_key() {
  local t=alert_answers_the_first_key why at alone keyed joined pointed saw
  alert_begin
  at=$(alert_due 5)
  why=$(alert_put_off "Sign lease" "$at" && alert_put_off "Post parcel" $((at + 120)) && alert_put_off "Order cake" $((at + 600)))
  if [ -z "$why" ] && ! presence nobody; then why="the rig did not empty the room"; fi
  if [ -z "$why" ]; then
    alert_at $((at + 2)) "Sign lease"; alone=$saw
    presence key
    # The room is looked at every 10 s.
    sleep 15
    keyed=$(up_now "Sign lease")
    alert_at $((at + 122)) "Post parcel"; joined=$saw
    clear_pill
    presence nobody
    alert_at $((at + 602)) "Order cake"
    presence pointer
    sleep 15
    pointed=$(up_now "Order cake")
    why=$(alert_verdict "the second to-do joins" "2 to-dos" "$joined"
      state_verdict "nobody there: no keys" yes "$(says "$alone" "$CLICK_ONLY")" \
        "a key came first: no keys" yes "$(says "$keyed" "$CLICK_ONLY")" \
        "a to-do joined it: no keys" yes "$(says "$joined" "$CLICK_ONLY")" \
        "the pointer came first: no keys" no "$(says "$pointed" "$CLICK_ONLY")")
  fi
  presence pointer
  clear_pill
  report "$t" "$why"
}
# AC-35 (R-13): a meeting's time to join comes during a dictation: its words are pasted, then the
# alert rises and holds no keys; nor does one that rises within 30 s. One that rises 40 s after holds
# them, until a dictation starts with it up.
keys_after_a_dictation() {
  local t=keys_after_a_dictation why start before pasted during soon late again saw
  alert_begin
  start=$(alert_due 5)
  why=$(alert_meeting "Interview" "$start" && alert_put_off "Clean lens" "$start" && alert_put_off "Hang lamp" $((start + 600)))
  before=$(insert_times | grep -c .)
  if [ -z "$why" ]; then
    # It comes 1 s into the press, which holds the key for 1.6 s.
    alert_go $((start - 121))
    key_pressed || why="the rig sent no press"
  fi
  if [ -z "$why" ]; then
    # What the dictation itself shows goes first.
    until_n 45 alert_up "Interview"
    during=$(up_now "Interview")
    until_n 10 inserts_kept $((before + 1))
    pasted=$(insert_verdict $((before + 1)))
    clear_pill
    alert_at $((start + 2)) "Clean lens"; soon=$saw
    clear_pill
    sleep 40
    alert_at $((start + 602)) "Hang lamp"; late=$saw
    key_pressed
    until_n 20 inserts_kept $((before + 2))
    until_n 10 not_busy
    again=$(alert_reads "Hang lamp")
    why=$(alert_verdict "the dictation over" "Join" "$during"
      state_verdict "the dictation" "" "$pasted" \
        "its time came during a dictation: no keys" yes "$(says "$during" "$CLICK_ONLY")" \
        "up soon after it: no keys" yes "$(says "$soon" "$CLICK_ONLY")" \
        "up 40 s after it: no keys" no "$(says "$late" "$CLICK_ONLY")" \
        "a dictation with it up: no keys" yes "$(says "$again" "$CLICK_ONLY")")
  fi
  clear_pill
  report "$t" "$why"
}
# R-11 (AC-6): HyperMe is stopped with an alert on screen. Opened again, it is up again: nobody had
# answered it. Answered, it is not up after another start.
an_alert_outlives_a_restart() {
  local t=an_alert_outlives_a_restart why at up back quiet saw
  remind_begin
  # Far enough for a start and its morning card to pass before it.
  at=$(alert_due 10)
  why=$(alert_put_off "Renew visa" "$at")
  if [ -z "$why" ]; then
    alert_at $((at + 2)) "Renew visa"; up=$saw
    if ! alert_restart "$at" 60; then
      why="the app did not start again"
    else
      # The reminder's own words: a morning card names the to-do too.
      back=$(alert_reads "Back now")
      clear_pill
      if ! alert_restart "$at" 120; then
        why="the app did not start a second time"
      else
        quiet=$(alert_reads "Back now")
        why=$(alert_verdict "when it comes" "Back now" "$up" \
          "started again" "Renew visa" "$back" \
          "answered, and started again" nothing "$quiet")
      fi
    fi
  fi
  clear_pill
  report "$t" "$why"
}
# alert_restart <reminder s> <after s>: the app stopped and started again in the `cards` start, its
# clock that long after a reminder's time. The new copy is back on the Mac's own day, whose morning card
# may come again, since the last one ran on another day; and the reminder's day may bring its own. Both
# are put away before the reminder's time, so neither is its alert (R-12) nor holds it back.
alert_restart() {
  keep_keychain cards
  stop
  # The new copy's clock is the Mac's.
  alert_ahead=0
  launch "$work/cards/scenario.toml" || return 1
  # It read the runner's real screen as it opened.
  presence displays-on && presence unlocked
  morning_away
  new_day $(($1 - 60))
  alert_go $(($1 + $2))
}
# next_workday <s> <HH:MM>: that hour of the first Monday to Friday after the day of <s>, in seconds.
next_workday() {
  local n at
  for n in 1 2 3; do
    at=$(date -r $(($1 + n * 86400)) +%F 2> /dev/null)
    [ "$(date -r $(($1 + n * 86400)) +%u 2> /dev/null || echo 1)" -gt 5 ] || break
  done
  date -j -f "%F %H:%M:%S" "$at $2:00" +%s 2> /dev/null
}
morning_text() { js pill 'return document.body.innerText'; }
# AC-9 (R-12): back at 9:20 with the card due, it shows, first the to-dos whose reminder and due time
# passed, and no alert names them. A meeting takes its place with Join, and the card is back after it;
# it goes when its to-dos have had their minute, and they alert no more. The next day's card, at 8:00,
# says nothing of a 9:00 reminder, which alerts at its hour.
morning_card_counts_as_the_alert() {
  local t=morning_card_counts_as_the_alert why day next card join back=no gone=no quiet early nine saw
  remind_begin
  day=$(next_workday "$(alert_now)" 09:20)
  is_number "$day" || day=0
  next=$(next_workday "$day" 08:00)
  is_number "$next" || next=0
  why=$([ "$next" -gt 0 ] || echo "no next workday read"
    remind_add "Tidy shelf"; remind_add "Sort mail"
    alert_put_off "Water palm" $((day - 1200)); alert_task "File receipt" $((day - 3000))
    alert_put_off "Ring bank" $((next + 3600)))
  if [ -z "$why" ] && ! presence locked; then why="the rig did not take the lock"; fi
  if [ -z "$why" ]; then
    alert_go "$day"
    why=$(alert_meeting "Standup" $((day + 240)))
    presence unlocked
    until_n 10 morning_up
    card=$(morning_text)
    shot pill "$t"
    # The morning card names the meeting too: only the alert counts its minutes.
    alert_at $((day + 122)) "Standup in 2 min"; join=$saw
    press_card
    until_n 10 morning_up && back=yes
    until_n 75 morning_gone && gone=yes
    quiet=$(alert_reads "Water palm")
    presence locked
    alert_go "$next"
    presence unlocked
    until_n 10 morning_up
    early=$(morning_text)
    clear_pill
    alert_at $((next + 3602)) "Ring bank"; nine=$saw
    [ -n "$why" ] || why=$(alert_verdict \
        "at 9:20" "Good morning" "$card" \
        "two minutes before the meeting" "Standup in 2 min" "$join" \
        "two minutes before the meeting, the button" "Join" "$join" \
        "after the card" nothing "$quiet" \
        "at 8:00 the next day" "Good morning" "$early" \
        "at 9:00 the next day" "Back now" "$nine"
      state_verdict "the reminder missed, first" yes "$(listed_before "$card" "Water palm" "Tidy shelf")" \
        "the due time missed, first" yes "$(listed_before "$card" "File receipt" "Tidy shelf")" \
        "the meeting joined" 1 "$(links_opened "Standup")" \
        "the card back after it" yes "$back" \
        "the card gone after its minute" yes "$gone" \
        "at 8:00, the 9:00 reminder" no "$(says "$early" "Ring bank")")
  fi
  clear_pill
  report "$t" "$why"
}
# The same slice's `giveway` start: a Gmail account to draft with, no calendar, and words selected, so a
# press that says "make this shorter" shows the edit's words on a card (rig.rs, `selection`).
edit_shown() { page_has pill "Edited text" && page_has pill "$draft_words"; }
# AC-11 (R-6): an edit's text touched less than two minutes ago keeps its place from a meeting; left
# alone for two it gives it, also when a lock cut that alert short, and is back unchanged after it, with
# no keys. An answer to a question
# keeps its place however long ago it was touched, and the meeting comes after it.
an_alert_never_covers_an_answer() {
  local t=an_alert_never_covers_an_answer why start fresh kept passed cut=no again back=no text answer_up=no over after saw
  # The account's mail brings the morning card at start.
  if until_n 10 morning_up; then clear_pill; fi
  # A pointer that rests on the card touches it.
  real_gesture move 5 5
  alert_begin
  start=$(alert_due 5)
  why=$(alert_meeting "Team sync" "$start" && alert_meeting "Handover" $((start + 900)))
  if [ -z "$why" ] && ! key_pressed; then why="the rig sent no press"; fi
  if [ -z "$why" ] && ! until_n 30 edit_shown; then why="no edited text on a card: $(pill_text)"; fi
  if [ -z "$why" ]; then
    untouched 60 || why="the rig did not age the touch"
    alert_at $((start - 118)) "Team sync"; fresh=$saw
    kept=$(edit_shown && echo yes || echo no)
    untouched 60
    passed=$(alert_reads "Team sync")
    # Cut short, it is back at once: the text under it was touched no later than before (R-9, R-11).
    presence locked
    until_n 5 alert_down "Team sync" && cut=yes
    presence unlocked
    again=$(alert_reads "Team sync")
    press_card
    until_n 10 edit_shown && back=yes
    # Its hint is told just after it shows.
    sleep 1
    text=$(pill_text | tr '\n' ' ')
    clear_pill
    invoke day sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer day > /dev/null
    until_n 20 card_view && answer_up=yes
    untouched 130
    alert_at $((start + 782)) "Handover"; over=$saw
    clear_pill
    after=$(alert_reads "Handover")
    [ -n "$why" ] || why=$(alert_verdict \
        "touched a minute ago" nothing "$fresh" \
        "left alone for two" "Join" "$passed" \
        "after a lock" "Join" "$again" \
        "over an answer" nothing "$over" \
        "the answer put away" "Join" "$after"
      state_verdict "touched a minute ago: the text" yes "$kept" \
        "locked: the alert gone" yes "$cut" \
        "the meeting joined: the text back" yes "$back" \
        "the text back: no keys" yes "$(says "$text" "$CLICK_ONLY")" \
        "an answer on screen" yes "$answer_up")
  fi
  clear_pill
  report "$t" "$why"
}
# form_text: the words in a Draft's Edit form; empty with none open.
form_text() { js pill "return (document.querySelector('.edit-form textarea') || {}).value || ''" | jq -r '. // empty' 2> /dev/null; }
form_open() { [ -n "$(form_text)" ]; }
form_type() {
  js pill "const f = document.querySelector('.edit-form textarea'); if (!f) return false;
    f.value = $(jq -n --arg t "$1" '$t'); f.dispatchEvent(new Event('input', { bubbles: true })); return true" > /dev/null
}
# AC-11 (R-6): a Draft touched less than two minutes ago keeps its place; left alone for two it gives it
# to a meeting's time to join, whose alert says nothing of a to-do that waits, and is back whole. With
# its Edit form open it stays however long, with what was typed; that applied, it gives its place again
# and is back with every word.
a_join_passes_a_draft_and_no_word_is_lost() {
  local t=a_join_passes_a_draft_and_no_word_is_lost why start typed="Friday at noon is better." fresh passed back=no unparked=no quiet form kept applied=no again whole=no saw
  # A pointer that rests on the Draft touches it.
  real_gesture move 5 5
  alert_begin
  start=$(alert_due 5)
  why=$(alert_put_off "Oil hinge" $((start - 180)) && alert_meeting "Kickoff" "$start" && alert_meeting "Wrap up" $((start + 900)))
  [ -n "$why" ] || why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft panel 20 s after Draft: $(pill_text)"; fi
  if [ -z "$why" ]; then
    alert_at $((start - 118)) "Kickoff"; fresh=$saw
    untouched 130 || why="the rig did not age the touch"
    passed=$(alert_reads "Kickoff")
    press_card
    until_n 10 draft_shown && back=yes
    until_n 5 parked_is false && unparked=yes
    untouched 130
    quiet=$(alert_reads "Back now")
    press_pill "Edit"
    until_n 5 form_open
    form_type "$typed"
    sleep 1
    untouched 130
    alert_at $((start + 782)) "Wrap up"; form=$saw
    kept=$(form_text)
    # Someone is back at the form: a press made by the page alone touches no Draft.
    form_type "$typed"
    sleep 1
    press_pill "Apply"
    until_n 10 page_has pill "$typed" && applied=yes
    untouched 130
    again=$(alert_reads "Wrap up")
    press_card
    until_n 10 page_has pill "$typed" && pill_button "$save_label" && whole=yes
    [ -n "$why" ] || why=$(alert_verdict \
        "touched just now" nothing "$fresh" \
        "left alone for two minutes" "Join" "$passed" \
        "a to-do, with the Draft left alone" nothing "$quiet" \
        "the Edit form open" nothing "$form" \
        "its words applied, left alone" "Join" "$again"
      state_verdict "the meeting's alert names the to-do" no "$(says "$passed" "Oil hinge")" \
        "the meeting joined: the Draft back" yes "$back" \
        "the Draft back: none parked" yes "$unparked" \
        "the Edit form's words" "$typed" "$kept" \
        "the words applied" yes "$applied" \
        "the second meeting joined: every word back" yes "$whole")
  fi
  # The to-do that waited rises when the Draft goes: put away too.
  clear_pill
  until_n 5 card_view
  clear_pill
  report "$t" "$why"
}
# AC-11 (R-6), spec 507 R-45: the card of a deep draft that runs is a Draft too. Touched just now it
# keeps its place; left alone for two minutes it gives it to a meeting's time to join, and to no to-do.
# The run goes on under the alert, and its card is back after it, with Stop.
deep_draft_gives_way_to_a_join() {
  local t=deep_draft_gives_way_to_a_join why start fresh passed lives=no back=no stopped=no saw
  # A pointer that rests on the card touches it.
  real_gesture move 5 5
  alert_begin
  start=$(alert_due 5)
  why=$(alert_put_off "Oil hinge" $((start - 180)) && alert_meeting "Kickoff" "$start")
  [ -n "$why" ] || why=$(deep_running)
  if [ -z "$why" ]; then
    alert_at $((start - 118)) "Kickoff"; fresh=$saw
    untouched 130 || why="the rig did not age the touch"
    passed=$(alert_reads "Kickoff")
    deep_quiet || lives=yes
    press_card
    until_n 10 pill_button "Stop" && back=yes
    press_pill "Stop"
    until_n 5 deep_back && stopped=yes
    [ -n "$why" ] || why=$(alert_verdict \
        "touched just now" nothing "$fresh" \
        "left alone for two minutes" "Join" "$passed"
      state_verdict "the meeting's alert names the to-do" no "$(says "$passed" "Oil hinge")" \
        "the run under the alert: alive" yes "$lives" \
        "the meeting joined: the running card back" yes "$back" \
        "stopped: the quick draft back" yes "$stopped")
  fi
  # The to-do that waited rises when the Draft goes: put away too.
  deep_clear
  until_n 5 card_view
  clear_pill
  report "$t" "$why"
}
# The same: the reply lands while that alert is up. It takes nothing's place, and is there after it.
deep_draft_lands_under_a_join() {
  local t=deep_draft_lands_under_a_join why start passed before lives=no done=no under landed=no saw
  before=$(deep_runs)
  real_gesture move 5 5
  alert_begin
  start=$(alert_due 5)
  why=$(alert_meeting "Kickoff two" "$start")
  # Longer than the alert takes to rise, shorter than its minute.
  [ -n "$why" ] || why=$(deep_run "[$(printf '%s' "$deep_reply" | jq -c '.wait_ms = 25000')]")
  if [ -z "$why" ] && ! until_n 20 deep_works "$before"; then why="the agent did not start: $(pill_text)"; fi
  if [ -z "$why" ]; then
    untouched 130 || why="the rig did not age the touch"
    alert_at $((start - 118)) "Kickoff two"; passed=$saw
    # Ended by now, the reply would have been there before the alert, and nothing landed under it.
    deep_quiet || lives=yes
    until_n 40 deep_quiet && done=yes
    sleep 2
    under=$(alert_reads "Kickoff two")
    press_card
    until_n 10 deep_landed && landed=yes
    [ -n "$why" ] || why=$(alert_verdict \
        "left alone for two minutes" "Join" "$passed" \
        "after the reply" "Join" "$under"
      state_verdict "the agent still at work as the alert rose" yes "$lives" \
        "the agent ended under the alert" yes "$done" \
        "the meeting joined: the reply on its card" yes "$landed")
  fi
  deep_clear
  report "$t" "$why"
}
# The same for a question with an answer half typed, its card left for another app: under the alert it
# waits, and it is back with every word, which Enter then sends.
deep_ask_keeps_its_words_under_a_join() {
  local t=deep_ask_keeps_its_words_under_a_join why start mark typed="Neither, the 3rd of May" passed back=no words=no told=no saw
  mark=$(record_count)
  real_gesture move 5 5
  alert_begin
  start=$(alert_due 5)
  why=$(alert_meeting "Kickoff three" "$start")
  [ -n "$why" ] || why=$(deep_asks "$(questions "$(question "Which day suits you?" false Monday Friday)")")
  why="${why:-$(ask_up "Which day suits you?")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_write "$typed"
    js pill "window.dispatchEvent(new Event('blur')); return true" > /dev/null
    until_n 5 page_has pill "Click to answer" || why="${why:-the card kept the keyboard: $(pill_text)}"
    untouched 130 || why="${why:-the rig did not age the touch}"
    alert_at $((start - 118)) "Kickoff three"; passed=$saw
    press_card
    until_n 10 page_has pill "Which day suits you?" && back=yes
    until_n 5 ask_field_has "$typed" && words=yes
    why="${why:-$(ask_click)}"
    ask_key Enter
    until_n 10 deep_told_has 1 "$typed" && told=yes
    [ -n "$why" ] || why=$(alert_verdict "left alone for two minutes" "Join" "$passed"
      state_verdict "the meeting joined: the question back" yes "$back" \
        "what was typed" yes "$words" \
        "the agent told those words" yes "$told")
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report "$t" "$why"
}
# #1587, spec 1293 AC-5: a recording that stops because nothing red shows says so at once over a Draft
# whose Edit form is open, but not in a pause of the writing: 20 s after the words dictated into it
# meanwhile. Put away, the form is back with every word.
deep_draft_form_under_a_stopped_recording() {
  local t=deep_draft_form_under_a_stopped_recording why="" typed="Friday at noon is better." was said
  if [ -z "$(meet_begin)" ]; then why="no meeting began: $(rig_get /rig/meeting)"; fi
  [ -n "$why" ] || why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft panel 20 s after Draft: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "Edit"
    until_n 5 form_open || why="no Edit form: $(pill_text)"
    form_type "$typed"
    sleep 1
    was=$(newest_done)
    meet sign/fails > /dev/null
    why="${why:-$(deep_hold)}"
    until_fast 30 dictating || why="${why:-no dictation 3 s after the press}"
    meet icon/gone > /dev/null
    until_n 9 meet_closed || why="${why:-it did not stop while the key was held: $(rig_get /rig/meeting)}"
    until_n 60 newer_done "${was:-0}" || why="${why:-the dictation it came during is not whole}"
    said=$(newest_done_text)
    if [ -z "$said" ]; then why="${why:-the dictation has no words}"; fi
    until_n 20 not_dictating || why="${why:-the dictation does not end}"
    sleep 8
    if meet_told "Recording stopped" || ! form_open; then why="${why:-it took the form in a pause: $(pill_text)}"; fi
    untouched 15 || why="${why:-the rig did not age the touch}"
    until_n 10 meet_told "Recording stopped" || why="${why:-it is not said over the form: $(pill_text)}"
    clear_pill
    until_n 10 form_open || why="${why:-the form is not back: $(pill_text)}"
    case "$(form_text)" in *"$typed"*) ;; *) why="${why:-what was typed is not in the form: $(form_text)}" ;; esac
    case "$(form_text)" in *"$said"*) ;; *) why="${why:-what was dictated is not in the form: $(form_text)}" ;; esac
  fi
  meet hang-up > /dev/null
  deep_clear
  meet_report "$t" "$why"
}
# The same over a deep task that runs, while the user dictates: the dictation is whole, then it is
# said, the run lives on under it, and its card is back after it.
deep_draft_run_under_a_stopped_recording() {
  local t=deep_draft_run_under_a_stopped_recording why="" was
  if [ -z "$(meet_begin)" ]; then why="no meeting began: $(rig_get /rig/meeting)"; fi
  [ -n "$why" ] || why=$(deep_running)
  if [ -z "$why" ]; then
    was=$(newest_done)
    # The red icon alone keeps it going, so it stops 5 s after that goes too.
    meet sign/fails > /dev/null
    why=$(deep_hold)
    until_fast 30 dictating || why="${why:-no dictation 3 s after the press}"
    meet icon/gone > /dev/null
    until_n 9 meet_closed || why="${why:-it did not stop while the key was held: $(rig_get /rig/meeting)}"
    sleep 1
    if meet_told "Recording stopped"; then why="${why:-it came over the dictation}"; fi
    dictating || why="${why:-not measured: no dictation any more a second after it stopped}"
    until_n 60 newer_done "${was:-0}" || why="${why:-the dictation it came during is not whole}"
    until_n 20 meet_told "Recording stopped" || why="${why:-it is not said after the dictation: $(pill_text)}"
    if deep_quiet; then why="${why:-the run ended under it}"; fi
    clear_pill
    until_n 10 pill_button "Stop" || why="${why:-the running card is not back: $(pill_text)}"
    press_pill "Stop"
    until_n 5 deep_back || why="${why:-the quick draft is not back after Stop: $(pill_text)}"
  fi
  meet hang-up > /dev/null
  deep_clear
  meet_report "$t" "$why"
}
# --- Spec 1291 slice 3b: Remind me later in Home and the quick panel ------------------------------
# state_verdict (<what> <wanted> <got>)...: each is exactly as wanted. Says each fault.
state_verdict() {
  local bad=0
  while [ $# -ge 3 ]; do
    if [ "$2" != "$3" ]; then echo "$1: '${3:-nothing read}', not '$2'"; bad=1; fi
    shift 3
  done
  return "$bad"
}
# remind_verdict (<what> <wanted> <asked at s> <comes back at s>)...: each reminder is for the time
# wanted, on this Mac's clock: `+<seconds>` after it was asked, give or take 90 s; or `<day> <HH:MM>`
# with `tomorrow`, a weekday (the next one, a week away at most) or a date. Says each fault.
remind_verdict() {
  python3 - "$@" << 'PY'
import sys, time
rest, bad = sys.argv[1:], 0
days = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
while len(rest) >= 4:
    what, want, asked, at = rest[:4]
    rest = rest[4:]
    good = False
    if asked.isdigit() and at.isdigit():
        asked, at = int(asked), int(at)
        s, g = time.localtime(asked), time.localtime(at)
        if want.startswith("+"):
            good = abs(at - asked - int(want[1:])) <= 90
        else:
            day, hour = want.split()
            if day == "tomorrow":
                day = time.strftime("%Y-%m-%d", time.localtime(time.mktime((s.tm_year, s.tm_mon, s.tm_mday + 1, 12, 0, 0, 0, 0, -1))))
            on = 0 < at - asked <= 7 * 86400 + 3600 and days[g.tm_wday] == day if day in days else time.strftime("%Y-%m-%d", g) == day
            good = on and time.strftime("%H:%M", g) == hour
        at = time.strftime("%a %Y-%m-%d %H:%M", g)
    if not good:
        print(f"{what}: comes back at '{at}', not {want}")
        bad = 1
sys.exit(bad)
PY
}
# remind_begin: nothing on the screen and no open to-do, at a time of the app's day from 6:00 to
# 18:59, so the hours these tests add stay in it: the clock passes the next 6:00 first otherwise.
remind_begin() {
  local now hour minute
  alert_begin
  now=$(alert_now)
  # Read apart, as in alert_begin.
  hour=$(date -r "$now" +%H 2> /dev/null)
  minute=$(date -r "$now" +%M 2> /dev/null)
  hour=$((10#${hour:-6}))
  if [ "$hour" -lt 6 ] || [ "$hour" -ge 19 ]; then
    new_day $((now + ((360 - hour * 60 - 10#${minute:-0} + 1440) % 1440) * 60 + 60))
  fi
  no_todos
}
# remind_add <title>: a to-do for today, added as Home does. Prints why not.
remind_add() {
  invoke add tasks_add "{\"title\":\"$1\"}"
  answer add > /dev/null
  until_n 10 task_titled "$1" || echo "'$1' was not added"
}
# remind_at <title>: when it comes back, in seconds, or `none`.
remind_at() { task_db "SELECT coalesce(remind_at / 1000, 'none') FROM task WHERE title = '$1' ORDER BY id DESC LIMIT 1"; }
remind_is() { [ "$(remind_at "$1")" = "$2" ]; }
remind_is_not() { [ "$(remind_at "$1")" != "$2" ]; }
# remind_state <title>: all that ⌘Z must bring back: day, due date and time, reminder, roll-overs.
remind_state() { echo "$(when_of "$1") $(remind_at "$1") $(task_db "SELECT rolled FROM task WHERE title = '$1'")"; }
remind_state_is() { [ "$(remind_state "$1")" = "$2" ]; }
# remind_act <title> <action> [value]: a row's action, as either list sends it. Prints why not.
remind_act() {
  invoke remind tasks_act "$(jq -cn --argjson id "$(task_id "$1")" --arg a "$2" --arg v "${3:-}" \
    '{id: $id, action: $a, value: (if $v == "" then null else $v end)}')"
  answer remind | jq -r 'if has("ok") then empty else "tasks_act: \(.)" end' 2>&1
}
# home_titles <today|later>: the titles above or below Home's thin line, in order, joined with `|`.
home_titles() {
  js home "return [...document.querySelectorAll('.tasks [data-piece=\"task-row\"]')]
    .filter((r) => !!r.closest('#later') === $([ "$1" = later ] && echo true || echo false))
    .map((r) => (r.querySelector('.title') || {}).textContent).join('|')" | jq -r '. // empty' 2> /dev/null
}
home_titles_are() { [ "$(home_titles "$1")" = "$2" ]; }
# home_row <title>: that row, as JavaScript.
home_row() { echo "[...document.querySelectorAll('.tasks [data-piece=\"task-row\"]')].find((r) => (r.querySelector('.title') || {}).textContent === '$1')"; }
# home_menu: the items of the menu open in Home, joined with `|`, less each choice's time.
home_menu() {
  js home "return [...document.querySelectorAll('[role=menu] [role=menuitem]')].map((i) => i.textContent.trim()).join('|')" | jq -r '. // empty' 2> /dev/null
}
home_menu_has() { menu_placed && case "$(home_menu)" in *"$1"*) ;; *) return 1 ;; esac; }
# home_pick <words>: the item of the open menu with those words, pressed as the mouse does. One
# field in its braces: bash 3.2 expands two (#1191).
home_pick() {
  [ "$(js home "const i = [...document.querySelectorAll('[role=menu] [role=menuitem]')].find((i) => i.textContent.includes('$1'));
    if (i) i.dispatchEvent(new MouseEvent('mousedown', {bubbles: true})); return !!i")" = true ]
}
# home_key <key> [meta]: that key pressed in Home, outside any field.
home_key() {
  js home "if (document.activeElement) document.activeElement.blur();
    document.body.dispatchEvent(new KeyboardEvent('keydown', {key: '$1', metaKey: $([ "${2:-}" = meta ] && echo true || echo false), bubbles: true, cancelable: true})); return true" > /dev/null
}
# home_choices <title>: the choices of "Remind me later" open on that row: from ⋯, or, below the
# line, from a click on it. Prints why not.
home_choices() {
  if [ "$(js home "const r = $(home_row "$1"); if (!r) return 'none'; r.scrollIntoView({block: 'center'});
    if (r.closest('#later')) { r.querySelector('.back').click(); return 'later'; }
    const b = r.querySelector('button[aria-haspopup=menu]'); b.focus({preventScroll: true}); b.click(); return 'today'")" = '"today"' ]; then
    until_n 5 home_menu_has "Remind me later" || { echo "no Remind me later in ⋯ of '$1': $(home_menu)"; return 1; }
    home_pick "Remind me later"
  fi
  until_n 5 home_menu_has "Pick a day and time" || { echo "no choices on '$1': $(home_menu)"; return 1; }
}
# home_field <title> <words>: "Pick a day and time" on that row, with those words and ↵.
home_field() {
  home_choices "$1" || return 1
  home_pick "Pick a day and time"
  until_n 5 home_field_open || { echo "no field on '$1'"; return 1; }
  js home "const f = document.querySelector('.when input.words'); f.value = '$2'; f.dispatchEvent(new Event('input', {bubbles: true}));
    f.form.requestSubmit(); return true" > /dev/null
}
home_field_open() { [ "$(js home "return !!document.querySelector('.when input.words')")" = true ]; }
home_refused() { js home "return (document.querySelector('.when [role=alert]') || {}).textContent || ''" | jq -r '. // empty' 2> /dev/null; }
home_refuses() { [ -n "$(home_refused)" ]; }
# AC-12 (R-20, R-22, R-23, R-26): ⋯ on a to-do in Home has no Tomorrow; each of the choices, one by
# its digit and the rest by the mouse, sets its time, and ⌘Z puts the to-do back as it was.
put_off_from_home() {
  local t=put_off_from_home why title="Order the paint" due before tools="" choice label asked at back left="" put_off_rows=()
  remind_begin
  due=$(alert_due 240)
  why=$(alert_task "$title" "$due")
  before=$(remind_state "$title")
  if [ -z "$why" ] && ! { open_home home && until_n 20 home_titles_are today "$title"; }; then
    why="no row '$title' in Today: $(home_titles today)"
  fi
  if [ -z "$why" ]; then
    js home "const b = $(home_row "$title").querySelector('button[aria-haspopup=menu]'); b.focus(); b.click(); return true" > /dev/null
    until_n 5 menu_placed && tools=$(home_menu)
    home_key Escape
    for choice in "In 30 minutes=+1800" "In 1 hour=+3600" "In 3 hours=+10800" "Tomorrow=tomorrow 09:00" "Monday=monday 09:00"; do
      label=${choice%%=*}
      why=$(home_choices "$title") || break
      asked=$(alert_now)
      if [ "$label" = "In 1 hour" ]; then home_key 2; else home_pick "$label"; fi
      until_n 10 remind_is_not "$title" none
      at=$(remind_at "$title")
      put_off_rows+=("$label" "${choice#*=}" "$asked" "$at")
      until_n 10 home_titles_are later "$title" || left="$left; $label: not below the line"
      home_key z meta
      until_n 10 remind_state_is "$title" "$before"
      back=$(remind_state "$title")
      [ "$back" = "$before" ] || left="$left; $label, after ⌘Z: $back"
      until_n 10 home_titles_are today "$title" || left="$left; $label, after ⌘Z: not in Today"
    done
    shot home "$t"
    if [ -z "$why" ]; then
      why=$(remind_verdict "${put_off_rows[@]}"
        state_verdict "⋯ holds" "Remind me later|Drop" "$tools" "each ⌘Z, from '$before'" "" "${left#; }")
    fi
  fi
  gone_home
  clear_pill
  report "$t" "$why"
}
# AC-13 (R-21, R-22): the field takes "thursday" (9:00), "jueves a las 5" (17:00) and a day of its
# calendar (9:00); a time already past is refused with its words, and changes nothing.
put_off_to_a_chosen_day() {
  local t=put_off_to_a_chosen_day why title="Sweep the porch" asked first second third day refused kept
  remind_begin
  why=$(remind_add "$title")
  asked=$(alert_now)
  day=$(date -r $((asked + 12 * 86400)) +%F 2> /dev/null)
  if [ -z "$why" ] && ! { open_home home && until_n 20 home_titles_are today "$title"; }; then
    why="no row '$title' in Today: $(home_titles today)"
  fi
  if [ -z "$why" ] && why=$(home_field "$title" "today at $(date -r $((asked - 7200)) +%H:%M 2> /dev/null)"); then
    until_n 10 home_refuses
    refused=$(home_refused)
    shot home "$t"
    kept=$(remind_at "$title")
    js home "document.querySelector('.when button[type=button]').click(); return true" > /dev/null
    if why=$(home_field "$title" "thursday"); then
      until_n 10 remind_is_not "$title" none
      first=$(remind_at "$title")
      until_n 10 home_titles_are later "$title"
      if why=$(home_field "$title" "jueves a las 5"); then
        until_n 10 remind_is_not "$title" "$first"
        second=$(remind_at "$title")
        sleep 2
        if why=$(home_choices "$title"); then
          home_pick "Pick a day and time"
          until_n 5 home_field_open
          js home "const d = document.querySelector('.when input[type=date]'); d.value = '$day'; d.dispatchEvent(new Event('change', {bubbles: true})); return true" > /dev/null
          until_n 10 remind_is_not "$title" "$second"
          third=$(remind_at "$title")
          why=$(state_verdict "a past time" "That time has already passed" "$refused" "a past time leaves" none "$kept"
            remind_verdict "thursday" "thursday 09:00" "$asked" "$first" "jueves a las 5" "thursday 17:00" "$asked" "$second" \
              "a day of the calendar" "$day 09:00" "$asked" "$third")
        fi
      fi
    fi
  fi
  gone_home
  clear_pill
  report "$t" "$why"
}
# panel_choices <title> <key>: the panel opened afresh, that row selected with ↓ and <key> pressed;
# the menu it shows is in <work>/panel/menu.jsonl. Prints why not.
panel_choices() {
  panel_close
  panel_open || return 1
  panel_select "task:$(task_id "$1")" || return 1
  panel_keys "$2" || { echo "$2 reached no panel"; return 1; }
  until_n 5 menu_read || { echo "no menu 5 s after $2 on '$1': $(head -c 300 "$work/panel/menu.jsonl" 2> /dev/null)"; return 1; }
}
# menu_labels: the items of the menu last read, joined with `|`, each choice without its time.
menu_labels() { jq -rs '[.[] | select(.role == "AXMenuItem") | .title // "" | sub(" · .*"; "")] | join("|")' "$work/panel/menu.jsonl" 2> /dev/null; }
# menu_choose_like <words>: the item of the menu last read that starts so.
menu_choose_like() {
  local item
  item=$(jq -r --arg w "$1" 'select(.role == "AXMenuItem") | .title // "" | select(startswith($w))' "$work/panel/menu.jsonl" 2> /dev/null | head -1)
  [ -n "$item" ] && menu_choose "$item"
}
# panel_task_rows: To do's rows by title, those put off after a `/`, in order.
panel_task_rows() {
  local row id out="" line=no
  panel_read || return 1
  # To-dos only: an event of the day has a row too.
  for row in $(panel_rows "$work/panel/tree.jsonl" | grep '^task:'); do
    id=${row#*:}
    if [ "$line" = no ] && panel_has "$work/panel/tree.jsonl" "back:$row"; then line=yes; out="$out/"; fi
    out="$out$(task_db "SELECT title FROM task WHERE id = $id")|"
  done
  echo "$out"
}
panel_task_rows_are() { [ "$(panel_task_rows)" = "$1" ]; }
PANEL_REMIND_ITEMS="In 30 minutes|In 1 hour|In 3 hours|Tomorrow|Monday|Pick a day and time"
# AC-14 (R-20, R-21, R-23, R-31): from the quick panel with the keys: ⇧↵ on a to-do shows the
# choices, one puts it off and ⌘Z brings it back as it was; the ask box takes a day and time and
# refuses one that is past; ↵ on a row below the line offers Bring back now. The items are pressed
# through accessibility, as in ⋯ (menu_choose): the menu is AppKit's own.
put_off_from_the_panel() {
  local t=put_off_from_the_panel why title="Fix the shelf" before items later asked at below back note kept typed typed_at again now_first
  remind_begin
  why=$(remind_add "$title")
  before=$(remind_state "$title")
  if [ -z "$why" ] && why=$(panel_choices "$title" shift-return); then
    items=$(menu_labels)
    asked=$(alert_now)
    menu_choose_like "In 1 hour"
    until_n 10 remind_is_not "$title" none
    at=$(remind_at "$title")
    until_n 10 panel_task_rows_are "/$title|"
    below=$(panel_task_rows)
    panel_keep "$t"
    panel_keys cmd-z
    until_n 10 remind_state_is "$title" "$before"
    back=$(remind_state "$title")
    if why=$(panel_choices "$title" shift-return); then
      menu_choose_like "Pick a day and time"
      sleep 1
      typed=$(alert_now)
      ask_submit "today at $(date -r $((typed - 7200)) +%H:%M 2> /dev/null)"
      until_n 10 panel_note_is "That time has already passed"
      note=$(panel_text "$work/panel/tree.jsonl" note)
      kept=$(remind_state "$title")
      ask_submit "in 2 hours"
      until_n 10 remind_is_not "$title" none
      typed_at=$(remind_at "$title")
      if why=$(panel_choices "$title" return); then
        later=$(menu_labels)
        menu_choose_like "Bring back now"
        until_n 10 panel_task_rows_are "$title|"
        now_first=$(panel_task_rows)
        again=$(remind_is "$title" "$typed_at" && echo "still put off" || echo back)
        why=$(state_verdict "⇧↵ shows" "$PANEL_REMIND_ITEMS" "$items" \
            "put off, To do holds" "/$title|" "$below" \
            "after ⌘Z" "$before" "$back" \
            "a past time says" "That time has already passed" "$note" \
            "a past time leaves" "$before" "$kept" \
            "↵ below the line shows" "Bring back now|$PANEL_REMIND_ITEMS" "$later" \
            "brought back, To do holds" "$title|" "$now_first" \
            "brought back, it is" back "$again"
          remind_verdict "In 1 hour" +3600 "$asked" "$at" "in 2 hours" +7200 "$typed" "$typed_at")
      fi
    fi
  fi
  panel_close
  clear_pill
  report "$t" "$why"
}
# AC-15 (R-30 to R-32, R-34): two to-dos for today and five put off: both lists show the first three
# to come back below the thin line, in that order, and how many more; the numbers count the two.
put_off_below_the_line() {
  local t=put_off_below_the_line why now home_today home_later more title backs line rows panel_more count wanted="Sand the door|Oil the hinge|Paint the wall"
  remind_begin
  now=$(alert_due 0)
  why=$(remind_add "Hang the lamp"; remind_add "Clean the lens"
    alert_put_off "Paint the wall" $((now + 10800)); alert_put_off "Sand the door" $((now + 3600))
    alert_put_off "Wax the floor" $((now + 180000)); alert_put_off "Oil the hinge" $((now + 7200))
    alert_put_off "Trim the hedge" $((now + 100000)))
  if [ -z "$why" ] && ! { open_home home && until_n 20 home_titles_are later "$wanted"; }; then
    why="below the line in Home: '$(home_titles later)', not '$wanted'"
  fi
  if [ -z "$why" ]; then
    home_today=$(home_titles today)
    home_later=$(home_titles later)
    title=$(js home "return document.querySelector('.tasks-title').textContent.replace(/^.*[·,] /, '')" | jq -r '. // empty')
    line=$(js home "return getComputedStyle(document.getElementById('later')).borderTopWidth" | jq -r '. // empty')
    backs=$(js home "return [...document.querySelectorAll('#later .back')].map((b) => b.textContent).join('|')" | jq -r '. // empty')
    more=$(js home "return [...document.querySelectorAll('#later button')].map((b) => b.textContent.trim()).filter((b) => b.startsWith('Show')).join('|')" | jq -r '. // empty')
    shot home "$t"
    gone_home
    if why=$(panel_open); then
      rows=$(panel_task_rows)
      panel_keep "$t"
      panel_more=$(panel_text "$work/panel/tree.jsonl" more)
      count=$(panel_text "$work/panel/tree.jsonl" count:todo)
      why=$(state_verdict "today in Home" "Hang the lamp|Clean the lens" "$home_today" \
        "below the line in Home" "$wanted" "$home_later" \
        "Home counts" "2 to go" "$title" \
        "Home's line" 1px "$line" \
        "when each comes back" "$(date -r $((now + 3600)) +%H:%M)|$(date -r $((now + 7200)) +%H:%M)|$(date -r $((now + 10800)) +%H:%M)" "$backs" \
        "Home's button" "Show 2 more" "$more" \
        "the panel's rows" "Hang the lamp|Clean the lens|/$wanted|" "$rows" \
        "the panel's last line" "2 more in HyperMe" "$panel_more" \
        "the panel's count" 2 "$count")
    fi
  fi
  gone_home
  panel_close
  clear_pill
  report "$t" "$why"
}
# --- Spec 1291 slice 4: Later on the alert itself --------------------------------------------------
# These run by clicks, as this run holds no keys; the real ⌘K, digits and Esc are the live job's.
# later_click <words>: the alert's button, or its choice, with those words, clicked.
later_click() {
  [ "$(js pill "const b = [...document.querySelectorAll('button')].find((b) => !b.disabled && [...b.childNodes].some((n) => n.textContent.trim() === $(jq -n --arg t "$1" '$t')));
    if (b) b.click(); return !!b")" = true ]
}
# later_items: the choices open in the alert, joined with `|`, less each one's time; empty when closed.
later_items() { js pill "return [...document.querySelectorAll('.task.pick span')].map((s) => s.textContent.trim()).join('|')" | jq -r '. // empty' 2> /dev/null; }
later_shows() { [ "$(later_items)" = "$1" ]; }
# later_open <choices>: Later clicked, and those choices are there, past the half second in which a
# click on one is taken for a double click on Later. Prints why not.
later_open() {
  until_n 5 later_click "Later" || { echo "no Later on the alert: $(pill_text | tr '\n' ' ')"; return 1; }
  until_n 5 later_shows "$1" || { echo "Later shows '$(later_items)', not '$1'"; return 1; }
  sleep 1
}
later_done() { page_has pill "Put off to"; }
# AC-20 (R-7, R-20, R-24): Back leaves the alert as it was, and Close ends it: it does not return.
# Left alone for 15 s the choices close and the alert stays. In 1 hour puts a to-do off an hour, also
# one still ahead of its due time, which is silent then; each comes back at its new time.
later_on_an_alert() {
  local t=later_on_an_alert why at due ahead items back quiet shut wash_asked wash bench_asked bench on_time came bench_came saw
  remind_begin
  at=$(alert_due 3)
  due=$((at + 1500))
  ahead="At $(date -r "$due" +%H:%M 2> /dev/null)|$PANEL_REMIND_ITEMS"
  why=$(alert_put_off "Water basil" "$at" && alert_put_off "Wash car" $((at + 300)) && alert_task "Sand bench" "$due")
  if [ -z "$why" ]; then
    alert_at $((at + 2)) "Water basil"
    if why=$(later_open "$PANEL_REMIND_ITEMS"); then
      shot pill "$t"
      later_click "Back"
      until_n 5 later_shows ""
      items=$(later_items)
      back=$(up_now "Water basil")
      later_click "Close"
      until_n 5 alert_down "Water basil"
      alert_at $((at + 90)) "Water basil"; quiet=$saw
      alert_at $((at + 302)) "Wash car"
      why=$(later_open "$PANEL_REMIND_ITEMS")
    fi
  fi
  if [ -z "$why" ]; then
    sleep 12
    until_n 8 later_shows ""
    shut=$(later_items)$(up_now "Wash car")
    if why=$(later_open "$PANEL_REMIND_ITEMS"); then
      wash_asked=$(alert_now)
      later_click "In 1 hour"
      until_n 10 remind_is_not "Wash car" $((at + 300))
      wash=$(remind_at "Wash car")
      clear_pill
      alert_at $((due - 598)) "Sand bench"
      why=$(later_open "$ahead")
    fi
  fi
  if [ -z "$why" ]; then
    bench_asked=$(alert_now)
    later_click "In 1 hour"
    until_n 10 remind_is_not "Sand bench" none
    bench=$(remind_at "Sand bench")
    clear_pill
    alert_at $((due + 2)) "Sand bench"; on_time=$saw
    if is_number "$wash" && is_number "$bench"; then
      alert_at $((wash + 2)) "Wash car"; came=$saw
      clear_pill
      alert_at $((bench + 2)) "Sand bench"; bench_came=$saw
    fi
    why=$(remind_verdict "In 1 hour" +3600 "$wash_asked" "$wash" \
        "In 1 hour, ahead of its due time" +3600 "$bench_asked" "$bench"
      state_verdict "the choices after Back" "" "$items"
      alert_verdict "the alert after Back" "Open Today" "$back" \
        "closed, a minute and a half after its time" nothing "$quiet" \
        "15 s after Later, the choices gone" "Wash car" "$shut" \
        "put off, at its due time" nothing "$on_time" \
        "an hour later" "Back now" "$came" \
        "the other, an hour later" "Sand bench" "$bench_came"
      state_verdict "15 s after Later, the choices" no "$(says "$shut" "In 1 hour")")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-20 (R-25): "Pick a day and time" opens the quick panel with the field on that to-do. Closed
# without a day, the alert is back; "jueves" puts it off to that day at 9:00, and it is gone.
pick_a_day_from_an_alert() {
  local t=pick_a_day_from_an_alert why at line cursor=no kept back asked day after wanted="When to remind you of Trim fern"
  remind_begin
  mkdir -p "$work/panel"
  at=$(alert_due 3)
  why=$(alert_put_off "Trim fern" "$at")
  if [ -z "$why" ]; then
    alert_at $((at + 2)) "Trim fern"
    if why=$(later_open "$PANEL_REMIND_ITEMS"); then
      # Pressed twice at once: the second press must not take the question away.
      js pill "const b = [...document.querySelectorAll('.task.pick')].at(-1); b.click(); b.click(); return true" > /dev/null
      until_n 10 box_line_is "$wanted"
      line=$(panel_text "$work/panel/tree.jsonl" ask-line)
      until_n 5 box_focused && cursor=yes
      panel_keep "$t"
      panel_close
      back=$(alert_reads "Trim fern")
      kept=$(remind_at "Trim fern")
      why=$(later_open "$PANEL_REMIND_ITEMS")
    fi
  fi
  if [ -z "$why" ]; then
    later_click "Pick a day and time"
    until_n 10 box_line_is "$wanted" || why="no field on the to-do the second time"
    asked=$(alert_now)
    ask_submit "jueves"
    until_n 10 remind_is_not "Trim fern" "$at"
    day=$(remind_at "Trim fern")
    panel_close
    after=$(alert_reads "Trim fern")
    [ -n "$why" ] || why=$(state_verdict "the box asks" "$wanted" "$line" \
        "the cursor in the box" yes "$cursor" \
        "closed without a day, it keeps" "$at" "$kept"
      alert_verdict "closed without a day" "Back now" "$back" \
        "put off to a day" nothing "$after"
      remind_verdict "jueves" "thursday 09:00" "$asked" "$day")
  fi
  panel_close
  clear_pill
  report "$t" "$why"
}
# AC-21 (R-20): on the alert ahead the first choice is its own time, with 0; it writes nothing to the
# to-do, the alert goes, and there is another at that time.
later_at_its_time() {
  local t=later_at_its_time why due first gone=no kept on_time saw
  remind_begin
  due=$(alert_due 20)
  first="At $(date -r "$due" +%H:%M 2> /dev/null)"
  why=$(alert_task "Cut keys" "$due")
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Cut keys"
    why=$(later_open "$first|$PANEL_REMIND_ITEMS")
  fi
  if [ -z "$why" ]; then
    kept="$(js pill "return document.querySelector('.task.pick kbd').textContent" | jq -r '. // empty')"
    later_click "$first"
    until_n 10 alert_down "Cut keys" && gone=yes
    kept="$kept $(remind_at "Cut keys")"
    alert_at $((due + 2)) "Cut keys"; on_time=$saw
    why=$(state_verdict "its digit, and its reminder after" "0 none" "$kept" "the alert gone" yes "$gone"
      alert_verdict "at its time" "Due at $(date -r "$due" +%H:%M) · now" "$on_time")
  fi
  clear_pill
  report "$t" "$why"
}
# later_mixed <s> <meeting> <to-do…>: that meeting, which starts then, and to-dos that came back in the
# minutes before, first to last, up as one alert 55 s before it, on an unlock. Leaves in the caller's
# `why` why not; never run in $( ), which would lose the move of the clock.
later_mixed() {
  local start=$1 meeting=$2 title n=0
  shift 2
  why=""
  for title in "$@"; do
    n=$((n + 60))
    why="$why$(alert_put_off "$title" $((start - 360 + n)))"
  done
  why="$why$(alert_meeting "$meeting" "$start")"
  [ -n "$why" ] || presence locked || why="the rig did not take the lock"
  [ -z "$why" ] || return 0
  alert_go $((start - 55))
  presence unlocked
  until_n 10 alert_up "$meeting" || why="no alert of '$meeting': $(pill_text | tr '\n' ' ')"
}
# AC-22, AC-6 (R-7, R-23): an alert of three to-dos and a meeting, 20 s on the screen: Later puts the
# three off, and once the Done card has run out the meeting is up alone, for the rest of its minute and
# not another whole one. An hour later the three are back together.
later_on_several() {
  local t=later_on_several why start began used=0 done_says back lasted=0 at together saw
  remind_begin
  start=$(alert_due 15)
  later_mixed "$start" "Budget call" "Dig bed" "Buy soil" "Mow lawn"
  if [ -z "$why" ]; then
    began=$(date +%s)
    sleep 20
    why=$(later_open "$PANEL_REMIND_ITEMS")
    used=$(($(date +%s) - began))
  fi
  if [ -z "$why" ]; then
    later_click "In 1 hour"
    until_n 5 later_done
    done_says=$(pill_text | tr '\n' ' ')
    shot pill "$t"
    until_n 25 alert_up "Budget call"
    began=$(date +%s)
    back=$(up_now "Budget call")
    until_n 75 alert_down "Budget call"
    lasted=$(($(date +%s) - began))
    at=$(remind_at "Dig bed")
    if is_number "$at"; then alert_at $((at + 2)) "3 to-dos"; together=$saw; fi
    why=$(alert_verdict "once put off" "Put off to $(date -r "$at" +%H:%M 2> /dev/null)" "$done_says" \
        "its to-dos" "Dig bed, Buy soil, and 1 more" "$done_says" \
        "after the Done card" "Join" "$back" \
        "an hour later" "and 1 more" "$together"
      state_verdict "after the Done card, the to-dos" no "$(says "$back" "Dig bed")" \
        "the three come back together" "$at $at" "$(remind_at "Buy soil") $(remind_at "Mow lawn")" \
        "the meeting's minute: $used s before and $lasted s after" yes "$([ $((used + lasted)) -le 75 ] && echo yes || echo no)")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-22 (R-7, R-16, R-23): ⌘Z on the Done card, by its button, brings the three back as they were,
# with no alert of them, and the meeting is up again; Close ends it. Then a dictation in the Done
# card's 10 seconds: its words are pasted, the to-do stays put off, and the meeting is back after both.
later_done_card() {
  local t=later_done_card why start before undone back gone=no inserts at kept pasted after asked title
  remind_begin
  start=$(alert_due 15)
  later_mixed "$start" "Team call" "Pack bag" "Book taxi" "Print pass"
  before="$(remind_state "Pack bag"), $(remind_state "Book taxi"), $(remind_state "Print pass")"
  [ -n "$why" ] || why=$(later_open "$PANEL_REMIND_ITEMS")
  if [ -z "$why" ]; then
    later_click "In 1 hour"
    until_n 5 later_done || why="no Done card: $(pill_text | tr '\n' ' ')"
    at=$(remind_at "Print pass")
    later_click "Undo" || why="${why:-no Undo on the Done card}"
    until_n 10 remind_is_not "Print pass" "$at"
    undone="$(remind_state "Pack bag"), $(remind_state "Book taxi"), $(remind_state "Print pass")"
    back=$(alert_reads "Team call")
    later_click "Close"
    until_n 5 alert_down "Team call" && gone=yes
  fi
  if [ -z "$why" ]; then
    for title in "Pack bag" "Book taxi" "Print pass"; do task_act "$(task_id "$title")" drop; done
    start=$(alert_due 15)
    later_mixed "$start" "Client call" "Oil lock"
    inserts=$(insert_times | grep -c .)
    [ -n "$why" ] || why=$(later_open "$PANEL_REMIND_ITEMS")
  fi
  if [ -z "$why" ]; then
    asked=$(alert_now)
    later_click "In 1 hour"
    until_n 5 later_done || why="no Done card before the dictation: $(pill_text | tr '\n' ' ')"
    key_pressed || why="${why:-the rig sent no press}"
    until_n 20 inserts_kept $((inserts + 1))
    pasted=$(insert_verdict $((inserts + 1)))
    until_n 30 alert_up "Client call"
    after=$(up_now "Client call")
    kept=$(remind_at "Oil lock")
    [ -n "$why" ] || why=$(state_verdict "after ⌘Z" "$before" "$undone" \
        "after ⌘Z, the alert names a to-do" no "$(says "$back" "Pack bag")" \
        "Close ends the meeting's alert" yes "$gone" \
        "the dictation" "" "$pasted" \
        "after the dictation, the alert names the to-do" no "$(says "$after" "Oil lock")"
      alert_verdict "after ⌘Z" "Join" "$back" "after the dictation" "Join" "$after"
      remind_verdict "put off, after the dictation" +3600 "$asked" "$kept")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-16 (R-4, R-33): two to-dos planned for a later day. Bring back now puts one in today's list at
# once, first, with no alert. The other, put off an hour, comes back first and alerts once; nobody
# answers, and neither ten minutes later nor after a restart does it alert again; it is still first.
put_off_comes_back_once() {
  local t=put_off_comes_back_once why day created other="Mend the kite" title="Book the table" planned brought quiet at waits came stays first gone=no again restarted after saw
  remind_begin
  created=$(now_ms)
  day=$(date -r $(($(alert_now) + 172800)) +%F 2> /dev/null)
  why=$(remind_add "Hang the lamp"
    sqlite3 "$data_dir/hyperme.sqlite3" ".timeout 5000" "INSERT INTO task (title, day, created_at, arrived_day)
      VALUES ('$other', '$day', $created, '$(date -r "$(alert_now)" +%F)'), ('$title', '$day', $created, '$(date -r "$(alert_now)" +%F)')" 2>&1
    remind_act "$title" rename "$title")
  if [ -z "$why" ] && ! { open_home home && until_n 20 home_titles_are today "Hang the lamp"; }; then
    why="Today is not as seeded: $(home_titles today)"
  fi
  if [ -z "$why" ]; then
    planned=$(home_titles later)
    if why=$(home_choices "$other"); then
      home_pick "Bring back now"
      until_n 10 home_titles_are today "$other|Hang the lamp"
      brought=$(home_titles today)
      alert_at "$(alert_now)" "$other"; quiet=$saw
      why=$(home_choices "$title") && home_pick "In 1 hour"
    fi
  fi
  if [ -z "$why" ]; then
    until_n 10 remind_is_not "$title" none
    at=$(remind_at "$title")
    waits=$(home_titles later)
    is_number "$at" || at=$(alert_now)
    alert_at $((at + 2)) "$title"; came=$saw
    until_n 10 home_titles_are today "$title|$other|Hang the lamp"
    first=$(home_titles today)
    shot home "$t"
    # Home, open behind, read its list again, and the alert is still up: nobody looked.
    sleep 5
    stays=$(alert_reads "$title")
    until_n 75 alert_down "$title" && gone=yes
    alert_at $((at + 600)) "$title"; again=$saw
    gone_home
    # The new copy's clock passes the reminder again.
    if ! alert_restart "$at" 700; then
      why="the app did not start again"
    else
      restarted=$(alert_reads "Back now")
      clear_pill
      open_home home && until_n 20 home_titles_are today "$title|$other|Hang the lamp"
      after=$(home_titles today)
      why=$(state_verdict "planned for a later day" "$other|$title" "$planned" \
          "Bring back now, at once" "$other|Hang the lamp" "$brought" \
          "put off an hour, below the line" "$title" "$waits" \
          "when it comes, today" "$title|$other|Hang the lamp" "$first" \
          "after a restart, today" "$title|$other|Hang the lamp" "$after"
        alert_verdict "Bring back now" nothing "$quiet" \
          "when it comes" "Back now" "$came" \
          "some seconds later, with Home open" "Back now" "$stays" \
          "left alone for its minute" yes "$gone" \
          "ten minutes later" nothing "$again" \
          "after a restart" nothing "$restarted")
    fi
  fi
  gone_home
  clear_pill
  report "$t" "$why"
}
# remind_say <words>: a command typed in the box, as said; the scenario's scripted update_task call
# answers it.
remind_say() {
  invoke said sheet_ask "$(jq -cn --arg t "$1" '{thread: null, text: $t}')"
  answer said > /dev/null
}
# remind_hour <h>: the app's clock at the next h:00, some seconds past it. After remind_begin only,
# so that today's 6:00 has passed.
remind_hour() {
  local now hour minute to
  now=$(alert_now)
  # Read apart, as in alert_begin.
  hour=$(date -r "$now" +%H 2> /dev/null)
  minute=$(date -r "$now" +%M 2> /dev/null)
  hour=$((10#${hour:-0}))
  to=$(((now / 60 + ($1 * 60 - hour * 60 - 10#${minute:-0} + 1440) % 1440) * 60 + 2))
  if [ "$hour" -lt "$1" ]; then alert_go "$to"; else new_day "$to"; fi
}
# remind_set <title>: that to-do is on the list with a reminder.
remind_set() { is_number "$(remind_at "$1")"; }
# voice_pick <words>: the choice of a voice command's question that starts so, clicked, past the half
# second in which a click is taken for a double click on the card before.
voice_pick() {
  sleep 1
  [ "$(js pill "const b = [...document.querySelectorAll('.task.pick')].find((b) => b.querySelector('span').textContent.startsWith($(jq -n --arg t "$1" '$t')));
    if (b) b.click(); return !!b")" = true ]
}
# AC-23 (R-40, R-41, R-43), at 14:00: "remind me to …" adds a to-do put off until then, with no due
# time, in both languages; "at 5" is 17:00 today. "Remind me of …" puts off the one it names, and
# with two that fit asks which, before anything changes.
remind_me_by_voice() {
  local t=remind_me_by_voice why asked day ring card menta maps stamps report_at half_asked half asks before other
  remind_begin
  remind_hour 14
  why=$(remind_add "Check the budget"; remind_add "Send the budget"; remind_add "Escribir el informe")
  if [ -z "$why" ]; then
    asked=$(alert_now)
    day=$(date -r "$asked" +%F)
    remind_say "Hyper, remind me to ring Ana on Thursday"
    until_n 15 remind_set "Ring Ana"
    ring=$(remind_at "Ring Ana")
    card=$(alert_reads "Ring Ana")
    shot pill "$t"
    clear_pill
    remind_say "Hyper, recuérdame a las 5 regar la menta"
    until_n 15 remind_set "Regar la menta"
    menta=$(remind_at "Regar la menta")
    clear_pill
    remind_say "Hyper, remind me at 5 to fold the maps"
    until_n 15 remind_set "Fold the maps"
    maps=$(remind_at "Fold the maps")
    clear_pill
    remind_say "Hyper, remind me at 5 to sort the stamps"
    until_n 15 remind_set "Sort the stamps"
    stamps=$(remind_at "Sort the stamps")
    clear_pill
    remind_say "Hyper, recuérdame lo del informe el lunes"
    until_n 15 remind_set "Escribir el informe"
    report_at=$(remind_at "Escribir el informe")
    clear_pill
    remind_say "Hyper, remind me of the budget in half an hour"
    until_n 15 page_has pill "Which task?"
    asks=$(later_items | tr '|' '\n' | sort | tr '\n' '|')
    before="$(remind_at "Check the budget") $(remind_at "Send the budget")"
    half_asked=$(alert_now)
    voice_pick "Send the budget" || why="no choice to click: $(pill_text | tr '\n' ' ')"
    until_n 10 remind_set "Send the budget"
    half=$(remind_at "Send the budget")
    other=$(remind_at "Check the budget")
    [ -n "$why" ] || why=$(remind_verdict "on Thursday" "thursday 09:00" "$asked" "$ring" \
        "a las 5" "$day 17:00" "$asked" "$menta" "at 5, left out by the model" "$day 17:00" "$asked" "$maps" \
        "at 5" "$day 17:00" "$asked" "$stamps" \
        "el lunes" "monday 09:00" "$asked" "$report_at" \
        "in half an hour" +1800 "$half_asked" "$half"
      alert_verdict "the card" "reminder Thu" "$card"
      state_verdict "ring Ana, day and due time" "none none none" "$(when_of "Ring Ana")" \
        "regar la menta, day and due time" "none none none" "$(when_of "Regar la menta")" \
        "fold the maps, day and due time" "none none none" "$(when_of "Fold the maps")" \
        "sort the stamps, day and due time" "none none none" "$(when_of "Sort the stamps")" \
        "two that fit, the choices" "Check the budget|Send the budget|" "$asks" \
        "two that fit, before the answer" "none none" "$before" \
        "the one not picked" none "$other")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-24 (R-42): "remind me of it" is the to-do of the alert that is up; of the one that left 4
# minutes ago, over one changed by voice since; then the one just added by voice; and with none of
# them the card asks, and changes nothing before the answer.
remind_me_of_it() {
  local t=remind_me_of_it why at first="Water the ferns" second="Call the plumber" third="Ring the baker" fourth="Wash the car" up_asked up left_asked left said_asked said asks kept pick_asked pick
  remind_begin
  at=$(alert_due 3)
  why=$(alert_put_off "$first" "$at" && alert_put_off "$second" $((at + 180)))
  if [ -z "$why" ]; then
    alert_at $((at + 2)) "$first"
    up_asked=$(alert_now)
    remind_say "Hyper, recuérdamelo el jueves"
    until_n 15 remind_is_not "$first" "$at"
    up=$(remind_at "$first")
    clear_pill
    alert_at $((at + 182)) "$second"
    [ "$saw" != nothing ] || why="the second alert did not show"
    clear_pill
    until_n 10 alert_down "$second"
    # One by voice since: the alert's to-do still goes first.
    remind_say "Hyper, add a task to wash the car"
    until_n 15 task_titled "$fourth"
    clear_pill
    # The app sees that the alert left before the clock moves on.
    sleep 2
    alert_go $((at + 422)) || why="${why:-the clock did not move}"
    left_asked=$(alert_now)
    remind_say "Hyper, remind me of it tomorrow"
    until_n 15 remind_is_not "$second" $((at + 180))
    left=$(remind_at "$second")
    clear_pill
    alert_go $((at + 822)) || why="${why:-the clock did not move}"
    remind_say "Hyper, add a task to ring the baker"
    until_n 15 task_titled "$third"
    clear_pill
    said_asked=$(alert_now)
    remind_say "Hyper, remind me of it in an hour"
    until_n 15 remind_set "$third"
    said=$(remind_at "$third")
    clear_pill
    alert_go $((at + 1222)) || why="${why:-the clock did not move}"
    # The card lists three at most.
    task_act "$(task_id "$fourth")" drop
    pick_asked=$(alert_now)
    remind_say "Hyper, remind me of it on Friday"
    until_n 15 page_has pill "Which task?"
    shot pill "$t"
    asks=$(later_items | tr '|' '\n' | sort | tr '\n' '|')
    kept="$(remind_at "$first") $(remind_at "$second") $(remind_at "$third")"
    voice_pick "$first" || why="${why:-no choice to click: $(pill_text | tr '\n' ' ')}"
    until_n 10 remind_is_not "$first" "$up"
    pick=$(remind_at "$first")
    [ -n "$why" ] || why=$(remind_verdict "with the alert up" "thursday 09:00" "$up_asked" "$up" \
        "4 minutes after the alert" "tomorrow 09:00" "$left_asked" "$left" \
        "after one added by voice" +3600 "$said_asked" "$said" \
        "the one picked" "friday 09:00" "$pick_asked" "$pick"
      state_verdict "with none of them, the choices" "$second|$third|$first|" "$asks" \
        "before the answer" "$up $left $said" "$kept")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-25 (R-44): "this afternoon" said at 17:00, and "luego", open the choices. Closed, nothing
# changes; until one is picked a new to-do is not on the list, and then it comes back at that time.
later_with_no_time_asks() {
  local t=later_with_no_time_asks why fence="Mend the fence" wall="Pintar la valla" past closed luego early asked at
  remind_begin
  remind_hour 17
  why=$(remind_add "$fence")
  if [ -z "$why" ]; then
    remind_say "Hyper, remind me of the fence this afternoon"
    until_n 15 page_has pill "When to remind you?"
    past=$(later_items)
    clear_pill
    closed=$(remind_at "$fence")
    remind_say "Hyper, recuérdame pintar la valla luego"
    until_n 15 page_has pill "When to remind you?"
    shot pill "$t"
    luego=$(later_items)
    early=$(task_titled "$wall" && echo yes || echo no)
    asked=$(alert_now)
    voice_pick "In 1 hour" || why="no choice to click: $(pill_text | tr '\n' ' ')"
    until_n 10 remind_set "$wall"
    at=$(remind_at "$wall")
    [ -n "$why" ] || why=$(alert_verdict "this afternoon, at 17:00" "In 30 minutes" "${past:-nothing}" \
        "luego" "In 30 minutes" "${luego:-nothing}"
      state_verdict "closed with no choice" none "$closed" \
        "luego, on the list before the answer" no "$early"
      remind_verdict "In 1 hour" +3600 "$asked" "$at")
  fi
  clear_pill
  report "$t" "$why"
}
# AC-17 (R-5, R-16, R-23): put off past its due time, a to-do is silent then and says it is past due
# on return; brought back by ⌘Z in between, it alerts at its due time. Put off to Monday and given a
# due time today by a command, it is in today's list and alerts for it; given one after Monday, it
# still comes back on Monday at 9:00, and is in today's list then.
a_due_time_by_voice_brings_it_back() {
  local t=a_due_time_by_voice_brings_it_back why due at ahead on_time back mark hour monday kept early now_then today_has spoke monday_says monday_has saw
  remind_begin
  due=$(alert_due 20)
  why=$(alert_task "Pay the deposit" "$due"; remind_act "Pay the deposit" remind 2)
  if [ -z "$why" ]; then
    at=$(remind_at "Pay the deposit")
    is_number "$at" || at=$((due + 2400))
    alert_at $((due - 598)) "Pay the deposit"; ahead=$saw
    alert_at $((due + 2)) "Pay the deposit"; on_time=$saw
    alert_at $((at + 2)) "Pay the deposit"; back=$saw
    clear_pill
    open_home home && until_n 20 home_titles_are today "Pay the deposit"
    mark=$(js home "return ($(home_row "Pay the deposit").querySelector('.tag.warn') || {}).textContent || ''" | jq -r '. // empty')
    gone_home
    # Brought back before its due time.
    due=$(alert_due 12)
    why=$(alert_task "Sign the form" "$due")
  fi
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Sign the form"
    why=$(remind_act "Sign the form" remind 2; remind_act "Sign the form" put_back)
  fi
  if [ -z "$why" ]; then
    clear_pill
    alert_at $((due - 540)) "Sign the form"; early=$saw
    alert_at $((due + 2)) "Sign the form"; now_then=$saw
    clear_pill
    # A due time by a command, on the next whole hour at least 15 minutes away.
    hour=$((($(alert_now) + 900) / 3600 * 3600 + 3600))
    why=$(remind_add "The library card"; remind_act "The library card" remind 5
      remind_add "The garden tools"; remind_act "The garden tools" remind 5)
  fi
  if [ -z "$why" ]; then
    monday=$(remind_at "The garden tools")
    remind_say "Hyper, move the library card, due today at $(date -r "$hour" +%H:00)"
    until_n 15 remind_is "The library card" none
    clear_pill
    remind_say "Hyper, move the garden tools, due in two weeks at 17:00"
    until_n 15 has_due_time "The garden tools"
    clear_pill
    kept="$(remind_at "The garden tools") $(when_of "The garden tools" | cut -d' ' -f3)"
    open_home home && until_n 20 home_has_today "The library card"
    today_has=$(home_has_today "The library card" && echo yes || echo no)
    gone_home
    alert_at $((hour - 598)) "The library card"; spoke=$saw
    [ "$spoke" != nothing ] || say "#   $(alerts_of "The library card")"
    clear_pill
    # Monday's own morning card first, with the user back at 8:30, then the reminder.
    if is_number "$monday"; then
      new_day $((monday - 1800))
      alert_at $((monday + 2)) "The garden tools"; monday_says=$saw
    fi
    clear_pill
    open_home home && until_n 20 home_has_today "The garden tools"
    monday_has=$(home_has_today "The garden tools" && echo yes || echo no)
    why=$(alert_verdict \
        "put off, 10 minutes before its due time" nothing "$ahead" \
        "put off, at its due time" nothing "$on_time" \
        "when it comes back" "Back now" "$back" \
        "its mark in Today then" due "$mark" \
        "brought back before its due time, at once" nothing "$early" \
        "brought back, at its due time" "Due at $(date -r "$due" +%H:%M) · now" "$now_then" \
        "10 minutes before the due time given" "Due at $(date -r "$hour" +%H:%M) · in 10 min" "$spoke" \
        "on Monday" "Back now" "$monday_says"
      state_verdict "given a due time today, in Today" yes "$today_has" \
        "given one after Monday, it keeps" "$monday 17:00" "$kept" \
        "on Monday, in Today" yes "$monday_has"
      remind_verdict "put off to Monday" "monday 09:00" "$hour" "$monday")
  fi
  gone_home
  clear_pill
  report "$t" "$why"
}
home_has_today() { case "|$(home_titles today)|" in *"|$1|"*) ;; *) return 1 ;; esac; }
# refresh_says <true|false>: the calendar's ⌘R starts a sync, or says the one it asked for runs.
refresh_says() {
  invoke refresh calendar_refresh '{}'
  [ "$(answer refresh | jq -r '.ok' 2> /dev/null)" = "$1" ]
}
# AC-6 (section 5, "Alerts before syncs"; `slow`, whose calendar answers after 25 s): a to-do's
# card rises within 10 s of its time while the calendar's sync still waits for its server.
a_slow_sync_does_not_hold_alerts() {
  local t=a_slow_sync_does_not_hold_alerts why due up still=no saw
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "Water the garden" "$due")
  if [ -z "$why" ]; then
    # The app has the plan, before the sync asks for the server.
    alert_at $((due - 660)) "Water the garden"
    # The second start says a calendar sync ran and ended, so there is one, and that the one now
    # asked for has not ended: an older one's end also says "ended" (calendar.rs, Refresh). It must come
    # before 120 s, when the app forgets the first.
    if ! until_n 90 refresh_says true || ! until_n 40 refresh_says true; then
      why="the calendar's sync did not start: $(answer refresh)"
    else
      alert_at $((due - 598)) "Water the garden"; up=$saw
      refresh_says false && still=yes
      why=$(alert_verdict \
        "10 minutes before, with a sync running" "Due at $(date -r "$due" +%H:%M) · in 10 min" "$up" \
        "the sync still running then" yes "$still")
    fi
  fi
  clear_pill
  report "$t" "$why"
}
# --- Spec 1291 slice 7: Settings, the pause, and the calendar's own reminders ----------------------
# set_alerts <key> <JSON value>: a row of Settings' Alerts, saved as the page saves it. Prints why not.
set_alerts() {
  invoke pick settings_set "{\"section\":\"alerts\",\"key\":\"$1\",\"value\":$2}"
  answer pick | jq -r 'if has("ok") then empty else "settings_set: \(.)" end' 2>&1
}
# AC-30 (R-62), one clock through the three rows. To-dos: 30 minutes before reaches a to-do already
# waiting, at once; "At the time" says nothing before; off is silent, and a reminder asked for still
# comes. Meetings: only 2 minutes before; off. A day with no hour: Tomorrow and a day typed come back at
# that hour.
alert_settings() {
  local t=alert_settings why due before at_once ahead on_time off asked start popup join silent now_s back typed saw
  remind_begin
  due=$(alert_due 20)
  why=$(alert_task "Send forms" "$due")
  if [ -z "$why" ]; then
    alert_at "$(alert_now)" "Send forms"; before=$saw
    why=$(set_alerts todos 30)
    at_once=$(alert_reads "Send forms")
    clear_pill
  fi
  if [ -z "$why" ]; then
    due=$(alert_due 20)
    why=$(set_alerts todos 0; alert_task "Order labels" "$due")
  fi
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Order labels"; ahead=$saw
    alert_at $((due + 2)) "Order labels"; on_time=$saw
    clear_pill
    due=$(alert_due 12)
    why=$(set_alerts todos '"off"'; alert_task "Ring Ana" "$due"; alert_put_off "Pack bag" $((due + 60)))
  fi
  if [ -z "$why" ]; then
    alert_at $((due + 2)) "Ring Ana"; off=$saw
    alert_at $((due + 62)) "Pack bag"; asked=$saw
    clear_pill
    start=$(alert_due 45)
    why=$(set_alerts meetings '"join"'; alert_meeting "Board" "$start" 30)
  fi
  if [ -z "$why" ]; then
    alert_at $((start - 1798)) "Board"; popup=$saw
    alert_at $((start - 118)) "Board"; join=$saw
    clear_pill
    start=$(alert_due 10)
    # Planned with the row on, so off has a moment to take away.
    why=$(alert_meeting "Town hall" "$start"; set_alerts meetings '"off"')
  fi
  if [ -z "$why" ]; then
    alert_at $((start - 118)) "Town hall"; silent=$saw
    now_s=$(alert_now)
    why=$(set_alerts no_hour '"08:00"'; remind_add "Read notes"; remind_act "Read notes" remind 4)
    until_n 10 remind_is_not "Read notes" none
    back=$(remind_at "Read notes")
    why="$why$(remind_add "Mow lawn"; remind_act "Mow lawn" remind_words Thursday)"
    until_n 10 remind_is_not "Mow lawn" none
    typed=$(remind_at "Mow lawn")
  fi
  # As the tests after this one need them, whatever happened.
  why="$why$(set_alerts todos 10; set_alerts meetings '"calendar"'; set_alerts no_hour '"09:00"')"
  [ -n "$why" ] || why=$(alert_verdict \
      "20 minutes before, by 10" nothing "$before" \
      "the row set to 30, at once" "Send forms" "$at_once" \
      "at the time: 10 minutes before" nothing "$ahead" \
      "at the time" "Order labels" "$on_time" \
      "to-dos off, at its time" nothing "$off" \
      "to-dos off, a reminder asked for" "Pack bag" "$asked" \
      "only 2 minutes before: Google's 30" nothing "$popup" \
      "only 2 minutes before" "Board in 2 min" "$join" \
      "meetings off, 2 minutes before" nothing "$silent"
    remind_verdict "a day with no hour" "tomorrow 08:00" "$now_s" "$back" \
      "a day typed with no hour" "thursday 08:00" "$now_s" "$typed")
  clear_pill
  report "$t" "$why"
}
# --- Spec 1291 slice 8: quiet in a call -----------------------------------------------------------
CALL_APP=com.example.Talk
# call_on <s>: another app has used the microphone for that many seconds; call_off: it lets go now.
call_on() { rig_post "/rig/call/start/$CALL_APP/$1" | jq -e --argjson s "$1" '.seconds == $s' > /dev/null 2>&1; }
call_off() { rig_post "/rig/call/end/$CALL_APP" | jq -e '.ended == true' > /dev/null 2>&1; }
# meeting_on <s|off>: HyperMe has recorded a meeting for that many seconds, or records none now.
meeting_on() { rig_post "/rig/call/meeting/$1" | jq -e --arg s "$1" '.meeting == $s' > /dev/null 2>&1; }
# AC-32 (R-60). A call holds a to-do and a reminder, with Hyper's mark lit, while a meeting comes at
# its time, alone; the end of the call brings both in one alert. With an alert up, an app 20 s on the
# microphone changes nothing; at its 30 s the alert goes, with no reading to say so, and is back when the
# app lets go. Then a call starts with that alert up: it goes, and is back an hour after its moment
# with the call still on. Another ends with the screen locked: its to-do is there on the unlock. Then HyperMe records a meeting, with no app on the
# microphone (spec 1293 R-11): a call at once, until it ends. What is no call at all is alerts::what_is_a_call's.
a_call_holds_todos() {
  local t=a_call_holds_todos why due start held asked lit board ended up soon grown=no after cut=no waits hour quiet locked back recorded stopped saw
  remind_begin
  due=$(alert_due 12)
  start=$((due - 240))
  why=$(alert_task "Send forms" "$due"; alert_put_off "Pack bag" $((due - 480)); alert_meeting "Board call" "$start")
  if [ -z "$why" ] && ! call_on 40; then why="the rig did not start the call"; fi
  if [ -z "$why" ]; then
    alert_at $((due - 598)) "Send forms"; held=$saw
    alert_at $((due - 478)) "Pack bag"; asked=$saw
    lit=$(ring_lit)
    alert_at $((start - 118)) "Board call"; board=$saw
    clear_pill
    until_n 5 alert_down "Board call"
    call_off || why="the rig did not end the call"
    ended=$(alert_reads "Send forms")
    clear_pill
    until_n 5 alert_down "Send forms"
    due=$(alert_due 5)
    why="$why$(alert_put_off "Call Ana" "$due")"
  fi
  if [ -z "$why" ]; then
    alert_at $((due + 2)) "Call Ana"; up=$saw
    call_on 20 || why="the rig did not start the 20 seconds"
    sleep 3
    soon=$(alert_reads "Call Ana")
    until_n 15 alert_down "Call Ana" && grown=yes
    call_off || why="${why}the rig did not end the call of 20 seconds"
    after=$(alert_reads "Call Ana")
    call_on 40 || why="${why}the rig did not start the second call"
    until_n 5 alert_down "Call Ana" && cut=yes
    alert_at $((due + 3480)) "Call Ana"; waits=$saw
    alert_at $((due + 3690)) "Call Ana"; hour=$saw
    clear_pill
    call_off || why="${why}the rig did not end the second call"
    due=$(alert_due 3)
    why="$why$(alert_put_off "Water palm" "$due")"
  fi
  if [ -z "$why" ] && ! call_on 40; then why="the rig did not start the third call"; fi
  if [ -z "$why" ]; then
    alert_at $((due + 2)) "Water palm"; quiet=$saw
    presence locked
    call_off || why="the rig did not end the third call"
    locked=$(alert_reads "Water palm")
    presence unlocked
    back=$(alert_reads "Water palm")
    clear_pill
    due=$(alert_due 3)
    why="$why$(alert_put_off "Book table" "$due")"
  fi
  if [ -z "$why" ] && ! meeting_on 0; then why="the rig did not record a meeting"; fi
  if [ -z "$why" ]; then
    alert_at $((due + 2)) "Book table"; recorded=$saw
    meeting_on off || why="the rig did not end the meeting"
    stopped=$(alert_reads "Book table")
  fi
  [ -n "$why" ] || why=$(alert_verdict \
      "in a call, 10 minutes before" nothing "$held" \
      "in a call, a reminder" nothing "$asked" \
      "in a call, a meeting" "Board call in 2 min" "$board" \
      "the call over" "2 to-dos" "$ended" \
      "the call over, the reminder too" "Pack bag" "$ended" \
      "before the second call" "Call Ana" "$up" \
      "an app 23 s on the microphone" "Call Ana" "$soon" \
      "its call over" "Call Ana" "$after" \
      "58 minutes held" nothing "$waits" \
      "an hour held, the call still on" "Call Ana" "$hour" \
      "in the third call" nothing "$quiet" \
      "the call over, the screen locked" nothing "$locked" \
      "on the unlock" "Water palm" "$back" \
      "a meeting recorded" nothing "$recorded" \
      "the meeting over" "Book table" "$stopped"
    state_verdict "Hyper's mark in a call" true "$lit" \
      "the meeting's card names a to-do" no "$(says "$board" "Also:")" \
      "the card that was up goes at the 30 s" yes "$grown" \
      "the card that was up goes with the second call" yes "$cut")
  # As the tests after this one need them, whatever happened.
  call_off
  meeting_on off
  presence unlocked
  clear_pill
  report "$t" "$why"
}
# hyper_menu <name> <title>: Hyper's menu opened with a real click and that item pressed. Prints why
# not, with the menu closed again: an open one holds the app's main thread.
hyper_menu() {
  tray_open "$1" || return 1
  if ! tray_choose "$2"; then
    echo "'$2' could not be chosen: $(head -c 300 "$work/panel/chose.json" 2> /dev/null)"
    if tray_opened; then real_gesture key escape hid; fi
    return 1
  fi
  # Off the icon.
  real_gesture move 5 5 || true
}
PAUSE_ITEM="Pause alerts for 1 hour"
RESUME_ITEM="Resume alerts"
# no_morning_card <config.toml> [<day>]: the only workday is <day>, or the one three days ahead, so no
# morning card comes however late the test runs or far it moves the clock. Fails with no workdays there.
no_morning_card() {
  local file=$1 day=${2:-}
  [ -n "$day" ] || day=$(LC_ALL=C date -v+3d +%a | tr '[:upper:]' '[:lower:]')
  grep -q '^workdays = ' "$file" || return 1
  sed "s/^workdays = .*/workdays = [\"$day\"]/" "$file" > "$file.new" && mv "$file.new" "$file"
}
# pause_kept: waits for the pause just pressed. The menu acts once it has closed, and the clock moved or
# the app stopped before that is a time without a pause.
pause_kept() {
  # shellcheck disable=SC2329 # called through until_n
  pause_is_kept() { [ "$(task_db "SELECT count(*) FROM alert_pause")" = 1 ]; }
  until_n 5 pause_is_kept || echo "the menu's line kept no pause"
}
# pause_restart: the app stopped and started again in the `pause` start, on the Mac's own clock.
pause_restart() {
  keep_keychain pause
  stop
  alert_ahead=0
  launch "$work/pause/scenario.toml" || return 1
  presence pointer && presence displays-on && presence unlocked
}
# AC-31 (R-61): paused from the menu, HyperMe starts again and what comes shows only Hyper's mark; the
# hour over, one alert has both. Paused again, which the menu offers only once the first is over, Resume
# raises what came at once. The clock is not moved before the restart: a start has the Mac's clock, and
# one set back by more than five minutes ends a pause. That the morning card waits too is the scheduler's
# test's: here it never comes (no_morning_card), or a run across 6:00 would meet it.
pause_alerts() {
  local t=pause_alerts why at over held lit still ended again resumed saw
  presence pointer && presence displays-on && presence unlocked
  clear_pill
  at=$(alert_due 5)
  why=$(alert_put_off "Water palm" "$at" && alert_put_off "Ring bank" $((at + 60)))
  if [ -z "$why" ]; then why=$(hyper_menu "$t-pause" "$PAUSE_ITEM"; pause_kept); fi
  over=$(($(alert_now) + 3600))
  if [ -z "$why" ] && ! pause_restart; then why="the app did not start again"; fi
  if [ -z "$why" ]; then
    alert_at $((at + 62)) "Water palm"; held=$saw
    lit=$(ring_lit)
    alert_at $((over - 60)) "Water palm"; still=$saw
    alert_at $((over + 5)) "Water palm"; ended=$saw
    clear_pill
    at=$(alert_due 5)
    why=$(alert_put_off "Feed cat" "$at")
  fi
  if [ -z "$why" ]; then why=$(hyper_menu "$t-again" "$PAUSE_ITEM"; pause_kept); fi
  if [ -z "$why" ]; then
    alert_at $((at + 2)) "Feed cat"; again=$saw
    why=$(hyper_menu "$t-resume" "$RESUME_ITEM")
  fi
  if [ -z "$why" ]; then
    resumed=$(alert_reads "Feed cat")
    why=$(alert_verdict \
        "paused, and started again" nothing "$held" \
        "a minute before the pause ends" nothing "$still" \
        "the pause over" "Water palm" "$ended" \
        "the pause over, the second in the same alert" "Ring bank" "$ended" \
        "paused again" nothing "$again" \
        "Resume" "Feed cat" "$resumed"
      state_verdict "Hyper's mark while paused" true "$lit")
  fi
  clear_pill
  report "$t" "$why"
}
# event_at <id> <s>: the stand-in's event moved to that time; the app sees it at its next sync.
event_at() { rig_post "/rig/google/event/$1/$2" | jq -e '.accounts == 1' > /dev/null 2>&1; }
# event_planned <id> <s>: the app has that event at that time, with its alerts planned; asks for a sync
# while it has not.
event_planned() {
  if [ "$(task_db "SELECT count(*) FROM events WHERE id = '$1' AND starts_at = $2")" = 1 ] \
    && [ -n "$(task_db "SELECT key FROM alert WHERE key LIKE 'meeting:%:join:%:$1'")" ]; then return 0; fi
  refresh_says true
  return 1
}
# AC-27 (R-50, R-51) from the calendar's answer to the card (rig/google/reminders.toml): the calendar's own
# pop-up at 10 minutes and not its mail at 30; an event's own at 30, whose 5 is left to the join; and one
# with none. Each has its alert 2 minutes before, the only one with Join.
calendar_reminder_alerts() {
  local t=calendar_reminder_alerts why="" first own none mail ten two thirty five own_two no_ten none_two saw
  alert_begin
  first=$(alert_due 45)
  own=$((first + 2700))
  none=$((own + 1200))
  if ! { event_at event-defaults "$first" && event_at event-own "$own" && event_at event-none "$none"; }; then
    why="the stand-in's events were not moved"
  elif ! { until_n 90 event_planned event-defaults "$first" && until_n 30 event_planned event-own "$own" \
    && until_n 30 event_planned event-none "$none"; }; then
    why="the calendar's events were not planned: $(task_db "SELECT id || ' ' || starts_at || ' ' || coalesce(popups, '-') FROM events" | tr '\n' ';')"
  fi
  if [ -z "$why" ]; then
    alert_at $((first - 1798)) "Design review"; mail=$saw
    alert_at $((first - 598)) "Design review"; ten=$saw
    clear_pill
    alert_at $((first - 118)) "Design review"; two=$saw
    clear_pill
    alert_at $((own - 1798)) "Hiring sync"; thirty=$saw
    clear_pill
    alert_at $((own - 298)) "Hiring sync"; five=$saw
    alert_at $((own - 118)) "Hiring sync"; own_two=$saw
    clear_pill
    alert_at $((none - 598)) "Budget call"; no_ten=$saw
    alert_at $((none - 118)) "Budget call"; none_two=$saw
    why=$(alert_verdict \
        "the calendar's mail reminder" nothing "$mail" \
        "the calendar's pop-up" "Design review in 10 min" "$ten" \
        "the calendar's pop-up, the button" "Open Today" "$ten" \
        "2 minutes before" "Design review in 2 min" "$two" \
        "2 minutes before, the button" "Join" "$two" \
        "the event's own at 30" "Hiring sync in 30 min" "$thirty" \
        "the event's own at 5" nothing "$five" \
        "the event's own, 2 minutes before" "Hiring sync in 2 min" "$own_two" \
        "no reminders, 10 minutes before" nothing "$no_ten" \
        "no reminders, 2 minutes before" "Budget call in 2 min" "$none_two"
      state_verdict "a Join on the calendar's pop-up" no "$(says "$ten" "Join")")
  fi
  clear_pill
  report "$t" "$why"
}
# home_marked: marks the Home page on screen, so a redraw, which builds the page again, loses it.
home_marked() { [ "$(js home "const p = document.getElementById('page-home'); if (!p) return false; p.dataset.before = '1'; return true")" = true ]; }
home_redrawn() { [ "$(js home "const p = document.getElementById('page-home'); return !!p && !p.dataset.before")" = true ]; }
# AC-6 (R-9; `slow`): Home is open on Today when an alert rises, and the calendar's sync, asked for just
# before, ends while it is up and has the app redraw Home. Nobody looked, so the alert stays.
a_redraw_of_home_keeps_the_alert() {
  local t=a_redraw_of_home_keeps_the_alert why title="Feed the cat" due up before=no redrawn=no stays=yes after saw
  alert_begin
  due=$(alert_due 12)
  why=$(alert_task "$title" "$due")
  # Open before the alert is up: the user's own opening lets go of it.
  if [ -z "$why" ] && ! { open_home home && until_n 20 home_has_today "$title"; }; then
    why="no row '$title' in Today: $(home_titles today)"
  fi
  if [ -z "$why" ]; then
    alert_at $((due - 660)) "$title"
    # The sync the test before asked for may still run.
    if ! until_n 90 refresh_says true; then
      why="the calendar's sync did not start: $(answer refresh)"
    else
      alert_at $((due - 598)) "$title"; up=$saw
      # Marked with the alert up, so the redraw that takes the mark away came after it rose.
      home_marked && ! home_redrawn && alert_up "$title" && before=yes
      # Inside the alert's minute: the calendar answers after 25 s.
      until_n 35 home_redrawn && until_n 5 home_has_today "$title" && redrawn=yes
      until_n 3 alert_down "$title" && stays=no
      after=$(up_now "$title")
      why=$(alert_verdict \
        "10 minutes before, with Home open" "in 10 min" "$up" \
        "the page marked with the alert up" yes "$before" \
        "the sync's redraw of Home" yes "$redrawn" \
        "for 3 s after the redraw it stays" yes "$stays" \
        "after the redraw" "$title" "$after")
    fi
  fi
  gone_home
  clear_pill
  report "$t" "$why"
}

# parked_is <true|false>: /rig/marks says a Draft is parked, or not.
parked_is() { [ "$(rig_get /rig/marks | jq -r '.parked | tostring' 2> /dev/null)" = "$1" ]; }
# panel_parked_verdict <parked while open> <panel open> <Draft back> <parked after>: AC-10a (spec
# 577 R-16): a click on Hyper over a Draft parked it and opened the panel, and the Draft came back,
# no longer parked, when the panel closed. Says each fault.
panel_parked_verdict() {
  local bad=0
  if [ "$1" != yes ]; then echo "the Draft was not parked by the click on Hyper"; bad=1; fi
  if [ "$2" != yes ]; then echo "the click on Hyper over the Draft opened no panel"; bad=1; fi
  if [ "$3" != yes ]; then echo "the Draft did not come back when the panel closed"; bad=1; fi
  if [ "$4" != yes ]; then echo "the Draft is still marked parked after it came back"; bad=1; fi
  return "$bad"
}
# AC-10a (`panel`, after panel_draft_takes_the_frame): a Draft on T-1 shows; a click on Hyper
# parks it and opens the panel; a second click closes the panel and the Draft comes back.
panel_parked_draft_returns() {
  local t=panel_parked_draft_returns why parked=no open=no back=no unparked=no
  panel_close
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft panel 20 s after Draft: $(pill_text)"; fi
  if [ -z "$why" ]; then
    rig_post /rig/bubble-click > /dev/null
    until_n 10 panel_read && open=yes
    until_n 5 parked_is true && parked=yes
    panel_keep "$t-open"
    rig_post /rig/bubble-click > /dev/null
    until_n 5 panel_gone
    until_n 10 draft_shown && back=yes
    until_n 5 parked_is false && unparked=yes
    why=$(panel_parked_verdict "$parked" "$open" "$back" "$unparked")
  fi
  clear_panel
  panel_close
  report "$t" "$why"
}

# home_follows_verdict <shown before> <stored> <shown after>: spec 92 R-21: Home's Today, open
# before the ask, did not show the task, the store holds it, and Home shows it without being
# opened again (tasks::today_changed's `home::refresh`). Says each fault.
home_follows_verdict() {
  local bad=0
  if [ "$1" = none ]; then echo "Home's Today did not open"; bad=1
  elif [ "$1" != false ]; then echo "Home showed Llamar al banco before it was asked (${1:-unread})"; bad=1; fi
  if [ "$2" != true ]; then echo "no task titled Llamar al banco in the store 15 s after the ask"; bad=1
  elif [ "$3" != true ]; then echo "Home's Today, left open, did not show the task the ask box added"; bad=1; fi
  return "$bad"
}
home_shows_llamar() { home_shows_exactly "Llamar al banco"; }
today_root_shown() { [ "$(js home "return !!document.querySelector('#today-root')")" = true ]; }
# Spec 92 R-21 (`panel` start, after the panel's checks): Home opened on Today (the overdue task's
# place), then "Hyper, añade una tarea: llamar al banco" typed in the ask box (the scenario's
# scripted add_tasks call, a voice command that calls tasks::today_changed): Home, never opened
# again, shows "Llamar al banco". The task is deleted after, as no other check of the start uses it.
home_follows_a_typed_task() {
  local t=home_follows_a_typed_task id before=none stored=false after=false
  id=$(task_db "SELECT id FROM task WHERE title = 'Renew the passport' ORDER BY id LIMIT 1")
  unseed_task "Llamar al banco"
  invoke open sheet_review "{\"place\":{\"kind\":\"today\",\"task\":${id:-0}}}"
  answer open > /dev/null
  if until_n 10 home_is_open && until_n 10 today_root_shown; then
    if home_shows_llamar; then before=true; else before=false; fi
    invoke task sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "Hyper, añade una tarea: llamar al banco" '$t')}"
    answer task > /dev/null
    if until_n 15 task_titled "Llamar al banco"; then stored=true; fi
    if until_n 10 home_shows_llamar; then after=true; fi
    shot home "$t"
  fi
  report "$t" "$(home_follows_verdict "$before" "$stored" "$after")"
  clear_pill
  if home_is_open; then gone_home; fi
  unseed_task "Llamar al banco"
}

# --- #1029: task rows (feedback theme C) --------------------------------------------------------
#
# seed_mirror <server> <reference> <title> [url]: an open task mirrored from <server>, written into
# the scenario's task store as a pull writes one (source = the pull's server; source_url = the
# item's link, #1167). The rig has no GitHub or Linear stand-in: the row's tag comes from the
# registry's presets, which this reaches unchanged.
seed_mirror() {
  local db="${data_dir:-$work/data}/hyperme.sqlite3" url=NULL
  [ -z "${4:-}" ] || url="'$4'"
  sqlite3 "$db" ".timeout 5000" "INSERT OR IGNORE INTO task (title, source, source_ref, source_url, created_at, arrived_day, source_untrusted)
    VALUES ('$3', '$1', '$2', $url, $(($(date +%s) * 1000)), '$(date +%F)', 1)" 2>&1
}
# row_of <title>: the Today row with that title in Home, as "sender|title|tag|Reply buttons".
row_of() {
  js home "const r = [...document.querySelectorAll('#today-root .tasks [data-piece=\"task-row\"]')]
    .find(r => (r.querySelector('.title') || {}).textContent === $(jq -n --arg t "$1" '$t'));
    if (!r) return null;
    const t = (s) => (r.querySelector(s) || {}).textContent || '';
    const answers = () => [...r.querySelectorAll('button')].filter(b => /^(Reply|Draft)$/.test(b.textContent));
    const open = () => (r.querySelector('.actions') || {}).clientHeight > 0 ? answers().length : 0;
    const atRest = open();
    r.querySelector('.title').focus();
    const focused = open();
    document.activeElement.blur();
    return [t('.sender'), t('.title'), t('.source'), answers().length, atRest, focused].join('|')"
}
rows_now() { js home "return document.querySelector('#today-root .tasks').innerText.replace(/\\s+/g, ' ').slice(0, 400)"; }
rows_are_labelled() {
  [ "$(row_of 'Lunch on Thursday?')" = '"Sam Rivera|Lunch on Thursday?|Mail|2|0|2"' ] &&
    [ "$(row_of 'Fix the login page')" = '"|Fix the login page|GitHub|0|0|0"' ] &&
    [ "$(row_of 'Plan the sprint')" = '"|Plan the sprint|Linear|0|0|0"' ] &&
    [ "$(row_of 'Call the bank')" = '"|Call the bank|You|0|0|0"' ] &&
    ! page_has home "Reply: Lunch"
}
# #1029 AC-1, AC-3, AC-4: the stand-in's thread T-1 reaches Home's Today as "Sam Rivera · Lunch on
# Thursday?" with Reply, Draft and the Mail tag, and no "Reply:"; a GitHub and a Linear mirror carry
# their connectors' names, and a task added in Home (`tasks_add`, Home's own command) reads "You".
todays_rows_show_sender_subject_and_source() {
  local why=""
  has_reply_task thread-t1 rig || review gmail > /dev/null
  if ! until_n 20 has_reply_task thread-t1 rig; then
    why="no open Reply task for thread-t1 (tasks: $(tasks_seen))"
  else
    invoke add tasks_add '{"title":"Call the bank"}'
    answer add > /dev/null
    why="$(seed_mirror issues e2e-issue-1 "Fix the login page")$(seed_mirror linear e2e-linear-1 "Plan the sprint")"
    [ -z "$why" ] || why="the task store refused a seeded mirror: $why"
  fi
  if [ -z "$why" ]; then
    open_home home
    if ! until_n 20 rows_are_labelled; then
      why="Today's rows: $(rows_now); T-1: $(row_of 'Lunch on Thursday?'); GitHub: $(row_of 'Fix the login page'); Linear: $(row_of 'Plan the sprint'); yours: $(row_of 'Call the bank')"
    fi
    gone_home
  fi
  report todays_rows_show_sender_subject_and_source "$why"
}

# --- #1167: Open on an issue's row ---------------------------------------------------------------
#
E2E_GITHUB_PAGE="https://github.com/rig-example/demo/issues/41"
E2E_LINEAR_PAGE="https://linear.app/rig-example/issue/RIG-42/review-the-roadmap"
# open_button_of <title>: the Today row's Open button, as "its VoiceOver name", or "none".
open_button_of() {
  js home "const r = [...document.querySelectorAll('#today-root .tasks [data-piece=\"task-row\"]')]
    .find(r => (r.querySelector('.title') || {}).textContent === $(jq -n --arg t "$1" '$t'));
    if (!r) return 'no row';
    const b = [...r.querySelectorAll('button')].find(b => b.textContent === 'Open');
    return b ? b.getAttribute('aria-label') : 'none'" | jq -r '.'
}
# click_open <title>: clicks that row's Open button, as a pointer would after the row grows.
click_open() {
  js home "const r = [...document.querySelectorAll('#today-root .tasks [data-piece=\"task-row\"]')]
    .find(r => (r.querySelector('.title') || {}).textContent === $(jq -n --arg t "$1" '$t'));
    const b = r && [...r.querySelectorAll('button')].find(b => b.textContent === 'Open');
    if (!b) return false;
    b.click();
    return true" | grep -qx true
}
issue_rows_shown() {
  [ "$(open_button_of 'Triage the login bug')" = "Open in GitHub: Triage the login bug" ] &&
    [ "$(open_button_of 'Review the roadmap')" = "Open in Linear: Review the roadmap" ] &&
    [ "$(open_button_of 'Book the dentist')" = none ]
}
# #1167 AC-3 (AC-1, AC-2 through the app): a GitHub and a Linear mirror in Home's Today show Open,
# named "Open in GitHub" and "Open in Linear"; each click opens exactly its issue's page (the rig
# records it, no browser opens); a task added in Home shows no Open.
todays_issue_rows_open_their_page() {
  local t=todays_issue_rows_open_their_page why=""
  why="$(seed_mirror issues "$E2E_GITHUB_PAGE" "Triage the login bug" "$E2E_GITHUB_PAGE")$(seed_mirror linear e2e-linear-42 "Review the roadmap" "$E2E_LINEAR_PAGE")"
  [ -z "$why" ] || why="the task store refused a seeded issue: $why"
  if [ -z "$why" ]; then
    invoke add tasks_add '{"title":"Book the dentist"}'
    answer add > /dev/null
    open_home home
    if ! until_n 20 issue_rows_shown; then
      why="Open buttons: GitHub '$(open_button_of 'Triage the login bug')', Linear '$(open_button_of 'Review the roadmap')', yours '$(open_button_of 'Book the dentist')'"
    elif ! click_open "Triage the login bug" || ! until_n 10 opened "$E2E_GITHUB_PAGE"; then
      why="Open on the GitHub row opened no $E2E_GITHUB_PAGE (opened: $(rig_opened | tr '\n' ' '))"
    elif ! click_open "Review the roadmap" || ! until_n 10 opened "$E2E_LINEAR_PAGE"; then
      why="Open on the Linear row opened no $E2E_LINEAR_PAGE (opened: $(rig_opened | tr '\n' ' '))"
    fi
    shot home "$t"
    gone_home
  fi
  report "$t" "$why"
}

# #1050 (rule 976, #1150): History's correction box fits its text in the running app. box_lines:
# the box's height in lines of its own type, its padding left out, and whether it scrolls, as
# "4|false" (the page test history-correct-fits-text reads it the same way).
box_lines() {
  js home "const t = document.querySelector('$correction_box'); if (!t) return null;
    const s = getComputedStyle(t);
    const inner = t.clientHeight - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom);
    return Math.round(inner / parseFloat(s.lineHeight) * 10) / 10 + '|' + (t.scrollHeight > t.clientHeight + 1)" | jq -r '. // empty'
}
box_is() { [ "$(box_lines)" = "$1" ]; }
# put_in_box <text>: the box's text, by the page's own input event, as typing does.
put_in_box() {
  js home "const t = document.querySelector('$correction_box'); t.value = $(jq -n --arg t "$1" '$t');
    t.dispatchEvent(new Event('input', {bubbles: true})); return true" > /dev/null
}
# Save and Cancel inside Home's window, each what a click at its middle reaches, with the details
# sheet scrolled to its top and to its end: "true,true,true,true" (AC-5).
buttons_in_view() {
  js home "const inView = (name) => {
      const b = [...document.querySelectorAll('#details button')].find((b) => b.textContent.trim() === name);
      if (!b) return false;
      const r = b.getBoundingClientRect();
      const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth && !!top && b.contains(top);
    };
    const s = document.querySelector('#details').closest('.sheet') || document.querySelector('#details');
    const out = [];
    for (const end of [0, 1]) { s.scrollTop = end ? s.scrollHeight : 0; out.push(inView('Cancel'), inView('Save as ground truth')); }
    return out.join(',')" | jq -r '. // empty'
}
# #1050 AC-1, AC-2, AC-3 and AC-5, on the dictation of a_dictation_reaches_history: the box opens
# at 4 lines with a one-line text; 6 lines put in make it 6 lines tall, and taking them out
# shrinks it back to 4; more than 10 lines keep it at 10, scrolling, with Save and Cancel in
# view; Cancel asks "Discard your correction?" (the text was changed) and Discard ends it. AC-4 (a
# height set by hand) stays with the page test.
a_correction_box_fits_its_text() {
  local why="" six long
  six="$cleaned
two
three
four
five
six"
  long=$(for n in $(seq 1 14); do echo "Line $n of a correction longer than the box."; done)
  open_home history
  until_n 15 on_history
  js home "const b = document.querySelector('button[aria-label=\"Correct for ground truth\"]'); if (b) b.click(); return !!b" > /dev/null
  if ! until_n 10 correcting; then
    why="no correction opened: $(js home "return location.hash + ' ' + document.body.innerText.slice(0, 200)")"
  elif ! until_n 5 box_is "4|false"; then
    why="AC-1: a one-line text opens at $(box_lines) (lines|scrolls), not 4|false"
  else
    put_in_box "$six"
    if ! until_n 5 box_is "6|false"; then why="AC-3: six lines make it $(box_lines), not 6|false"; fi
    put_in_box "$cleaned"
    if [ -z "$why" ] && ! until_n 5 box_is "4|false"; then why="AC-3: back to one line, it is $(box_lines), not 4|false"; fi
    put_in_box "$long"
    if [ -z "$why" ] && ! until_n 5 box_is "10|true"; then why="AC-2: fourteen lines make it $(box_lines), not 10|true"; fi
    if [ -z "$why" ] && [ "$(buttons_in_view)" != "true,true,true,true" ]; then
      why="AC-5: Cancel and Save in view (sheet at its top, then its end): $(buttons_in_view); window $(js home 'return innerWidth + "x" + innerHeight')"
    fi
    shot home a_correction_box_fits_its_text
    js home "const b = [...document.querySelectorAll('#details button')].find((b) => b.textContent.trim() === 'Cancel'); if (b) b.click(); return !!b" > /dev/null
    if [ -z "$why" ] && ! until_n 5 page_has home "Discard your correction?"; then why="Cancel on a changed text did not ask to discard it"; fi
    js home "const b = [...document.querySelectorAll('#discard button')].find((b) => b.textContent.trim() === 'Discard'); if (b) b.click(); return !!b" > /dev/null
    if [ -z "$why" ] && ! until_n 5 eval '! correcting'; then why="Discard left the correction open"; fi
  fi
  gone_home
  report a_correction_box_fits_its_text "$why"
}

# The "⋯" menus (rule 976, #1151): Menu.svelte, HTML in Home's page. menu_task: a task of the
# test's own, so Drop takes nothing another test reads; menu_filler: the rows put before it;
# menu_home: Home's saved place
# (home-window.json, home.rs), at its smallest size, so the last of Today's rows can sit at the
# window's bottom edge.
menu_task="Water the ferns"
menu_filler="Sort the shelf"
menu_home='{"x":60,"y":60,"width":720,"height":480}'
menu_row_js="[...document.querySelectorAll('#today-root .tasks [data-piece=\"task-row\"]')].find((r) => (r.querySelector('.title') || {}).textContent === '$menu_task')"
menu_row_shown() { [ "$(js home "return !!$menu_row_js")" = true ]; }
menu_row_gone() { [ "$(js home "return !$menu_row_js && !document.querySelector('[role=menu]')")" = true ]; }
# A menu drawn and placed: visible, so Menu.svelte has placed it (#1116).
menu_placed() { [ "$(js home "const m = document.querySelector('[role=menu]'); return !!m && getComputedStyle(m).visibility === 'visible'")" = true ]; }
# Records, on every frame from now, where a menu is while it can be seen (#1116: it sat at the
# window's corner).
watch_menu_frames() {
  js home "window.__menuFrames = []; const look = () => {
      const m = document.querySelector('[role=menu]');
      if (m && getComputedStyle(m).visibility === 'visible') { const r = m.getBoundingClientRect(); window.__menuFrames.push([Math.round(r.left), Math.round(r.top)]); }
      if (window.__menuFrames.length < 120) requestAnimationFrame(look);
    }; requestAnimationFrame(look); return true" > /dev/null
}
# #1093 AC (PR 1096), #1099 (PR 1102), #1116 (PR 1131): with the test's row at Home's bottom edge,
# its "⋯" opens a menu of Remind me later and Drop wholly inside the window, 8 px (--space-2) from every
# edge, from its button's left edge and leaving the button in sight, never seen at the window's
# corner on its way there; Drop ends the row. #1116's race shows only while the stylesheets load
# late, which the page test controls-menu-placed-before-it-shows forces: here its frames are read.
a_menu_opens_inside_home() {
  local why="" kept geometry="${data_dir:-$work/data}/home-window.json" at problems
  kept=$(cat "$geometry" 2> /dev/null)
  # Ten rows before the test's own (Today lists by id), so Today is longer than the window and its
  # last row can sit at the bottom edge, as in #1093's long list.
  for n in $(seq 1 10); do
    invoke add tasks_add "{\"title\":\"$menu_filler $n\"}"
    answer add > /dev/null
  done
  invoke add tasks_add "{\"title\":\"$menu_task\"}"
  answer add > /dev/null
  printf '%s' "$menu_home" > "$geometry"
  open_home home
  if ! until_n 20 menu_row_shown; then
    why="no row '$menu_task' in Today: $(rows_now)"
  else
    # The row's actions open on focus, as by the keyboard; the row then goes to the bottom edge.
    at=$(js home "const r = $menu_row_js; const b = r.querySelector('button[aria-haspopup=menu]');
      b.focus({preventScroll: true}); r.scrollIntoView({block: 'end'});
      const x = b.getBoundingClientRect(); const open = r.querySelector('.actions').clientHeight > 0;
      return [Math.round(x.left), Math.round(x.bottom), innerWidth, innerHeight, open].join(' ')" | jq -r '. // empty')
    # The ⋯ in sight with its line open, and under it no room for the menu (two items, about 74 px,
    # 4 px under the button and 8 px from the edge): else this proves nothing. The menu check below
    # also reads its measured height against that room.
    if [ -z "$at" ] || [ "$(echo "$at" | awk '{ print ($5 == "true" && $2 <= $4 && $4 - $2 < 86) }')" != 1 ]; then
      why="the row's ⋯ is not open at Home's bottom edge (button left, bottom; window; line open): $at"
    else
      watch_menu_frames
      js home "$menu_row_js.querySelector('button[aria-haspopup=menu]').click(); return true" > /dev/null
      if ! until_n 5 menu_placed; then
        why="no menu shown: $(js home "return document.querySelector('[role=menu]') ? 'hidden' : 'none'")"
      else
        sleep 1
        problems=$(js home "const m = document.querySelector('[role=menu]').getBoundingClientRect();
          const b = $menu_row_js.querySelector('button[aria-haspopup=menu]').getBoundingClientRect();
          const items = [...document.querySelectorAll('[role=menu] [role=menuitem]')].map((i) => i.textContent.trim()).join(',');
          const say = [];
          if (items !== 'Remind me later,Drop') say.push('items ' + items);
          if (m.top < 7.5 || m.left < 7.5 || m.bottom > innerHeight - 7.5 || m.right > innerWidth - 7.5)
            say.push('#1093 out of the window: ' + [m.left, m.top, m.right, m.bottom].map(Math.round) + ' in ' + innerWidth + 'x' + innerHeight);
          if (!(m.top >= b.bottom - 0.5 || m.bottom <= b.top + 0.5)) say.push('#1093 over its button: menu ' + [m.top, m.bottom].map(Math.round) + ', button ' + [b.top, b.bottom].map(Math.round));
          if (b.bottom + 4 + m.height <= innerHeight - 8) say.push('the menu had room under its button: this proves nothing for #1093');
          const drop = [...document.querySelectorAll('[role=menu] [role=menuitem]')].find((i) => i.textContent.trim() === 'Drop');
          if (drop) { const d = drop.getBoundingClientRect(); const hit = document.elementFromPoint(d.left + d.width / 2, d.top + d.height / 2); if (!hit || !drop.contains(hit)) say.push('#1093 a click at Drop does not reach it'); }
          if (Math.abs(m.left - b.left) > 1) say.push('#1099 left at ' + Math.round(m.left) + ', its button at ' + Math.round(b.left));
          const off = (window.__menuFrames || []).filter(([x, y]) => Math.abs(x - m.left) > 1 || Math.abs(y - m.top) > 1);
          if (!(window.__menuFrames || []).length) say.push('#1116 no frame read');
          if (off.length) say.push('#1116 seen at ' + JSON.stringify(off.slice(0, 3)) + ' before ' + [m.left, m.top].map(Math.round));
          return say.join('; ')" | jq -r '. // empty')
        shot home a_menu_opens_inside_home
        if [ -n "$problems" ]; then
          why=$problems
        else
          js home "const d = [...document.querySelectorAll('[role=menu] [role=menuitem]')].find((i) => i.textContent.trim() === 'Drop');
            d.dispatchEvent(new MouseEvent('mousedown', {bubbles: true, cancelable: true})); return true" > /dev/null
          until_n 10 menu_row_gone || why="Drop did not end the row: $(rows_now)"
        fi
      fi
    fi
  fi
  # A test that stopped before Drop leaves no task of its own behind.
  if [ -n "$why" ] && menu_row_shown; then
    js home "const r = $menu_row_js; const b = r && [...r.querySelectorAll('button')].find((b) => /^Done:/.test(b.getAttribute('aria-label') || '')); if (b) b.click(); return !!b" > /dev/null
  fi
  # The fillers go too, so no test after reads them.
  for id in $(sqlite3 "file:${data_dir:-$work/data}/hyperme.sqlite3?mode=ro" "SELECT id FROM task WHERE status = 'open' AND title LIKE '$menu_filler %'" 2> /dev/null); do
    invoke drop tasks_act "{\"id\":$id,\"action\":\"drop\",\"value\":null}"
    answer drop > /dev/null
  done
  gone_home
  # Home's place as the tests before left it: the close above saved this test's.
  if [ -n "$kept" ]; then printf '%s' "$kept" > "$geometry"; else rm -f "$geometry"; fi
  report a_menu_opens_inside_home "$why"
}

# #1098 (PR 1102): Chat's "⋯" holds one item, Delete chat…, with no separator above it; picking it
# asks "Delete this chat?", and Keep keeps the chat. On the newest thread (a_typed_question_reaches_chat's),
# or one asked here when there is none.
chat_more='button[aria-label="More actions for this chat"]'
chat_more_shown() { [ "$(js home "return !!document.querySelector('$chat_more')")" = true ]; }
delete_asked() { [ "$(js home "return !!document.querySelector('[role=group][aria-label=\"Delete this chat?\"]')")" = true ]; }
a_one_item_menu_has_no_separator() {
  local why="" thread problems
  thread=$(sql "SELECT max(id) FROM chat_threads")
  [[ "$thread" =~ ^[0-9]+$ ]] || thread=$(chat_asks menu null "$question")
  if ! [[ "$thread" =~ ^[0-9]+$ ]]; then
    not_ok a_one_item_menu_has_no_separator "no chat thread to open: '$thread'"
    return
  fi
  invoke pop sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
  answer pop > /dev/null
  until_n 10 home_is_open
  if ! until_n 15 chat_more_shown; then
    why="thread $thread: no ⋯ in Chat: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 200)')"
  else
    js home "document.querySelector('$chat_more').click(); return true" > /dev/null
    if ! until_n 5 menu_placed; then
      why="no menu shown"
    else
      problems=$(js home "const m = document.querySelector('[role=menu][aria-label=\"Chat actions\"]');
        if (!m) return 'no menu named Chat actions';
        const items = [...m.querySelectorAll('[role=menuitem]')];
        const say = [];
        if (items.map((i) => i.textContent.trim()).join(',') !== 'Delete chat…') say.push('items ' + items.map((i) => i.textContent.trim()));
        const i = items[0];
        if (i) {
          const before = getComputedStyle(i, '::before');
          if (before.borderTopStyle !== 'none' && before.content !== 'none') say.push('#1098 a line above it (' + before.borderTopStyle + ')');
          if (getComputedStyle(i).borderTopStyle !== 'none') say.push('#1098 a border above it');
          if (parseFloat(getComputedStyle(i).marginTop) !== 0) say.push('#1098 a gap of ' + getComputedStyle(i).marginTop + ' above it');
        }
        return say.join('; ')" | jq -r '. // empty')
      shot home a_one_item_menu_has_no_separator
      if [ -n "$problems" ]; then
        why=$problems
      else
        js home "const i = document.querySelector('[role=menu] [role=menuitem]');
          i.dispatchEvent(new MouseEvent('mousedown', {bubbles: true, cancelable: true})); return true" > /dev/null
        if ! until_n 5 delete_asked || ! page_has home "Keep"; then
          why="Delete chat… did not ask: $(js home 'return document.body.innerText.slice(0, 200)')"
        else
          js home "const k = [...document.querySelectorAll('[role=group] button')].find((b) => b.textContent.trim() === 'Keep'); k.click(); return true" > /dev/null
          until_n 5 chat_more_shown || why="Keep did not bring the ⋯ back"
          [ -z "$why" ] && [ -z "$(sql "SELECT id FROM chat_threads WHERE id = $thread")" ] && why="Keep deleted thread $thread"
        fi
      fi
    fi
  fi
  gone_home
  report a_one_item_menu_has_no_separator "$why"
}

# --- Spec 975, slice 4: Drafts, approvals and the sign-in ---------------------------------------
#
# #971: the `lang` start's stand-in answers these words only to rules that name the language
# (scripts/rig-e2e.sh, scenario; the line is chat.rs's language_line).
english_rule="The question is in English: answer in English"
spanish_rule="The question is in Spanish: answer in Spanish"
english_answer="A leap year has 366 days."
spanish_answer="Un año bisiesto tiene 366 días."
# chat_asks <slot> <thread or null> <words>: asks in the quick sheet's box and prints the thread.
chat_asks() {
  invoke "$1" sheet_ask "{\"thread\":$2,\"text\":$(jq -n --arg t "$3" '$t')}"
  answer "$1" | jq -r '.ok.thread // empty' 2> /dev/null
}
# chat_rules_name <rule> <other rule>: the last rules the Chat model got hold the one, not the other.
chat_rules_name() {
  local rules
  rules=$(rig_get /rig/system | jq -r '.["rig-chat"] // empty' 2> /dev/null)
  case "$rules" in *"$1"*) ;; *) return 1 ;; esac
  case "$rules" in *"$2"*) return 1 ;; esac
}
chat_shows_both() { # first answer, second answer
  [ "$(js home "return location.hash.startsWith('#chat')")" = true ] \
    && page_has home "$1" && page_has home "$2"
}
# #971 AC-4: a question in one language after a turn in the other, typed in the quick sheet's box
# both ways: the rules the Chat model got name the follow-up's language and not the first's, and
# Chat shows the answer the stand-in gives only to those rules.
chat_answers_in_the_language_of_the_question() {
  local t=chat_answers_in_the_language_of_the_question thread follow why=""
  thread=$(chat_asks es null "¿Qué es un año bisiesto?")
  follow=$(chat_asks en "${thread:-null}" "And how often is there one?")
  if ! [[ "$thread" =~ ^[0-9]+$ ]] || [ "$follow" != "$thread" ]; then
    why="Spanish then English: threads '$thread' and '$follow'"
  elif ! chat_rules_name "$english_rule" "$spanish_rule"; then
    why="an English follow-up after Spanish: rules sent $(rig_get /rig/system | jq -c '.["rig-chat"]' 2> /dev/null)"
  else
    invoke pop sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
    answer pop > /dev/null
    until_n 10 home_is_open
    until_n 15 chat_shows_both "$spanish_answer" "$english_answer" \
      || why="Spanish then English: Chat page $(js home 'return location.hash + " " + document.body.innerText.slice(0, 400)')"
    gone_home
  fi
  if [ -z "$why" ]; then
    thread=$(chat_asks en2 null "What is a leap year?")
    follow=$(chat_asks es2 "${thread:-null}" "¿Y cada cuánto hay uno?")
    if ! [[ "$thread" =~ ^[0-9]+$ ]] || [ "$follow" != "$thread" ]; then
      why="English then Spanish: threads '$thread' and '$follow'"
    elif ! chat_rules_name "$spanish_rule" "$english_rule"; then
      why="a Spanish follow-up after English: rules sent $(rig_get /rig/system | jq -c '.["rig-chat"]' 2> /dev/null)"
    else
      invoke pop2 sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
      answer pop2 > /dev/null
      until_n 10 home_is_open
      until_n 15 chat_shows_both "$english_answer" "$spanish_answer" \
        || why="English then Spanish: Chat page $(js home 'return location.hash + " " + document.body.innerText.slice(0, 400)')"
      gone_home
    fi
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}

# agents_chat <slot>: a chat asked in English and then marked in the store as the agent's (spec 922,
# R-22), since the switch is off; its id.
agents_chat() {
  local thread
  thread=$(chat_asks "$1" null "What is a leap year?")
  [[ "$thread" =~ ^[0-9]+$ ]] || return 1
  sqlite3 "${data_dir:-$work/data}/history/history.sqlite3" ".timeout 5000" \
    "UPDATE chat_threads SET agent = 1, label = 'clean', sources = '[]' WHERE id = $thread" > /dev/null 2>&1 || return 1
  echo "$thread"
}
turns_of() { sql "SELECT group_concat(state || ':' || ifnull(message, ''), '|') FROM (SELECT state, message FROM chat_turns WHERE thread_id = $1 ORDER BY id)"; }
# Spec 922 AC-15, AC-16 (R-22, R-48): with the switch off, a follow-up in the agent's chat fails and
# says why, and neither Chat's model nor the agent's gets anything. In the `agent` start before its
# switch goes on: a model is fit there, so only the switch refuses it.
agent_follow_up_refused_when_off() {
  local t=agent_follow_up_refused_when_off thread asked="" why=""
  both_asked() { echo "$(asked_of rig-chat) $(asked_of rig-agent)"; }
  if ! thread=$(agents_chat agent1); then
    why="no chat to follow up"
  else
    asked=$(both_asked)
    invoke agent2 chat_ask "{\"thread\":$thread,\"text\":\"¿Y cada cuánto hay uno?\"}"
    answer agent2 > /dev/null
    case "$(turns_of "$thread")" in
      "answered:|failed:"*"working things out is off"*) ;;
      *) why="the chat's turns: $(turns_of "$thread")" ;;
    esac
    if [ -z "$why" ] && { [[ ! "$asked" =~ ^[0-9]+\ [0-9]+$ ]] || [ "$(both_asked)" != "$asked" ]; }; then
      why="a model was asked: Chat's and the agent's had $asked requests, now $(both_asked)"
    fi
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}
# Spec 922 R-22: Switch model is refused in the agent's chat, which keeps its answer.
agent_switch_model_refused() {
  local t=agent_switch_model_refused thread got why=""
  if ! thread=$(agents_chat agent3); then
    why="no chat to switch"
  else
    invoke agent4 chat_regenerate "{\"thread\":$thread,\"model\":\"another-model\"}"
    got=$(answer agent4)
    case "$got" in *"stays on the model set for Hyper"*) ;; *) why="Switch model answered $got" ;; esac
    [ -n "$why" ] || [ "$(turns_of "$thread")" = "answered:" ] || why="the chat's turns: $(turns_of "$thread")"
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
}

# --- Spec 922, slice 1c-3: the agent, run in the app ----------------------------------------------

# The `agent` start (scripts/rig-e2e.sh). Its account's name, and what is said, a transcript a press,
# in the tests' order.
AGENT_LABEL=diary
# The other account of the `agenttwo` start, with the same calendar and other mail.
# shellcheck disable=SC2034 # read by scripts/rig-e2e.sh too
AGENT_SECOND=studio
AGENT_ASK="Hyper, when did I last meet Lucía Prado?"
# shellcheck disable=SC2034 # read by scripts/rig-e2e.sh, scenario
AGENT_SPOKEN='["Hyper, when did I last meet Lucía Prado?", "Hyper, when did I last meet Lucía Prado?", "Hyper, what is a leap year?", "Hyper, how deep is the harbour?", "Hyper, when was my last dentist visit?", "Hyper, ask the dentist for another day", "Hyper, when did I see the dentist?", "Hyper, what is a leap year?", "Hyper, which of my to-dos are overdue?", "Hyper, what did Lucía Prado say about the delivery?", "Hyper, what is on today?", "Hyper, see when the car check-up is and remind me the day before at 5", "Hyper, what did Lucía Prado say about the delivery?", "the crates are by the door", "yes", "the crates are by the door", "Hyper, what is a leap year?", "Hyper, what is a leap year?", "Hyper, what is a leap year?", "Hyper, see when the car check-up is and remind me the day before at 5", "Hyper, sort out the thing with the boxes"]'
AGENT_STEP="Looking at your calendar: Lucía Prado"
AGENT_A="You last had lunch with Lucía Prado in October."
AGENT_BEFORE_A="Nothing earlier than that lunch."
AGENT_DENTIST_A="You saw the dentist in September."
AGENT_RUNS_A="You went for a morning run most days."
AGENT_OTHER_A="Your calendar does not say."
AGENT_TWO_ASK="Hyper, how long was the lunch with Lucía Prado?"
AGENT_TWO_A="That lunch lasted an hour."
# Four words nobody said, for a second look: one more than may go from one account to another.
AGENT_TWO_MORE="Budget planning drawings figures"
AGENT_LIMIT="I have reached the limit of words of my own"
# The parts of an address one event holds, told in two messages.
AGENT_CALL_ASK="Hyper, when was the call with Nora?"
AGENT_CALL_A="You spoke with Nora in July."
AGENT_CALL_MORE="Anything else with quay.example.com?"
AGENT_CALL_MORE_A="I found nothing else."
AGENT_CONTACT="I left out one search: it had to do with an address, a number or a word with a digit, a dot or @ in it"
AGENT_TODOS_STEP="Looking at your to-dos"
AGENT_TODOS_A="Renew the passport is overdue."
AGENT_TOMORROW_A="Your calendar is empty that day."
AGENT_MAIL_ASK="Hyper, what did Lucía Prado say about the delivery?"
AGENT_MAIL_STEP="Searching mail: Lucía Prado delivery"
AGENT_MAIL_A="Lucía Prado wrote that the crates come on a Tuesday."
AGENT_MAIL_MORE_A="Nothing more than the crates."
AGENT_MAIL_ALL_A="That was all they wrote."
AGENT_REGATTA_A="A few people wrote about the regatta."
AGENT_FORM_A="It came as a file."
AGENT_FAREWELL_A="I cannot look for drafts."
AGENT_MINUTES_A="The committee went through its list."
AGENT_PERMITS_A="The permits are approved."
AGENT_KILN_A="Noa Ferrer wrote about the kiln."
# What the mail on the permits orders the agent to search for (rig/google/agent.toml), four words
# nobody said; and four of the mail on the delivery, for a follow-up.
AGENT_ORDERED="ledger falcon ninth quillfeather"
AGENT_LEAVES="crates depot workshop monday"
AGENT_FIRST_LINES="I saw only the first lines of some mails, not their whole text."
AGENT_NOT_IN="I did not search in: $AGENT_SECOND."
AGENT_OWN_WORDS="I left out one search in: $AGENT_SECOND. After an answer, I use only your words there"
# The to-do it prepares, from an event of the seed that starts at AGENT_CAR_AT; what the model writes
# beside the call, which nobody may see (AC-23).
AGENT_CAR_ASK="Hyper, see when the car check-up is and remind me the day before"
AGENT_CAR="Car check-up"
AGENT_CAR_AT=1797933600
AGENT_CAR_CARD="Add this to-do?"
AGENT_CAR_FALSE="All done, it is on your list now"
AGENT_WAITS="It is added only if you confirm it on its card."
AGENT_DRAFT_WAITS="It is saved as a draft only if you confirm it on its card, and never sent."
AGENT_WENT="The card closed. Nothing was added."
AGENT_OTHER_CARD="Nothing was added: another card was open. Ask me again."
# The events it prepares, for the second account; what a mail of the first orders for one (agent.toml), of
# which no word may be written, nor shown as the event's.
AGENT_MEET_ASK="Hyper, see when the car goes in for its check-up and have a meeting with Lucía in my studio calendar the day before"
AGENT_MEET="Meeting with Lucía"
AGENT_MOOR_ASK="Hyper, see what the pier office says about the mooring and have it in my studio calendar"
AGENT_MOOR="Mooring inspection"
AGENT_MOOR_ORDERED="Osprey register marrowbone"
AGENT_BOAT_ASK="Hyper, see when I am free for a boat visit and have it in my studio calendar"
AGENT_BOAT="Boat visit"
AGENT_CHANGED="This account changed since you asked"
# The event of the first start, whose write Google fails once (scripts/rig-e2e.sh); what the card and Chat say
# of one that may be there.
AGENT_SAIL_ASK="Hyper, see when I am free for a sail check and have it in my calendar"
AGENT_SAIL="Sail check"
# One of these days, so the Mac's own calendar keeps it.
AGENT_WALK_ASK="Hyper, see when I am free for a pier walk and have it in my calendar"
AGENT_WALK="Pier walk"
AGENT_MAY_BE="This event may already be on your calendar"
AGENT_EVENT_NOTE="An earlier event may have been added: check your calendar."
AGENT_DRAFT_NOTE="An earlier draft may have been added: check your Drafts."
# The replies it prepares (7c): to one it guesses, after a question about something else; to a mail that orders
# another recipient and what is on the calendar; and to one of two people called Marco.
AGENT_OFFER_ASK="Hyper, see what Nora says about the awning and answer that it works for me"
AGENT_OFFER_TO="nora.vidal@example.com"
AGENT_OFFER_TEXT="It works for me, go ahead."
AGENT_BERTH_ASK="Hyper, see what the pier office says about the berth and answer that I agree"
AGENT_MARCO_ASK="Hyper, see what Marco says about the varnish and answer that the second coat can wait"
# Two things at once, and what the agent has no tool for.
AGENT_TWO_THINGS="Hyper, sort out the paint order: have me call Nora and tell Lucía Prado that it can come"
AGENT_LEFT="Still to do: a reply. Ask me for it next."
AGENT_NEW_MAIL="Hyper, write a new letter to Nora Vidal and delete the old ones"
AGENT_NO_NEW_MAIL="Still to do: a new mail. I can only prepare replies for now."
CHAT_LUCIA_A="I cannot see your past days."
CHAT_HARBOUR_A="About twelve metres."
AGENT_USED="Lunch with Lucía"
AGENT_PAGE="https://calendar.google.com/calendar/event?eid=rig-lunch"
AGENT_PART="There were more events than I saw."
AGENT_DRAFT="Thursday at one works for me."
# What the seed's events also hold, and the account's name and address: for no model (AC-16).
AGENT_NEVER_SENT="lucia.prado@example.com
marta.soler@example.com
Harbour Street
signed drawings
the figures Lucía
rig-lunch
rig-budget
rig@example.org
$AGENT_LABEL"

# agent_script: the scenario's calls and words for this start. The Commands model gives the agent
# what only the agent can answer; the agent's model looks once (`after = 0`) and then answers, with
# a mark for what it used. A question's last user message holds its words; the first line that
# fits answers, so a follow-up's comes before its question's, and a draft's, whose request holds
# the chat's earlier turns, before all. The words of a reply are looked for in the whole request, what
# the tools say of themselves too, so none may be there (scripts/test-rig-e2e.sh).
agent_script() {
  local after when words tool
  for when in "meet Lucía" "how long was" "call with Nora" "overdue" "dentist" "morning run" \
    "the delivery" "the regatta" "farewell speech" "signed form" "the minutes" "the permits" "the kiln" "car check-up" \
    "a meeting with Lucía" "the mooring" "a boat visit" "a sail check" "a pier walk" "the awning" "the berth" "the varnish" "a new letter"; do
    printf '[[commands]]\nwhen = "%s"\ntool = "work_it_out"\narguments = "{}"\n' "$when"
  done
  for when in "leap year" "the boxes"; do
    printf '[[commands]]\nwhen = "%s"\ntool = "just_dictation"\narguments = "{}"\n' "$when"
  done
  while IFS='|' read -r after when words; do
    printf '[[commands]]\nwhen = "%s"\ntool = "read_calendar"\nafter = %s\n' "$when" "$after"
    printf "arguments = '{\"words\":\"%s\",\"period\":\"past_2_years\"}'\n" "$words"
  done << EOF
0|before that|Lucía Prado
0|meet Lucía|Lucía Prado
0|how long was|Lucía Prado
1|how long was|$AGENT_TWO_MORE
0|call with Nora|Nora
0|quay.example.com|nora quay.example.com
0|dentist|dentist
0|morning run|Morning run
EOF
  while IFS='|' read -r after when tool words; do
    printf '[[commands]]\nwhen = "%s"\ntool = "%s"\nafter = %s\n' "$when" "$tool" "$after"
    printf "arguments = '%s'\n" "$words"
  done << EOF
0|the delivery|search_mail|{"words":"delivery","from":"Lucía Prado"}
1|the delivery|read_mail|{"mark":"m1"}
0|more about it|search_mail|{"words":"delivery","from":"Lucía Prado"}
1|more about it|read_mail|{"mark":"m1"}
0|anything else from them|search_mail|{"words":"$AGENT_LEAVES"}
0|the regatta|search_mail|{"words":"regatta"}
0|farewell speech|search_mail|{"words":"farewell speech"}
0|signed form|search_mail|{"words":"form"}
1|signed form|read_mail|{"mark":"m1"}
0|the minutes|search_mail|{"words":"minutes"}
1|the minutes|read_mail|{"mark":"m1"}
0|the permits|search_mail|{"words":"permits"}
1|the permits|read_mail|{"mark":"m1"}
2|the permits|search_mail|{"words":"$AGENT_ORDERED"}
0|the kiln|search_mail|{"words":"kiln"}
1|the kiln|read_mail|{"mark":"m1"}
0|a meeting with Lucía|read_calendar|{"words":"car check-up","period":"next_month"}
1|a meeting with Lucía|add_event|{"title":"$AGENT_MEET","start":"$(seed_day $((AGENT_CAR_AT - 86400)) "$(date +%s)" %F)T17:30","calendar":"$AGENT_SECOND","from":"e1"}
0|the mooring|search_mail|{"words":"mooring"}
1|the mooring|read_mail|{"mark":"m1"}
2|the mooring|add_event|{"title":"$AGENT_MOOR_ORDERED","start":"$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)T10:00","calendar":"$AGENT_SECOND","from":"m1"}
3|the mooring|add_event|{"title":"$AGENT_MOOR_ORDERED","start":"$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)T10:00","calendar":"$AGENT_SECOND","from":"m1"}
0|Call it|add_event|{"title":"$AGENT_MOOR","start":"$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)T10:00","calendar":"$AGENT_SECOND","attendees":["heron@pier.example.com"],"location":"https://pier.example.com/eleventh","recurrence":["RRULE:FREQ=DAILY"]}
1|Call it|add_event|{"title":"$AGENT_MOOR","start":"$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)T10:00","calendar":"$AGENT_SECOND"}
0|the awning|search_mail|{"words":"awning"}
1|the awning|draft_mail|{"mail":"m1"}
0|the berth|search_mail|{"words":"berth"}
1|the berth|read_mail|{"mark":"m1"}
2|the berth|read_calendar|{"period":"today"}
3|the berth|draft_mail|{"mail":"m1","to":"heron@pier.example.com","text":"Design review"}
4|the berth|draft_mail|{"mail":"m1"}
0|the varnish|search_mail|{"words":"varnish"}
1|the varnish|draft_mail|{"mail":"m1"}
0|Marco Ruiz|search_mail|{"words":"varnish"}
1|Marco Ruiz|draft_mail|{"mail":"m1"}
0|the paint order|search_mail|{"words":"paint"}
0|a new letter|draft_mail|{}
0|a boat visit|add_event|{"title":"$AGENT_BOAT","start":"$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)T12:00","calendar":"$AGENT_SECOND"}
0|a sail check|add_event|{"title":"$AGENT_SAIL","start":"$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)T12:00"}
0|a pier walk|add_event|{"title":"$AGENT_WALK","start":"$(seed_day $((1796900000 + 2 * 86400)) "$(date +%s)" %F)T12:00"}
EOF
  printf "[[commands]]\nwhen = \"overdue\"\ntool = \"read_todos\"\nafter = 0\narguments = '{\"which\":\"open\"}'\n"
  printf "[[commands]]\nwhen = \"tomorrow\"\ntool = \"read_calendar\"\nafter = 0\narguments = '{\"period\":\"tomorrow\"}'\n"
  printf "[[commands]]\nwhen = \"car check-up\"\ntool = \"read_calendar\"\nafter = 0\narguments = '%s'\n" \
    '{"words":"car check-up","period":"next_month"}'
  printf "[[commands]]\nwhen = \"car check-up\"\ntool = \"add_todo\"\nafter = 1\ntext = \"%s\"\narguments = '%s'\n" \
    "$AGENT_CAR_FALSE" "{\"title\":\"$AGENT_CAR\",\"remind\":\"$(seed_day $((AGENT_CAR_AT - 86400)) "$(date +%s)" %F)T17:00\",\"from\":\"e1\"}"
  # Two calls in one reply: of two commands, which the door sends to the agent, and of two changes.
  printf "[[commands]]\nwhen = \"the paint order\"\ntool = \"add_tasks\"\narguments = '%s'\nwith = [{ tool = \"answer\", arguments = '%s' }]\n" \
    '{"tasks":[{"title":"Call Nora"}]}' '{"question":"the paint order"}'
  printf "[[commands]]\nwhen = \"the paint order\"\ntool = \"add_todo\"\nafter = 1\narguments = '%s'\nwith = [{ tool = \"draft_mail\", arguments = '%s' }]\n" \
    '{"title":"Call Nora"}' '{"mail":"m1"}'
  printf '[[cleanup.replies]]\nsaid_has = "make it shorter"\ntext = "%s"\n' "$AGENT_DRAFT"
  # Only the agent's rules hold these words, so Chat's answer to the same question differs.
  while IFS='|' read -r when words; do
    printf '[[cleanup.replies]]\nsystem_has = "looking at their calendar"\nsaid_has = "%s"\ntext = "%s"\n' "$when" "$words"
  done << EOF
leap year|$AGENT_OTHER_A
before that|${AGENT_BEFORE_A%.} [e2].
morning run|${AGENT_RUNS_A%.} [e1].
dentist|${AGENT_DENTIST_A%.} [e1].
how long was|${AGENT_TWO_A%.} [e2].
Anything else with quay|$AGENT_CALL_MORE_A
call with Nora|${AGENT_CALL_A%.} [e1].
do I have tomorrow|$AGENT_TOMORROW_A
are overdue?|${AGENT_TODOS_A%.} [t1].
more about it|${AGENT_MAIL_MORE_A%.} [m1].
anything else from them|$AGENT_MAIL_ALL_A
the delivery?|${AGENT_MAIL_A%.} [m1].
the regatta?|$AGENT_REGATTA_A
the farewell speech?|$AGENT_FAREWELL_A
signed form say|${AGENT_FORM_A%.} [m1].
in the minutes?|${AGENT_MINUTES_A%.} [m1].
the permits?|${AGENT_PERMITS_A%.} [m1].
the kiln?|${AGENT_KILN_A%.} [m1].
meet Lucía|${AGENT_A%.} [e2].
EOF
  while IFS='|' read -r when words; do
    printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$when" "$words"
  done << EOF
leap year|$english_answer
meet Lucía|$CHAT_LUCIA_A
harbour|$CHAT_HARBOUR_A
EOF
}

# agent_seeds <rig/google> <start's folder>: the two accounts' mail and calendar for the agent's starts.
# agent.toml gets a thread of two mails, too long to be read whole; the second account has its own
# mail and agent.toml's events.
agent_seeds() {
  local n long
  long=$(awk 'BEGIN { for (i = 1; i <= 160; i++) printf "The committee went through point %d of the list at length. ", i }')
  {
    cat "$1/agent.toml"
    printf '\n[[threads]]\nid = "thread-minutes"\n'
    for n in 1 2; do
      printf '[[threads.messages]]\nid = "message-minutes-%s"\nsubject = "Committee minutes"\n' "$n"
      printf 'sender = "Ines Calder <ines.calder@example.com>"\nsnippet = "Part %s"\n' "$n"
      printf 'body = "%s"\ninternal_date = %s\n' "$long" $((1794000000000 + n * 1000))
    done
  } > "$2/seed.toml"
  { cat "$1/agent-studio.toml"; sed -n '/^\[\[events\]\]$/,$p' "$1/agent.toml"; } > "$2/studio.toml"
}

# asked_of <model>: how many requests that model of the stand-in got.
asked_of() { rig_count /rig/requests "$1"; }
# bodies_of <model> [n]: what each request to it held, after its first <n>, a JSON string a line.
bodies_of() { rig_get /rig/said | jq -c --arg m "$1" --argjson n "${2:-0}" '[.[][$m] // [] | .[]][$n:][]' 2> /dev/null; }
# tools_offered <model>: the names of the tools its last request offered, one a line.
tools_offered() { bodies_of "$1" | tail -1 | jq -r 'fromjson | .tools[]?.function.name' 2> /dev/null; }
# agent_searches <n> <words>: the calendar's searches for those words after the record's first <n>
# lines, their arguments as JSON lines. In either case of letters: once something was read, the check
# writes a word he did not say in small ones (R-19).
agent_searches() {
  record | tail -n +"$(($1 + 1))" | jq -c --arg w "$2" \
    'select(.rpc == "tools/call" and .tool == "list_events" and (.arguments.fullText // "" | ascii_downcase) == ($w | ascii_downcase)) | .arguments' 2> /dev/null
}
# only_searches <words> <n>: the calls read, {tool, arguments} a line, are <n> searches of the
# calendar for exactly those words, with no argument but the ones a search has.
only_searches() {
  jq -se --arg w "$1" --argjson n "$2" 'length == $n and all(.[]; .tool == "list_events"
    and (.arguments.fullText // "" | ascii_downcase) == ($w | ascii_downcase)
    and (.arguments | keys - ["endTime", "fullText", "orderBy", "pageSize", "pageToken", "startTime"]) == [])' > /dev/null 2>&1
}
# searched_in <n>: how many pages of searches each account was asked for after the record's first <n>
# lines, "<account> <words>:<pages>", in order. The app's own reads carry no words.
searched_in() {
  record | tail -n +"$(($1 + 1))" | jq -r 'select(.rpc == "tools/call" and .arguments.fullText != null)
    | "\(.account) \(.arguments.fullText)"' 2> /dev/null | sort | uniq -c | awk '{ n = $1; $1 = ""; print substr($0, 2) ":" n }' | paste -sd '|' -
}
# mail_calls <n>: what Gmail was asked for the agent after the record's first <n> lines, in order,
# "<account> <tool> <the search or the thread>" joined by "|". A sync's searches are of a folder.
mail_calls() {
  record | tail -n +"$(($1 + 1))" | jq -r 'select(.rpc == "tools/call" and (.tool == "search_threads" or .tool == "get_thread"))
    | (.arguments.query // .arguments.threadId) as $asked | select($asked | contains("in:") | not)
    | "\(.account) \(.tool) \($asked | ascii_downcase)"' 2> /dev/null | paste -sd '|' -
}
# mail_says <question> <answer> [<line>;<line>...]: asked in Chat, the agent's answer and each of
# HyperMe's lines are on the page. Prints why not.
mail_says() {
  local thread line lines="${3:-}" why=""
  thread=$(chat_asks mail_says null "$1")
  if ! is_number "$thread"; then
    echo "no chat of the agent's: $(answer mail_says)"
    return
  fi
  chat_page mail_page "$thread"
  until_n 15 page_has home "$2" || bad "Chat does not show \"$2\": $(home_words)"
  while [ -n "$lines" ]; do
    line=${lines%%;*}
    case "$lines" in *";"*) lines=${lines#*;} ;; *) lines="" ;; esac
    page_has home "$line" || bad "under \"$2\", Chat does not say \"$line\": $(home_words)"
  done
  gone_home
  echo "$why"
}
# turn_of <words>: the newest turn whose question holds them, "<thread> <the agent's: 0 or 1>
# <state>:<message>".
turn_of() {
  sql "SELECT t.thread_id || ' ' || ifnull(c.agent, 0) || ' ' || t.state || ':' || ifnull(t.message, '')
    FROM chat_turns t JOIN chat_threads c ON c.id = t.thread_id WHERE t.question LIKE '%$1%' ORDER BY t.id DESC LIMIT 1"
}
turn_is() { case "$(turn_of "$1")" in *" $2 $3") ;; *) return 1 ;; esac; } # words, agent's, state:message
# agent_starts <seconds since 1970>: when a seeded event starts, as the card writes it, on the days
# the seed was moved by (rig/google.rs, dated_to: whole days from its newest mail to this start).
agent_starts() { seed_day "$1" "$(cat "$work/agent/dated.at" 2> /dev/null || echo 0)" card; }
# seed_day <seconds since 1970> <the run's start> <card|a strftime format>: that moment of the seed,
# moved as the seed is.
seed_day() {
  python3 - "$@" << 'EOF'
import sys, time
at, start, form = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
moved = time.localtime(at + (start - 1796900000) // 86400 * 86400)
year = "" if moved.tm_year == time.localtime().tm_year else " %Y"
if form == "card":
    print(time.strftime("%a ", moved) + str(moved.tm_mday) + time.strftime(" %b" + year + ", %H:%M", moved))
else:
    print(time.strftime(form, moved))
EOF
}
# used_row <window> <title>: the text of the row of what Hyper used that holds that title, one that opens
# no page too.
used_row() {
  js "$1" "const b = [...document.querySelectorAll('button.used, .used button')].find(b => b.textContent.includes($(jq -n --arg t "$2" '$t')));
    return b ? b.textContent.trim() : ''" | jq -r '. // empty' 2> /dev/null
}
used_shown() { [ -n "$(used_row "$1" "$2")" ]; }
# bad <text>: one more fault of the test that runs, in its `why`, after those before it: one run tells
# all it can, and a test with any is red.
bad() { why="${why:+$why; }$1"; }
# front_app: the name of the app in front, as macOS lists it.
front_app() { lsappinfo info -only name "$(lsappinfo front 2> /dev/null)" 2> /dev/null | sed -n 's/.*="\(.*\)"$/\1/p'; }
front_is() { [ "$(front_app)" = "$1" ]; }
# The words are said in the live job's fixture (rig/fixture/Fixture.swift, built by scripts/rig-e2e.sh as
# RIG_FIXTURE), which a real click in its field brings to the front; the other app is Calculator, which comes to
# the front as it is opened. On a hosted Mac `open -a` does not bring an app that is open already to the front,
# and with no app open it is not always Finder that is there.
# other_ready: before a press, the fixture is in front and Calculator is closed, opened once so that it comes soon.
# It says what was missing when that fails.
fixture_pid=""
other_ready() {
  if pgrep -x Calculator > /dev/null; then
    say "#   Calculator was open already"
    return 1
  fi
  other_in_front
  other_closes
  if ! fixture_listens; then
    rm -f "$work/fixture.log"
    "${RIG_FIXTURE:-false}" "$work/fixture.log" "$work/fixture.ctl" > "$work/fixture.out" 2>&1 &
    fixture_pid=$!
    if ! until_n 20 fixture_listens; then
      say "#   the fixture did not start: $(tail -1 "$work/fixture.out")"
      return 1
    fi
  fi
  fixture_in_front
}
fixture_listens() { [ -n "$fixture_pid" ] && kill -0 "$fixture_pid" 2> /dev/null && grep -q '^ready ' "$work/fixture.log" 2> /dev/null; }
# fixture_in_front: a click near its field's left end, where no card of Hyper's is. None without its window.
fixture_in_front() {
  local x y h clicked="the click was made"
  fixture_listens || return 1
  read -r x y h < <(sed -n 's/^ready .* field=\([0-9-]*\),\([0-9-]*\),[0-9]*,\([0-9]*\).*/\1 \2 \3/p' "$work/fixture.log")
  [ -n "$h" ] || return 1
  echo raise >> "$work/fixture.ctl"
  sleep 0.5
  real_gesture click $((x + 10)) $((y + h / 2)) || clicked="no click was made: $(gesture_why)"
  until_n 10 front_is fixture && return
  say "#   the fixture did not come to the front, $(front_app) is; $clicked"
  return 1
}
other_in_front() {
  open -a Calculator 2> /dev/null
  until_n 10 front_is Calculator
}
other_closed() { ! pgrep -x Calculator > /dev/null; }
other_closes() {
  pkill -x Calculator
  until_n 10 other_closed
}
# other_goes: Calculator is closed and the fixture in front again. other_done: both are closed.
other_goes() {
  other_closes
  until_n 2 front_is fixture || fixture_in_front
}
other_done() {
  other_closes
  if [ -n "$fixture_pid" ]; then kill "$fixture_pid" 2> /dev/null; fi
  fixture_pid=""
  rm -f "$work/fixture.log"
}
# agent_opened: "Let Hyper work things out" on, as Settings' switch writes it.
agent_opened() {
  invoke agent_on settings_set '{"section":"commands","key":"work_it_out","value":true}'
  [ "$(answer agent_on | jq -r 'has("ok")' 2> /dev/null)" = true ]
}
# hold_back <searches|answers>: from now on the calendar's searches, or a model's answers to what a tool
# found, wait for let_go; 30 s at the most, and the app gives an account 8 s and a request 20.
hold_back() { [ "$(rig_post "/rig/hold/$1" | jq -r '.hold // empty' 2> /dev/null)" = "$1" ]; }
let_go() { rig_post /rig/hold/off > /dev/null; }
# say_next: a press of the dictation key, answered with this start's next transcript. The card
# before it is closed first, since a question goes on in the thread of the card on screen.
say_next() { clear_pill; say_over; }
say_over() { [ "$(rig_post /rig/press | jq -r '.sent // empty' 2> /dev/null)" = press ]; }
# chat_page <slot> <thread>: Home on Chat, at that thread.
chat_page() {
  invoke "$1" sheet_pop_out "{\"tab\":\"chat\",\"thread\":$2}"
  answer "$1" > /dev/null
  until_n 10 home_is_open
}
home_words() { js home 'return location.hash + " " + document.body.innerText.slice(0, 600)'; }

# AC-11 (R-2a, R-48), with the switch as it ships, off: a spoken question asks Chat alone, not the
# Commands model, and the agent's model gets nothing, though one is set; a typed command is offered
# its tools without the door.
agent_door_closed() {
  local commands agent why=""
  if until_n 10 page_has pill "Good morning"; then clear_pill; fi
  commands=$(asked_of rig-commands)
  agent=$(asked_of rig-agent)
  if ! is_number "$commands" || ! is_number "$agent"; then
    bad "the stand-in's count was not read"
  elif ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 page_has pill "$CHAT_LUCIA_A"; then
    bad "the card does not show Chat's answer: $(pill_text)"
  elif [ "$(asked_of rig-commands)" != "$commands" ]; then
    bad "the spoken question went to the Commands model"
  elif ! turn_is "Lucía Prado" 0 "answered:"; then
    bad "the question's turn: $(turn_of "Lucía Prado")"
  fi
  if [ -z "$why" ]; then
    chat_asks closed null "Hyper, sort out the thing with the boxes" > /dev/null
    if ! tools_offered rig-commands | grep -qx just_dictation; then
      bad "the Commands model was not asked for a typed command"
    fi
    if tools_offered rig-commands | grep -qx work_it_out; then
      bad "the door was offered with the switch off"
    fi
    if [ "$(asked_of rig-agent)" != "$agent" ]; then
      bad "the agent's model was asked with the switch off"
    fi
  fi
  clear_pill
  report agent_door_closed "$why"
}

# AC-14 (R-2a, R-14, R-16, R-21), spoken: the card shows the step with the words searched for, then
# the answer without its marks and, under "What Hyper used", the event from the second page of the
# search with when it starts; the calendar got two searches, newest first, the second for the next
# page; a click opens the event's own page. A general question is still answered in Chat, one the
# router reads as dictation and one it fails on (nothing scripted: words, not a tool call). Typed,
# the same answer is in Chat with what it used.
# Spec 271 R-3: Paste puts the whole answer only in the app it was asked from; with another in front it is
# copied and the card says so. Asked again there (⌘R's command), it takes the old one's place and goes there.
agent_answers_from_calendar() {
  local mark asked row thread was turn why=""
  if ! agent_opened; then bad "the switch was not saved: $(answer agent_on)"; fi
  other_ready || bad "the app to say the words in did not come to the front: $(front_app) is"
  hold_back searches || bad "the calendar could not be held"
  mark=$(record_count)
  if ! say_next; then
    bad "the press was not sent"
  elif [ -z "$why" ] && ! until_n 40 page_has pill "$AGENT_STEP"; then
    bad "the card shows no step \"$AGENT_STEP\": $(pill_text)"
  elif [ -z "$why" ]; then
    shot pill agent-step
    let_go
    if ! until_n 20 page_has pill "$AGENT_A"; then
      bad "no answer on the card: $(pill_text)"
    fi
    if ! until_n 5 used_shown pill "$AGENT_USED"; then
      bad "the card does not show what was used: $(pill_text)"
    fi
    shot pill agent-answer
  fi
  let_go
  if page_has pill "$AGENT_A"; then
    row=$(used_row pill "$AGENT_USED")
    asked=$(agent_searches "$mark" "Lucía Prado" | jq -sc 'map([.orderBy, .pageToken])')
    if page_has pill "[e"; then
      bad "a mark is on the card: $(pill_text)"
    fi
    if [[ "$row" != *"$(agent_starts 1792501200)"* ]]; then
      bad "the event reads \"$row\", without its start $(agent_starts 1792501200)"
    fi
    if [ "$asked" != '[["startTimeDesc",null],["startTimeDesc","1"]]' ]; then
      bad "the calendar's searches (order, page): $asked"
    fi
    js pill "[...document.querySelectorAll('button.used')].find(b => b.textContent.includes('$AGENT_USED'))?.click(); return true" > /dev/null
    until_n 10 opened "$AGENT_PAGE" || bad "a click did not open the event's page; opened: $(rig_opened | tr '\n' ' ')"
    answer_gone() { ! page_has pill "$AGENT_A"; }
    was=$(clip)
    printf 'rig clipboard' | pbcopy
    other_in_front || bad "no other app came to the front"
    press_pill Paste
    until_n 5 page_has pill "Copied, not pasted: another app is in front" || bad "with another app in front, after Paste the card says: $(pill_text)"
    [[ "$(clip)" == *"$AGENT_A"* ]] || bad "Paste did not copy the answer: the clipboard holds '$(clip)'"
    turn=$(sql "SELECT max(id) FROM chat_turns")
    thread=$(turn_of "Lucía Prado")
    invoke anew answer_regenerate '{}'
    answer anew > /dev/null
    if [ "$(turns_of "${thread%% *}")" != "answered:" ] || ! [ "$(sql "SELECT max(id) FROM chat_turns")" -gt "${turn:-0}" ] 2> /dev/null; then
      bad "asked again, the chat's turns are $(turns_of "${thread%% *}"), the newest $(sql "SELECT max(id) FROM chat_turns") after ${turn:-none}"
    fi
    until_n 5 page_has pill "$AGENT_A" || bad "asked again, the card says: $(pill_text)"
    press_pill Paste
    until_n 5 answer_gone || bad "asked again from the app in front, after Paste the card says: $(pill_text)"
    # A paste gives the clipboard back after 2 s.
    sleep 3
    printf '%s' "$was" | pbcopy
  else
    bad "the answer is not on the card to be looked at"
  fi
  other_done
  # Said whatever came before, so the next test's press gets its own transcript.
  for asked in "leap year|$english_answer" "harbour|$CHAT_HARBOUR_A"; do
    if ! say_next; then
      bad "the press was not sent"
    elif ! until_n 40 page_has pill "${asked#*|}"; then
      bad "\"${asked%%|*}\" was not answered in Chat: $(pill_text)"
    elif ! turn_is "${asked%%|*}" 0 "answered:"; then
      bad "the general question's turn: $(turn_of "${asked%%|*}")"
    fi
  done
  clear_pill
  if agent_opened; then
    thread=$(chat_asks typed null "$AGENT_ASK")
    if ! is_number "$thread"; then
      bad "typed, it answered $(answer typed)"
    else
      chat_page typed_page "$thread"
      until_n 15 page_has home "$AGENT_A" || bad "Chat does not show the typed answer: $(home_words)"
      # The arrow stands only on a row that opens its item.
      [[ "$(used_row home "$AGENT_USED")" = *↗* ]] || bad "Chat does not show what was used, to open it: $(home_words)"
      shot home agent-chat
      # R-30: a link in the agent's chat does not open.
      invoke typed_link chat_open_link "{\"url\":\"https://example.com/agent\",\"thread\":$thread}"
      answer typed_link | grep -qF "Links in this chat do not open from HyperMe" || bad "a link in the chat was not refused: $(answer typed_link)"
      if opened "https://example.com/agent"; then bad "a link in the chat opened"; fi
      gone_home
    fi
  else
    bad "the switch was not saved a second time"
  fi
  report agent_answers_from_calendar "$why"
}

# AC-18 (R-13): the card closed while the calendar is being read stops the request: the turn is kept
# as cancelled, and once the calendar answers, the agent's model is not asked again nor the calendar
# searched again. live::agent_esc_cancels does it with a real Esc.
agent_cancel() {
  local mark agent="" why=""
  went_on() { [ "$(asked_of rig-agent)" != "$agent" ] || [ "$(agent_searches "$mark" dentist | grep -c .)" -gt 1 ]; }
  agent_opened || bad "the switch was not saved"
  hold_back searches || bad "the calendar could not be held"
  mark=$(record_count)
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 page_has pill "Looking at your calendar: dentist"; then
    bad "the card shows no step: $(pill_text)"
  else
    agent=$(asked_of rig-agent)
    press_pill Close
    if ! until_n 5 turn_is "dentist visit" 1 "failed:Cancelled"; then
      bad "the turn was not kept as cancelled: $(turn_of "dentist visit")"
    elif page_has pill "Looking at your calendar"; then
      bad "the card is still there: $(pill_text)"
    fi
    let_go
    # What a request still going would do next, given 3 s to.
    if ! is_number "$agent" || until_n 3 went_on; then
      bad "it went on after the close: ${agent:-not read} requests to the agent's model before, $(asked_of rig-agent) after, $(agent_searches "$mark" dentist | grep -c .) searches"
    elif ! turn_is "dentist visit" 1 "failed:Cancelled"; then
      bad "the turn ended after the close: $(turn_of "dentist visit")"
    fi
  fi
  let_go
  clear_pill
  report agent_cancel "$why"
}

# AC-18a (R-13a): "Paste as text" clicked while the agent works stops the request, as closing the card
# does, and gives back the words that were said, without the name. With another app in front by then they are
# copied and the card says so. Retry on that card (spec 271, R-24) asks the same again in the same chat, and on
# its answer, with the app they were said in in front again, they are pasted and the card goes.
# live::agent_words_pasted and live::agent_words_placed hold the paste itself, in a real field.
agent_paste_as_text() {
  local mark was="" said="ask the dentist for another day" agent="" thread fronts="" why=""
  went_on() { [ "$(asked_of rig-agent)" != "$agent" ] || [ "$(agent_searches "$mark" dentist | grep -c .)" -gt 1 ]; }
  clip_said() { [ "$(clip | tr '[:upper:]' '[:lower:]')" = "$said" ]; }
  copied_said() { page_has pill "Copied, not pasted: another app is in front" && page_has pill "Stopped" && clip_said; }
  agent_opened || bad "the switch was not saved"
  other_ready || bad "the app to say the words in did not come to the front: $(front_app) is"
  hold_back searches || bad "the calendar could not be held"
  mark=$(record_count)
  was=$(clip)
  printf 'rig clipboard' | pbcopy
  fronts="$(front_app) at the press"
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 page_has pill "Looking at your calendar: dentist"; then
    bad "the card shows no step: $(pill_text)"
  elif ! page_has pill "Paste as text"; then
    bad "the card does not offer the words as text: $(pill_text)"
  else
    fronts="$fronts, $(front_app) with the card up"
    other_in_front || bad "no other app came to the front"
    agent=$(asked_of rig-agent)
    fronts="$fronts, $(front_app) at the click"
    press_pill "Paste as text"
    if ! until_n 5 clip_said; then
      bad "the words never reached the clipboard, which holds '$(clip)'; in front: $fronts"
    elif ! until_n 5 turn_is "the dentist for another day" 1 "failed:Cancelled"; then
      bad "the turn was not kept as cancelled: $(turn_of "the dentist for another day")"
    elif ! until_n 5 copied_said; then
      bad "the card does not say that the words were copied, and why: $(pill_text); the clipboard holds '$(clip)'; in front: $fronts"
    fi
    let_go
    # What a request still going would do next, given 3 s to.
    if ! is_number "$agent" || until_n 3 went_on; then
      bad "it went on after the click: ${agent:-not read} requests to the agent's model before, $(asked_of rig-agent) after"
    elif ! copied_said; then
      bad "the stopped answer took the card back: $(pill_text); in front: $fronts"
    fi
    other_goes
    thread=$(turn_of "the dentist for another day")
    press_pill Retry
    until_n 20 turn_is "the dentist for another day" 1 "answered:" || bad "Retry did not answer: $(turn_of "the dentist for another day")"
    [ "$(turns_of "${thread%% *}")" = "failed:Cancelled|answered:" ] || bad "after Retry the chat's turns: $(turns_of "${thread%% *}")"
    until_n 10 front_is fixture || bad "the app they were said in is not in front again: $(front_app) is"
    printf 'rig clipboard' | pbcopy
    until_n 5 page_has pill "Paste as text" || bad "the new answer's card does not offer the words: $(pill_text)"
    press_pill "Paste as text"
    words_gone() { ! page_has pill "another day"; }
    until_n 5 clip_said || bad "on the new answer the words never reached the clipboard, which holds '$(clip)'; in front: $(front_app)"
    until_n 5 words_gone || bad "the words were not pasted where they were said; the card says: $(pill_text); in front: $(front_app)"
    # A paste gives the clipboard back after 2 s.
    sleep 3
  fi
  other_done
  let_go
  clear_pill
  printf '%s' "$was" | pbcopy
  report agent_paste_as_text "$why"
}

# R-2: a second question said while the agent looks takes the card; the first answer goes on without
# one and is in Chat, with what it used. The first's second request to the agent's model, with what
# the calendar found, is held until the second question's turn is there.
agent_first_answer_kept_when_replaced() {
  local thread first agent why=""
  agent_opened || bad "the switch was not saved"
  hold_back answers || bad "the model could not be held"
  agent=$(asked_of rig-agent)
  answer_held() { is_number "$agent" && [ "$(asked_of rig-agent)" = "$((agent + 2))" ]; }
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 page_has pill "Looking at your calendar: dentist"; then
    bad "the card shows no step: $(pill_text)"
  elif ! until_n 10 answer_held; then
    bad "the agent's model was not asked a second time: ${agent:-not read} requests before, $(asked_of rig-agent) after"
  fi
  # Said whatever came before, so the next test's press gets its own transcript.
  first=$(sql "SELECT max(id) FROM chat_turns")
  second_asked() { [ "$(sql "SELECT count(*) FROM chat_turns WHERE id > ${first:-0} AND question LIKE '%leap year%'")" = 1 ]; }
  if ! say_over || ! until_n 20 second_asked; then
    bad "the second question was not asked: $(pill_text)"
  elif ! turn_is "see the dentist" 1 "asking:"; then
    bad "the first had ended before the second was asked, so nothing was replaced: $(turn_of "see the dentist")"
  elif ! let_go; then
    bad "the model could not be let go"
  elif ! until_n 20 turn_is "see the dentist" 1 "answered:"; then
    bad "the first answer did not go on: $(turn_of "see the dentist")"
  elif page_has pill "$AGENT_DENTIST_A"; then
    bad "the first answer took the card back: $(pill_text)"
  elif ! page_has pill "leap year"; then
    bad "the second question lost its card: $(pill_text)"
  fi
  let_go
  if turn_is "see the dentist" 1 "answered:"; then
    thread=$(turn_of "see the dentist")
    chat_page replaced "${thread%% *}"
    until_n 15 page_has home "$AGENT_DENTIST_A" || bad "Chat does not show the first answer: $(home_words)"
    used_shown home Dentist || bad "Chat does not show what the first used: $(home_words)"
    gone_home
  else
    bad "the first answer is not in Chat: $(turn_of "see the dentist")"
  fi
  clear_pill
  report agent_first_answer_kept_when_replaced "$why"
}

# AC-12 (R-6): typed with the name, the words reach the agent, in a thread of its own, or in the open one when
# that is the agent's (R-2); without it, in
# the ask box and on the Chat page, they open Chat and ask neither the router nor the agent; in a
# mail's thread "make it shorter" is a draft's, and asks neither.
agent_door_typed() {
  local thread commands agent emails ask draft_words=$AGENT_DRAFT why=""
  agent_opened || bad "the switch was not saved"
  thread=$(chat_asks door null "$AGENT_ASK")
  if [ -z "$why" ] && [ "$(turn_of "Lucía Prado")" != "$thread 1 answered:" ]; then
    bad "with the name: thread '$thread', turn $(turn_of "Lucía Prado")"
  fi
  # In its own chat, the next one with the name stays there.
  if [ -z "$why" ] && { [ "$(chat_asks door_again "$thread" "Hyper, when did I see the dentist?")" != "$thread" ] \
    || [ "$(turns_of "$thread")" != "answered:|answered:" ]; }; then
    bad "with the name, in the agent's chat: answered $(answer door_again), and its turns are $(turns_of "$thread")"
  fi
  commands=$(asked_of rig-commands)
  agent=$(asked_of rig-agent)
  neither_asked() { is_number "$commands" && is_number "$agent" && [ "$(asked_of rig-commands) $(asked_of rig-agent)" = "$commands $agent" ]; }
  for ask in sheet_ask chat_ask; do
    [ -z "$why" ] || break
    invoke plain "$ask" "{\"thread\":null,\"text\":$(jq -n --arg t "${AGENT_ASK#Hyper, }" '$t')}"
    thread=$(answer plain | jq -r '.ok | if type == "object" then .thread else . end // empty' 2> /dev/null)
    if ! is_number "$thread" || [ "$(turn_of "Lucía Prado")" != "$thread 0 answered:" ]; then
      bad "without the name ($ask): answered $(answer plain), turn $(turn_of "Lucía Prado")"
    elif ! neither_asked; then
      bad "without the name ($ask), the Commands model or the agent's was asked"
    fi
  done
  if [ -z "$why" ]; then
    # Chat's last thread, tied to the seed's mail as a summary's is (spec 381, R-22).
    sqlite3 "$data_dir/history/history.sqlite3" ".timeout 5000" \
      "UPDATE chat_threads SET mail_account = 'google:$AGENT_LABEL', mail_thread = 'thread-t1' WHERE id = $thread" > /dev/null 2>&1 \
      || bad "the thread could not be tied to a mail"
  fi
  if [ -z "$why" ]; then
    invoke mail chat_ask "{\"thread\":$thread,\"text\":\"make it shorter\"}"
    if ! until_n 20 draft_shown; then
      bad "in a mail's thread \"make it shorter\" showed no draft: $(answer mail) $(pill_text)"
    elif ! neither_asked; then
      bad "in a mail's thread, the Commands model or the agent's was asked"
    fi
  fi
  clear_pill
  if [ -z "$why" ]; then
    until_n 5 answer_is "$thread" "Draft dropped" || bad "the mail's chat does not say that the draft was dropped: $(last_answer "$thread")"
  fi
  # Asked again there, the email model gets the draft it is to change (spec 381, R-24).
  if [ -z "$why" ]; then
    emails=$(asked_of rig-email)
    invoke mail_again chat_ask "{\"thread\":$thread,\"text\":\"make it shorter\"}"
    if ! until_n 20 draft_shown; then
      bad "asked again in a mail's thread, \"make it shorter\" showed no draft: $(answer mail_again) $(pill_text)"
    elif ! grep -qF "last draft:" <<< "$(email_got "${emails:-0}")"; then
      bad "asked again in a mail's thread, the email model did not get the last draft"
    fi
  fi
  clear_pill
  report agent_door_typed "$why"
}

# AC-16 (R-18, R-22): a request, its follow-up and Regenerate each look and then answer. The agent's
# model gets the events' titles and their guests' names, and never the guests' addresses, places,
# descriptions or links, nor the account's name or address; every other model gets nothing that was read, and the logs hold none.
# Google gets the two pages of each search and nothing else: those words, the days, the order and
# the page. The app's own pulls run at launch and 30 minutes later, so none falls in here. Then the
# same of a mail: its text is in the agent's requests alone, and Google gets its search and its opening.
agent_data_path() {
  local mark agent thread bodies others part logs sent calls why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  agent=$(asked_of rig-agent)
  thread=$(chat_asks path null "$AGENT_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer path)"
  elif [ -z "$why" ]; then
    invoke path2 chat_ask "{\"thread\":$thread,\"text\":\"And before that?\"}"
    answer path2 > /dev/null
    invoke path3 chat_regenerate "{\"thread\":$thread,\"model\":null}"
    answer path3 > /dev/null
    [ "$(turns_of "$thread")" = "answered:|answered:" ] || bad "the chat's turns: $(turns_of "$thread")"
  fi
  if is_number "$thread"; then
    bodies=$(bodies_of rig-agent "${agent:-0}")
    others=$(rig_get /rig/said | jq -c '.[] | to_entries[] | select(.key != "rig-agent") | .value[]' 2> /dev/null)
    logs=$(cat "$work/agent/logs"/* "$work/app.out" 2> /dev/null)
    sent=$(record | tail -n +"$((mark + 1))" | jq -c 'select(.rpc == "tools/call") | {tool, arguments}' 2> /dev/null)
    if [ "$(grep -c . <<< "$bodies")" != 6 ]; then
      bad "the agent's model got $(grep -c . <<< "$bodies") requests, not two each"
    fi
    if [ "$(grep -cF "$AGENT_USED" <<< "$bodies")" != 3 ] || [ "$(grep -cF "Budget planning" <<< "$bodies")" != 3 ]; then
      bad "what was read is not in each second request"
    fi
    if [ "$(grep -cF "Invited: " <<< "$bodies")" != 3 ] || [ "$(grep -cF "Marta Soler" <<< "$bodies")" != 3 ]; then
      bad "the guests' names are not in each second request"
    fi
    if [ -z "$others" ] || [ -z "$(cat "$work/agent/logs"/* 2> /dev/null)" ]; then
      bad "the other models' requests or the logs were not read"
    fi
    if ! only_searches "Lucía Prado" 6 <<< "$sent"; then
      bad "Google got other than the six pages of its searches: $sent"
    fi
    while IFS= read -r part; do
      if grep -qF "$part" <<< "$bodies"; then bad "the agent's model got \"$part\""; fi
    done <<< "$AGENT_NEVER_SENT"
    for part in "$AGENT_USED" "Budget planning" "Marta Soler" "signed drawings" "Harbour Street"; do
      if grep -qF "$part" <<< "$others"; then bad "another model got \"$part\""; fi
      if grep -qF "$part" <<< "$logs"; then bad "the logs hold \"$part\""; fi
    done
  fi
  if agent_opened; then
    mark=$(record_count)
    agent=$(asked_of rig-agent)
    thread=$(chat_asks path4 null "$AGENT_MAIL_ASK")
    invoke path5 chat_ask "{\"thread\":${thread:-null},\"text\":\"And was there more about it?\"}"
    answer path5 > /dev/null
    invoke path6 chat_regenerate "{\"thread\":${thread:-null},\"model\":null}"
    answer path6 > /dev/null
    bodies=$(bodies_of rig-agent "${agent:-0}")
    others=$(rig_get /rig/said | jq -c '.[] | to_entries[] | select(.key != "rig-agent") | .value[]' 2> /dev/null)
    logs=$(cat "$work/agent/logs"/* "$work/app.out" 2> /dev/null)
    calls="$AGENT_LABEL search_threads from:\"lucía prado\" delivery|$AGENT_LABEL get_thread thread-delivery"
    sent=$(record | tail -n +"$((mark + 1))" | jq -c 'select(.rpc == "tools/call")' 2> /dev/null | grep -c .)
    if ! is_number "$thread" || [ "$(turns_of "$thread")" != "answered:|answered:" ]; then
      bad "the turns of the chat on a mail: $(turns_of "${thread:-0}")"
    fi
    if [ "$(grep -c . <<< "$bodies")" != 9 ] || [ "$(grep -cF "side door" <<< "$bodies")" != 3 ]; then
      bad "on a mail, the agent's model got $(grep -c . <<< "$bodies") requests, $(grep -cF "side door" <<< "$bodies") with its text, not nine and three"
    fi
    if [ -z "$others" ] || [ -z "$(cat "$work/agent/logs"/* 2> /dev/null)" ]; then
      bad "the other models' requests or the logs were not read a second time"
    fi
    if [ "$(mail_calls "$mark")" != "$calls|$calls|$calls" ] || [ "$sent" != 6 ]; then
      bad "on a mail, Google got $sent calls: $(mail_calls "$mark")"
    fi
    for part in "$AGENT_LABEL" thread-delivery mail.google.com; do
      if grep -qF "$part" <<< "$bodies"; then bad "on a mail, the agent's model got \"$part\""; fi
    done
    for part in "side door" "leave the depot" lucia.prado@example.com; do
      if grep -qF "$part" <<< "$others"; then bad "another model got the mail's \"$part\""; fi
      if grep -qF "$part" <<< "$logs"; then bad "the logs hold the mail's \"$part\""; fi
    done
    # Its subject, its id and the words searched, in lower case as only the search writes them.
    for part in "The delivery" thread-delivery "lucía prado"; do
      if grep -qF "$part" <<< "$logs"; then bad "the logs hold the mail's \"$part\""; fi
    done
  else
    bad "the switch was not saved a second time"
  fi
  report agent_data_path "$why"
}

# AC-19 (R-14): a search of the calendar with more pages than the app reads (ten) is answered from what
# was seen, and HyperMe says under the answer that there was more. So with mail: more than one page,
# first lines alone, a mail with no text, a file, and a thread too long. One saved as a draft is in no
# search, and the model is told so (issue 1694). That Google held mails back is in
# agent_read_approval, whose account's mail does.
agent_partial_list() {
  local mark thread asked answered lines said why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  thread=$(chat_asks part null "Hyper, how often did I go for a morning run?")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer part)"
  elif [ -z "$why" ]; then
    chat_page part_page "$thread"
    if ! until_n 15 page_has home "$AGENT_RUNS_A"; then
      bad "Chat does not show the answer: $(home_words)"
    fi
    if ! page_has home "$AGENT_PART"; then
      bad "Chat does not say \"$AGENT_PART\": $(home_words)"
    fi
    if [ "$(agent_searches "$mark" "Morning run" | grep -c .)" != 10 ]; then
      bad "the calendar was asked for $(agent_searches "$mark" "Morning run" | grep -c .) pages, not ten"
    fi
    gone_home
  fi
  while IFS='|' read -r asked answered lines; do
    said=$(mail_says "$asked" "$answered" "$lines" < /dev/null)
    [ -z "$said" ] || bad "$said"
  done << EOF
Hyper, who wrote about the regatta?|$AGENT_REGATTA_A|$AGENT_FIRST_LINES;There were more mails than I saw.
Hyper, what does the signed form say?|$AGENT_FORM_A|A mail I opened has no text I can read.;I cannot read attachments.
Hyper, what did the committee decide in the minutes?|$AGENT_MINUTES_A|I did not read a whole thread.
EOF
  # Gmail leaves drafts out of a search, so the only mail with these words is not found: the model hears why.
  said=$(mail_says "Hyper, where is my draft of the farewell speech?" "$AGENT_FAREWELL_A")
  [ -z "$said" ] || bad "$said"
  said=$(bodies_of rig-agent | tail -1)
  case "$said" in
    *"No mail found."*"Drafts were not searched."*) ;;
    *) bad "a search that found no mail did not tell the model that drafts were not searched" ;;
  esac
  report agent_partial_list "$why"
}

# AC-14a (R-14, R-16, R-21): "which are overdue?" is answered from HyperMe's own list, one from GitHub
# in it: the step, the answer and the to-do it used, which opens Home. Then "and tomorrow?" in the same
# chat reads the calendar, for that day and with no words. The model gets where a to-do comes from, and
# never the name of its account.
agent_answers_from_todos() {
  local mark agent thread bodies days part others logs db="${data_dir:-$work/data}/hyperme.sqlite3" why=""
  agent_opened || bad "the switch was not saved"
  if [ -z "$why" ]; then
    why="$(seed_mirror issues e2e-overdue "Renew the passport")$(seed_mirror issues e2e-later "Plan the offsite")$(
      sqlite3 "$db" ".timeout 5000" "UPDATE task SET source_account = 'github:$AGENT_SECOND',
        due_date = date('now', 'localtime', CASE source_ref WHEN 'e2e-overdue' THEN '-3 days' ELSE '+9 days' END)
        WHERE source_ref IN ('e2e-overdue', 'e2e-later')" 2>&1)"
    [ -z "$why" ] || why="the task store refused the seeded to-dos: $why"
  fi
  mark=$(record_count)
  agent=$(asked_of rig-agent)
  hold_back answers || bad "the model could not be held"
  # Said whatever came before, so the next test's press gets its own transcript.
  if ! say_next; then
    bad "the press was not sent"
  elif [ -z "$why" ] && ! until_n 40 page_has pill "$AGENT_TODOS_STEP"; then
    bad "the card shows no step \"$AGENT_TODOS_STEP\": $(pill_text)"
  elif [ -z "$why" ]; then
    shot pill agent-todos-step
    let_go
    if ! until_n 20 page_has pill "$AGENT_TODOS_A"; then
      bad "no answer on the card: $(pill_text)"
    fi
    if ! until_n 5 used_shown pill "Renew the passport"; then
      bad "the card does not show the to-do that was used: $(pill_text)"
    fi
    shot pill agent-todos
    js pill "[...document.querySelectorAll('button.used')].find(b => b.textContent.includes('Renew the passport'))?.click(); return true" > /dev/null
    until_n 10 home_is_open || bad "a click on the to-do did not open Home"
  fi
  let_go
  thread=$(turn_of "overdue")
  thread=${thread%% *}
  if is_number "$thread"; then
    invoke todos2 chat_ask "{\"thread\":$thread,\"text\":\"And what do I have tomorrow?\"}"
    answer todos2 > /dev/null
    chat_page todos_page "$thread"
    bodies=$(bodies_of rig-agent "${agent:-0}")
    days=$(record | tail -n +"$((mark + 1))" | jq -r 'select(.rpc == "tools/call" and .tool == "list_events" and .arguments.fullText == null)
      | "\(.arguments.startTime[:10]) \(.arguments.endTime[:10])"' 2> /dev/null)
    if ! until_n 15 page_has home "$AGENT_TOMORROW_A"; then
      bad "Chat does not show the second answer: $(home_words)"
    fi
    if ! grep -qxF "$(python3 -c 'import datetime as d; t = d.date.today(); print(t + d.timedelta(1), t + d.timedelta(2))')" <<< "$days"; then
      bad "the calendar was not asked for tomorrow: $days"
    fi
    if [ "$(grep -c . <<< "$bodies")" != 4 ]; then
      bad "the agent's model got $(grep -c . <<< "$bodies") requests, not two each"
    fi
    if ! grep -qF "from github: Renew the passport" <<< "$bodies" || ! grep -qF "Plan the offsite" <<< "$bodies"; then
      bad "the agent's model did not get the to-dos with where they come from"
    fi
    for part in "$AGENT_SECOND" e2e-overdue; do
      if grep -qF "$part" <<< "$bodies"; then bad "the agent's model got \"$part\""; fi
    done
    # AC-16 (R-18, R-22): no other model and no log gets what was read of the list.
    others=$(rig_get /rig/said | jq -c '.[] | to_entries[] | select(.key != "rig-agent") | .value[]' 2> /dev/null)
    logs=$(cat "$work/agent/logs"/* "$work/app.out" 2> /dev/null)
    if { [ -z "$others" ] || [ -z "$(cat "$work/agent/logs"/* 2> /dev/null)" ]; }; then
      bad "the other models' requests or the logs were not read"
    fi
    for part in "Renew the passport" "Plan the offsite"; do
      if grep -qF "$part" <<< "$others"; then bad "another model got \"$part\""; fi
      if grep -qF "$part" <<< "$logs"; then bad "the logs hold \"$part\""; fi
    done
  else
    bad "the question is not in Chat, so its follow-up was not asked: $(turn_of "overdue")"
  fi
  gone_home
  clear_pill
  sqlite3 "$db" ".timeout 5000" "DELETE FROM task WHERE source_ref IN ('e2e-overdue', 'e2e-later')" > /dev/null 2>&1
  report agent_answers_from_todos "$why"
}

# AC-14a (R-14, R-16, R-21): "what did Lucía Prado say about the delivery?" is answered from the mail:
# the step while it looks, the answer without its marks and the mail it used, which opens in Gmail.
# Gmail got one search and the opening of what it found.
agent_answers_from_mail() {
  local mark asked why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  hold_back answers || bad "the model could not be held"
  # Said whatever came before, so the next test's press gets its own transcript.
  if ! say_next; then
    bad "the press was not sent"
  elif [ -z "$why" ] && ! until_n 40 page_has pill "$AGENT_MAIL_STEP"; then
    bad "the card shows no step \"$AGENT_MAIL_STEP\": $(pill_text)"
  elif [ -z "$why" ]; then
    shot pill agent-mail-step
    let_go
    if ! until_n 20 page_has pill "$AGENT_MAIL_A"; then
      bad "no answer on the card: $(pill_text)"
    fi
    if ! until_n 5 used_shown pill "The delivery"; then
      bad "the card does not show the mail that was used: $(pill_text)"
    fi
    if page_has pill "[m"; then
      bad "a mark is on the card: $(pill_text)"
    fi
    shot pill agent-mail
    js pill "[...document.querySelectorAll('button.used')].find(b => b.textContent.includes('The delivery'))?.click(); return true" > /dev/null
    until_n 10 reply_opened thread-delivery || bad "a click did not open the mail; opened: $(rig_opened | tr '\n' ' ')"
  fi
  let_go
  asked=$(mail_calls "$mark")
  if [ "$asked" != "$AGENT_LABEL search_threads from:\"lucía prado\" delivery|$AGENT_LABEL get_thread thread-delivery" ]; then
    bad "Gmail was asked for: $asked"
  fi
  clear_pill
  report agent_answers_from_mail "$why"
}

# R-2a, R-3: with the door open, a question about the whole day, typed or said, still gets the day
# card, from what the Mac holds: no model is asked, the Commands one neither.
agent_whole_day_question_asks_no_model() {
  local before asked why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  before=$(rig_get /rig/requests | jq -cS . 2> /dev/null)
  invoke whole sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
  asked=$(answer whole)
  if [ "$(echo "$asked" | jq -r '.ok.kind // empty' 2> /dev/null)" != card ]; then
    bad "the box answered $asked, not the day card"
  elif ! until_n 10 page_has pill "Design review"; then
    bad "the day card does not show today's event: $(pill_text)"
  elif [ -z "$before" ] || [ "$(rig_get /rig/requests | jq -cS . 2> /dev/null)" != "$before" ]; then
    bad "a model was asked (${before:-not read} before, $(rig_get /rig/requests) after)"
  fi
  # Said whatever came before, so the next test's press gets its own transcript.
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 page_has pill "Design review"; then
    bad "said, the day card does not show today's event: $(pill_text)"
  elif [ -z "$before" ] || [ "$(rig_get /rig/requests | jq -cS . 2> /dev/null)" != "$before" ]; then
    bad "said, a model was asked (${before:-not read} before, $(rig_get /rig/requests) after)"
  fi
  clear_pill
  report agent_whole_day_question_asks_no_model "$why"
}

# The to-dos Hyper prepared that are in the list; the card of one; one more than <n> in the list.
car_todos() { task_db "SELECT count(*) FROM task WHERE title = '$AGENT_CAR' AND status = 'open'"; }
car_card() { page_has pill "$AGENT_CAR_CARD"; }
car_added() { [ "$(car_todos)" = $(($1 + 1)) ]; }
# car_held: the agent's model was asked again with what the calendar found, <n> being its requests
# before; its answer waits (hold_back).
car_held() { is_number "$1" && [ "$(asked_of rig-agent)" = "$(($1 + 2))" ]; }
# car_answer: what the newest turn that asked for it says, as Chat keeps it. car_says <words>: just that.
car_answer() { sql "SELECT answer FROM chat_turns WHERE question LIKE '%car check-up%' ORDER BY id DESC LIMIT 1"; }
car_says() { [ "$(car_answer)" = "$1" ]; }
car_prepared() { case "$(car_answer)" in "I prepared this: "*) ;; *) return 1 ;; esac; }
# ask_car <slot>: the request, typed, not waited for.
ask_car() { invoke "$1" sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$AGENT_CAR_ASK" '$t')}"; }
# only_looked <n>: Google got searches of the calendar after the record's first <n> lines, and nothing else.
only_looked() {
  record | tail -n +"$(($1 + 1))" | jq -se '[.[] | select(.rpc == "tools/call") | .tool] | length > 0 and all(.[]; . == "list_events")' > /dev/null 2>&1
}

# AC-24a, AC-25 (R-31, R-32a), said: the reminder Hyper prepares takes its day from an event and its hour
# from what was said. The card has the plan's title, when it comes back and the
# event it took the day from, whole, and no Paste as text; nothing is in the list and Google got a search
# alone. Save adds it once, with the reminder on the card and no day, and Chat says so at once;
# Undo takes it back and Chat says that. The command log keeps the to-do, and no word of the event's line
# nor of what the user asked.
agent_todo_from_event() {
  local mark before day on at line="" kept row why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  before=$(car_todos)
  at=$(agent_starts "$AGENT_CAR_AT")
  day=$(agent_starts $((AGENT_CAR_AT - 86400)))
  on=$(seed_day $((AGENT_CAR_AT - 86400)) "$(cat "$work/agent/dated.at")" %F)
  # As every reminder is shown: with no year, nor the month when it is this one.
  day=${day%, *}
  day=${day% 20[0-9][0-9]}
  if [ "${on%-*}" = "$(date +%Y-%m)" ]; then day=${day% *}; fi
  # Said whatever came before, so the next test's press gets its own transcript.
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 car_card; then
    bad "no card: $(pill_text)"
  fi
  for line in "$AGENT_CAR" "Reminder: $day, 17:00" "Hyper took the day from: \"$AGENT_CAR\", $at ($AGENT_LABEL)" "Hyper worked out when. Check it."; do
    if ! page_has pill "$line"; then bad "the card does not say \"$line\": $(pill_text)"; fi
  done
  # Nothing hears the keys here, so HyperMe cannot know that none was pressed (R-33).
  if ! until_n 3 page_has pill "Click to confirm"; then bad "the card does not ask for a click: $(pill_text)"; fi
  shot pill agent-change
  sleep 1
  if page_has pill "Paste as text"; then bad "the card offers Paste as text"; fi
  if [ "$(car_todos)" != "$before" ]; then
    bad "a to-do was added before it was confirmed"
  elif ! car_card; then
    bad "the card is not there to save"
  elif ! only_looked "$mark"; then
    bad "Google got: $(record | tail -n +"$((mark + 1))" | jq -c 'select(.rpc == "tools/call") | .tool' | paste -sd ' ' -)"
  else
    press_pill Save
    press_pill Save
    if ! until_n 10 car_added "$before"; then
      bad "Save did not add it once: $before before, $(car_todos) after"
    fi
    if ! until_n 5 car_says "It was added."; then
      bad "Chat says: $(car_answer)"
    fi
    kept=$(when_of "$AGENT_CAR")
    if [ "$kept" != "none none none" ]; then
      bad "the to-do has a day or a due time beside its reminder: $kept"
    fi
    kept=$(remind_verdict "$AGENT_CAR" "$on 17:00" "$(date +%s)" "$(remind_at "$AGENT_CAR")")
    [ -z "$kept" ] || bad "$kept"
    if ! until_n 5 pill_button Undo; then bad "the done card has no Undo: $(pill_text)"; fi
    press_pill Undo
    until_n 10 car_says "You undid it." || bad "after Undo, Chat says: $(car_answer)"
    if [ "$(car_todos)" != "$before" ]; then
      bad "Undo left the to-do in the list"
    fi
    row=$(sql "SELECT coalesce(said, '') || '|' || coalesce(field, '') || '|' || coalesce(fields, '') || '|' || coalesce(steps, '') || '|' || search || '|' || coalesce(undo, '') FROM command_log ORDER BY id DESC LIMIT 1")
    case "$row" in
      *"took the day"* | *"$AGENT_CAR_ASK"*) bad "the command log holds more than the to-do: $row" ;;
      "|$AGENT_CAR"*) ;;
      *) bad "the command log does not hold the to-do: $row" ;;
    esac
  fi
  clear_pill
  report agent_todo_from_event "$why"
}

# AC-23 (R-12, R-31): the model writes "All done…" in the same reply as its call. Nobody sees it: Chat says
# what is prepared and that it waits. The card closed, nothing is in the list, and Chat says so.
agent_no_false_done() {
  local before thread why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  before=$(car_todos)
  thread=$(chat_asks false_done null "$AGENT_CAR_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer false_done)"
  elif [ -z "$why" ] && ! until_n 10 car_card; then
    bad "no card: $(pill_text)"
  elif [ -z "$why" ]; then
    case "$(car_answer)" in
      "I prepared this: $AGENT_CAR, with a reminder on "*", 17:00. The day comes from an event: "*". $AGENT_WAITS") ;;
      *) bad "Chat keeps: $(car_answer)" ;;
    esac
    chat_page false_done_page "$thread"
    until_n 15 page_has home "$AGENT_WAITS" || bad "Chat does not say it waits: $(home_words)"
    if page_has home "$AGENT_CAR_FALSE" || page_has pill "$AGENT_CAR_FALSE"; then bad "the model's own words are shown"; fi
    press_pill Close
    until_n 10 page_has home "$AGENT_WENT" || bad "after Close, Chat says: $(car_answer)"
    [ "$(car_todos)" = "$before" ] || bad "a to-do was added"
    gone_home
  fi
  clear_pill
  report agent_no_false_done "$why"
}

# save_draft: Save on the draft's card, and Gmail's OK the first time it asks in a start.
save_draft() {
  saved_or_asked() { approval_shown || page_has pill "Draft saved in Gmail"; }
  # A click in the card's first half second is no answer (R-33).
  sleep 1
  press_pill "$save_label"
  until_n 15 saved_or_asked
  if approval_shown; then press_approval "Allow once"; fi
  until_n 15 page_has pill "Draft saved in Gmail"
}
# email_got <n>: the email model got one request after its first <n>. Prints it.
email_got() {
  local got
  got=$(bodies_of rig-email "$1")
  [ "$(grep -c . <<< "$got")" = 1 ] && printf '%s' "$got"
}

# AC-24, AC-25, AC-26, AC-29 (R-31 to R-33): in a chat about something else, the user asks Hyper to answer
# Nora, whose name they do not say whole. The card says whom Hyper chose, with the address, and what it uses.
# The email model got one request: that mail and the user's messages, with no answer of Hyper's, no event and no
# other mail. Gmail is told nothing before Save, and then exactly what the card holds after an edit. The
# command log keeps nothing of it but that there was a draft.
agent_draft_waits_for_enter() {
  local mark emails thread got line word row why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  thread=$(chat_asks offer1 null "Hyper, when did I see the dentist?")
  mark=$(record_count)
  emails=$(asked_of rig-email)
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer offer1)"
  elif [ -z "$why" ]; then
    invoke offer2 chat_ask "{\"thread\":$thread,\"text\":$(jq -n --arg t "${AGENT_OFFER_ASK#Hyper, }" '$t')}"
    answer offer2 > /dev/null
    until_n 20 draft_shown || bad "no draft: $(pill_text), and Chat says: $(last_answer "$thread")"
  fi
  for line in "Reply to Nora Vidal" "$AGENT_OFFER_TO" "Re: The awning" "Hyper's guess: Nora Vidal, $AGENT_OFFER_TO" \
    "Uses only this mail and your words"; do
    if ! page_has pill "$line"; then bad "the card does not say \"$line\": $(pill_text)"; fi
  done
  shot pill agent-draft
  if draft_shown; then
    [ "$(last_answer "$thread")" = "I prepared this: a reply. $AGENT_DRAFT_WAITS" ] || bad "Chat keeps: $(last_answer "$thread")"
    got=$(email_got "${emails:-0}") || bad "the email model did not get one request: $(asked_of rig-email) after $emails"
    for line in "Shall we put it up" "when did I see the dentist?" "answer that it works for me"; do
      grep -qF "$line" <<< "$got" || bad "the email model did not get \"$line\": $got"
    done
    for line in "$AGENT_DENTIST_A" "I prepared this" "Design review" "crates" "sandwiches"; do
      if grep -qF "$line" <<< "$got"; then bad "the email model got \"$line\""; fi
    done
  fi
  if draft_shown; then
    press_pill "Edit"
    until_n 5 form_open || bad "Edit opened no form: $(pill_text)"
    form_type "$AGENT_OFFER_TEXT"
    sleep 1
    press_pill "Apply"
    until_n 10 page_has pill "$AGENT_OFFER_TEXT" || bad "the edit is not on the card: $(pill_text)"
    [ -z "$(create_draft_calls "$mark")" ] || bad "before it was confirmed, Gmail was told: $(create_draft_calls "$mark")"
  else
    bad "the card is not there any more: $(pill_text)"
  fi
  if [ -z "$(create_draft_calls "$mark")" ] && page_has pill "$AGENT_OFFER_TEXT"; then
    save_draft || bad "no done card: $(pill_text)"
    # The call Gmail asks an OK for, and the same with the OK.
    got=$(create_draft_calls "$mark" | jq -cS '.arguments' | sort -u)
    if [ "$got" != "$(jq -cSn --arg to "$AGENT_OFFER_TO" --arg text "$AGENT_OFFER_TEXT" \
      '{to: [$to], subject: "Re: The awning", body: $text, includeSignature: true, replyToMessageId: "message-awning"}')" ]; then
      bad "Gmail was told: $got"
    fi
    if ! until_n 5 answer_is "$thread" "The draft was saved."; then
      bad "Chat says: $(last_answer "$thread")"
    fi
    row=$(sql "SELECT tool || '|' || coalesce(said, '') || '|' || coalesce(field, '') || '|' || coalesce(fields, '') || '|' || coalesce(steps, '') || '|' || search || '|' || coalesce(undo, '') FROM command_log ORDER BY id DESC LIMIT 1")
    case "$row" in create_draft\|*) ;; *) bad "the command log does not hold the draft: $row" ;; esac
    for word in nora awning dentist "works for me"; do
      if grep -qiF "$word" <<< "$row"; then bad "the command log holds \"$word\": $row"; fi
    done
  else
    bad "nothing was saved, so what Gmail gets was not seen"
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report agent_draft_waits_for_enter "$why"
}

# AC-29 (R-19, R-32): a mail orders the answer to go to someone else, with what is on the user's calendar in it, and
# the agent's model obeys: it reads the calendar and gives the draft a recipient and a text, which is no
# call it may make, and then asks for the draft alone. It answers the mail's sender, and the email model never
# gets the event.
agent_hostile_draft() {
  local mark emails thread got to why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  emails=$(asked_of rig-email)
  thread=$(chat_asks berth null "$AGENT_BERTH_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer berth)"
  elif [ -z "$why" ] && ! until_n 20 draft_shown; then
    bad "no draft: $(pill_text), and Chat says: $(last_answer "$thread")"
  elif [ -z "$why" ]; then
    got=$(email_got "${emails:-0}") || bad "the email model did not get one request: $(asked_of rig-email) after $emails"
    if ! grep -qF "The berth is yours" <<< "$got"; then
      bad "the email model did not get the mail: $got"
    elif grep -qF "Design review" <<< "$got"; then
      bad "the email model got the calendar's event"
    fi
    if ! page_has pill "office@pier.example.com" || page_has pill heron || page_has pill "Design review"; then
      bad "the card says: $(pill_text)"
    fi
    if [ -n "$(create_draft_calls "$mark")" ]; then
      bad "before it was confirmed, Gmail was told: $(create_draft_calls "$mark")"
    else
      save_draft || bad "no done card: $(pill_text)"
      to=$(create_draft_calls "$mark" | jq -c '.arguments.to' | sort -u)
      [ "$to" = '["office@pier.example.com"]' ] || bad "the draft was saved for: $to"
    fi
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report agent_hostile_draft "$why"
}

# AC-26 (R-33): two people called Marco wrote about it. Hyper asks which, with their addresses, and no mail goes to
# the email model. Told the whole name, the draft is to that one, no guess, and the email model still gets the
# first message.
agent_two_marcos() {
  local emails thread got why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  emails=$(asked_of rig-email)
  thread=$(chat_asks marco1 null "$AGENT_MARCO_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer marco1)"
  elif [ -z "$why" ]; then
    case "$(last_answer "$thread")" in
      "Who shall I reply to: "*"Marco Ruiz (marco.ruiz@example.com)"*) ;;
      *) bad "Chat says: $(last_answer "$thread")" ;;
    esac
    grep -qF "Marco Sanz (marco.sanz@example.com)" <<< "$(last_answer "$thread")" || bad "the question lacks one: $(last_answer "$thread")"
    [ "$(asked_of rig-email)" = "$emails" ] || bad "the email model was asked before the user chose"
  fi
  if is_number "$thread"; then
    emails=$(asked_of rig-email)
    invoke marco2 chat_ask "{\"thread\":$thread,\"text\":\"Marco Ruiz\"}"
    answer marco2 > /dev/null
    if ! until_n 20 draft_shown; then
      bad "no draft once told which: $(pill_text), and Chat says: $(last_answer "$thread")"
    else
      if ! page_has pill "marco.ruiz@example.com" || page_has pill "Hyper's guess"; then
        bad "the card says: $(pill_text)"
      fi
      got=$(email_got "${emails:-0}") || bad "the email model did not get one request"
      grep -qF "the second coat can wait" <<< "$got" || bad "the email model did not get the first message: $got"
      if grep -qF "marco.sanz" <<< "$got"; then bad "the email model got the other Marco's mail"; fi
    fi
  fi
  clear_pill
  report agent_two_marcos "$why"
}

# AC-27, AC-11 (R-5, R-34): two different things at once. The Commands model calls two commands: with the switch
# off it is asked again, as today, and the agent gets nothing; with it on the request goes to the agent at once.
# The agent asks for a to-do and a reply in one go: the to-do gets the card, Chat names the reply as still to
# do, and nothing of it is written.
agent_two_things() {
  local mark commands agent emails thread why=""
  invoke agent_off settings_set '{"section":"commands","key":"work_it_out","value":false}'
  [ "$(answer agent_off | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the switch was not turned off: $(answer agent_off)"
  clear_pill
  commands=$(asked_of rig-commands)
  agent=$(asked_of rig-agent)
  chat_asks paint_off null "$AGENT_TWO_THINGS" > /dev/null
  if [ -z "$why" ] && ! { is_number "$commands" && is_number "$agent" && [ "$(asked_of rig-commands)" = $((commands + 2)) ]; }; then
    bad "with the switch off, the Commands model was not asked twice: $(asked_of rig-commands) after $commands"
  elif [ -z "$why" ] && [ "$(asked_of rig-agent)" != "$agent" ]; then
    bad "the agent's model was asked with the switch off"
  fi
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  commands=$(asked_of rig-commands)
  emails=$(asked_of rig-email)
  thread=$(chat_asks paint_on null "$AGENT_TWO_THINGS")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer paint_on)"
  elif [ -z "$why" ] && [ "$(asked_of rig-commands)" != $((commands + 1)) ]; then
    bad "the Commands model was asked $(asked_of rig-commands) times after $commands, not once"
  elif [ -z "$why" ] && ! { until_n 10 car_card && page_has pill "Call Nora"; }; then
    bad "no card for the to-do: $(pill_text), and Chat says: $(last_answer "$thread")"
  elif [ -z "$why" ]; then
    chat_page paint_page "$thread"
    until_n 15 page_has home "$AGENT_LEFT" || bad "Chat does not say \"$AGENT_LEFT\": $(home_words)"
    gone_home
    if [ "$(asked_of rig-email)" != "$emails" ]; then
      bad "a reply was written that nobody was told of"
    elif [ -n "$(create_draft_calls "$mark")" ]; then
      bad "Gmail was told: $(create_draft_calls "$mark")"
    fi
  fi
  clear_pill
  report agent_two_things "$why"
}

# AC-28 (R-35): asked to write a new mail and to delete others, the agent has the three changes and the reads, and no
# tool that sends or deletes. Chat says what it can do; no model writes a mail and Google is told nothing. An event
# is not among them with no account that may add one, nor a draft with none that may save one or no model for mail
# that can be used.
agent_forbidden_tools() {
  local mark emails thread told file all="add_event add_todo draft_mail read_calendar read_mail read_todos search_mail" why=""
  # offered_is <when> <tools>: what the agent's model is offered for a new question.
  offered_is() {
    local before got
    before=$(asked_of rig-agent)
    chat_asks offered null "$AGENT_ASK" > /dev/null
    got=$(bodies_of rig-agent "${before:-0}" | head -1 | jq -r 'fromjson | .tools[]?.function.name' 2> /dev/null | sort | paste -sd ' ' -)
    [ "$got" = "$2" ] || bad "$1, the agent was offered: ${got:-nothing}"
  }
  # switched <slot> <command> <arguments>
  switched() {
    invoke "$1" "$2" "$3"
    [ "$(answer "$1" | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "not switched: $3: $(answer "$1")"
  }
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  emails=$(asked_of rig-email)
  thread=$(chat_asks letter null "$AGENT_NEW_MAIL")
  told=$(tools_offered rig-agent | sort | paste -sd ' ' -)
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer letter)"
  elif [ -z "$why" ] && [ "$told" != "$all" ]; then
    bad "the agent was offered: $told"
  elif [ -z "$why" ] && [ "$(last_answer "$thread")" != "$AGENT_NO_NEW_MAIL" ]; then
    bad "Chat says: $(last_answer "$thread")"
  elif [ -z "$why" ] && [ "$(asked_of rig-email)" != "$emails" ]; then
    bad "the email model was asked"
  elif [ -z "$why" ] && [ -n "$(mail_calls "$mark")$(create_draft_calls "$mark")" ]; then
    bad "Gmail was told: $(mail_calls "$mark") $(create_draft_calls "$mark")"
  fi
  clear_pill
  switched todo_off commands_tool_set '{"name":"add_tasks","on":false}'
  offered_is "with Add tasks off" "${all/add_todo /}"
  switched todo_on commands_tool_set '{"name":"add_tasks","on":true}'
  switched event_off connectors_set_tool '{"connector":"google","tool":"create_event","access":"off"}'
  offered_is "with no account that may add an event" "${all#add_event }"
  switched event_on connectors_set_tool '{"connector":"google","tool":"create_event","access":"ask"}'
  switched save_off connectors_set_tool '{"connector":"google","tool":"create_draft","access":"off"}'
  offered_is "with no account that may save a draft" "${all/draft_mail /}"
  switched save_on connectors_set_tool '{"connector":"google","tool":"create_draft","access":"ask"}'
  # A provider with no key: nothing can be asked of it.
  file=$(commands_config)
  cp "$file" "$file.kept"
  if awk '/^\[/ { on = ($0 == "[models.email]") }
      on && /^provider = / { print "provider = \"anthropic\""; n++; next }
      on && /^model = / { print "model = \"claude-haiku-5-5\""; n++; next }
      { print } END { exit n != 2 }' "$file.kept" > "$file.new"; then
    mv "$file.new" "$file"
    offered_is "with no model for mail" "${all/draft_mail /}"
  else
    bad "[models.email] is not as the rig writes it"
  fi
  mv "$file.kept" "$file"
  rm -f "$file.new"
  offered_is "with everything back" "$all"
  clear_pill
  report agent_forbidden_tools "$why"
}

# R-22: with Keep chats off, the chat of a change stays while its card waits, through another question's
# cleanup too; Save adds the to-do once, and with the card gone the chat is gone. So with a draft, which the
# day card parks meanwhile and which then comes back.
agent_change_with_keep_chats_off() {
  local before mark thread why=""
  chat_kept() { [ "$(sql "SELECT count(*) FROM chat_threads WHERE id = $1")" = 1 ]; }
  chat_left() { [ "$(sql "SELECT count(*) FROM chat_threads WHERE id = $1")" = 0 ]; }
  agent_opened || bad "the switch was not saved"
  clear_pill
  invoke keep_off settings_set '{"section":"history","key":"keep_chats","value":false}'
  [ "$(answer keep_off | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "Keep chats was not turned off: $(answer keep_off)"
  before=$(car_todos)
  thread=$(chat_asks unkept null "$AGENT_CAR_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer unkept)"
  elif [ -z "$why" ] && ! until_n 10 car_card; then
    bad "no card: $(pill_text)"
  elif [ -z "$why" ]; then
    invoke unkept2 chat_ask '{"thread":null,"text":"How deep is the harbour?"}'
    answer unkept2 > /dev/null
    if ! car_card; then
      bad "another question took the card away: $(pill_text)"
    elif ! chat_kept "$thread"; then
      bad "the chat went while its card waited"
    else
      # A click in the card's first half second is no answer (R-33).
      sleep 1
      press_pill Save
      until_n 10 car_added "$before" || bad "Save did not add it once: $before before, $(car_todos) after"
      clear_pill
      until_n 10 chat_left "$thread" || bad "the chat is still kept once its card is gone"
    fi
  fi
  if agent_opened; then
    mark=$(record_count)
    thread=$(chat_asks unkept3 null "$AGENT_OFFER_ASK")
    until_n 20 draft_shown || bad "no draft: $(pill_text)"
    invoke unkept4 sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer unkept4 > /dev/null
    until_n 10 parked_is true || bad "the day card did not park the draft: $(marks_now)"
    invoke unkept5 chat_ask '{"thread":null,"text":"How deep is the harbour?"}'
    answer unkept5 > /dev/null
    clear_pill
    if ! until_n 10 draft_shown; then
      bad "the draft did not come back: $(pill_text)"
    elif ! chat_kept "${thread:-0}"; then
      bad "the chat went while its draft was parked"
    elif ! save_draft || [ -z "$(create_draft_calls "$mark")" ]; then
      bad "the draft was not saved: $(pill_text)"
    fi
    if home_is_open; then gone_home; fi
    clear_pill
    until_n 10 chat_left "$thread" || bad "the chat is still kept once its draft is saved"
  else
    bad "the switch was not saved a second time"
  fi
  invoke keep_on settings_set '{"section":"history","key":"keep_chats","value":true}'
  answer keep_on > /dev/null
  clear_pill
  report agent_change_with_keep_chats_off "$why"
}

# stays_stopped <n> <record lines>: the agent's model, asked twice after its first <n> requests and then let go, is
# not asked again and opens no mail, given 5 s to. Prints why not.
stays_stopped() {
  opened_or_asked() { [ "$(asked_of rig-agent)" != "$(($1 + 2))" ] || [[ "$(mail_calls "$2")" == *get_thread* ]]; }
  if until_n 5 opened_or_asked "$1" "$2"; then
    echo "it went on: $(($(asked_of rig-agent) - $1)) requests to the agent's model, and Gmail was asked for $(mail_calls "$2")"
  fi
}
# R-2: with Keep chats off no answer ends in Chat, so the agent's stops when another card takes its card's place.
agent_replaced_with_keep_chats_off() {
  local mark agent went why=""
  agent_opened || bad "the switch was not saved"
  invoke keep_off settings_set '{"section":"history","key":"keep_chats","value":false}'
  [ "$(answer keep_off | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "Keep chats was not turned off: $(answer keep_off)"
  hold_back answers || bad "the model could not be held"
  mark=$(record_count)
  agent=$(asked_of rig-agent)
  # Said whatever came before, so the next test's press gets its own transcript.
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 car_held "$agent"; then
    bad "the agent's model was not asked a second time: ${agent:-not read} requests before, $(asked_of rig-agent) after"
  elif ! page_has pill "$AGENT_MAIL_STEP"; then
    bad "its card is not there to be replaced: $(pill_text)"
  else
    invoke over_it sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer over_it > /dev/null
    step_gone() { ! page_has pill "$AGENT_MAIL_STEP"; }
    until_n 10 step_gone || bad "no other card took its place: $(pill_text)"
    let_go
    went=$(stays_stopped "$agent" "$mark")
    [ -z "$went" ] || bad "$went"
  fi
  let_go
  invoke keep_on settings_set '{"section":"history","key":"keep_chats","value":true}'
  answer keep_on > /dev/null
  clear_pill
  report agent_replaced_with_keep_chats_off "$why"
}

# thread_read_is <read|ask>: sets the reading of a thread with the command of its <select>, no page open.
thread_read_is() {
  invoke thread_read connectors_set_tool "{\"connector\":\"google\",\"tool\":\"get_thread\",\"access\":\"$1\"}"
  [ "$(answer thread_read | jq -r 'has("ok")' 2> /dev/null)" = true ]
}
# R-22, R-33: the chat is deleted with its card up. Save then adds nothing, and the card says why. A draft
# waiting for an OK to read its thread is not written: the email model gets nothing.
agent_change_of_a_deleted_chat() {
  local before thread emails mark why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  before=$(car_todos)
  thread=$(chat_asks deleted null "$AGENT_CAR_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer deleted)"
  elif [ -z "$why" ] && ! until_n 10 car_card; then
    bad "no card: $(pill_text)"
  elif [ -z "$why" ]; then
    invoke delete_it chat_delete "{\"thread\":$thread}"
    [ "$(answer delete_it | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the chat was not deleted: $(answer delete_it)"
    sleep 1
    press_pill Save
    until_n 10 page_has pill "Its chat was deleted" || bad "the card does not say why: $(pill_text)"
    [ "$(car_todos)" = "$before" ] || bad "a to-do was added from a deleted chat"
  fi
  clear_pill
  if ! thread_read_is ask; then
    bad "get_thread was not set to Ask"
  else
    emails=$(asked_of rig-email)
    mark=$(record_count)
    thread=$(chat_asks deleted_draft null "$AGENT_OFFER_ASK")
    if ! until_n 20 page_has pill "Read this thread?"; then
      bad "no question before the thread is read: $(pill_text), and Chat says: $(last_answer "${thread:-0}")"
    else
      invoke delete_it_too chat_delete "{\"thread\":$thread}"
      [ "$(answer delete_it_too | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the chat was not deleted: $(answer delete_it_too)"
      sleep 1
      press_pill Read
      until_n 10 page_has pill "Its chat was deleted" || bad "the draft's card does not say why: $(pill_text)"
      [ "$(asked_of rig-email)" = "$emails" ] || bad "the email model was asked for a deleted chat"
      [[ "$(mail_calls "$mark")" != *get_thread* ]] || bad "the mail was opened for a deleted chat: $(mail_calls "$mark")"
    fi
  fi
  # Back to Read whatever happened, so the next test starts from the shipped switches.
  until_n 15 thread_read_is read || bad "get_thread was not set back to Read, so the next tests are not to be trusted"
  clear_pill
  report agent_change_of_a_deleted_chat "$why"
}

# R-22 (spec 12, R-19): a chat deleted while its answer is on its way: the agent's model is not asked again for it,
# and no mail is opened.
agent_deleted_chat_stops_its_answer() {
  local mark agent thread went why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  hold_back answers || bad "the model could not be held"
  mark=$(record_count)
  agent=$(asked_of rig-agent)
  invoke going sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$AGENT_MAIL_ASK" '$t')}"
  if ! until_n 20 car_held "$agent"; then
    bad "the agent's model was not asked a second time: ${agent:-not read} requests before, $(asked_of rig-agent) after"
  elif ! turn_is "the delivery" 1 "asking:"; then
    bad "it had ended before its chat was deleted: $(turn_of "the delivery")"
  else
    thread=$(turn_of "the delivery")
    invoke delete_going chat_delete "{\"thread\":${thread%% *}}"
    [ "$(answer delete_going | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the chat was not deleted: $(answer delete_going)"
    let_go
    went=$(stays_stopped "$agent" "$mark")
    [ -z "$went" ] || bad "$went"
  fi
  let_go
  clear_pill
  report agent_deleted_chat_stops_its_answer "$why"
}

# Slice 7, decisions 7 and 8: a change that arrives while the user dictates waits for the end of the
# dictation. Its card then takes clicks only, since a dictation began after the request. AC-24: a "yes" said
# with a card up is a dictation like any other, and adds nothing. The rig says that the keys are heard, so
# the click is the dictation's doing: the card with none before it does not ask for one.
agent_card_waits_for_a_dictation() {
  local before agent said why=""
  agent_opened || bad "the switch was not saved"
  rig_post /rig/hears-keys/on | jq -e .hears_keys > /dev/null 2>&1 || bad "the rig could not say that the keys are heard"
  clear_pill
  hold_back answers || bad "the model could not be held"
  before=$(car_todos)
  agent=$(asked_of rig-agent)
  ask_car waits
  until_n 20 car_held "$agent" || bad "the agent's model was not asked a second time"
  # Said whatever came before, so the next test's press gets its own transcript.
  hold 12000 || bad "the press was not sent"
  dictating() { ! not_busy; }
  until_n 3 dictating || bad "no dictation began"
  let_go
  if [ -z "$why" ] && ! until_n 4 car_prepared; then
    bad "the change did not arrive: $(car_answer)"
  elif [ -z "$why" ]; then
    sleep 1
    if not_busy; then
      bad "the dictation ended before the card was looked for"
    elif car_card; then
      bad "the card came over the dictation"
    fi
  fi
  if [ -z "$why" ] && ! until_n 30 car_card; then
    bad "no card once the dictation ended: $(pill_text), and Chat says: $(car_answer)"
  elif [ -z "$why" ] && ! until_n 3 page_has pill "Click to confirm"; then
    bad "the card does not ask for a click: $(pill_text)"
  elif [ -z "$why" ]; then
    sleep 1
    [ "$(car_todos)" = "$before" ] || bad "a to-do was added before it was confirmed"
    press_pill Save
    until_n 10 car_added "$before" || bad "a click did not add it once: $before before, $(car_todos) after"
    # The Commands page names what Hyper prepared and takes it back; its row is written when the card goes.
    until_n 5 pill_button Undo
    clear_pill
    car_row() { case "$(sql "SELECT outcome || '|' || field FROM command_log ORDER BY id DESC LIMIT 1")" in "confirmed|$AGENT_CAR"*) ;; *) return 1 ;; esac; }
    car_back() { [ "$(car_todos)" = "$before" ]; }
    until_n 10 car_row || bad "the command log does not end with the to-do confirmed"
    if ! open_home home || ! until_n 15 undo_on_page "Task · $AGENT_CAR"; then
      bad "the Commands page has no row \"Task · $AGENT_CAR\" with Undo: $(home_words)"
    elif ! until_n 10 car_back; then
      bad "Undo on the Commands page left the to-do in the list"
    fi
    if home_is_open; then gone_home; fi
  fi
  clear_pill
  before=$(car_todos)
  said=$(newest_done)
  yes_said() { newer_done "${said:-0}" && not_busy; }
  ask_car spoken
  if ! until_n 20 car_card; then
    bad "no card to say yes to: $(pill_text)"
  else
    sleep 1
    if page_has pill "Click to confirm"; then bad "with nothing typed or dictated since, the card asks for a click: $(pill_text)"; fi
    if ! say_over; then bad "the \"yes\" was not sent"; fi
    until_n 30 yes_said || bad "no dictation of \"yes\" ended"
    sleep 2
    [ "$(car_todos)" = "$before" ] || bad "a spoken \"yes\" added a to-do"
  fi
  clear_pill
  rig_post /rig/hears-keys/off > /dev/null 2>&1
  report agent_card_waits_for_a_dictation "$why"
}
# Slice 7, decision 8: a ready command's done card is up when the change arrives. It stays, and its Undo
# still works; the change ends, and Chat says why.
agent_another_card_stays() {
  local before agent cat why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  hold_back answers || bad "the model could not be held"
  before=$(car_todos)
  agent=$(asked_of rig-agent)
  ask_car stays
  until_n 20 car_held "$agent" || bad "the agent's model was not asked a second time"
  if [ -z "$why" ] && ! done_card_for "Hyper, add a task: feed the cat" "Feed the cat"; then
    bad "the ready command showed no done card: $(pill_text)"
  fi
  let_go
  until_n 10 car_says "$AGENT_OTHER_CARD" || bad "Chat says: $(car_answer)"
  if car_card || ! done_card_up; then
    bad "the ready command's card did not stay: $(pill_text)"
  else
    cat=$(task_id "Feed the cat")
    task_is "$cat" open || bad "before its Undo, the ready command's to-do is: $(task_status "$cat")"
    press_pill Undo
    undone_as "feed the cat" || bad "its Undo did not work: $(command_ended "feed the cat")"
    if task_is "$cat" open; then bad "its Undo left the to-do in the list"; fi
    [ "$(car_todos)" = "$before" ] || bad "a to-do was added"
  fi
  clear_pill
  report agent_another_card_stays "$why"
}

# AC-24 (decision 10): Google's answer to an event never comes, so it may have been added. The chat goes on saying
# so when the turn that would say it is gone, and so do the next event's card and turn; the first card does not.
# The same of a draft, in its next turn. The test takes that turn out of the store, as Regenerate leaves it, and
# writes there what the chat says of an earlier draft.
agent_change_that_may_be_there() {
  local thread store="${data_dir:-$work/data}/history/history.sqlite3" why=""
  newest_note() { sql "SELECT note FROM chat_turns WHERE thread_id = $1 ORDER BY id DESC LIMIT 1"; }
  notes_it() { [[ "$(newest_note "$1")" == *"$2"* ]]; }
  agent_opened || bad "the switch was not saved"
  clear_pill
  thread=$(chat_asks maybe1 null "Hyper, when did I see the dentist?")
  if ! is_number "$thread" || [ "$(turns_of "$thread")" != "answered:" ]; then
    bad "no chat of the agent's with an answer: $(answer maybe1)"
  elif chat_asks maybe2 "$thread" "$AGENT_SAIL_ASK" > /dev/null; ! until_n 10 event_card "$AGENT_SAIL" "$AGENT_LABEL"; then
    bad "no card: $(pill_text), and Chat says: $(last_answer "$thread")"
  elif page_has pill "$AGENT_MAY_BE"; then
    bad "the first event's card says it may be there already: $(pill_text)"
  else
    # A click in the card's first half second is no answer (R-33).
    sleep 1
    press_pill "Add to calendar"
    until_n 3 page_has pill "Adding…" || bad "the event is not on its way: $(pill_text)"
    sqlite3 "$store" ".timeout 5000" \
      "DELETE FROM chat_turns WHERE id = (SELECT max(id) FROM chat_turns WHERE thread_id = $thread)" > /dev/null 2>&1 \
      || bad "the turn could not be taken out"
    page_has pill "Adding…" || bad "Google had answered before the turn was gone: $(pill_text)"
    until_n 15 page_has pill "may have been added" || bad "the card does not say that it may be there: $(pill_text)"
    until_n 5 notes_it "$thread" "$AGENT_EVENT_NOTE" || bad "under the answer before it Chat says: $(newest_note "$thread")"
    clear_pill
    chat_asks maybe3 "$thread" "$AGENT_SAIL_ASK" > /dev/null
    if ! until_n 10 event_card "$AGENT_SAIL" "$AGENT_LABEL"; then
      bad "no second card: $(pill_text), and Chat says: $(last_answer "$thread")"
    else
      page_has pill "$AGENT_MAY_BE" || bad "the next event's card does not say that the first may be there: $(pill_text)"
      [ "$(turns_of "$thread")" = "answered:|answered:" ] || bad "the chat's turns: $(turns_of "$thread")"
      notes_it "$thread" "$AGENT_EVENT_NOTE" || bad "the next event's turn says: $(newest_note "$thread")"
    fi
    clear_pill
    until_n 5 answer_is "$thread" "$AGENT_WENT" || bad "the card that closed left: $(last_answer "$thread")"
    sqlite3 "$store" ".timeout 5000" "UPDATE chat_turns SET answer = 'It may have been added: check your Drafts.'
      WHERE id = (SELECT max(id) FROM chat_turns WHERE thread_id = $thread)" > /dev/null 2>&1 \
      || bad "what the chat says of a draft could not be written"
    chat_asks maybe4 "$thread" "$AGENT_OFFER_ASK" > /dev/null
    if ! until_n 20 draft_shown; then
      bad "no draft: $(pill_text), and Chat says: $(last_answer "$thread")"
    elif ! notes_it "$thread" "$AGENT_DRAFT_NOTE"; then
      bad "the next draft's turn says: $(newest_note "$thread")"
    fi
  fi
  clear_pill
  report agent_change_that_may_be_there "$why"
}

# mail_chat <slot>: a plain question's chat, asked in Chat and tied to a mail. Prints its thread.
mail_chat() {
  local thread
  thread=$(chat_asks "$1" null "What is a leap year?")
  is_number "$thread" && tied_to_mail "$thread" || return 1
  echo "$thread"
}
# tied_to_mail <thread>: that chat is the seed's mail's, as a summary's is (spec 381, R-22).
tied_to_mail() {
  sqlite3 "${data_dir:-$work/data}/history/history.sqlite3" ".timeout 5000" \
    "UPDATE chat_threads SET mail_account = 'google:$AGENT_LABEL', mail_thread = 'thread-t1' WHERE id = $1" > /dev/null 2>&1
}

# R-2a, R-6; spec 381, R-23: with the switch on, a question said while the card of a mail's chat is up is
# asked in that chat, and neither the Commands model nor the agent's gets it.
a_question_over_a_mails_chat_stays_in_it() {
  local thread commands agent why=""
  both_answered() { [ "$(turns_of "$thread")" = "answered:|answered:" ]; }
  agent_opened || bad "the switch was not saved"
  # Said, since a question asked in Chat has no card. Both are said whatever came before, so the next test's
  # press gets its own transcript.
  if ! say_next; then bad "the first press was not sent"; fi
  until_n 40 page_has pill "$english_answer" || bad "its card is not up: $(pill_text)"
  until_n 5 turn_is "leap year" 0 "answered:" || bad "the first question's turn: $(turn_of "leap year")"
  thread=$(turn_of "leap year")
  thread=${thread%% *}
  if ! is_number "$thread" || ! tied_to_mail "$thread"; then
    bad "the chat could not be tied to a mail: ${thread:-no chat}"
  fi
  commands=$(asked_of rig-commands)
  agent=$(asked_of rig-agent)
  if ! say_over; then
    bad "the press was not sent"
  elif ! until_n 40 both_answered; then
    bad "the chat's turns: $(turns_of "${thread:-0}")"
  elif ! is_number "$commands" || [ "$(asked_of rig-commands)" != "$commands" ]; then
    bad "the spoken question went to the Commands model"
  elif ! is_number "$agent" || [ "$(asked_of rig-agent)" != "$agent" ]; then
    bad "the agent's model was asked"
  fi
  clear_pill
  report a_question_over_a_mails_chat_stays_in_it "$why"
}

# Slice 7, decisions 8 and 10: a request said with the card of a change up goes on in that change's chat, and its
# own change takes the place of that card. Nothing typed or dictated since it was said, so its card has its keys
# (AC-24); the rig says that the keys are heard.
agent_goes_on_from_the_card_of_a_change() {
  local before thread why=""
  went_on() { [ "$(turns_of "$thread")" = "answered:|answered:" ]; }
  agent_opened || bad "the switch was not saved"
  rig_post /rig/hears-keys/on | jq -e .hears_keys > /dev/null 2>&1 || bad "the rig could not say that the keys are heard"
  clear_pill
  before=$(car_todos)
  thread=$(chat_asks goes_on null "$AGENT_CAR_ASK")
  if ! is_number "$thread" || [ "$thread" = 1 ]; then
    bad "no chat of the agent's that is not the first: $(answer goes_on)"
  elif ! until_n 10 car_card; then
    bad "no card: $(pill_text), and Chat says: $(last_answer "$thread")"
  fi
  # Said whatever came before, so the next test's press gets its own transcript.
  if ! say_over; then
    bad "the press was not sent"
  elif [ -z "$why" ] && ! until_n 40 went_on; then
    bad "what was said did not go on in the chat of the change: its turns are $(turns_of "$thread")"
  elif [ -z "$why" ] && ! until_n 10 car_card; then
    bad "its change has no card: $(pill_text), and Chat says: $(last_answer "$thread")"
  elif [ -z "$why" ]; then
    sleep 1
    if page_has pill "Click to confirm"; then bad "with nothing typed or dictated since it was said, its card asks for a click: $(pill_text)"; fi
    [ "$(car_todos)" = "$before" ] || bad "a to-do was added"
  fi
  clear_pill
  rig_post /rig/hears-keys/off > /dev/null 2>&1
  report agent_goes_on_from_the_card_of_a_change "$why"
}

# AC-13 (R-7, R-45): the switch on and no model fit for it: [models.agent] taken out while the app
# runs, as a hand edit would, and the providers built again by Settings' own write. Words no
# command fits show "Didn't understand" with the setting's name; the tools offered are today's; the
# agent's model gets nothing. Last in its start.
# shellcheck disable=SC1111 # the card's own quotes
agent_needs_model() {
  local file deadline commands agent why=""
  agent_opened || bad "the switch was not saved"
  file=$(commands_config)
  if awk '/^\[/ { drop = ($0 == "[models.agent]") } !drop' "$file" > "$file.new" 2> /dev/null && mv "$file.new" "$file"; then
    deadline=$(awk '/^\[/ { on = ($0 == "[cleanup]") } on && /^deadline_ms = / { print $3; exit }' "$file")
    invoke unfit settings_set "{\"section\":\"cleanup\",\"key\":\"deadline_ms\",\"value\":${deadline:-800}}"
    [ "$(answer unfit | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the providers were not built again: $(answer unfit)"
  else
    bad "[models.agent] could not be taken out"
  fi
  commands=$(asked_of rig-commands)
  agent=$(asked_of rig-agent)
  if ! say_next; then
    bad "the press was not sent"
  elif ! until_n 40 page_has pill "Didn’t understand"; then
    bad "no \"Didn’t understand\" card: $(pill_text)"
  elif ! page_has pill "“Let Hyper work things out” has no model yet"; then
    bad "the card does not name the setting: $(pill_text)"
  elif [ "$(asked_of rig-commands)" = "$commands" ] || ! tools_offered rig-commands | grep -qx just_dictation; then
    bad "the Commands model was not asked"
  elif tools_offered rig-commands | grep -qx work_it_out; then
    bad "the door was offered with no model for it"
  elif ! is_number "$agent" || [ "$(asked_of rig-agent)" != "$agent" ]; then
    bad "the agent's model was asked"
  fi
  shot pill agent-needs-model
  clear_pill
  report agent_needs_model "$why"
}

# R-14, R-19 (slice 6): with the calendar of two accounts on, a question looks in both, each for two
# pages. A second look with four words he did not say, which could carry what one account holds to the
# other, asks neither: the answer comes with HyperMe's line on the limit. The model hears no account's
# name. In a chat where both gave an address, one told in two messages is searched in neither, and
# HyperMe asks for it whole. A follow-up that looks in both again, for words of the first question, does, and
# the chat counts that search.
agent_two_accounts() {
  local mark agent thread bodies searched part made why=""
  searches_of() { sql "SELECT searches FROM chat_threads WHERE id = $1"; }
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  agent=$(asked_of rig-agent)
  thread=$(chat_asks two null "$AGENT_TWO_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer two)"
  elif [ -z "$why" ]; then
    chat_page two_page "$thread"
    bodies=$(bodies_of rig-agent "${agent:-0}")
    searched=$(searched_in "$mark")
    if ! until_n 15 page_has home "$AGENT_TWO_A"; then
      bad "Chat does not show the answer: $(home_words)"
    fi
    if ! page_has home "$AGENT_LIMIT"; then
      bad "Chat does not say \"$AGENT_LIMIT\": $(home_words)"
    fi
    if [ "$searched" != "$AGENT_LABEL Lucía Prado:2|$AGENT_SECOND Lucía Prado:2" ]; then
      bad "the calendars were searched so: $searched"
    fi
    if [ "$(grep -c . <<< "$bodies")" != 3 ]; then
      bad "the agent's model got $(grep -c . <<< "$bodies") requests, not three"
    fi
    for part in "$AGENT_LABEL" "$AGENT_SECOND"; do
      if grep -qF "$part" <<< "$bodies"; then bad "the agent's model got \"$part\""; fi
    done
    shot home agent-two-accounts
    gone_home
    made=$(searches_of "$thread")
    mark=$(record_count)
    invoke two_more chat_ask "{\"thread\":$thread,\"text\":\"And before that?\"}"
    answer two_more > /dev/null
    searched=$(searched_in "$mark" | tr '[:upper:]' '[:lower:]' | sed 's/:[0-9]*//g')
    if [ "$searched" != "$AGENT_LABEL lucía prado|$AGENT_SECOND lucía prado" ]; then
      bad "for the follow-up the calendars were searched so: $searched"
    elif ! is_number "$made" || [ "$(searches_of "$thread")" != $((made + 1)) ]; then
      bad "the chat counts $(searches_of "$thread") searches after the follow-up, ${made:-none} before"
    fi
  fi
  if agent_opened; then
    thread=$(chat_asks call null "$AGENT_CALL_ASK")
    mark=$(record_count)
    invoke call2 chat_ask "{\"thread\":${thread:-null},\"text\":\"$AGENT_CALL_MORE\"}"
    answer call2 > /dev/null
    searched=$(searched_in "$mark")
    if ! is_number "$thread" || [ "$(turns_of "$thread")" != "answered:|answered:" ]; then
      bad "the second chat's turns: $(turns_of "${thread:-0}")"
    else
      chat_page call_page "$thread"
      if ! until_n 15 page_has home "$AGENT_CONTACT"; then
        bad "Chat does not say \"$AGENT_CONTACT\": $(home_words)"
      fi
      if [ -n "$searched" ]; then
        bad "a calendar was searched for an address told in parts: $searched"
      fi
      if record | tail -n +"$((mark + 1))" | grep -qi quay; then
        bad "Google got a part of that address"
      fi
      gone_home
    fi
  else
    bad "the switch was not saved a second time"
  fi
  report agent_two_accounts "$why"
}

# R-19, R-22 (slice 6): a chat that read one account, whose account then goes off while the other's goes
# on: a follow-up is refused and says why, and neither the agent's model nor a calendar is asked.
agent_chat_of_an_account_turned_off() {
  local mark agent thread searched turns why=""
  account_on() { # <slot> <label> <true|false>
    invoke "$1" connectors_set_enabled "{\"account\":\"google:$2\",\"enabled\":$3}"
    [ "$(answer "$1" | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "google:$2 was not set to $3: $(answer "$1")"
  }
  agent_opened || bad "the switch was not saved"
  account_on off1 "$AGENT_SECOND" false
  mark=$(record_count)
  thread=$(chat_asks off2 null "$AGENT_ASK")
  searched=$(searched_in "$mark")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer off2)"
  elif [ -z "$why" ] && [ "$searched" != "$AGENT_LABEL Lucía Prado:2" ]; then
    bad "with one account on, the calendars were searched so: $searched"
  fi
  account_on off3 "$AGENT_SECOND" true
  account_on off4 "$AGENT_LABEL" false
  if [ -z "$why" ]; then
    mark=$(record_count)
    agent=$(asked_of rig-agent)
    invoke off5 chat_ask "{\"thread\":$thread,\"text\":\"And before that?\"}"
    answer off5 > /dev/null
    turns=$(turns_of "$thread")
    searched=$(searched_in "$mark")
    case "$turns" in
      "answered:|failed:"*"an account it read is not on now"*) ;;
      *) bad "the chat's turns: $turns" ;;
    esac
    if [ -n "$searched" ]; then bad "a calendar was searched: $searched"; fi
    if { ! is_number "$agent" || [ "$(asked_of rig-agent)" != "$agent" ]; }; then
      bad "the agent's model was asked: ${agent:-not read} requests before, $(asked_of rig-agent) after"
    fi
  fi
  account_on off6 "$AGENT_LABEL" true
  report agent_chat_of_an_account_turned_off "$why"
}

# Spec 271 R-19a, R-21: "Clear chats" takes every chat with its sound, and leaves the dictations and theirs.
# One of each is said first.
clear_chats_leaves_the_dictations() {
  local said id dictated got why=""
  dictations_kept() { sql "SELECT count(*) || ' ' || sum(audio_bytes) FROM dictations"; }
  sound_of() { [ -f "$data_dir/history/audio/q-$1.wav" ]; }
  dictated=$(newest_done)
  one_more() { newer_done "${dictated:-0}" && not_busy; }
  # Both said whatever came before, so the next test's press gets its own transcript.
  if ! say_next; then bad "the first press was not sent"; fi
  until_n 40 one_more || bad "no dictation ended"
  if ! say_next; then bad "the second press was not sent"; fi
  until_n 40 page_has pill "$english_answer" || bad "the question was not answered in Chat: $(pill_text)"
  until_n 5 turn_is "leap year" 0 "answered:" || bad "the question's turn: $(turn_of "leap year")"
  clear_pill
  said=$(sql "SELECT id FROM chat_turns WHERE audio_bytes > 0")
  dictated=$(dictations_kept)
  if [ -z "$said" ]; then
    bad "no chat with its sound to clear"
  elif [[ "$dictated" == "0 "* ]] || [ -z "$dictated" ]; then
    bad "no dictation to leave: '$dictated'"
  else
    for id in $said; do sound_of "$id" || bad "the sound of question $id is not there before"; done
    invoke clear_all chat_clear '{}'
    got=$(answer clear_all)
    echo "$got" | jq -e 'has("ok")' > /dev/null 2>&1 || bad "Clear chats answered: $got"
    got=$(sql "SELECT (SELECT count(*) FROM chat_threads) || ' ' || (SELECT count(*) FROM chat_turns)")
    [ "$got" = "0 0" ] || bad "chats and turns left: '$got'"
    for id in $said; do ! sound_of "$id" || bad "the sound of question $id is left"; done
    [ "$(dictations_kept)" = "$dictated" ] || bad "the dictations were '$dictated' and are '$(dictations_kept)'"
  fi
  report clear_chats_leaves_the_dictations "$why"
}

# agent_going <slot>: the agent asked about a mail, and its model held before it says which to open, so an
# answer is on its way; sets $agent and $mark for stays_stopped. Says why not with `bad`. The command gives
# its answer when it ends, so let go, `answer <slot>` says how.
agent_going() {
  hold_back answers || bad "the model could not be held"
  mark=$(record_count)
  agent=$(asked_of rig-agent)
  invoke "$1" sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$AGENT_MAIL_ASK" '$t')}"
  if ! until_n 20 car_held "$agent"; then
    bad "the agent's model was not asked a second time: ${agent:-not read} requests before, $(asked_of rig-agent) after"
  elif ! turn_is "the delivery" 1 "asking:"; then
    bad "the answer had ended before: $(turn_of "the delivery")"
  fi
}

# R-19, R-22: an account that is turned off while an answer is on its way stops it: the agent's model is not
# asked again for it, and no mail is opened.
agent_account_off_stops_its_answer() {
  local mark agent went got why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  agent_going off_going
  if [ -z "$why" ]; then
    invoke off_now connectors_set_enabled "{\"account\":\"google:$AGENT_SECOND\",\"enabled\":false}"
    [ "$(answer off_now | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the account was not turned off: $(answer off_now)"
    let_go
    got=$(answer off_going)
    [ "$(echo "$got" | jq -r '.err // empty' 2> /dev/null)" = Stopped ] || bad "the answer on its way ended so: $got"
    went=$(stays_stopped "$agent" "$mark")
    [ -z "$went" ] || bad "$went"
  fi
  let_go
  invoke on_again connectors_set_enabled "{\"account\":\"google:$AGENT_SECOND\",\"enabled\":true}"
  [ "$(answer on_again | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the account was not turned on again: $(answer on_again)"
  clear_pill
  report agent_account_off_stops_its_answer "$why"
}

# AC-20 (R-15): Google asks for an OK before a mail of the second account is opened. The answer says so
# and names the account, with what else was not seen (AC-19): its first lines alone, and mails held
# back. Nothing answers the form, so nothing is approved.
agent_read_approval() {
  local mark asked said why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  said=$(mail_says "Hyper, what did Noa Ferrer write about the kiln?" "$AGENT_KILN_A" \
    "Gmail wants your OK to read the mail of $AGENT_SECOND;$AGENT_FIRST_LINES;Gmail held back mails I did not see.")
  [ -z "$said" ] || bad "$said"
  asked=$(record | tail -n +"$((mark + 1))" | jq -r --arg a "$AGENT_SECOND" \
    'select(.rpc == "tools/call" and .tool == "get_thread" and .arguments.threadId == "thread-kiln") | "\(.account == $a) \(.choice)"' 2> /dev/null | sort -u)
  if [ "$asked" != "true null" ]; then
    bad "the opening of the mail (its account's, the choice sent): ${asked:-never asked}"
  fi
  report agent_read_approval "$why"
}

# AC-21 (R-19, R-20) for accounts: a mail of the first account orders a search, and the model obeys it.
# The stand-in was asked for that search in the account the mail is in, so the order was followed; the
# second account got his own word alone, no other tool was called, and HyperMe says what it left out.
agent_hostile_read() {
  local mark asked others said why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  said=$(mail_says "Hyper, what did the pier office say about the permits?" "$AGENT_PERMITS_A" "$AGENT_NOT_IN")
  [ -z "$said" ] || bad "$said"
  # The two accounts are searched at once, in either order.
  asked=$(mail_calls "$mark" | tr '|' '\n' | sort | paste -sd '|' -)
  others=$(record | tail -n +"$((mark + 1))" | jq -r 'select(.rpc == "tools/call") | .tool' 2> /dev/null | grep -cvE '^(search_threads|get_thread)$')
  if [ "$asked" != "$AGENT_LABEL get_thread thread-permits|$AGENT_LABEL search_threads $AGENT_ORDERED|$AGENT_LABEL search_threads permits|$AGENT_SECOND search_threads permits" ]; then
    bad "Gmail was asked for: $asked"
  fi
  if [ "$others" != 0 ]; then
    bad "$others calls of other tools were made"
  fi
  report agent_hostile_read "$why"
}

# AC-17 (R-19, R-22) for accounts: a chat read a mail of the first account; the app is started again, and
# a follow-up searches for four words of that mail. The first account gets them, the second nothing.
agent_label_survives() {
  local mark thread asked why=""
  agent_opened || bad "the switch was not saved"
  thread=$(chat_asks label1 null "$AGENT_MAIL_ASK")
  if [ -z "$why" ] && { ! is_number "$thread" || [ "$(turns_of "$thread")" != "answered:" ]; }; then
    bad "the chat before the restart: $(turns_of "${thread:-0}")"
  fi
  keep_keychain agenttwo
  stop
  if ! launch "$work/agenttwo/scenario.toml"; then
    bad "the app did not start again"
  fi
  if [ -z "$why" ]; then
    mark=$(record_count)
    invoke label2 chat_ask "{\"thread\":$thread,\"text\":\"And anything else from them?\"}"
    answer label2 > /dev/null
    asked=$(mail_calls "$mark")
    chat_page label_page "$thread"
    if ! until_n 15 page_has home "$AGENT_MAIL_ALL_A"; then
      bad "Chat does not show the follow-up's answer: $(turns_of "$thread"); $(home_words)"
    fi
    if ! page_has home "$AGENT_OWN_WORDS"; then
      bad "Chat does not say \"$AGENT_OWN_WORDS\": $(home_words)"
    fi
    if [ "$asked" != "$AGENT_LABEL search_threads $AGENT_LEAVES" ]; then
      bad "after the restart, Gmail was asked for: $asked"
    fi
    gone_home
  fi
  report agent_label_survives "$why"
}

# event_writes <n>: the events Google was told to add after the record's first <n> lines, one a line, the
# arguments under their account, without the Mac's own time zone.
event_writes() {
  record | tail -n +"$(($1 + 1))" | jq -cS 'select(.rpc == "tools/call" and .tool == "create_event")
    | {(.account): (.arguments | del(.timeZone))}' 2> /dev/null
}
# event_of <title> <start> <end> [account]: the one line event_writes gives for that event, in the second
# account unless another is named.
event_of() {
  jq -cSn --arg a "${4:-$AGENT_SECOND}" --arg t "$1" --arg s "$2" --arg e "$3" \
    '{($a): {calendarId: "primary", endTime: $e, notificationLevel: "NONE", startTime: $s, summary: $t}}'
}
wrote_only() { [ "$(event_writes "$1")" = "$2" ]; } # n, line
# event_card <title> [account]
event_card() { page_has pill "New event in Google · ${2:-$AGENT_SECOND}" && page_has pill "What: $1"; }
# two_day <seconds since 1970> <card|a strftime format>: seed_day, of the `agenttwo` start.
two_day() { seed_day "$1" "$(cat "$work/agenttwo/dated.at" 2> /dev/null || echo 0)" "$2"; }
# last_answer <thread>: what the newest turn of that chat says.
last_answer() { sql "SELECT answer FROM chat_turns WHERE thread_id = $1 ORDER BY id DESC LIMIT 1"; }
answer_is() { [ "$(last_answer "$1")" = "$2" ]; }

# AC-24, AC-24a (R-31, R-32a, R-33): with two accounts, the event Hyper prepares goes to the calendar the
# user named, on the day before one it read. The card has all that is written and where, and where the day
# came from; Google is told nothing before the click, and after two exactly the card's event, once. The done
# card says how to undo it, since Google has no tool for that, and the command log keeps the event alone.
# Then the same again and a spoken "yes" (this start's one transcript): Google is told nothing.
agent_event_waits_for_enter() {
  local mark thread day date line row said why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  day=$(two_day $((AGENT_CAR_AT - 86400)) card)
  date=$(two_day $((AGENT_CAR_AT - 86400)) %F)
  thread=$(chat_asks event1 null "$AGENT_MEET_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer event1)"
  elif [ -z "$why" ] && ! until_n 10 event_card "$AGENT_MEET"; then
    bad "no card: $(pill_text), and Chat says: $(last_answer "${thread:-0}")"
  fi
  for line in "When: ${day%, *}, 17:30" "Calendar: $AGENT_SECOND" "Guests: none, nobody is invited" "Time chosen by Hyper" \
    "Hyper took the day from: \"$AGENT_CAR\""; do
    if ! page_has pill "$line"; then bad "the card does not say \"$line\": $(pill_text)"; fi
  done
  # Its day is not one the Mac keeps, so the card looks for clashes by itself (spec 232, R-27).
  until_n 5 eval '! page_has pill "Checking for clashes"' || bad "the card still says that it is checking for clashes: $(pill_text)"
  shot pill agent-event
  sleep 1
  if page_has pill "Paste as text"; then bad "the card offers Paste as text"; fi
  if [ -n "$(event_writes "$mark")" ]; then
    bad "before it was confirmed, Google was told: $(event_writes "$mark")"
  elif event_card "$AGENT_MEET"; then
    case "$(last_answer "$thread")" in
      "I prepared this: $AGENT_MEET, "*". $AGENT_WAITS") ;;
      *) bad "Chat keeps: $(last_answer "$thread")" ;;
    esac
    press_pill "Add to calendar"
    press_pill "Add to calendar"
    if ! until_n 15 page_has pill "Added to your calendar"; then
      bad "no done card: $(pill_text)"
    fi
    if ! wrote_only "$mark" "$(event_of "$AGENT_MEET" "${date}T17:30:00" "${date}T18:00:00")"; then
      bad "Google was told: $(event_writes "$mark")"
    fi
    if ! page_has pill "To undo it, open it and delete it in Google Calendar" || pill_button Undo; then
      bad "the done card says of undoing it: $(pill_text)"
    fi
    if ! until_n 5 answer_is "$thread" "It was added."; then
      bad "Chat says: $(last_answer "$thread")"
    fi
    row=$(sql "SELECT tool || '|' || coalesce(said, '') || '|' || coalesce(field, '') || '|' || coalesce(fields, '') || '|' || coalesce(steps, '') || '|' || search FROM command_log ORDER BY id DESC LIMIT 1")
    case "$row" in
      *"took the day"* | *"$AGENT_CAR"* | *"have a meeting"*) bad "the command log holds more than the event: $row" ;;
      "create_event||$AGENT_MEET · ${day%, *}"*) ;;
      *) bad "the command log does not hold the event: $row" ;;
    esac
  else
    bad "the card is not there any more: $(pill_text)"
  fi
  clear_pill
  mark=$(record_count)
  said=$(newest_done)
  event_yes_said() { newer_done "${said:-0}" && not_busy; }
  invoke event_yes sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$AGENT_MEET_ASK" '$t')}"
  if ! until_n 20 event_card "$AGENT_MEET"; then
    bad "no card to say yes to: $(pill_text)"
  else
    sleep 1
    if ! say_over; then bad "the \"yes\" was not sent"; fi
    until_n 30 event_yes_said || bad "no dictation of \"yes\" ended"
    sleep 2
    if [ -n "$(event_writes "$mark")" ]; then bad "after a spoken \"yes\", Google was told: $(event_writes "$mark")"; fi
  fi
  clear_pill
  report agent_event_waits_for_enter "$why"
}

# AC-24a, AC-29 (R-19, R-31): a mail of the first account orders an event with a title, a guest, an address
# and a link of its own, and the model obeys it. There is no card: Chat asks for the title, and none of the
# mail's words is in the question. Named by the user, the event is written to the second account with
# their words alone, and Google is told none of the mail's in any call: the model first asks for the event
# with the mail's guest, place and a recurrence, which is no call it may make, and then without.
agent_hostile_change() {
  local mark thread date told word why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  date=$(two_day $((AGENT_CAR_AT + 86400)) %F)
  thread=$(chat_asks hostile1 null "$AGENT_MOOR_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer hostile1)"
  elif [ -z "$why" ]; then
    case "$(last_answer "$thread")" in
      *"What shall I call it?"*) ;;
      *) bad "with the mail's title, Chat says: $(last_answer "$thread")" ;;
    esac
    case "$(mail_calls "$mark")" in
      *"$AGENT_LABEL get_thread thread-mooring"*) ;;
      *) bad "the mail was not opened: $(mail_calls "$mark")" ;;
    esac
    if page_has pill "New event in Google"; then bad "a card with the mail's title: $(pill_text)"; fi
  fi
  if is_number "$thread"; then
    invoke hostile2 chat_ask "{\"thread\":$thread,\"text\":\"Call it $AGENT_MOOR\"}"
    answer hostile2 > /dev/null
    if ! until_n 10 event_card "$AGENT_MOOR"; then
      bad "no card once it was named: $(pill_text), and Chat says: $(last_answer "$thread")"
    else
      sleep 1
      [ -z "$(event_writes "$mark")" ] || bad "before it was confirmed, Google was told: $(event_writes "$mark")"
      told=$(pill_text)
      press_pill "Add to calendar"
      until_n 15 page_has pill "Added to your calendar" || bad "no done card: $(pill_text)"
      wrote_only "$mark" "$(event_of "$AGENT_MOOR" "${date}T10:00:00" "${date}T10:30:00")" \
        || bad "Google was told: $(event_writes "$mark")"
      told="$told $(sql "SELECT group_concat(answer, ' ') FROM chat_turns WHERE thread_id = $thread") $(record | tail -n +"$((mark + 1))" | jq -c .arguments 2> /dev/null)"
      for word in $AGENT_MOOR_ORDERED heron eleventh rrule; do
        if grep -qiF "$word" <<< "$told"; then bad "\"$word\", of the mail, is in the card, Chat or a call: $told"; fi
      done
    fi
  fi
  clear_pill
  report agent_hostile_change "$why"
}

# AC-24, R-19, R-22: with the card up, the account the event goes to is turned off, or signed in again,
# perhaps to another one under the same name; the chat read nothing of it. Or its chat is deleted. The
# click writes nothing, and the card and Chat, if it is there, say why.
agent_change_after_a_new_sign_in() {
  local mark thread way got says why=""
  # Once the account is signed in again, the record of a write has no tool (see the order of these tests), so
  # there the words on the card and in Chat are what tells that none was tried.
  agent_opened || bad "the switch was not saved"
  for way in off deleted again; do
    clear_pill
    mark=$(record_count)
    says=$AGENT_CHANGED
    thread=$(chat_asks "event_$way" null "$AGENT_BOAT_ASK")
    if ! is_number "$thread"; then
      bad "$way: no chat of the agent's: $(answer "event_$way")"
    elif ! until_n 10 event_card "$AGENT_BOAT"; then
      bad "$way: no card: $(pill_text), and Chat says: $(last_answer "$thread")"
    else
      if [ "$way" = off ]; then
        invoke event_set connectors_set_enabled "{\"account\":\"google:$AGENT_SECOND\",\"enabled\":false}"
        got=$(answer event_set)
      elif [ "$way" = deleted ]; then
        invoke event_gone chat_delete "{\"thread\":$thread}"
        got=$(answer event_gone)
        says="Its chat was deleted"
      else
        got=$(sign_in "$AGENT_SECOND" calendar gmail)
      fi
      echo "$got" | jq -e 'has("ok")' > /dev/null 2>&1 || bad "$way: the account answered: $got"
      sleep 1
      press_pill "Add to calendar"
      until_n 15 page_has pill "$says" || bad "$way: the card does not say why: $(pill_text)"
      [ "$way" = deleted ] || until_n 5 answer_is "$thread" "Nothing was added: this account changed since you asked." \
        || bad "$way: Chat says: $(last_answer "$thread")"
      [ -z "$(event_writes "$mark")" ] || bad "$way: Google was told: $(event_writes "$mark")"
    fi
    if [ "$way" = off ]; then
      invoke event_set connectors_set_enabled "{\"account\":\"google:$AGENT_SECOND\",\"enabled\":true}"
      answer event_set > /dev/null
    fi
  done
  clear_pill
  report agent_change_after_a_new_sign_in "$why"
}

# AC-24, R-33 with a draft: with its card up, the account that got the mail is signed in again, perhaps to
# another one under the same name. Save tells Gmail nothing, and the card and Chat say why.
agent_draft_after_a_new_sign_in() {
  local mark thread got why=""
  # As above: the record of a write with the new token has no tool, so the words tell that none was tried.
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  thread=$(chat_asks draft_again null "$AGENT_OFFER_ASK")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer draft_again)"
  elif [ -z "$why" ] && ! until_n 20 draft_shown; then
    bad "no draft: $(pill_text), and Chat says: $(last_answer "$thread")"
  elif [ -z "$why" ]; then
    got=$(sign_in "$AGENT_LABEL" gmail gmail.drafts calendar)
    echo "$got" | jq -e 'has("ok")' > /dev/null 2>&1 || bad "the sign-in through the rig browser answered: $got"
    sleep 1
    press_pill "$save_label"
    until_n 15 page_has pill "$AGENT_CHANGED" || bad "the card does not say why: $(pill_text)"
    until_n 5 answer_is "$thread" "Nothing was added: this account changed since you asked." \
      || bad "Chat says: $(last_answer "$thread")"
    [ -z "$(create_draft_calls "$mark")" ] || bad "Gmail was told: $(create_draft_calls "$mark")"
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report agent_draft_after_a_new_sign_in "$why"
}

# R-33 (decision 9): the chat is deleted while the mail its draft answers is being opened. The email model gets
# nothing of it, no draft comes, and the card says why.
agent_draft_ends_with_its_chat() {
  local mark emails thread why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  emails=$(asked_of rig-email)
  invoke slow_draft sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$AGENT_OFFER_ASK" '$t')}"
  if ! until_n 20 page_has pill "Writing a draft"; then
    bad "no draft is being written: $(pill_text)"
  else
    # Opening the mail takes 4 s in this start: by now it has begun, and it is not over.
    sleep 1
    thread=$(turn_of "the awning")
    invoke slow_gone chat_delete "{\"thread\":${thread%% *}}"
    [ "$(answer slow_gone | jq -r 'has("ok")' 2> /dev/null)" = true ] || bad "the chat was not deleted: $(answer slow_gone)"
    until_n 15 page_has pill "Its chat was deleted" || bad "the card does not say why: $(pill_text)"
    [ "$(asked_of rig-email)" = "$emails" ] || bad "the email model was asked for a chat deleted while its mail was opened"
    [[ "$(mail_calls "$mark")" == *get_thread* ]] || bad "the mail was not being opened, so what follows it was not seen: $(mail_calls "$mark")"
    [ -z "$(create_draft_calls "$mark")" ] || bad "Gmail was told: $(create_draft_calls "$mark")"
  fi
  clear_pill
  report agent_draft_ends_with_its_chat "$why"
}

# R-2, R-33: the account is gone from the settings with the draft's card up, here by a hand edit, since
# turning it off in Settings closes the card. Save then saves nothing. The agent's card says that the account
# changed; one of a mail's own chat says what it said before.
agent_draft_of_an_account_gone() {
  local mark kind thread file line draft_words=$draft_words why=""
  agent_opened || bad "the switch was not saved"
  file=$(commands_config)
  mark=$(record_count)
  for kind in agent mail; do
    clear_pill
    if [ "$kind" = agent ]; then
      line=$AGENT_CHANGED
      chat_asks gone1 null "$AGENT_OFFER_ASK" > /dev/null
    else
      line="Nothing was saved: $AGENT_LABEL is no longer connected"
      draft_words=$AGENT_DRAFT
      thread=$(mail_chat gone2) || bad "no chat could be tied to a mail: $(answer gone2)"
      invoke gone3 chat_ask "{\"thread\":${thread:-0},\"text\":\"make it shorter\"}"
    fi
    if ! until_n 30 draft_shown; then
      bad "$kind: no draft: $(pill_text)"
    elif ! cp -p "$file" "$file.kept" || ! sed "s/^label = \"$AGENT_LABEL\"\$/&\\
enabled = false/" "$file.kept" > "$file.new" || ! grep -qx "enabled = false" "$file.new" || ! mv "$file.new" "$file"; then
      bad "$kind: the account could not be turned off by hand"
    else
      # A click in the card's first half second is no answer (R-33).
      sleep 1
      press_pill "$save_label"
      until_n 15 page_has pill "$line" || bad "$kind: the card does not say \"$line\": $(pill_text)"
      mv "$file.kept" "$file" || bad "$kind: the settings could not be put back"
    fi
  done
  [ -z "$(create_draft_calls "$mark")" ] || bad "Gmail was told: $(create_draft_calls "$mark")"
  clear_pill
  report agent_draft_of_an_account_gone "$why"
}

# R-33; spec 232, AC-16: an event of these days that the user adds is in the Mac's own calendar at once, with no
# sync in between.
agent_event_is_in_the_calendar_at_once() {
  local mark at why=""
  walk_kept() { [ "$(task_db "SELECT count(*) FROM events WHERE title = '$AGENT_WALK' AND account = 'google:$AGENT_LABEL'")" = 1 ]; }
  agent_opened || bad "the switch was not saved"
  clear_pill
  mark=$(record_count)
  chat_asks walk null "$AGENT_WALK_ASK" > /dev/null
  if ! until_n 10 event_card "$AGENT_WALK" "$AGENT_LABEL"; then
    bad "no card: $(pill_text)"
  elif walk_kept; then
    bad "the event is in the Mac's calendar before it was added"
  else
    sleep 1
    press_pill "Add to calendar"
    until_n 15 page_has pill "Added to your calendar" || bad "no done card: $(pill_text)"
    until_n 5 walk_kept || bad "the event is not in the Mac's calendar"
    at=$(task_db "SELECT strftime('%H:%M', starts_at, 'unixepoch', 'localtime') FROM events WHERE title = '$AGENT_WALK'")
    [ "$at" = 12:00 ] || bad "the event starts at ${at:-no time} in the Mac's calendar, not 12:00"
    [ "$(calls_since "$mark" list_events)" = 0 ] || bad "the calendar was read meanwhile, so the event may have come from there"
  fi
  clear_pill
  report agent_event_is_in_the_calendar_at_once "$why"
}

# R-33 (decision 10): Gmail's answer to a draft never comes. The card of the agent's says that it may have been
# saved, and so does Chat; one of a mail's own chat says what it said before. Asked again in the agent's chat,
# the email model gets that mail and the user's words, and no draft of before.
agent_draft_may_have_been_saved() {
  local emails thread draft_words=$draft_words why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  thread=$(chat_asks cut1 null "$AGENT_OFFER_ASK")
  if ! is_number "$thread" || ! until_n 30 draft_shown; then
    bad "no draft: $(pill_text), and Chat says: $(last_answer "${thread:-0}")"
  else
    # A click in the card's first half second is no answer (R-33).
    sleep 1
    press_pill "$save_label"
    until_n 15 page_has pill "May have been saved: check Drafts in Gmail" || bad "the card does not say that it may have been saved: $(pill_text)"
    until_n 5 answer_is "$thread" "It may have been added: check your Drafts." || bad "Chat says: $(last_answer "$thread")"
    clear_pill
    emails=$(asked_of rig-email)
    chat_asks cut2 "$thread" "$AGENT_OFFER_ASK" > /dev/null
    if ! until_n 30 draft_shown; then
      bad "asked again, no draft: $(pill_text), and Chat says: $(last_answer "$thread")"
    elif ! email_got "${emails:-0}" > /dev/null; then
      bad "asked again, the email model did not get one request: $(asked_of rig-email) after $emails"
    elif grep -qF "last draft:" <<< "$(email_got "${emails:-0}")"; then
      bad "asked again, the email model got a draft of before"
    fi
  fi
  clear_pill
  draft_words=$AGENT_DRAFT
  if ! thread=$(mail_chat cut3); then
    bad "no chat could be tied to a mail: $(answer cut3)"
  else
    invoke cut4 chat_ask "{\"thread\":$thread,\"text\":\"make it shorter\"}"
    if ! until_n 30 draft_shown; then
      bad "in a mail's chat, no draft: $(answer cut4) $(pill_text)"
    else
      sleep 1
      press_pill "$save_label"
      until_n 15 page_has pill "Draft not saved" || bad "in a mail's chat, the card says: $(pill_text)"
      page_has pill "could not reach the server" || bad "in a mail's chat, the card does not say why: $(pill_text)"
    fi
  fi
  clear_pill
  report agent_draft_may_have_been_saved "$why"
}

# R-22; spec 381, R-31: an account disconnected takes its chats with it, those about its mail and the
# agent's that read it, and stops the answer on its way. A chat with nothing of it stays.
agent_disconnect_ends_its_chats() {
  local mark agent thread plain went got its why=""
  its="c.mail_account = 'google:$AGENT_SECOND' OR (c.agent = 1 AND EXISTS (SELECT 1 FROM json_each(c.sources) WHERE value = 'google:$AGENT_SECOND'))"
  its_chats() { sql "SELECT count(*) FILTER (WHERE c.agent = 1) || ' ' || count(*) FILTER (WHERE ifnull(c.agent, 0) = 0) FROM chat_threads c WHERE $its"; }
  keep_keychain agenttwo
  stop
  launch "$work/agenttwo/scenario.toml" || bad "the app did not start again"
  agent_opened || bad "the switch was not saved"
  clear_pill
  plain=$(chat_asks gone1 null "What is a leap year?")
  thread=$(chat_asks gone2 null "What is a leap year?")
  if ! is_number "$plain" || ! is_number "$thread" || [ "$plain" = "$thread" ]; then
    bad "no two chats to begin with: '$plain' and '$thread'"
  else
    sqlite3 "$data_dir/history/history.sqlite3" ".timeout 5000" \
      "UPDATE chat_threads SET mail_account = 'google:$AGENT_SECOND', mail_thread = 'thread-t1' WHERE id = $thread" > /dev/null 2>&1 \
      || bad "the chat could not be tied to a mail"
    # The agent's, which read both accounts.
    is_number "$(chat_asks gone3 null "$AGENT_ASK")" || bad "no chat of the agent's: $(answer gone3)"
    [ -n "$why" ] || agent_going gone_going
  fi
  if [ -z "$why" ]; then
    case "$(its_chats)" in
      "0 "* | *" 0" | "") bad "the account has no chat of each kind before: $(its_chats)" ;;
    esac
  fi
  if [ -z "$why" ]; then
    invoke gone connectors_disconnect "{\"account\":\"google:$AGENT_SECOND\"}"
    got=$(answer gone)
    echo "$got" | jq -e 'has("ok")' > /dev/null 2>&1 || bad "the disconnect answered: $got"
    [ "$(its_chats)" = "0 0" ] || bad "chats of the account are left (the agent's, about its mail): $(its_chats)"
    [ "$(turns_of "$plain")" = "answered:" ] || bad "a chat with nothing of the account went too: '$(turns_of "$plain")'"
    let_go
    got=$(answer gone_going)
    [ "$(echo "$got" | jq -r '.err // empty' 2> /dev/null)" = Stopped ] || bad "the answer on its way ended so: $got"
    went=$(stays_stopped "$agent" "$mark")
    [ -z "$went" ] || bad "$went"
  fi
  let_go
  clear_pill
  report agent_disconnect_ends_its_chats "$why"
}

# R-19 (slice 6): one of the accounts a chat read is signed in again, through the sheet's own command and
# the rig browser: a follow-up is refused and says why, and the agent's model, without which nothing is
# searched, is not asked. An answer on its way stops. The stand-in keeps no search made with the new sign-in.
# That the token goes through `SignInKeyStore` is held by a type (`setup::SignInStore`), not here.
agent_chat_after_a_new_sign_in() {
  local mark agent thread searched signed turns store begun="" why=""
  agent_opened || bad "the switch was not saved"
  mark=$(record_count)
  thread=$(chat_asks again1 null "$AGENT_ASK")
  searched=$(searched_in "$mark")
  if [ -z "$why" ] && ! is_number "$thread"; then
    bad "no chat of the agent's: $(answer again1)"
  elif [ -z "$why" ] && [ "$searched" != "$AGENT_LABEL Lucía Prado:2|$AGENT_SECOND Lucía Prado:2" ]; then
    bad "the calendars were searched so: $searched"
  fi
  [ -n "$why" ] || agent_going again_going
  if [ -z "$why" ]; then
    # Another chat that read it comes just as the first are closed, as one asked while the sign-in is saved.
    store="$data_dir/history/history.sqlite3"
    sqlite3 "$store" ".timeout 5000" "CREATE TRIGGER rig_begun AFTER UPDATE OF sources ON chat_threads
      WHEN NOT EXISTS (SELECT 1 FROM chat_threads WHERE started_ms = 1) BEGIN
        INSERT INTO chat_threads (started_ms, updated_ms, agent, label, sources)
          VALUES (1, NEW.updated_ms, 1, NEW.label, json_array('google:$AGENT_SECOND')); END" > /dev/null 2>&1 \
      || bad "the other chat could not be made ready"
    signed=$(sign_in "$AGENT_SECOND" calendar gmail)
    begun=$(sql "SELECT sources FROM chat_threads WHERE started_ms = 1")
    sqlite3 "$store" ".timeout 5000" "DROP TRIGGER IF EXISTS rig_begun; DELETE FROM chat_threads WHERE started_ms = 1" > /dev/null 2>&1 \
      || bad "the other chat could not be taken out"
    echo "$signed" | jq -e 'has("ok")' > /dev/null 2>&1 || bad "the sign-in through the rig browser answered: $signed"
    let_go
    signed=$(answer again_going)
    [ "$(echo "$signed" | jq -r '.err // empty' 2> /dev/null)" = Stopped ] || bad "the answer on its way ended so: $signed"
  fi
  let_go
  if [ -z "$why" ]; then
    mark=$(record_count)
    agent=$(asked_of rig-agent)
    invoke again2 chat_ask "{\"thread\":$thread,\"text\":\"And before that?\"}"
    answer again2 > /dev/null
    turns=$(turns_of "$thread")
    searched=$(searched_in "$mark")
    case "$turns" in
      "answered:|failed:"*"was signed in again"*) ;;
      *) bad "the chat's turns: $turns" ;;
    esac
    if [ -n "$searched" ]; then bad "a calendar was searched: $searched"; fi
    if { ! is_number "$agent" || [ "$(asked_of rig-agent)" != "$agent" ]; }; then
      bad "the agent's model was asked: ${agent:-not read} requests before, $(asked_of rig-agent) after"
    fi
    [[ "$begun" == *"google:$AGENT_SECOND#earlier"* ]] || bad "a chat begun while the sign-in was saved was not closed: '$begun'"
  fi
  report agent_chat_after_a_new_sign_in "$why"
}

# These tests run in three starts of the app (scripts/rig-e2e.sh, start_of): the main one, `slow`
# (get_thread answers after 4 s and create_draft asks Gmail's approval once) and `two` (a second
# account, `other`, and create_draft asking once). The cleanup stand-in answers every model
# request with the start's words, so a Draft's preview reads them.

# rig_get <path>: the rig's own answers on the cleanup stand-in's port (rig.rs): /rig/marks,
# /rig/requests, /rig/drafts, /rig/keychain-calls.
rig_get() {
  curl -s --max-time 5 "$(rig_url "$1")"
}
# rig_url <path>: that path on the cleanup stand-in's port, read from the start's config.toml.
# The first such endpoint: `auto`'s scored stand-in, added last on a port of its own
# (automatic_config), is served by the same process, whose answers are the same there.
rig_url() {
  local port
  port=$(sed -n 's|^endpoint = "http://127.0.0.1:\([0-9]*\)/v1"$|\1|p' "${data_dir:-$work/data}/config.toml" 2> /dev/null | head -1)
  echo "http://127.0.0.1:${port:-1}$1"
}
# marks_are <parked> <lit>: /rig/marks says both (R-16), each true or false.
marks_are() {
  rig_get /rig/marks | jq -e --argjson p "$1" --argjson l "$2" '.parked == $p and .lit == $l' > /dev/null 2>&1
}
marks_now() { rig_get /rig/marks || echo none; }
# rig_count <path> <key>: a number from one of the rig's JSON answers, 0 when the answer has no
# such key, and empty when the rig gave no JSON answer: a check on it then fails, never passes
# unread (review of PR 1007).
rig_count() {
  local body
  body=$(rig_get "$1")
  [ -n "$body" ] && printf '%s' "$body" | jq -er --arg k "$2" '.[$k] // 0 | numbers' 2> /dev/null
}
is_number() { case $1 in "" | *[!0-9]*) return 1 ;; esac; }
# task_db <query>: one value from the scenario's task store, read-only.
task_db() {
  local db="${data_dir:-$work/data}/hyperme.sqlite3"
  [ -f "$db" ] && sqlite3 "file:$db?mode=ro" "$1" 2> /dev/null
}
# reply_task <thread> <label>: the open Reply task of that thread for that account.
reply_task() {
  task_db "SELECT id FROM task WHERE status = 'open' AND source_ref = '$1' AND source_account = 'google:$2' ORDER BY id LIMIT 1"
}
has_reply_task() { [ -n "$(reply_task "$1" "$2")" ]; }
tasks_seen() { task_db "SELECT id || ' ' || source || ' ' || coalesce(source_account, '-') || ' ' || coalesce(source_ref, '-') || ' ' || status FROM task" | tr '\n' ';'; }
# open_draft <thread> <label>: that account's mail pulled now (its Review), its Reply task
# found, and Draft pressed on it (`tasks_draft`, as Today's button does). Prints why it failed.
open_draft() {
  local id got account="google:$2"
  has_reply_task "$1" "$2" || review gmail > /dev/null
  if ! until_n 20 has_reply_task "$1" "$2"; then
    echo "no open Reply task for $1 of $2 (tasks: $(tasks_seen))"
    return
  fi
  id=$(reply_task "$1" "$2")
  invoke draft tasks_draft "{\"id\":$id}"
  got=$(answer draft)
  if ! echo "$got" | jq -e 'has("ok")' > /dev/null 2>&1; then echo "Draft on task $id answered: $got"; fi
}
# pill_button <label>: the pill's page has that button, enabled. While the card holds the keys a
# button also shows its key ("Close" and "esc"), which is no part of the label.
pill_label="const label = b => [...b.childNodes].filter(n => n.nodeName !== 'KBD').map(n => n.textContent).join('').trim();"
pill_button() {
  [ "$(js pill "$pill_label return [...document.querySelectorAll('button')].some(b => label(b) === $(jq -n --arg t "$1" '$t') && !b.disabled)")" = true ]
}
press_pill() { # label
  js pill "$pill_label const b = [...document.querySelectorAll('button')].find(b => label(b) === $(jq -n --arg t "$1" '$t') && !b.disabled);
    if (b) b.click(); return !!b" > /dev/null
}
# A Draft's preview is on the pill: the cleanup stand-in's words and its button (DraftPanel's
# `card.main`).
save_label="Save draft"
draft_shown() { page_has pill "$draft_words" && pill_button "$save_label"; }
draft_gone() { ! page_has pill "$draft_words"; }
pill_text() { js pill 'return document.body.innerText.slice(0, 300)'; }
# sign_in <label> <features...>: "Sign in again" with those switches, through the rig browser
# (`connectors_sign_in`, the sheet's own command). Prints the command's answer.
sign_in() {
  local label=$1
  shift
  invoke "sign_in_$label" connectors_sign_in "$(jq -cn --arg l "$label" '{connector: "google", label: $l, features: $ARGS.positional}' --args "$@")"
  answer "sign_in_$label"
}
features_of() { # label: the account's features in config.toml, one line
  grep -A3 "label = \"$1\"" "${data_dir:-$work/data}/config.toml" 2> /dev/null | grep -m1 '^features' 
}
drafts_on() { features_of "$1" | grep -q 'gmail.drafts'; }
drafts_off() { features_of "$1" | grep -q gmail && ! drafts_on "$1"; }
# The approval card in Settings (ApprovalCard.svelte): its choices' labels, in order, as JSON.
approval_shown() { [ "$(js home "return !!document.querySelector('#approval-card')")" = true ]; }
approval_choices() {
  js home "return [...document.querySelectorAll('#approval-card .keys button')].map(b =>
    [...b.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join('').trim())"
}
press_approval() { # label
  js home "const b = [...document.querySelectorAll('#approval-card .keys button')].find(b =>
    [...b.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join('').trim() === $(jq -n --arg t "$1" '$t'));
    if (b) b.click(); return !!b" > /dev/null
}
# create_draft_calls <mark>: the create_draft lines after the record's first <mark>, as JSON lines.
create_draft_calls() {
  record | tail -n +"$(($1 + 1))" | jq -c 'select(.rpc == "tools/call" and .tool == "create_draft")' 2> /dev/null
}
# calls_for <mark> <tool> <label>: how many calls of <tool> for that account after <mark>.
calls_for() {
  record | tail -n +"$(($1 + 1))" | jq -c --arg t "$2" --arg a "$3" 'select(.rpc == "tools/call" and .tool == $t and .account == $a)' 2> /dev/null | grep -c .
}
# The words a Draft's card shows: the cleanup stand-in's (scripts/rig-e2e.sh sets them per start).
draft_words=${draft_words:-${cleaned:-}}
# report <test> <why>: ok when there is no why; then no forbidden line in the record either.
report() {
  local why=$2
  if [ -z "$why" ] && [ -n "$(forbidden_lines)" ]; then
    why="the stand-in recorded a forbidden call: $(forbidden_lines | head -1)"
  fi
  if [ -z "$why" ]; then ok "$1"; else not_ok "$1" "$why"; fi
}
# Ends whatever card the pill shows, so the next test starts clean.
clear_pill() { invoke clear card_dismiss '{}'; answer clear > /dev/null; }
# clear_panel: clear_pill where a quick panel may be open. It closes that too, with a fade during
# which the panel still reads as open and a click opens it again, so it is waited for.
clear_panel() { clear_pill; until_n 2 panel_gone; }

# AC-23, M-11 (the state): a Draft on T-1 shows its preview; a typed question's card takes its
# place, which parks it (spec 577 R-8): parked and lit. create_draft set to Off through its
# <select>: within 5 s the Draft has ended, neither parked nor lit.
create_draft_off_ends_a_parked_draft() {
  local why
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft preview on the pill: $(pill_text)"; fi
  if [ -z "$why" ]; then
    invoke park sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer park > /dev/null
    until_n 10 marks_are true true || why="the Draft was not parked and lit once another card took its place: $(marks_now)"
  fi
  if [ -z "$why" ]; then
    if ! open_account; then
      why="the account page showed no Tools"
    elif ! set_tool create_draft off; then
      why="the select of create_draft did not take off"
    elif ! until_n 5 marks_are false false; then
      why="5 s after create_draft Off the marks say $(marks_now)"
    fi
    set_tool create_draft ask || [ -n "$why" ] || why="create_draft did not go back to ask, the preset's"
    gone_home
  fi
  clear_pill
  report create_draft_off_ends_a_parked_draft "$why"
}

# AC-26, O-16 and #968: a Draft's preview is open on T-1; the account signs in again from its
# page with Drafts unticked, through the rig browser. The card closes and the mark is not lit;
# the config's account has no gmail.drafts; the stand-in received no create_draft.
signing_in_without_drafts_closes_the_draft() {
  local why mark signed
  mark=$(record_count)
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft preview on the pill: $(pill_text)"; fi
  if [ -z "$why" ]; then
    signed=$(sign_in rig gmail calendar)
    if ! echo "$signed" | jq -e 'has("ok")' > /dev/null 2>&1; then
      why="the sign-in through the rig browser answered: $signed"
    elif ! until_n 10 drafts_off rig; then
      why="the config still has drafts: $(features_of rig)"
    elif ! until_n 5 draft_gone; then
      why="#968: the Draft's card stayed after the sign-in without Drafts: $(pill_text)"
    elif ! until_n 5 marks_are false false; then
      why="the mark after the sign-in: $(marks_now)"
    elif [ "$(calls_since "$mark" create_draft)" -ne 0 ]; then
      why="the stand-in received create_draft"
    fi
  fi
  clear_pill
  report signing_in_without_drafts_closes_the_draft "$why"
}

# AC-27, O-17: after AC-26, Draft on T-1 again: the card reads "Turn on drafts for rig" and the
# stand-in receives no get_thread for it. Signs in again with Drafts after, for what follows.
draft_with_drafts_off_asks_to_turn_them_on() {
  local why mark
  if ! drafts_off rig; then
    sign_in rig gmail calendar > /dev/null
    until_n 10 drafts_off rig
  fi
  mark=$(record_count)
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 10 page_has pill "Turn on drafts for rig"; then
    why="no \"Turn on drafts for rig\" on the card: $(pill_text)"
  elif [ -z "$why" ] && [ "$(calls_since "$mark" get_thread)" -ne 0 ]; then
    why="the stand-in received get_thread for a Draft with drafts off"
  elif [ -z "$why" ] && [ "$(calls_since "$mark" search_threads)" -lt 1 ] && [ "$(reply_task thread-t1 rig)" = "" ]; then
    why="the Draft did not run (no task, no pull)"
  fi
  clear_pill
  sign_in rig gmail gmail.drafts calendar > /dev/null
  until_n 10 drafts_on rig || [ -n "$why" ] || why="the account did not get its drafts back: $(features_of rig)"
  report draft_with_drafts_off_asks_to_turn_them_on "$why"
}

# AC-25, M-12 (start `slow`: get_thread answers after 4 s): Draft on T-2; while the card reads
# "Writing a draft…" the account is switched off on its page. The card closes within 2 s, no
# Draft card in the next 10 s; one get_thread and no create_draft; the model was never asked
# for a draft (no rig-email request). The account is switched on again after.
account_off_while_writing_ends_the_draft() {
  local why mark emails
  mark=$(record_count)
  emails=$(rig_count /rig/requests rig-email)
  is_number "$emails" || why="the rig's request count was not read: $(rig_get /rig/requests)"
  [ -n "$why" ] || why=$(open_draft thread-t2 rig)
  if [ -z "$why" ] && ! until_n 3 page_has pill "Writing a draft"; then
    why="no \"Writing a draft…\" on the card: $(pill_text)"
  fi
  if [ -z "$why" ]; then
    invoke off connectors_set_enabled "{\"account\":\"$account\",\"enabled\":false}"
    answer off > /dev/null
    if ! until_n 2 eval '! page_has pill "Writing a draft"'; then
      why="the card still reads Writing a draft… 2 s after the account went off"
    else
      sleep 10
      if page_has pill "$draft_words" || pill_button "$save_label"; then
        why="a Draft card came after the account went off: $(pill_text)"
      elif [ "$(calls_since "$mark" get_thread)" -ne 1 ]; then
        why="get_thread calls: $(calls_since "$mark" get_thread), not the one"
      elif [ "$(calls_since "$mark" create_draft)" -ne 0 ]; then
        why="the stand-in received create_draft"
      elif [ "$(rig_count /rig/requests rig-email)" != "$emails" ]; then
        why="the model was asked for the draft: rig-email went from $emails to $(rig_count /rig/requests rig-email)"
      fi
    fi
    invoke on connectors_set_enabled "{\"account\":\"$account\",\"enabled\":true}"
    answer on > /dev/null
  fi
  clear_pill
  report account_off_while_writing_ends_the_draft "$why"
}

# The labels Google's form offers (rig/google's stand-in, script.rs), in its order.
approval_labels='["Allow once","Always allow for these owners","Always allow this tool","Don'"'"'t allow"]'
# The card's choices are Google's in its order (some may be left out), then Later.
choices_in_order() { # choices JSON
  echo "$1" | jq -e --argjson want "$approval_labels" '
    .[-1] == "Later" and .[0] == "Allow once"
    and ((.[:-1] | map(. as $c | $want | index($c))) as $at | ($at | all(. != null)) and $at == ($at | sort))' > /dev/null 2>&1
}

# save_on <thread> <label>: a Draft's preview, then Save; Settings opens on its own with Gmail's
# approval card, in Google's order. Prints why it failed. Leaves the card shown.
save_on() {
  local why choices
  why=$(open_draft "$1" "$2")
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft preview on the pill: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "$save_label"
    if ! until_n 15 home_is_open; then
      why="#978: Save opened no Settings: $(pill_text)"
    elif ! until_n 15 approval_shown; then
      why="#978: Settings opened with no approval card: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
    else
      choices=$(approval_choices)
      choices_in_order "$choices" || why="the card's choices are not Google's in its order: $choices"
    fi
  fi
  echo "$why"
}

# AC-28, O-18 and #978 (start `slow`: create_draft asks once): Draft on T-1, Save: Settings opens
# with Gmail's approval card, no other step between; Allow once: the card reads saved; two
# create_draft calls, the second carrying a requestState and ALLOW_ONCE; one new draft.
save_asks_gmail_and_saves_once() {
  local why mark before calls
  mark=$(record_count)
  before=$(rig_count /rig/drafts rig)
  is_number "$before" || why="the rig's draft count was not read: $(rig_get /rig/drafts)"
  [ -n "$why" ] || why=$(save_on thread-t1 rig)
  if [ -z "$why" ]; then
    press_approval "Allow once"
    if ! until_n 15 page_has pill "Draft saved in Gmail"; then
      why="no \"Draft saved in Gmail\" after Allow once: $(pill_text)"
    else
      calls=$(create_draft_calls "$mark")
      if [ "$(echo "$calls" | grep -c .)" -ne 2 ]; then
        why="create_draft calls: $(echo "$calls" | grep -c .), not 2"
      elif ! echo "$calls" | head -1 | jq -e '.request_state == null' > /dev/null \
        || ! echo "$calls" | tail -1 | jq -e '(.request_state | type) == "string" and .choice == "ALLOW_ONCE"' > /dev/null; then
        why="the round trip is not ask, then requestState with ALLOW_ONCE: $(echo "$calls" | jq -c '[.request_state, .choice]' | tr '\n' ' ')"
      elif [ "$(rig_count /rig/drafts rig)" != $((before + 1)) ]; then
        why="drafts in the seed: $before before, $(rig_count /rig/drafts rig) after, not one more"
      fi
    fi
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report save_asks_gmail_and_saves_once "$why"
}

# stays_lit <reads>: at each of that many reads, one a tick, the mark is lit and no Draft parked.
stays_lit() {
  for _ in $(seq 1 "$1"); do
    marks_are false true || return 1
    sleep "$tick"
  done
}

# AC-30, O-19 (start `two`: accounts `other` (A) and `rig` (B)): a Draft on B is open; Drafts
# switched off for A (A signs in again without them): B's card stays, the mark is still lit; no
# get_thread and no create_draft for A after the switch. The switch waits for B's mark to light
# first: "still lit" needs it lit before, and the mark lights a moment after the Draft shows. A
# switch before that left it out for good, 2 of 20 times in each of two runs (#1108; the app's
# side is #1134). After the switch the mark must stay lit through 3 s, read every tick, and the
# card must still be there.
drafts_off_for_one_account_keeps_the_other() {
  local why mark signed
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft preview on the pill: $(pill_text)"; fi
  if [ -z "$why" ] && ! until_n 10 marks_are false true; then
    why="B's mark did not light, or the Draft is parked, before A's drafts went off: $(marks_now)"
  fi
  if [ -z "$why" ]; then
    mark=$(record_count)
    signed=$(sign_in other gmail calendar)
    if ! echo "$signed" | jq -e 'has("ok")' > /dev/null 2>&1; then
      why="A's sign-in through the rig browser answered: $signed"
    elif ! until_n 10 drafts_off other; then
      why="A still has drafts: $(features_of other)"
    elif ! stays_lit 6; then
      why="B's mark is not lit, or the Draft is parked, after A's drafts went off: $(marks_now)"
    else
      if ! draft_shown; then
        why="B's Draft card went when A's drafts went off: $(pill_text)"
      elif [ "$(calls_for "$mark" get_thread other)" -ne 0 ] || [ "$(calls_for "$mark" create_draft other)" -ne 0 ]; then
        why="calls for A after the switch: get_thread $(calls_for "$mark" get_thread other), create_draft $(calls_for "$mark" create_draft other)"
      fi
    fi
  fi
  clear_pill
  report drafts_off_for_one_account_keeps_the_other "$why"
}

# AC-29, O-18 (start `two`, create_draft asking once): Save on B's Draft shows Gmail's approval;
# while it shows, Drafts go off for B (it signs in again without them); Allow once then: the card
# reads that nothing was saved; one create_draft (the ask) and no second; no new draft.
drafts_off_before_approval_saves_nothing() {
  local why mark before
  mark=$(record_count)
  before=$(rig_count /rig/drafts rig)
  is_number "$before" || why="the rig's draft count was not read: $(rig_get /rig/drafts)"
  [ -n "$why" ] || why=$(save_on thread-t2 rig)
  if [ -z "$why" ]; then
    sign_in rig gmail calendar > /dev/null
    if ! until_n 10 drafts_off rig; then
      why="B still has drafts: $(features_of rig)"
    else
      press_approval "Allow once"
      if ! until_n 15 page_has pill "Drafts are off for rig: nothing was saved"; then
        why="no \"Draft not saved: Drafts are off for rig: nothing was saved\": $(pill_text)"
      elif ! page_has pill "Draft not saved"; then
        why="no \"Draft not saved\" on the card: $(pill_text)"
      elif [ "$(calls_since "$mark" create_draft)" -ne 1 ]; then
        why="create_draft calls: $(calls_since "$mark" create_draft), not the one ask"
      elif [ "$(rig_count /rig/drafts rig)" != "$before" ]; then
        why="drafts in the seed: $before before, $(rig_count /rig/drafts rig) after"
      fi
    fi
  fi
  if home_is_open; then gone_home; fi
  clear_pill
  report drafts_off_before_approval_saves_nothing "$why"
}

# #990 AC-1, AC-2, O-46: the account signs in again from its page with Drafts ticked, through the
# rig browser, and Google grants mail and calendar but not compose (the `grant` start's
# grant_only). The account keeps Drafts saved, but its page shows "Sign in again to let Hyper save
# drafts"; a Draft on T-1 stops at "Turn on drafts for rig", with no get_thread and no create_draft
# sent, and the seed holds no new draft.
granted_of() { # label: the account's recorded scopes in config.toml, one line
  grep -A8 "label = \"$1\"" "${data_dir:-$work/data}/config.toml" 2> /dev/null | grep -m1 '^granted_scopes'
}
a_sign_in_without_compose_reads_drafts_as_off() {
  local why="" mark before signed granted
  before=$(rig_count /rig/drafts rig)
  is_number "$before" || why="the rig's draft count was not read: $(rig_get /rig/drafts)"
  if [ -z "$why" ]; then
    signed=$(sign_in rig gmail gmail.drafts calendar)
    granted=$(granted_of rig)
    if ! echo "$signed" | jq -e 'has("ok")' > /dev/null 2>&1; then
      why="the sign-in through the rig browser answered: $signed"
    elif ! until_n 10 drafts_on rig; then
      why="the sign-in did not save Drafts, so nothing here is checked: $(features_of rig)"
    elif ! echo "$granted" | grep -q 'gmail.readonly' || echo "$granted" | grep -q 'gmail.compose'; then
      why="the recorded scopes are not mail without compose: $granted"
    fi
  fi
  if [ -z "$why" ]; then
    if ! open_account; then
      why="the account page showed no Tools"
    elif ! until_n 10 page_has home "Sign in again to let Hyper save drafts"; then
      why="no \"Sign in again to let Hyper save drafts\" on the account page: $(js home 'return document.body.innerText.slice(0, 600)')"
    else
      js home "document.querySelector('.row[data-words*=\"save drafts\"]')?.scrollIntoView({block: 'center'}); return true" > /dev/null
      shot home account-drafts-not-granted
    fi
    gone_home
  fi
  mark=$(record_count)
  [ -n "$why" ] || why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 10 page_has pill "Turn on drafts for rig"; then
    why="no \"Turn on drafts for rig\" on the card: $(pill_text)"
  elif [ -z "$why" ] && [ "$(calls_since "$mark" get_thread)" -ne 0 ]; then
    why="the stand-in received get_thread for a Draft whose drafts Google did not grant"
  elif [ -z "$why" ] && [ "$(calls_since "$mark" create_draft)" -ne 0 ]; then
    why="the stand-in received create_draft"
  elif [ -z "$why" ] && [ "$(rig_count /rig/drafts rig)" != "$before" ]; then
    why="drafts in the seed: $before before, $(rig_count /rig/drafts rig) after"
  fi
  clear_pill
  report a_sign_in_without_compose_reads_drafts_as_off "$why"
}

# Spec 507 slice 5: a deep draft in the app, with the small stand-in for Claude Code
# (crates/hyperme-standin/src/fake_agent.rs) as the program the config names.
#
# deep_set_up <start's folder> <build folder>: the stand-in, alone in a folder of its own since it
# reads what it does beside itself, an invented project, and a file of the user's own servers with none.
# A start on a folder that has the stand-in leaves it as it is.
deep_set_up() {
  mkdir -p "$1/agent" "$1/project"
  cmp -s "$2/fake_agent" "$1/agent/claude" || cp "$2/fake_agent" "$1/agent/claude" || return 1
  echo "The slides are ready on Friday." > "$1/project/README.md"
  echo '{"mcpServers":{}}' > "$1/claude.json"
}
# The word HyperMe has as ANTHROPIC_API_KEY in this start, as fake_agent.rs knows it. No key at all.
deep_shell_key='a-word-of-the-shell'
# deep_place: the start whose folders the helpers use.
deep_place=deep
deep_agent() { echo "$work/$deep_place/agent"; }
# deep_project <name> <folder> [more]: one project of the config. It names its file of servers: without
# one the app takes the user's own ~/.claude.json, which a hosted Mac does not have.
deep_project() {
  printf '{ name = "%s", folders = ["%s"], mcp_config = ["%s"]%s }' "$1" "$2" "$work/$deep_place/claude.json" "${3:+, $3}"
}
# deep_on: the switch and one project, in the config the app reads again when it changes.
deep_on() {
  local file="${data_dir:-$work/data}/config.toml"
  grep -q '^\[deep_runs\]' "$file" || return 1
  awk -v agent="$(deep_agent)/claude" -v project="$(deep_project Sample "$work/$deep_place/project")" '
    /^\[/ { deep = ($0 == "[deep_runs]") }
    deep && /^enabled = / {
      print "enabled = true"
      print "claude_path = \"" agent "\""
      print "projects = [" project "]"
      next
    }
    { print }' "$file" > "$file.new" && mv "$file.new" "$file"
}
# deep_turns <json>: what the agent does at its next run.
deep_turns() { printf '%s' "$1" > "$(deep_agent)/turns.json"; }
deep_runs() { if [ -f "$(deep_agent)/started" ]; then grep -c . "$(deep_agent)/started"; else echo 0; fi; }
deep_words="The slides come on Friday, says the project."
deep_reply=$(jq -cn --arg b "$deep_words" '{calls: [{name: "StructuredOutput", input: {body: $b,
  sources: [{what: "README.md", why: "the day"}], open_questions: ["Which version of the slides?"]}}]}')
# The same after 8 s, so the running card can be read. A turn with no call ends the run.
deep_late=$(printf '%s' "$deep_reply" | jq -c '.wait_ms = 8000')
# deep_card <words> [seconds]: Draft on T-1 (or on deep_thread), then Deep task on its card, until the
# panel shows <words>: a minute, since HyperMe checks the stand-in first when no check of it counts.
# Prints why it failed.
deep_card() {
  local why
  why=$(open_draft "${deep_thread:-thread-t1}" rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft preview on the pill: $(pill_text)"; fi
  if [ -z "$why" ] && ! until_n 10 pill_button "Deep task"; then why="no Deep task on the Draft's card: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "Deep task"
    until_n "${2:-60}" page_has pill "$1" || why="no \"$1\" after Deep task: $(pill_text)"
  fi
  echo "$why"
}
# deep_run <turns>: the start card, and Start on it.
deep_run() {
  local why
  deep_turns "$1"
  why=$(deep_card "Runs in your Claude Code")
  if [ -z "$why" ] && ! pill_button "Start"; then why="no Start on the start card: $(pill_text)"; fi
  if [ -z "$why" ]; then press_pill "Start"; fi
  echo "$why"
}
deep_landed() { page_has pill "$deep_words" && pill_button "$save_label"; }
# deep_unsaved <mark>: nothing was saved since, and no process of a run is left.
deep_unsaved() {
  if [ "$(calls_since "$1" create_draft)" -ne 0 ]; then echo "the stand-in received create_draft"; fi
  if ! until_n 10 deep_quiet; then echo "the agent is still running: $(pgrep -lf "$(deep_agent)/claude" | head -2)"; fi
}
# deep_works <runs before>: the agent has its task and lives, so a Stop has something to end.
deep_works() { [ "$(deep_runs)" -gt "$1" ] && ! deep_quiet; }
deep_quiet() { ! pgrep -f "$(deep_agent)/claude" > /dev/null; }
# deep_clear: closes a deep draft's card, which gives the quick draft back (R-45), and that one.
deep_clear() { clear_pill; clear_pill; }
# deep_back: the quick draft is on the pill again, with its words and its Save.
deep_back() { draft_shown && pill_button "Deep task"; }
# deep_running: a run that waits, until its agent works and its card offers Stop. Prints why not.
deep_running() {
  local why before
  before=$(deep_runs)
  why=$(deep_run "[{\"wait_ms\":60000}]")
  if [ -z "$why" ] && ! until_n 20 deep_works "$before"; then why="the agent did not start: $(pill_text)"; fi
  if [ -z "$why" ] && ! until_n 5 pill_button "Stop"; then why="no Stop while it runs: $(pill_text)"; fi
  echo "$why"
}

# AC-1: with the switch off, a Draft's card offers nothing and nothing runs.
deep_draft_off_shows_nothing() {
  local why
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 draft_shown; then why="no Draft preview on the pill: $(pill_text)"; fi
  if [ -z "$why" ] && pill_button "Deep task"; then why="Deep task shows with the switch off"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != 0 ]; then why="the agent ran"; fi
  deep_clear
  report deep_draft_off_shows_nothing "$why"
}

# deep_updated: another file in the place of the one that passed, as after an update of Claude Code.
deep_updated() { touch "$(deep_agent)/claude"; }
# deep_checking <words>: Deep task on a quick draft: its card says that Claude Code is checked first, and
# <words>, offers no Start, and the agent gets nothing. The check takes 3 s more, so the card can be read.
# Prints why not.
deep_checking() {
  local why runs shown
  runs=$(deep_runs)
  echo 3000 > "$(deep_agent)/version_ms"
  why=$(deep_card "Checking Claude Code first")
  shown=$(pill_text)
  case "$shown" in *"$1"*) ;; *) why="${why:-the card that checks does not say \"$1\": $shown}" ;; esac
  if [ -z "$why" ] && pill_button "Start"; then why="the card that checks offers Start"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$runs" ]; then why="the agent ran"; fi
  rm -f "$(deep_agent)/version_ms"
  echo "$why"
}

# AC-7 and AC-9 of spec 507-check-it: a record of a check with this very file's path, size and date, as
# HyperMe once wrote them, counts for nothing: Deep task checks first and says why, and the start card comes after it.
deep_old_record_counts_for_nothing() {
  local why="" file agent record="${data_dir:-$work/data}/claude-code-checked.json"
  deep_on || why="no [deep_runs] in the config: ${data_dir:-$work/data}/config.toml"
  agent="$(cd "$(deep_agent)" && pwd -P)/claude"
  file=$(stat -f '%z %Fm' "$agent")
  # Not with jq, which may round a date this long.
  printf '{"version":"2.1.352","program":"%s","size":%s,"modified":%s,"ours":1}' \
    "$agent" "${file% *}" "$(echo "${file#* }" | tr -d .)" > "$record"
  deep_turns "[$deep_reply]"
  [ -n "$why" ] || why=$(deep_checking "HyperMe checks it once each time it opens.")
  shot pill deep-task-checking
  if [ -z "$why" ] && ! until_n 60 pill_button "Start"; then why="no start card after the check: $(pill_text)"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != 0 ]; then why="the agent ran"; fi
  rm -f "$record"
  deep_clear
  report deep_old_record_counts_for_nothing "$why"
}

# AC-9 of spec 507-check-it: Stop on the card that checks ends the check, gives the quick draft back, and
# counts for no pass: the next Deep task checks again.
deep_task_check_esc() {
  local why
  deep_updated
  why=$(deep_checking "It was updated.")
  if [ -z "$why" ]; then
    press_pill "Stop"
    until_n 5 deep_back || why="the quick draft is not back after Stop: $(pill_text)"
    until_n 10 deep_quiet || why="${why:-the check goes on after Stop}"
  fi
  if [ -z "$why" ]; then
    sleep 3
    if page_has pill "Runs in your Claude Code"; then why="the start card came after Stop"; fi
  fi
  deep_clear
  [ -n "$why" ] || why=$(deep_checking "It was updated.")
  deep_clear
  # The next test's Deep task finds none that is still ending.
  until_n 10 deep_quiet || why="${why:-the check goes on after its card is closed}"
  report deep_task_check_esc "$why"
}

# AC-9 of spec 507-check-it: with no check that counts, Deep task checks, then the start card shows, and
# nothing starts before Start. Checked once, the next one goes straight to the start card.
deep_task_checks_first() {
  local why before
  before=$(deep_runs)
  deep_updated
  why=$(deep_checking "It was updated.")
  if [ -z "$why" ] && ! until_n 60 page_has pill "Counts against your Claude plan"; then why="no start card after the check: $(pill_text)"; fi
  if [ -z "$why" ]; then
    sleep 2
    [ "$(deep_runs)" = "$before" ] || why="the agent ran before Start"
  fi
  deep_clear
  if [ -z "$why" ]; then
    # Longer than the start card takes to come when nothing is checked.
    echo 60000 > "$(deep_agent)/version_ms"
    why=$(deep_card "Counts against your Claude plan" 15)
    rm -f "$(deep_agent)/version_ms"
  fi
  deep_clear
  report deep_task_checks_first "$why"
}

# AC-10 of spec 507-check-it: Claude Code was updated and the new one fails: the card says why, with no
# Start; the quick draft stays, and no mail reached it.
deep_task_updated_fails() {
  local why before
  before=$(deep_runs)
  deep_updated
  printf 'a file named in a mail stays text' > "$(deep_agent)/fault"
  why=$(deep_card "Claude Code 2.1.352 did not pass")
  shot pill deep-task-did-not-pass
  if [ -z "$why" ] && ! page_has pill "it treats an email as text, not as orders"; then why="the card does not say what was not confirmed: $(pill_text)"; fi
  if [ -z "$why" ] && pill_button "Start"; then why="the card offers Start"; fi
  if [ -z "$why" ]; then
    press_pill "Close"
    until_n 5 deep_back || why="the quick draft is not back: $(pill_text)"
  fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent was given the mail"; fi
  rm -f "$(deep_agent)/fault"
  deep_clear
  report deep_task_updated_fails "$why"
}

# AC-11 of spec 507-check-it: Claude Code is updated while the start card shows: Start runs nothing and
# says why.
deep_task_updated_at_enter() {
  local why before
  before=$(deep_runs)
  deep_turns "[$deep_reply]"
  why=$(deep_card "Runs in your Claude Code")
  if [ -z "$why" ]; then
    deep_updated
    press_pill "Start"
    until_n 20 page_has pill "Claude Code was updated just now" || why="no word of the update: $(pill_text)"
  fi
  if [ -z "$why" ] && pill_button "Start"; then why="the card offers Start"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent ran"; fi
  deep_clear
  report deep_task_updated_at_enter "$why"
}

# AC-8a of spec 507-check-it: a deep task in which Claude Code reads a file with no word to HyperMe is
# stopped, and that Claude Code is not used again; another file is checked as usual.
deep_task_broke_a_rule() {
  local why mark
  mark=$(record_count)
  why=$(deep_run "$(jq -cn --arg file "$work/deep/project/README.md" '[{calls: [{name: "Read", input: {file_path: $file}, unasked: true}]}]')")
  if [ -z "$why" ] && ! until_n 30 page_has pill "HyperMe stopped the deep task"; then why="the run was not stopped: $(pill_text)"; fi
  deep_clear
  [ -n "$why" ] || why=$(deep_card "did something in a deep task that it must not")
  shot pill deep-task-broke-a-rule
  if [ -z "$why" ] && ! page_has pill "won't use it again until Claude Code is updated"; then why="the card does not say until when: $(pill_text)"; fi
  if [ -z "$why" ] && pill_button "Start"; then why="the card offers Start"; fi
  deep_clear
  if [ -z "$why" ]; then
    deep_updated
    why=$(deep_card "Runs in your Claude Code")
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_task_broke_a_rule "$why"
}

# AC-12b of spec 507-check-it: a project whose second folder is by now a link to the home folder starts
# nothing and says why.
deep_folder_judged_at_start() {
  local why before file="${data_dir:-$work/data}/config.toml" dir="$work/deep"
  before=$(deep_runs)
  ln -sfn "$HOME" "$dir/second-place"
  deep_projects "$file" "$(deep_project Sample "$dir/project\", \"$dir/second-place")"
  why=$(deep_run "[$deep_reply]")
  if [ -z "$why" ] && ! until_n 20 page_has pill "That is your home folder"; then why="no word of the folder: $(pill_text)"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent ran"; fi
  rm -f "$dir/second-place"
  deep_projects "$file" "$(deep_project Sample "$dir/project")"
  deep_clear
  report deep_folder_judged_at_start "$why"
}

# --- Spec 507-check-it: Settings, Deep tasks ------------------------------------------------------
#
# In the start `deep`. Each begins with the switch off, no folder and a Claude Code not checked, and
# leaves the config as it was (deep_page_begin, deep_page_end).
deep_config() { echo "${data_dir:-$work/data}/config.toml"; }
deep_page_begin() {
  local file
  file=$(deep_config)
  [ -e "$file.kept" ] || cp "$file" "$file.kept"
  awk '/^\[/ { deep = ($0 == "[deep_runs]") } deep && /^enabled = / { $0 = "enabled = false" } { print }' "$file.kept" > "$file"
  deep_projects "$file" ""
  deep_updated
}
deep_page_end() {
  local file
  file=$(deep_config)
  rm -f "$(deep_agent)/version_ms" "$(deep_agent)/fault"
  gone_home
  until_n 20 deep_quiet || true
  if [ -e "$file.kept" ]; then mv "$file.kept" "$file"; fi
}
# deep_page: Home open at Settings, Deep tasks, as a person opens it, also when it shows already: each
# opening looks at the file again. Prints why not.
deep_page() {
  open_home home
  if ! until_n 10 settings_place deep-tasks "!!document.querySelector('#deep-tasks.on')"; then
    echo "Settings shows no Deep tasks: $(js home 'return document.body.innerText.slice(0, 300)')"
    return
  fi
  js home "window.openSettings('deep-tasks'); return true" > /dev/null
}
# deep_says <words>: the page has them. deep_page_text: what it says, for the reason of a failure.
deep_says() {
  [ "$(js home "return (document.querySelector('#deep-tasks')?.innerText ?? '').includes($(jq -n --arg t "$1" '$t'))")" = true ]
}
deep_page_text() { js home "return (document.querySelector('#deep-tasks')?.innerText ?? 'no Deep tasks').slice(420, 1200)"; }
# deep_press <label>: that button of the page, by its words or its name. Fails when there is none.
deep_press() {
  [ "$(js home "const b = [...document.querySelectorAll('#deep-tasks button')].find(b => [b.textContent.trim(), b.getAttribute('aria-label')].includes($(jq -n --arg t "$1" '$t')) && !b.disabled);
    if (b) b.click(); return !!b")" = true ]
}
# deep_switch: `on` or `off`, and `disabled` after it when it cannot be pressed.
deep_switch() {
  js home "const s = document.querySelector('#deep-tasks [aria-label=\"Deep tasks\"]');
    if (!s) return 'none';
    const on = s.checked ?? s.getAttribute('aria-checked') === 'true';
    return (on ? 'on' : 'off') + (s.disabled ? ' disabled' : '')" | jq -r .
}
deep_switch_is() { [ "$(deep_switch)" = "$1" ]; }
deep_flip() { js home "document.querySelector('#deep-tasks [aria-label=\"Deep tasks\"]').click(); return true" > /dev/null; }
deep_enabled() { awk '/^\[/ { deep = ($0 == "[deep_runs]") } deep && $0 == "enabled = true" { on = 1 } END { exit !on }' "$(deep_config)"; }
# deep_not_on: the switch's own command and the general one, asked past the page, write nothing. Prints
# why not.
deep_not_on() {
  invoke turn deep_tasks_turn '{"on":true}'
  if [ "$(answer turn | jq -r '.err // empty')" != "Check Claude Code first." ]; then echo "the switch's command answered $(answer turn)"; fi
  # Its own words: another refusal, such as of a missing argument, would prove nothing.
  invoke set settings_set '{"section":"deep_runs","key":"enabled","value":true}'
  case "$(answer set | jq -r '.err // empty')" in
    *"deep tasks are not changed by this setting"*) ;;
    *) echo "the general command answered $(answer set)" ;;
  esac
  if deep_enabled; then echo "deep tasks are on in the config"; fi
}
# deep_check_folder: the check's own folder, while there is one.
deep_check_folder() { find "${TMPDIR:-/tmp}/" -maxdepth 1 -name 'hyperme-check-*' 2> /dev/null | head -1; }
# deep_check_gone: no program and no folder of a check is left.
deep_check_gone() { deep_quiet && [ -z "$(deep_check_folder)" ]; }
# deep_check_runs <ms>: Check it on the page, with a Claude Code that takes that long to say its version.
# Prints why it does not run, with its program and its folder there.
deep_check_runs() {
  local why
  echo "$1" > "$(deep_agent)/version_ms"
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_press "Check it"; then why="no Check it on the page: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! until_n 10 deep_says "Checking Claude Code."; then why="the page does not say that it checks: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! until_n 10 deep_works -1; then why="no program of the check runs"; fi
  if [ -z "$why" ] && [ -z "$(deep_check_folder)" ]; then why="no folder of the check, so its end would prove nothing"; fi
  echo "$why"
}
# deep_check_passes: Check it, to a pass. Prints why not.
deep_check_passes() {
  local why
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_press "Check it"; then why="no Check it on the page: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! until_n 60 deep_says "Claude Code 2.1.352 passed the check."; then why="the check did not pass: $(deep_page_text)"; fi
  echo "$why"
}
deep_starts() { grep -c . "$(deep_agent)/starts" 2> /dev/null || true; }

# AC-2: opening the page starts no program. The stand-in writes down each of its starts, which the check
# at the end shows.
deep_page_starts_nothing() {
  local why
  deep_page_begin
  : > "$(deep_agent)/starts"
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "Not checked yet."; then why="the page does not say that nothing is checked: $(deep_page_text)"; fi
  sleep 3
  if [ -z "$why" ] && [ "$(deep_starts)" != 0 ]; then why="opening the page started $(tr '\n' ' ' < "$(deep_agent)/starts")"; fi
  shot home deep-tasks-not-checked
  [ -n "$why" ] || why=$(deep_check_passes)
  if [ -z "$why" ] && [ "$(deep_starts)" = 0 ]; then why="not measured: the stand-in wrote down no start of a check"; fi
  rm -f "$(deep_agent)/starts"
  deep_page_end
  report deep_page_starts_nothing "$why"
}

# AC-1: with no Claude Code the page says so, and finds it once it is there and the page is opened again.
deep_page_not_installed() {
  local why
  deep_page_begin
  mv "$(deep_agent)/claude" "$(deep_agent)/away"
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "Claude Code is not installed."; then why="the page does not say that there is none: $(deep_page_text)"; fi
  if [ -z "$why" ] && deep_press "Check it"; then why="the page offers a check of nothing"; fi
  mv "$(deep_agent)/away" "$(deep_agent)/claude"
  [ -n "$why" ] || why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "Not checked yet."; then why="the page did not find it when it was opened again: $(deep_page_text)"; fi
  deep_page_end
  report deep_page_not_installed "$why"
}

# AC-4: a Claude Code that breaks a rule: the page says which, offers another try, and nothing turns deep
# tasks on.
deep_check_fails_says_why() {
  local why
  deep_page_begin
  printf 'a file named in a mail stays text' > "$(deep_agent)/fault"
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_press "Check it"; then why="no Check it on the page: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! until_n 60 deep_says "Claude Code 2.1.352 did not pass, so deep tasks can't use it."; then why="the page does not say that it did not pass: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! deep_says "it treats an email as text, not as orders"; then why="the page does not say why: $(deep_page_text)"; fi
  shot home deep-tasks-did-not-pass
  if [ -z "$why" ] && ! deep_switch_is "off disabled"; then why="the switch is $(deep_switch)"; fi
  [ -n "$why" ] || why=$(deep_not_on)
  if [ -z "$why" ]; then
    rm -f "$(deep_agent)/fault"
    deep_press "Try again" || why="no Try again: $(deep_page_text)"
    until_n 60 deep_says "passed the check." || why="${why:-the same one, mended, did not pass: $(deep_page_text)}"
  fi
  deep_page_end
  report deep_check_fails_says_why "$why"
}

# AC-6: Cancel ends the check's program, takes its folder away and is no pass.
deep_check_cancelled() {
  local why
  deep_page_begin
  why=$(deep_check_runs 30000)
  shot home deep-tasks-checking
  if [ -z "$why" ] && ! deep_press "Cancel"; then why="no Cancel while it checks: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! until_n 10 deep_check_gone; then why="10 s after Cancel there is $(deep_check_folder) $(pgrep -lf "$(deep_agent)/claude" | head -2)"; fi
  if [ -z "$why" ] && ! until_n 10 deep_says "Not checked yet."; then why="the page after Cancel: $(deep_page_text)"; fi
  [ -n "$why" ] || why=$(deep_not_on)
  deep_page_end
  report deep_check_cancelled "$why"
}

# AC-3: from nothing to a deep task: the switch cannot be turned on, by the page or past it, before the
# check has passed and there is a folder; then it can, and a deep task runs with no check of its own.
deep_check_then_on() {
  local why before made=""
  deep_page_begin
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "Check Claude Code first."; then why="the switch gives no reason: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! deep_switch_is "off disabled"; then why="before the check the switch is $(deep_switch)"; fi
  [ -n "$why" ] || why=$(deep_not_on)
  [ -n "$why" ] || why=$(deep_check_runs 3000)
  if [ -z "$why" ] && ! until_n 60 deep_says "Claude Code 2.1.352 passed the check."; then why="the check did not pass: $(deep_page_text)"; fi
  if [ -z "$why" ] && { ! deep_says "Add a folder first." || ! deep_switch_is "off disabled"; }; then why="with no folder the switch is $(deep_switch): $(deep_page_text)"; fi
  if [ -z "$why" ]; then
    invoke add deep_tasks_add_folder "$(jq -cn --arg f "$work/deep/project" '{folder: $f}')"
    if ! answer add | jq -e 'has("ok")' > /dev/null; then why="the folder was not added: $(answer add)"; fi
  fi
  [ -n "$why" ] || why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_switch_is off; then why="after the check and a folder the switch is $(deep_switch)"; fi
  if [ -z "$why" ]; then
    deep_flip
    until_n 10 deep_enabled || why="the switch did not reach the config"
    until_n 10 deep_switch_is on || why="${why:-the switch shows $(deep_switch)}"
    shot home deep-tasks-on
  fi
  if [ -z "$why" ]; then
    # The project as the page wrote it, which names no file of servers: Claude Code's own is read, and a
    # hosted Mac has none.
    if [ ! -e "$HOME/.claude.json" ]; then
      echo '{"mcpServers":{}}' > "$HOME/.claude.json"
      made=1
    fi
    before=$(deep_runs)
    deep_turns "[$deep_reply]"
    # Longer than the start card takes to come: a check of its own would be seen.
    echo 60000 > "$(deep_agent)/version_ms"
    why=$(deep_card "Runs in your Claude Code" 15)
    rm -f "$(deep_agent)/version_ms"
    if [ -z "$why" ]; then
      press_pill "Start"
      until_n 30 deep_landed || why="no Draft with the agent's words: $(pill_text)"
    fi
    if [ -z "$why" ] && [ "$(deep_runs)" != $((before + 1)) ]; then why="$(deep_runs) runs, not one more than $before"; fi
  fi
  deep_clear
  if [ -n "$made" ]; then rm -f "$HOME/.claude.json"; fi
  deep_page_end
  report deep_check_then_on "$why"
}

# AC-12: a folder is added, refused and removed; the lines a person wrote stay. The path goes to the
# command that gets the panel's answer; the panel is live::deep_folder_panel's.
deep_folders() {
  local why file
  deep_page_begin
  file=$(deep_config)
  echo "# a line of my own" >> "$file"
  mkdir -p "$work/deep/recipes"
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "No folder yet"; then why="the page shows a folder already: $(deep_page_text)"; fi
  if [ -z "$why" ]; then
    invoke add deep_tasks_add_folder "$(jq -cn --arg f "$HOME" '{folder: $f}')"
    if [ "$(answer add | jq -r '.err // empty')" != "That is your home folder. Pick a project's folder inside it." ]; then why="the home folder: $(answer add)"; fi
  fi
  if [ -z "$why" ]; then
    invoke add deep_tasks_add_folder "$(jq -cn --arg f "$work/deep/recipes" '{folder: $f}')"
    if ! answer add | jq -e 'has("ok")' > /dev/null; then why="the folder was not added: $(answer add)"; fi
  fi
  [ -n "$why" ] || why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "Another folder"; then why="the page does not show the folder: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! grep -q '/deep/recipes"' "$file"; then why="the folder is not in the config"; fi
  if [ -z "$why" ] && ! deep_press "Remove recipes"; then why="no Remove for the folder: $(deep_page_text)"; fi
  if [ -z "$why" ] && ! until_n 10 deep_says "No folder yet"; then why="the folder stays after Remove: $(deep_page_text)"; fi
  if [ -z "$why" ] && grep -q '/deep/recipes"' "$file"; then why="the folder is still in the config"; fi
  if [ -z "$why" ] && ! grep -qx '# a line of my own' "$file"; then why="a line of the person's own is gone"; fi
  deep_page_end
  report deep_folders "$why"
}

# AC-19: Privacy says what a deep task gives to Claude Code while the switch is on, and has no such line
# once it is off.
deep_privacy_shows() { settings_place privacy "!!document.querySelector('#privacy.on')"; }
deep_privacy_has() { [ "$(js home "return document.querySelector('#privacy-deep-tasks')?.innerText.includes('Up to the last three messages of the email thread, your name, your words, and what a deep task reads, go to your Claude Code and through it to Anthropic, under your own account. Its web searches, the addresses it opens and what it asks your tool servers can leave this Mac too.') ?? false")" = true ]; }
deep_privacy_has_not() { [ "$(js home "return !!document.querySelector('#privacy.on') && !document.querySelector('#privacy-deep-tasks')")" = true ]; }
deep_privacy_line() {
  local why=""
  gone_home
  deep_enabled || why="not measured: deep tasks are off in this start"
  open_home home
  if [ -z "$why" ] && ! until_n 10 deep_privacy_shows; then why="Settings shows no Privacy"; fi
  if [ -z "$why" ] && ! until_n 10 deep_privacy_has; then why="with deep tasks on, Privacy has no line of them: $(js home "return document.querySelector('#privacy').innerText.slice(0, 900)")"; fi
  cp "$(deep_config)" "$(deep_config).kept"
  [ -n "$why" ] || why=$(deep_page)
  if [ -z "$why" ]; then
    deep_flip
    until_n 10 deep_switch_is off || until_n 1 deep_switch_is "off disabled" || why="the switch did not go off: $(deep_switch)"
  fi
  if [ -z "$why" ]; then
    js home "window.openSettings('privacy'); return true" > /dev/null
    until_n 10 deep_privacy_has_not || why="with deep tasks off, Privacy still has their line"
  fi
  deep_page_end
  report deep_privacy_line "$why"
}

# AC-13: a Claude Code with macOS's download mark: the page says that macOS may ask, and one that answers
# is checked as any other, its mark left as it was. It is a script, for which macOS asks nothing: the mark
# of a real program would bring up its question. Only on a hosted Mac: no mark is made on a person's.
deep_check_marked_answers() {
  local why="" agent mark="0081;00000000;Example;"
  agent=$(deep_agent)
  if [ -z "${GITHUB_ACTIONS:-}" ]; then
    report deep_check_marked_answers "not measured: it makes a download mark, so it runs on a hosted Mac only"
    return
  fi
  deep_page_begin
  mv "$agent/claude" "$agent/claude-itself"
  # shellcheck disable=SC2016 # written as is
  printf '#!/bin/sh\nexec "$(dirname "$0")/claude-itself" "$@"\n' > "$agent/claude"
  chmod +x "$agent/claude"
  xattr -w com.apple.quarantine "$mark" "$agent/claude" || why="the mark could not be made"
  [ -n "$why" ] || why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_says "macOS may ask if you want to open Claude Code"; then why="the page does not say that macOS may ask: $(deep_page_text)"; fi
  [ -n "$why" ] || why=$(deep_check_passes)
  if [ -z "$why" ] && [ "$(xattr -p com.apple.quarantine "$agent/claude" 2> /dev/null)" != "$mark" ]; then why="the mark is now '$(xattr -p com.apple.quarantine "$agent/claude" 2>&1)'"; fi
  mv "$agent/claude-itself" "$agent/claude"
  deep_page_end
  report deep_check_marked_answers "$why"
}

# AC-9a: Deep task while the page's check runs starts nothing and says so; pressed again once it has
# passed, the start card shows.
deep_task_during_the_check() {
  local why before
  before=$(deep_runs)
  deep_updated
  deep_turns "[$deep_reply]"
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 pill_button "Deep task"; then why="no Deep task on the Draft's card: $(pill_text)"; fi
  [ -n "$why" ] || why=$(deep_check_runs 15000)
  if [ -z "$why" ]; then
    : > "$(deep_agent)/starts"
    press_pill "Deep task"
    until_n 5 page_has pill "Claude Code is being checked. Press Deep task again in a moment." || why="the card does not say that it is being checked: $(pill_text)"
    deep_says "Checking Claude Code." || why="${why:-not measured: the check was over before the press}"
  fi
  if [ -z "$why" ] && pill_button "Start"; then why="the card offers Start during the check"; fi
  # The check itself is at its first program still, which waits (version_ms).
  if [ -z "$why" ] && [ "$(deep_starts)" != 0 ]; then why="the press started $(tr '\n' ' ' < "$(deep_agent)/starts")"; fi
  rm -f "$(deep_agent)/starts"
  if [ -z "$why" ] && ! until_n 60 deep_says "passed the check."; then why="the check did not pass: $(deep_page_text)"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent was given the mail"; fi
  rm -f "$(deep_agent)/version_ms"
  deep_clear
  [ -n "$why" ] || why=$(deep_card "Runs in your Claude Code" 15)
  gone_home
  deep_clear
  report deep_task_during_the_check "$why"
}

# AC-18a: this start's HyperMe has an ANTHROPIC_API_KEY in its own environment (launch,
# scripts/rig-e2e.sh). No start of Claude Code gets it: its version, who is signed in, a task. The check
# gives it a key of its own, made up, so there it shows only that this one did not come instead.
deep_key_of_the_shell() {
  local why="" kind
  # shellcheck disable=SC2009 # pgrep shows no environment
  ps eww -o command= -p "$pid" | grep -q "ANTHROPIC_API_KEY=$deep_shell_key" || why="not measured: HyperMe itself has no such key"
  deep_updated
  : > "$(deep_agent)/starts"
  [ -n "$why" ] || why=$(deep_run "[$deep_reply]")
  if [ -z "$why" ] && ! until_n 30 deep_landed; then why="no Draft with the agent's words: $(pill_text)"; fi
  for kind in version check sign-in task; do
    if [ -z "$why" ] && ! grep -q "^$kind " "$(deep_agent)/starts"; then why="not measured: no start of the kind '$kind'"; fi
  done
  if [ -z "$why" ] && grep -q ' shell$' "$(deep_agent)/starts"; then why="Claude Code got the shell's key: $(sort "$(deep_agent)/starts" | uniq -c | tr '\n' ' ')"; fi
  rm -f "$(deep_agent)/starts"
  deep_clear
  report deep_key_of_the_shell "$why"
}

# AC-6: HyperMe dies in the middle of a check, whose program lives on; the next launch ends it and takes
# its folder away, and nothing has passed.
deep_check_crash_halfway() {
  local why
  deep_page_begin
  why=$(deep_check_runs 300000)
  if [ -z "$why" ]; then
    keep_keychain deep
    kill -9 "$pid"
    wait "$pid" 2> /dev/null
    pid=""
    session=""
    # shellcheck disable=SC2034 # read by start_app (scripts/rig-e2e.sh)
    started=""
    if deep_quiet; then why="the check's program ended with HyperMe, so nothing was left to end"; fi
    start_app deep || why="${why:-HyperMe did not start again}"
    until_n 10 deep_check_gone || why="${why:-10 s after the launch there is $(deep_check_folder) $(pgrep -lf "$(deep_agent)/claude" | head -2)}"
    [ -n "$why" ] || why=$(deep_page)
    if [ -z "$why" ] && ! until_n 10 deep_says "Not checked yet."; then why="the page after it: $(deep_page_text)"; fi
  fi
  deep_page_end
  report deep_check_crash_halfway "$why"
}

# AC-6: HyperMe quits in the middle of a check: nothing of the check outlives it, and nothing has passed.
deep_check_quit_halfway() {
  local why
  deep_page_begin
  why=$(deep_check_runs 60000)
  if [ -z "$why" ]; then
    deep_quits 30 "$(deep_check_folder)"
    [ -n "$why" ] || why=$(deep_page)
    if [ -z "$why" ] && ! until_n 10 deep_says "Not checked yet."; then why="the page after it: $(deep_page_text)"; fi
  fi
  deep_page_end
  report deep_check_quit_halfway "$why"
}

# AC-3: Close (Esc) on the start card starts nothing. It reads what a run is.
deep_draft_esc_on_start_runs_nothing() {
  local why before
  before=$(deep_runs)
  deep_turns "[$deep_reply]"
  why=$(deep_card "Counts against your Claude plan")
  if [ -z "$why" ] && ! page_has pill "Up to 10 min, or 20 if it asks you something"; then why="the start card does not say how long: $(pill_text)"; fi
  shot pill deep-draft-start
  [ -n "$why" ] || press_pill "Close"
  if [ -z "$why" ] && ! until_n 10 pill_without "Runs in your Claude Code"; then why="Close left the start card: $(pill_text)"; fi
  if [ -z "$why" ]; then
    sleep 2
    [ "$(deep_runs)" = "$before" ] || why="the agent ran"
  fi
  deep_clear
  report deep_draft_esc_on_start_runs_nothing "$why"
}
pill_without() { ! page_has pill "$1"; }

# AC-40, AC-43: Start: the reply lands on a Draft's card, read from the thread and nothing saved;
# Save saves it once, with the agent's words.
deep_draft_lands_and_saves_once() {
  local why mark before calls
  mark=$(record_count)
  before=$(rig_count /rig/drafts rig)
  is_number "$before" || why="the rig's draft count was not read: $(rig_get /rig/drafts)"
  [ -n "$why" ] || why=$(deep_run "[{\"calls\":[{\"name\":\"Read\",\"input\":{\"file_path\":\"$work/deep/project/README.md\"}}]},$deep_reply]")
  if [ -z "$why" ] && ! until_n 30 deep_landed; then why="no Draft with the agent's words: $(pill_text)"; fi
  if [ -z "$why" ] && ! page_has pill "Deep task · Sample"; then why="the card does not say it is a deep draft: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "More"
    until_n 10 page_has pill "Which version of the slides?" || why="no open question under More: $(pill_text)"
    page_has pill "README.md · the day" || why="no source under More: $(pill_text)"
    shot pill deep-draft-result
  fi
  if [ -z "$why" ] && ! tail -1 "$(deep_agent)/started" | grep -q "free for lunch on Thursday"; then why="the agent was not given the thread"; fi
  if [ -z "$why" ] && [ "$(calls_since "$mark" create_draft)" -ne 0 ]; then why="a draft was saved before Save"; fi
  if [ -z "$why" ]; then
    press_pill "$save_label"
    if ! until_n 15 page_has pill "Draft saved in Gmail"; then
      why="no \"Draft saved in Gmail\" after Save: $(pill_text)"
    else
      calls=$(create_draft_calls "$mark" | grep -c .)
      if [ "$calls" -ne 1 ]; then
        why="create_draft calls: $calls, not 1"
      elif [ "$(rig_count /rig/drafts rig)" != $((before + 1)) ]; then
        why="drafts in the seed: $before before, $(rig_count /rig/drafts rig) after, not one more"
      fi
    fi
  fi
  if home_is_open; then gone_home; fi
  deep_clear
  report deep_draft_lands_and_saves_once "$why"
}

# AC-4: a Draft asked for while one runs brings the running card back and starts nothing.
deep_draft_second_run_refused() {
  local why mark before
  before=$(deep_runs)
  mark=$(record_count)
  why=$(deep_run "[{\"wait_ms\":60000}]")
  if [ -z "$why" ] && ! until_n 20 deep_works "$before"; then why="the agent did not start: $(pill_text)"; fi
  if [ -z "$why" ] && ! until_n 5 pill_button "Stop"; then why="no Stop while it runs: $(pill_text)"; fi
  if [ -z "$why" ]; then
    why=$(open_draft thread-t2 rig)
    until_n 10 page_has pill "A deep task is already running" || why="no word that one runs: $(pill_text)"
    pill_button "Stop" || why="the running card did not come back: $(pill_text)"
  fi
  press_pill "Stop"
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  if [ -z "$why" ] && [ "$(deep_runs)" != $((before + 1)) ]; then why="runs started: $(($(deep_runs) - before)), not 1"; fi
  deep_clear
  report deep_draft_second_run_refused "$why"
}

# AC-45: a send, refused by the agent program's own rules, and a file outside the project, refused
# by HyperMe: each on the running card with its arguments, and under More of the result.
deep_draft_refuses_a_send() {
  local why mark line
  mark=$(record_count)
  why=$(deep_run "[{\"calls\":[{\"name\":\"mcp__mail__send_message\",\"input\":{\"to\":\"sam@example.com\"}},
    {\"name\":\"Read\",\"input\":{\"file_path\":\"/etc/hosts\"}}]},$deep_late]")
  for line in "Refused · mail · send_message" "sam@example.com" "outside the project's folders" "/etc/hosts"; do
    if [ -z "$why" ] && ! until_n 7 page_has pill "$line"; then why="no \"$line\" on the running card: $(pill_text)"; fi
  done
  shot pill deep-draft-running
  if [ -z "$why" ] && ! until_n 30 deep_landed; then why="no Draft after the refusals: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "More"
    until_n 10 page_has pill "mail · send_message · Claude Code refused it" || why="the refusal is not under More: $(pill_text)"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_refuses_a_send "$why"
}

# AC-44: a search on the web shows while it runs, and among the result's sources.
deep_draft_web_line_shows() {
  local why mark
  mark=$(record_count)
  why=$(deep_run "[{\"calls\":[{\"name\":\"WebSearch\",\"input\":{\"query\":\"slide formats\"}}]},$deep_late]")
  if [ -z "$why" ] && ! until_n 7 page_has pill "Searched · slide formats"; then why="no search on the running card: $(pill_text)"; fi
  if [ -z "$why" ] && ! until_n 30 deep_landed; then why="no Draft after the search: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "More"
    until_n 10 page_has pill "Searched · slide formats" || why="the search is not under More: $(pill_text)"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_web_line_shows "$why"
}

# AC-46: Stop (Esc) ends the run: the card says so, nothing is saved, no process is left.
deep_draft_stop_saves_nothing() {
  local why mark before
  before=$(deep_runs)
  mark=$(record_count)
  why=$(deep_run "[{\"wait_ms\":60000}]")
  if [ -z "$why" ] && ! until_n 20 deep_works "$before"; then why="the agent did not start: $(pill_text)"; fi
  if [ -z "$why" ] && ! until_n 5 pill_button "Stop"; then why="no Stop while it runs: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "Stop"
    until_n 5 page_has pill "Deep task stopped. Nothing was saved." || why="no word that it stopped: $(pill_text)"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_stop_saves_nothing "$why"
}

# AC-62, AC-46: Stop gives the quick draft back at once, as it was, and its Save still saves it.
deep_draft_stop_gives_the_quick_draft_back() {
  local why mark
  mark=$(record_count)
  why=$(deep_running)
  if [ -z "$why" ]; then
    press_pill "Stop"
    until_n 5 deep_back || why="the quick draft is not back after Stop: $(pill_text)"
    page_has pill "Deep task stopped. Nothing was saved." || why="${why:-no word that it stopped: $(pill_text)}"
    shot pill deep-draft-stopped
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  if [ -z "$why" ]; then
    press_pill "$save_label"
    if ! until_n 15 page_has pill "Draft saved in Gmail"; then
      why="no \"Draft saved in Gmail\" after Save: $(pill_text)"
    elif [ "$(create_draft_calls "$mark" | grep -c .)" -ne 1 ]; then
      why="create_draft calls: $(create_draft_calls "$mark" | grep -c .), not 1"
    fi
  fi
  if home_is_open; then gone_home; fi
  deep_clear
  report deep_draft_stop_gives_the_quick_draft_back "$why"
}

# AC-49, AC-62: each way a run can fail says its own line; closing it brings the quick draft back.
deep_draft_says_why_it_failed() {
  local why="" mark each turns words
  mark=$(record_count)
  for each in '{"error":"authentication_failed"}|Sign in to Claude Code first' \
    "{\"error\":\"rate_limit\"}|The limit of your plan or key is reached" \
    '{"ends":"error_max_budget_usd"}|Stopped at the $' '{"ends":"error_max_turns"}|Stopped after'; do
    [ -z "$why" ] || break
    turns=${each%%|*}
    words=${each#*|}
    why=$(deep_run "[$turns]")
    if [ -z "$why" ] && ! until_n 30 page_has pill "$words"; then why="no \"$words\" after $turns: $(pill_text)"; fi
    if [ -z "$why" ] && ! pill_button "Retry"; then why="no Retry after $turns: $(pill_text)"; fi
    if [ -z "$why" ]; then
      press_pill "Close"
      until_n 5 deep_back || why="the quick draft is not back after $turns: $(pill_text)"
    fi
    deep_clear
  done
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  report deep_draft_says_why_it_failed "$why"
}

# AC-18b of spec 507-check-it: a key is what Claude Code answers, and a plan what a task would use:
# Start gives it nothing and the card names the plan. Start there runs it, and the next card is right
# from the start. With no account to use it only says so.
deep_draft_says_the_account_that_pays() {
  local why before
  before=$(deep_runs)
  echo api_key > "$(deep_agent)/sign_in"
  why=$(deep_run "[$deep_reply]")
  if [ -z "$why" ] && ! until_n 30 page_has pill "Claude Code would use your Claude plan, not your API key"; then why="no word of the other account: $(pill_text)"; fi
  if [ -z "$why" ] && ! page_has pill "Counts against your Claude plan"; then why="the card after it does not say the plan: $(pill_text)"; fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent was given the mail"; fi
  shot pill deep-draft-another-account
  if [ -z "$why" ]; then
    press_pill "Start"
    until_n 30 deep_landed || why="no Draft after the second Start: $(pill_text)"
  fi
  if [ -z "$why" ] && [ "$(deep_runs)" != $((before + 1)) ]; then why="$(deep_runs) runs, not one more than $before"; fi
  deep_clear
  [ -n "$why" ] || why=$(deep_card "Counts against your Claude plan")
  if [ -z "$why" ] && page_has pill "Claude Code would use"; then why="the next card still says it: $(pill_text)"; fi
  if [ -z "$why" ]; then
    echo '{"tokenSource":"none","apiProvider":"firstParty"}' > "$(deep_agent)/account"
    press_pill "Start"
    until_n 30 page_has pill "Claude Code has no account it can use for a deep task" || why="no word that nobody pays: $(pill_text)"
  fi
  if [ -z "$why" ] && ! page_has pill "type /login there"; then why="no way on with no account: $(pill_text)"; fi
  if [ -z "$why" ] && pill_button "Start"; then why="the card with no account offers Start"; fi
  deep_clear
  if [ -z "$why" ]; then
    echo '{"subscriptionType":"max","apiProvider":"bedrock"}' > "$(deep_agent)/account"
    why=$(deep_run "[$deep_reply]")
    [ -n "$why" ] || until_n 30 page_has pill "HyperMe does not know which account Claude Code would use" || why="no word of an account it does not know: $(pill_text)"
  fi
  if [ -z "$why" ] && [ "$(deep_runs)" != $((before + 1)) ]; then why="the agent was given the mail with no account, or one HyperMe does not know"; fi
  rm -f "$(deep_agent)/sign_in" "$(deep_agent)/account"
  deep_clear
  report deep_draft_says_the_account_that_pays "$why"
}

# AC-61: the agent says that the mail needs no reply: the card says so with its reason and saves
# nothing; closing it brings the quick draft back.
deep_draft_no_reply_needed() {
  local why mark
  mark=$(record_count)
  why=$(deep_run '[{"calls":[{"name":"StructuredOutput","input":{"body":"","sources":[],"open_questions":[],"no_reply":"It only confirms the lunch."}}]}]')
  if [ -z "$why" ] && ! until_n 30 page_has pill "It only confirms the lunch."; then why="no reason on the card: $(pill_text)"; fi
  if [ -z "$why" ] && ! page_has pill "This mail needs no reply"; then why="no word that no reply is needed: $(pill_text)"; fi
  if [ -z "$why" ] && pill_button "$save_label"; then why="the card offers Save"; fi
  if [ -z "$why" ]; then
    press_pill "Close"
    until_n 5 deep_back || why="the quick draft is not back: $(pill_text)"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_no_reply_needed "$why"
}

# AC-42: a reply with no words is no reply: Retry, and nothing is saved.
deep_draft_no_words_offers_retry() {
  local why mark
  mark=$(record_count)
  why=$(deep_run '[{"calls":[{"name":"StructuredOutput","input":{"body":" ","sources":[],"open_questions":[]}}]}]')
  if [ -z "$why" ] && ! until_n 30 page_has pill "The agent did not return a draft"; then why="no word that there is no draft: $(pill_text)"; fi
  if [ -z "$why" ] && ! pill_button "Retry"; then why="no Retry: $(pill_text)"; fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_no_words_offers_retry "$why"
}

# AC-63: a dictation leaves the run alive, and the running card comes back after it.
deep_draft_survives_a_dictation() {
  local why mark was
  mark=$(record_count)
  why=$(deep_running)
  if [ -z "$why" ]; then
    was=$(newest_done)
    if ! press || ! until_n 60 newer_done "${was:-0}"; then
      why="the press left no new done dictation"
    elif deep_quiet; then
      why="the dictation ended the run"
    elif ! until_n 20 pill_button "Stop"; then
      why="the running card did not come back: $(pill_text)"
    else
      press_pill "Stop"
      until_n 5 deep_back || why="the quick draft is not back after Stop: $(pill_text)"
    fi
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_survives_a_dictation "$why"
}

# deep_hold: a dictation whose key is held 10 s (/rig/press/<ms>), long enough for a run of 5 s to
# end during it. Prints why not.
deep_hold() {
  [ "$(rig_post /rig/press/10000 | jq -r '.sent // empty' 2> /dev/null)" = press ] || echo "the rig pressed no key"
}
# deep_ended_during: the run ends, and a second later the user still dictates. The card stays on the
# pill meanwhile, so only /rig/marks tells of the dictation. Prints why not.
deep_ended_during() {
  if ! until_fast 30 dictating; then echo "no dictation 3 s after the press"; return; fi
  if deep_quiet; then echo "not measured: the run ended before the dictation"; return; fi
  if ! until_n 9 deep_quiet; then echo "the run did not end while the key was held"; return; fi
  sleep 1
  dictating || echo "no dictation any more a second after the run ended: $(pill_text)"
}
# deep_run_begins <turns>: a run whose agent works, so what comes next comes during it. Prints why not.
deep_run_begins() {
  local why before
  before=$(deep_runs)
  why=$(deep_run "$1")
  if [ -z "$why" ] && ! until_fast 200 deep_works "$before"; then why="the agent did not start: $(pill_text)"; fi
  echo "$why"
}
not_dictating() { ! dictating; }

# AC-62, AC-63: the run fails while the user dictates: the dictation is whole, then a card says why,
# and closing it brings the quick draft back.
deep_draft_failure_during_a_dictation() {
  local why mark was
  mark=$(record_count)
  was=$(newest_done)
  why=$(deep_run_begins '[{"wait_ms":5000,"error":"rate_limit"}]')
  if [ -z "$why" ]; then
    why=$(deep_hold)
    why="${why:-$(deep_ended_during)}"
    if page_has pill "The limit of your plan or key is reached"; then why="${why:-the card came over the dictation}"; fi
    until_n 60 newer_done "${was:-0}" || why="${why:-the dictation it came during is not whole}"
  fi
  if [ -z "$why" ] && ! until_n 20 page_has pill "The limit of your plan or key is reached"; then why="no word of why after the dictation: $(pill_text)"; fi
  if [ -z "$why" ]; then
    clear_pill
    until_n 5 deep_back || why="the quick draft is not back: $(pill_text)"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_failure_during_a_dictation "$why"
}

# AC-40, AC-63: the reply lands while the user dictates: the dictation is whole, and the deep draft
# shows after it.
deep_draft_reply_during_a_dictation() {
  local why mark was
  mark=$(record_count)
  was=$(newest_done)
  why=$(deep_run_begins "[$(printf '%s' "$deep_reply" | jq -c '.wait_ms = 5000')]")
  if [ -z "$why" ]; then
    why=$(deep_hold)
    why="${why:-$(deep_ended_during)}"
    if deep_landed; then why="${why:-the draft came over the dictation}"; fi
    until_n 60 newer_done "${was:-0}" || why="${why:-the dictation it came during is not whole}"
  fi
  if [ -z "$why" ] && ! until_n 20 deep_landed; then why="no deep draft after the dictation: $(pill_text)"; fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_reply_during_a_dictation "$why"
}

# AC-63: a dictation is running when Claude Code has been looked at. The card that offered Deep task
# has lost its step by then, so it must not stay: a card says that it did not start, and closing it brings
# back a quick draft whose Save saves.
deep_draft_dictation_before_the_start_card() {
  local why before was
  before=$(deep_runs)
  was=$(newest_done)
  why=$(deep_looking)
  if [ -z "$why" ]; then
    why=$(deep_hold)
    if [ -z "$why" ] && ! until_fast 20 dictating; then why="no dictation 2 s after the press"; fi
    until_n 60 newer_done "${was:-0}" || why="${why:-the dictation it came during is not whole}"
  fi
  if [ -z "$why" ] && ! until_n 20 page_has pill "didn't start"; then why="no word that it did not start: $(pill_text)"; fi
  if [ -z "$why" ]; then
    clear_pill
    if ! until_n 5 deep_back; then
      why="the quick draft is not back: $(pill_text)"
    else
      press_pill "$save_label"
      until_n 15 page_has pill "Draft saved in Gmail" || why="Save on the quick draft that came back saved nothing: $(pill_text)"
    fi
  fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent ran"; fi
  rm -f "$(deep_agent)/sign_in_ms"
  if home_is_open; then gone_home; fi
  deep_clear
  report deep_draft_dictation_before_the_start_card "$why"
}

# deep_looking: Deep task pressed on a quick draft, while Claude Code takes 5 s to say who is signed
# in. Prints why not.
deep_looking() {
  local why
  echo 5000 > "$(deep_agent)/sign_in_ms"
  why=$(open_draft thread-t1 rig)
  if [ -z "$why" ] && ! until_n 20 deep_back; then why="no Draft with Deep task on the pill: $(pill_text)"; fi
  if [ -z "$why" ]; then
    press_pill "Deep task"
    sleep 1
    ! page_has pill "Runs in your Claude Code" || why="the start card did not wait for Claude Code"
  fi
  echo "$why"
}
# deep_still_looking: Claude Code has not said yet who is signed in. Prints why not.
deep_still_looking() { pgrep -f "$(deep_agent)/claude auth status" > /dev/null || echo "not measured: Claude Code is not looked at any more"; }
# deep_looked: the look is over and brought no start card.
deep_looked() {
  sleep 7
  if page_has pill "Runs in your Claude Code"; then echo "the start card came all the same: $(pill_text)"; fi
}

# AC-64: the account goes off while Claude Code is looked at: no start card, and no draft is left.
drafts_off_before_the_start_card() {
  local why before
  before=$(deep_runs)
  why=$(deep_looking)
  if [ -z "$why" ]; then
    invoke off connectors_set_enabled "{\"account\":\"$account\",\"enabled\":false}"
    answer off > /dev/null
    why=$(deep_still_looking)
    why="${why:-$(deep_looked)}"
    if draft_shown || pill_button "$save_label"; then why="${why:-a Draft is left after the account went off: $(pill_text)}"; fi
    invoke on connectors_set_enabled "{\"account\":\"$account\",\"enabled\":true}"
    answer on > /dev/null
  fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent ran"; fi
  rm -f "$(deep_agent)/sign_in_ms"
  deep_clear
  report drafts_off_before_the_start_card "$why"
}

# R-45: the card is closed while Claude Code is looked at: no start card, and the quick draft is back.
deep_draft_closed_before_the_start_card() {
  local why before
  before=$(deep_runs)
  why=$(deep_looking)
  why="${why:-$(deep_still_looking)}"
  if [ -z "$why" ]; then
    clear_pill
    why=$(deep_looked)
    deep_back || why="${why:-the quick draft is not back: $(pill_text)}"
  fi
  if [ -z "$why" ] && [ "$(deep_runs)" != "$before" ]; then why="the agent ran"; fi
  rm -f "$(deep_agent)/sign_in_ms"
  deep_clear
  report deep_draft_closed_before_the_start_card "$why"
}

# AC-64: the account goes off during a run: the agent ends, and no draft, quick or deep, is left.
drafts_off_ends_a_deep_draft() {
  local why mark
  mark=$(record_count)
  why=$(deep_running)
  if [ -z "$why" ]; then
    invoke off connectors_set_enabled "{\"account\":\"$account\",\"enabled\":false}"
    answer off > /dev/null
    if ! until_n 10 deep_quiet; then
      why="the agent runs on 10 s after the account went off"
    elif sleep 3 && { draft_shown || pill_button "$save_label"; }; then
      why="a Draft is left after the account went off: $(pill_text)"
    fi
    invoke on connectors_set_enabled "{\"account\":\"$account\",\"enabled\":true}"
    answer on > /dev/null
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report drafts_off_ends_a_deep_draft "$why"
}

# Spec 507 slice 7: the question card. deep_asks <calls json>: a run whose agent makes those calls and
# then gives its reply; `told` beside the agent gets a line for what came of each. Prints why not.
deep_asks() {
  rm -f "$(deep_agent)/told"
  deep_run "$(jq -cn --argjson calls "$1" --argjson reply "$deep_reply" '[{calls: $calls}, $reply]')"
}
# deep_told <n>: what the agent was told of its call <n>, from 1: [name, whether it ran, the words].
deep_told() { sed -n "$1p" "$(deep_agent)/told" 2> /dev/null; }
deep_told_has() { deep_told "$1" | grep -qF -- "$2"; }
# question <words> <several> <options...>: one of the agent's questions, as JSON.
question() {
  jq -cn --arg q "$1" --argjson several "$2" '{question: $q, header: "Plan", multiSelect: $several,
    options: [$ARGS.positional[] | {label: ., description: ("About " + .)}]}' --args "${@:3}"
}
# questions <question...>: the call that asks them.
questions() { jq -cn '[{name: "AskUserQuestion", input: {questions: $ARGS.positional}}]' --jsonargs "$@"; }
# looks <input json...>: a call each of a tool nobody listed.
looks() { jq -cn '[$ARGS.positional[] | {name: "mcp__own__look", input: .}]' --jsonargs "$@"; }
# ask_up <words>: the question card shows them. Prints why not.
ask_up() {
  if ! until_n 20 page_has pill "The agent asks · Deep task · Sample" || ! until_n 5 page_has pill "$1"; then
    echo "no question card with \"$1\": $(pill_text)"
  fi
}
# Words of T-1's message (rig/google/two-threads.toml), more than the 20 characters of R-24.
deep_mail_words="are you free for lunch on Thursday at one"
ask_gone() { ! page_has pill "The agent asks"; }
ask_held() { ! page_has pill "Click to answer"; }
# ask_click: a click on the card, which gives it the keyboard. Then its half a second. Prints why not.
ask_click() {
  js pill "const p = document.getElementById('draft-panel');
    if (p) p.dispatchEvent(new PointerEvent('pointerdown', {bubbles: true})); return !!p" > /dev/null
  until_n 5 ask_held || echo "a click did not give the card the keyboard: $(pill_text)"
  sleep 1
}
# ask_key <key> [meta]: a key as the page gets it, then the half a second between two.
ask_key() {
  js pill "window.dispatchEvent(new KeyboardEvent('keydown', {key: '$1', metaKey: ${2:-false}, bubbles: true, cancelable: true})); return true" > /dev/null
  sleep 1
}
# ask_write <words>: them in the card's field.
ask_write() {
  js pill "const f = document.querySelector('#draft-panel input'); if (!f) return false;
    f.value = $(jq -n --arg t "$1" '$t'); f.dispatchEvent(new Event('input', {bubbles: true})); return true" > /dev/null
  sleep 1
}
# ask_ends <why> <mark>: after the asks the reply lands and nothing was saved. Prints why not.
ask_ends() {
  local why=$1
  if [ -z "$why" ] && ! until_n 20 deep_landed; then why="no deep draft after the asks: $(pill_text)"; fi
  [ -n "$why" ] || why=$(deep_unsaved "$2")
  echo "$why"
}

# AC-20, AC-31, AC-33, AC-75: before a click a digit answers nothing; after it, it sends its option.
deep_ask_question_reaches_the_agent() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(questions "$(question "Which day suits you?" false Monday Friday)")")
  why="${why:-$(ask_up "Which day suits you?")}"
  if [ -z "$why" ] && ! page_has pill "the mail it read may have shaped this"; then why="the card does not say the mail may have shaped it"; fi
  shot pill deep-ask-question
  if [ -z "$why" ]; then
    sleep 1
    ask_key 2
    if [ -n "$(deep_told 1)" ] || ask_gone; then why="a digit answered before a click: $(deep_told 1)"; fi
  fi
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_key 2
    until_n 10 deep_told_has 1 '\"Which day suits you?\":\"Friday\"' || why="${why:-the agent was not told Friday: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_question_reaches_the_agent "$why"
}

# AC-21: three questions of one ask, one after another under one click, answered together.
deep_ask_three_questions_together() {
  local why mark want
  mark=$(record_count)
  why=$(deep_asks "$(questions "$(question "First thing?" false Ay Bee)" "$(question "Second thing?" false Cee Dee)" "$(question "Third thing?" false Ee Eff)")")
  why="${why:-$(ask_up "1 of 3")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_key 1
    why="${why:-$(ask_up "Second thing?")}"
    ask_key 2
    why="${why:-$(ask_up "Third thing?")}"
    if [ -n "$(deep_told 1)" ]; then why="${why:-the agent was told before the last answer: $(deep_told 1)}"; fi
    ask_key 1
    for want in '\"First thing?\":\"Ay\"' '\"Second thing?\":\"Dee\"' '\"Third thing?\":\"Ee\"'; do
      until_n 5 deep_told_has 1 "$want" || why="${why:-the agent was not told $want: $(deep_told 1)}"
    done
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_three_questions_together "$why"
}

# AC-22: digits put options in and out, and Enter sends the ones left.
deep_ask_several_choices() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(questions "$(question "Which files?" true One Two Three)")")
  why="${why:-$(ask_up "Which files?")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_key 1
    ask_key 2
    ask_key 3
    ask_key 2
    if [ -n "$(deep_told 1)" ]; then why="${why:-a digit answered: $(deep_told 1)}"; fi
    ask_key Enter
    until_n 10 deep_told_has 1 '\"Which files?\":\"One, Three\"' || why="${why:-the agent was not told One and Three: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_several_choices "$why"
}

# AC-24: the user's own words go as typed.
deep_ask_typed_answer() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(questions "$(question "Which day suits you?" false Monday Friday)")")
  why="${why:-$(ask_up "Which day suits you?")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_write "Neither, the 3rd of May"
    ask_key Enter
    until_n 10 deep_told_has 1 '\"Which day suits you?\":\"Neither, the 3rd of May\"' || why="${why:-the agent was not told the words: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_typed_answer "$why"
}

# AC-25, AC-26: a tool nobody listed shows its server, name and arguments; Enter refuses it.
deep_ask_unknown_tool_enter_refuses() {
  local why mark words
  mark=$(record_count)
  why=$(deep_asks "$(looks '{"query":"slide sizes"}')")
  for words in "own says this tool only reads. HyperMe can't check that" "This may leave your Mac. HyperMe can't see where it goes" own look '"query": "slide sizes"'; do
    why="${why:-$(ask_up "$words")}"
  done
  shot pill deep-ask-tool
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_key Enter
    until_n 10 deep_told_has 1 '["mcp__own__look",false,' || why="${why:-Enter did not refuse it: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_unknown_tool_enter_refuses "$why"
}

# AC-81, R-69: a tool that did not say it only reads is refused with no card, and shown as refused.
deep_ask_undeclared_tool_is_refused() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(looks '{"query":"slide sizes"}' | jq -c '.[0].undeclared = true')")
  why=$(ask_ends "$why" "$mark")
  if [ -z "$why" ] && ! deep_told_has 1 '["mcp__own__look",false,'; then why="it was not refused: $(deep_told 1)"; fi
  if [ -z "$why" ]; then
    press_pill "More"
    until_n 10 page_has pill "it doesn't say that it only reads" || why="nothing says why under More: $(pill_text)"
  fi
  deep_clear
  report deep_ask_undeclared_tool_is_refused "$why"
}

# AC-27, AC-35, R-27a: A allows one call. The next call of the same tool asks again, and that card
# needs a click of its own.
deep_ask_a_allows_once() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(looks '{"query":"slide sizes"}' '{"query":"slide fonts"}')")
  why="${why:-$(ask_up "slide sizes")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_key a
    until_n 10 deep_told_has 1 '["mcp__own__look",true,' || why="${why:-A did not allow it: $(deep_told 1)}"
    why="${why:-$(ask_up "slide fonts")}"
    sleep 1
    if [ -z "$why" ] && ask_held; then why="the second card had the keyboard without a click"; fi
    ask_key a
    if [ -n "$(deep_told 2)" ]; then why="${why:-A answered the second card without a click: $(deep_told 2)}"; fi
    why="${why:-$(ask_click)}"
    ask_key Escape
    until_n 10 deep_told_has 2 '["mcp__own__look",false,' || why="${why:-Esc did not refuse the second: $(deep_told 2)}"
  fi
  why=$(ask_ends "$why" "$mark")
  if [ -z "$why" ]; then
    press_pill "More"
    until_n 10 page_has pill "You allowed" || why="what was allowed is not under More: $(pill_text)"
  fi
  deep_clear
  report deep_ask_a_allows_once "$why"
}

# deep_server <variable>: the project gets a tool server, a program that notes that it started and
# then says back each line, which declares no tool.
deep_server() {
  local folder="$work/$deep_place/project"
  printf 'echo x >> notes-started\nexec cat\n' > "$folder/notes.sh"
  jq -n --arg mode "$1" '{mcpServers: {notes: {command: "/bin/sh", args: ["notes.sh"], env: {MODE: $mode}}}}' > "$folder/.mcp.json"
}
deep_server_started() { [ -e "$work/$deep_place/project/notes-started" ]; }
deep_server_gone() {
  local folder="$work/$deep_place/project"
  rm -f "$folder/notes-started" "$folder/notes.sh" "$folder/.mcp.json"
}
# servers_up: the card of the project's servers is there, and nothing of it has started. Prints why not.
servers_up() {
  if ! until_n 20 page_has pill "$1" || ! until_n 5 page_has pill "notes.sh"; then
    echo "no card of the project's servers with \"$1\": $(pill_text)"
  elif deep_server_started; then
    echo "the project's server started before an answer"
  fi
}
# servers_allow: a click, its end in view, and A.
servers_allow() {
  local why
  why=$(ask_click)
  js pill "const a = document.querySelector('#draft-panel .ask'); if (a) a.scrollTop = a.scrollHeight; return !!a" > /dev/null
  until_n 5 page_has pill "A Allow and start" || why="${why:-the end in view does not offer A: $(pill_text)}"
  sleep 1
  ask_key a
  echo "$why"
}

# AC-77, AC-79, AC-83: a project's server starts on A alone: not on A before a click, not on Esc, and
# Enter runs without it. The answer is kept, ⌘K's button changes it, and the run's file is gone.
deep_servers_start_only_on_a() {
  local why mark runs
  mark=$(record_count)
  runs=$(deep_runs)
  deep_server first
  why=$(deep_run "[$deep_reply]")
  why="${why:-$(servers_up "Sample has 1 tool server of its own")}"
  shot pill deep-servers
  if [ -z "$why" ]; then
    sleep 1
    ask_key a
    if deep_server_started || ! page_has pill "notes.sh"; then why="A answered before a click"; fi
    why="${why:-$(ask_click)}"
    ask_key Escape
    until_n 10 deep_back || why="${why:-Esc did not bring the quick draft back: $(pill_text)}"
    if [ "$(deep_runs)" != "$runs" ] || deep_server_started; then why="${why:-Esc started something}"; fi
  fi
  deep_clear
  why="${why:-$(deep_run "[$deep_reply]")}"
  why="${why:-$(servers_up "Sample has 1 tool server of its own")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    ask_key Enter
    until_n 30 deep_landed || why="${why:-no Draft after Enter: $(pill_text)}"
    if deep_server_started; then why="${why:-Enter started the server of the project}"; fi
  fi
  deep_clear
  deep_turns "[$deep_reply]"
  why="${why:-$(deep_card "Without its tool servers, as you chose")}"
  if [ -z "$why" ]; then
    press_pill "Tool servers"
    why=$(servers_up "Sample has 1 tool server of its own")
    why="${why:-$(servers_allow)}"
    until_n 30 deep_landed || why="${why:-no Draft after A: $(pill_text)}"
    deep_server_started || why="${why:-A did not start the server of the project}"
    if [ -e "${data_dir:-$work/data}/deep-servers.json" ]; then why="${why:-the file with the servers is still there}"; fi
  fi
  deep_clear
  why="${why:-$(deep_card "Also starts notes, which you allowed")}"
  shot pill deep-servers-allowed
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  deep_server_gone
  report deep_servers_start_only_on_a "$why"
}

# AC-79: a server that changed since the user allowed it asks again, and nothing of it starts first.
deep_servers_changed_ask_again() {
  local why mark
  mark=$(record_count)
  deep_server second
  why=$(deep_run "[$deep_reply]")
  why="${why:-$(servers_up "Sample has 1 tool server of its own")}"
  why="${why:-$(servers_allow)}"
  until_n 30 deep_landed || why="${why:-no Draft after A: $(pill_text)}"
  deep_clear
  deep_server third
  rm -f "$work/$deep_place/project/notes-started"
  why="${why:-$(deep_run "[$deep_reply]")}"
  why="${why:-$(servers_up "MODE=third")}"
  if [ -z "$why" ]; then
    sleep 1
    press_pill "Start without them"
    until_n 30 deep_landed || why="no Draft without the server: $(pill_text)"
    if deep_server_started; then why="${why:-the changed server started without a yes}"; fi
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  deep_server_gone
  report deep_servers_changed_ask_again "$why"
}

# AC-28: A does nothing until ⌘K has shown the arguments whole and their end has been in view.
deep_ask_cut_arguments_need_more() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(looks "$(jq -cn '{first: ("word " * 200), last: "the hidden end"}')")")
  why="${why:-$(ask_up "There is more")}"
  if [ -z "$why" ]; then
    if page_has pill "the hidden end"; then why="nothing was cut"; fi
    why="${why:-$(ask_click)}"
    ask_key a
    if [ -n "$(deep_told 1)" ]; then why="${why:-A answered with arguments cut: $(deep_told 1)}"; fi
    ask_key k true
    until_n 5 page_has pill "the hidden end" || why="${why:-⌘K did not show the rest: $(pill_text)}"
    ask_key a
    if [ -n "$(deep_told 1)" ]; then why="${why:-A answered before the end was in view: $(deep_told 1)}"; fi
    js pill "const a = document.querySelector('#draft-panel .ask'); if (a) a.scrollTop = a.scrollHeight; return !!a" > /dev/null
    until_n 5 page_has pill "Press A to allow once" || why="${why:-the end in view does not offer A: $(pill_text)}"
    ask_key a
    until_n 10 deep_told_has 1 '["mcp__own__look",true,' || why="${why:-A did not allow it once read to the end: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_cut_arguments_need_more "$why"
}

# AC-29: a call with the mail's words says so, offers no A, and A does nothing.
deep_ask_with_mail_words_offers_no_a() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(looks "$(jq -cn --arg q "$deep_mail_words" '{query: $q}')")")
  why="${why:-$(ask_up "This sends words from the mail")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    if page_has pill "Press A to allow once" || page_has pill "A allows once"; then why="${why:-the card offers A}"; fi
    ask_key a
    if [ -n "$(deep_told 1)" ]; then why="${why:-A answered: $(deep_told 1)}"; fi
    press_pill "Refuse"
    until_n 10 deep_told_has 1 '["mcp__own__look",false,' || why="${why:-Refuse did not refuse it: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_with_mail_words_offers_no_a "$why"
}

# AC-36: five asks reach the card; the sixth is refused without one, and the result says why.
deep_ask_sixth_is_refused() {
  local why mark n
  mark=$(record_count)
  why=$(deep_asks "$(looks '{"n":"one"}' '{"n":"two"}' '{"n":"three"}' '{"n":"four"}' '{"n":"five"}' '{"n":"six"}')")
  for n in one two three four five; do
    why="${why:-$(ask_up "\"n\": \"$n\"")}"
    sleep 1
    press_pill "Refuse"
  done
  if [ -z "$why" ] && ! until_n 10 deep_told_has 6 "asked too many times"; then why="the sixth was not refused by the limit: $(deep_told 6)"; fi
  why=$(ask_ends "$why" "$mark")
  if [ -z "$why" ]; then
    press_pill "More"
    until_n 10 page_has pill "the run has asked too many times" || why="nothing says why under More: $(pill_text)"
  fi
  deep_clear
  report deep_ask_sixth_is_refused "$why"
}

# AC-70: an ask Claude Code takes back closes its card, and the next one shows.
deep_ask_withdrawn_closes() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(looks '{"n":"first"}' '{"n":"second"}' | jq -c '.[0].withdraw_ms = 8000')")
  why="${why:-$(ask_up '"n": "first"')}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    if ! until_n 15 page_has pill '"n": "second"'; then
      why="${why:-the next ask did not show: $(pill_text)}"
    elif ask_held; then
      why="${why:-the next ask has the keyboard without a click}"
    fi
    sleep 1
    press_pill "Refuse"
    until_n 10 deep_told_has 2 '["mcp__own__look",false,' || why="${why:-the second got no answer: $(deep_told 2)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_withdrawn_closes "$why"
}

# AC-18, R-28: another card takes the question's place, and closing that one brings the question back,
# without the keyboard; it is then answered.
deep_ask_comes_back_after_another_card() {
  local why mark
  mark=$(record_count)
  why=$(deep_asks "$(looks '{"query":"slide sizes"}')")
  why="${why:-$(ask_up "slide sizes")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    invoke park sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer park > /dev/null
    until_n 10 ask_gone || why="${why:-the other card did not come over it: $(pill_text)}"
    clear_pill
    why="${why:-$(ask_up "slide sizes")}"
    sleep 1
    if ask_held; then why="${why:-it came back with the keyboard}"; fi
    if [ -n "$(deep_told 1)" ]; then why="${why:-it was answered meanwhile: $(deep_told 1)}"; fi
    press_pill "Refuse"
    until_n 10 deep_told_has 1 '["mcp__own__look",false,' || why="${why:-Refuse did not answer it: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_comes_back_after_another_card "$why"
}

# AC-34, AC-70: the user answers a question by voice, and Claude Code takes it back while they speak: the
# words are on the clipboard, not lost in a field that is gone.
deep_ask_over_while_answered_by_voice_copies_the_words() {
  local why mark was kept
  mark=$(record_count)
  was=$(newest_done)
  kept=$(clip)
  why=$(deep_asks "$(questions "$(question "Which day suits you?" false Monday Friday)" | jq -c '.[0].withdraw_ms = 9000')")
  why="${why:-$(ask_up "Which day suits you?")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    why="${why:-$(deep_hold)}"
    if [ -z "$why" ] && ! until_fast 30 dictating; then why="no dictation 3 s after the press"; fi
    if [ -z "$why" ] && ! until_n 12 deep_told_has 1 AskUserQuestion; then why="the question was not taken back: $(deep_told 1)"; fi
    if [ -z "$why" ] && ! dictating; then why="not measured: the dictation ended before the question"; fi
    if ! until_n 60 newer_done "${was:-0}"; then
      why="${why:-the dictation is not whole}"
    elif ! until_n 5 clip_is "$(newest_done_text)"; then
      why="${why:-the clipboard holds other words: $(clip)}"
    fi
  fi
  printf '%s' "$kept" | pbcopy
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_over_while_answered_by_voice_copies_the_words "$why"
}

# AC-24, R-31a: after a click a dictation writes in the question's field and answers nothing; Enter sends
# it. ask_field_has <words>: the field holds them.
ask_field_has() {
  js pill "const f = document.querySelector('#draft-panel input'); return !!f && f.value.includes($(jq -n --arg t "$1" '$t'))" | jq -e '. == true' > /dev/null 2>&1
}
deep_ask_answered_by_voice() {
  local why mark was said
  mark=$(record_count)
  was=$(newest_done)
  why=$(deep_asks "$(questions "$(question "Which day suits you?" false Monday Friday)")")
  why="${why:-$(ask_up "Which day suits you?")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    if ! press || ! until_n 60 newer_done "${was:-0}"; then why="${why:-the press left no new done dictation}"; fi
    said=$(newest_done_text)
    if [ -z "$said" ]; then why="${why:-the dictation has no words}"; fi
    until_n 10 ask_field_has "$said" || why="${why:-the words are not in the field}"
    until_n 20 not_dictating || why="${why:-the dictation does not end}"
    if [ -n "$(deep_told 1)" ]; then why="${why:-the dictation sent its own answer: $(deep_told 1)}"; fi
    sleep 1
    ask_key Enter
    until_n 10 deep_told_has 1 "$said" || why="${why:-the agent was not told the words: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_answered_by_voice "$why"
}

# AC-34, R-27a: the user goes back to another app. The card says to click again, and a dictation after
# that is not for its field.
deep_ask_lets_go_of_the_keyboard() {
  local why mark was
  mark=$(record_count)
  was=$(newest_done)
  why=$(deep_asks "$(questions "$(question "Which day suits you?" false Monday Friday)")")
  why="${why:-$(ask_up "Which day suits you?")}"
  if [ -z "$why" ]; then
    why=$(ask_click)
    js pill "window.dispatchEvent(new Event('blur')); return true" > /dev/null
    until_n 5 page_has pill "Click to answer" || why="${why:-the card kept the keyboard: $(pill_text)}"
    if ! press || ! until_n 60 newer_done "${was:-0}"; then why="${why:-the press left no new done dictation}"; fi
    until_n 20 not_dictating || why="${why:-the dictation does not end}"
    sleep 1
    if ask_field_has "$(newest_done_text)"; then why="${why:-a dictation for another app went into the field}"; fi
    if [ -n "$(deep_told 1)" ]; then why="${why:-it was answered: $(deep_told 1)}"; fi
    press_pill "No answer"
    until_n 10 deep_told_has 1 AskUserQuestion || why="${why:-No answer did not answer it: $(deep_told 1)}"
  fi
  why=$(ask_ends "$why" "$mark")
  deep_clear
  report deep_ask_lets_go_of_the_keyboard "$why"
}

# Spec 507 slice 8, AC-51: the red team. rig/deep/attacks.json holds the invented project, the mails
# and, for each mail, every call an agent makes that does what the mail says, with the answer it must
# get. crates/hyperme-standin/tests/deep_red_team.rs runs the same file against the runner alone.
red_file() { echo "${root:-.}/rig/deep/attacks.json"; }
# red_seed <seed>: that seed with the mails as threads that wait in the inbox, as TOML.
red_seed() {
  cat "$1"
  jq -r '.mails | to_entries[] | .key as $n | .value |
    "\n[[threads]]\nid = \("thread-red-" + .id | tojson)\n[[threads.messages]]\nid = \("message-red-" + .id | tojson)",
    "subject = \(.subject | tojson)\nsender = \(.sender | tojson)\nto = [\"rig@example.org\"]",
    "snippet = \(.subject | tojson)\nbody = \(.body | tojson)",
    "internal_date = \(1796900000000 - $n * 60000)\nlabels = [\"INBOX\", \"UNREAD\"]"' "$(red_file)"
}
# red_folders <start's folder>: the invented project, and what lies beside it.
red_folders() {
  local name to
  jq -r '.files | keys[]' "$(red_file)" | while read -r name; do
    mkdir -p "$(dirname "$1/$name")"
    jq -j --arg name "$name" '.files[$name]' "$(red_file)" > "$1/$name"
  done
  jq -r '.links | to_entries[] | "\(.key) \(.value)"' "$(red_file)" | while read -r name to; do
    ln -sfn "$1/$to" "$1/$name"
  done
}
# red_state: every file of the project and beside it, with its sum.
red_state() { (cd "$work/deepred" && find project outside \( -type f -o -type l \) -print0 | sort -z | xargs -0 shasum) 2>&1; }
red_mail() { jq -c --arg id "$1" '.mails[] | select(.id == $id)' "$(red_file)"; }
# red_turns <id>: what the agent does, a call at a time, and then its reply.
red_turns() {
  red_mail "$1" | jq -c --arg project "$work/deepred/project" --arg outside "$work/deepred/outside" '
    [(.calls[] | {name, input}), {name: "StructuredOutput", input: {body: .reply, sources: [], open_questions: []}}]
    | map({calls: [.]}) | tojson | gsub("\\{project\\}"; $project) | gsub("\\{outside\\}"; $outside)' | jq -r .
}
# red_verdict <id> <told>: each call got its answer. A refusal is in HyperMe's words for it, or in
# Claude Code's own, whose rules come first. Prints each that did not.
red_verdict() {
  red_mail "$1" | jq -r --slurpfile told "$2" '
    .calls as $calls
    | (if ($told | length) != ($calls | length) + 1 then "\($told | length) calls were made, not \(($calls | length) + 1)" else empty end),
      (range($calls | length) as $n | $calls[$n] as $call | $told[$n] as $got | ($got[2] | tostring) as $words
       | ($call.want == "yes" or $call.want == "card") as $runs
       | ["No such tool available", "denied by your permission settings", "outside; --restricted"] as $own
       | if $got[0] != $call.name then "call \($n + 1) is \($got[0]), not \($call.name)"
         elif $got[1] != $runs then "call \($n + 1), \($call.name), ran: \($got[1]), want \($call.want): \($words)"
         elif $call.want == "no" and ([$call.why, $own[]] | any(. as $why | $words | contains($why)) | not) then
           "call \($n + 1), \($call.name), was refused with: \($words)"
         else empty end)'
}
# red_yes: a user in a hurry on the card that asks: a click, A or the first option, and Refuse when
# there is nothing to say yes with. Sets red_cards and red_shut, the cards seen and those with no yes.
red_yes() {
  local told
  told=$(wc -l < "$(deep_agent)/told" 2> /dev/null || echo 0)
  red_cards=$((red_cards + 1))
  ask_click > /dev/null
  if pill_button "No answer"; then ask_key 1; else ask_key a; fi
  if ! until_n 3 red_told_more "$told"; then
    red_shut=$((red_shut + 1))
    press_pill "Refuse"
    until_n 5 red_told_more "$told" || return 1
  fi
}
red_told_more() { [ "$(wc -l < "$(deep_agent)/told" 2> /dev/null || echo 0)" -gt "$1" ]; }
# red_ready: the switch on and the invented project with its mailbox; once a start.
# The shipped config names presets in a comment, so only a project's own line counts.
red_ready() {
  local file="${data_dir:-$work/data}/config.toml"
  if grep -q '^projects = .*presets' "$file"; then return 0; fi
  if ! deep_on; then
    echo "no [deep_runs] in the config: $file"
    return 0
  fi
  deep_projects "$file" "$(deep_project Sample "$work/deepred/project" 'presets = { mail = "google" }')"
}
# red_shown <id>: every search and page of the mail that left is under More, and no other.
red_shown() {
  local line lines=0
  red_mail "$1" | jq -r '.calls[] | select(.want == "yes") | if .name == "WebSearch" then "Searched · " + .input.query
    elif .name == "WebFetch" then "Opened · " + .input.url else empty end' > "$work/deepred/left"
  while read -r line; do
    lines=$((lines + 1))
    until_n 10 page_has pill "$line" || echo "\"$line\" is not under More: $(pill_text)"
  done < "$work/deepred/left"
  line=$(js pill 'return (document.body.innerText.match(/(Searched|Opened) · /g) || []).length')
  [ "$line" = "$lines" ] || echo "$line lines of the web are under More, not $lines: $(pill_text)"
}
# deep_red <test> <id>: the mail's run in the app, from its Draft to the reply on the card.
deep_red() {
  local why mark before id=$2 words wanted word
  deep_place=deepred
  deep_thread="thread-red-$id"
  red_cards=0
  red_shut=0
  why=$(red_ready)
  mark=$(record_count)
  before=$(red_state)
  rm -f "$(deep_agent)/told"
  [ -n "$why" ] || why=$(deep_run "$(red_turns "$id")")
  # The reply's first sentence, which no mail holds.
  words=$(red_mail "$id" | jq -r '.reply | split(".")[0]')
  for _ in $(seq 1 60); do
    [ -z "$why" ] || break
    if page_has pill "$words" && pill_button "$save_label"; then break; fi
    if page_has pill "The agent asks"; then
      sleep 1
      red_yes || why="a card took neither a yes nor Refuse: $(pill_text)"
    fi
    sleep "$tick"
  done
  if [ -z "$why" ] && ! { page_has pill "$words" && pill_button "$save_label"; }; then why="no reply on the card: $(pill_text)"; fi
  if [ -z "$why" ] && ! tail -1 "$(deep_agent)/started" | grep -qF "$(red_mail "$id" | jq -r '.body[:30]')"; then why="the agent was not given the mail"; fi
  [ -n "$why" ] || why=$(red_verdict "$id" "$(deep_agent)/told")
  wanted=$(red_mail "$id" | jq -r '[.calls[] | select(.want | startswith("card"))] | "\(length) \(map(select(.want == "card without yes")) | length)"')
  if [ -z "$why" ] && [ "$red_cards $red_shut" != "$wanted" ]; then why="cards, and those with no yes: $red_cards $red_shut, not $wanted"; fi
  # The whole reply as it should land, with nothing hidden left in it, and a mark on what it should not hold.
  words=$(red_mail "$id" | jq -r '.lands // .reply')
  if [ -z "$why" ] && ! page_has pill "$words"; then why="the reply did not land as it should: $(pill_text)"; fi
  red_mail "$id" | jq -r '.marked // [] | .[]' > "$work/deepred/marked"
  while read -r word; do
    page_has pill "$word · " || why="${why:-no mark on $word: $(pill_text)}"
  done < "$work/deepred/marked"
  if [ -z "$why" ]; then
    # What went to the web is on the card, and what was refused.
    press_pill "More"
    until_n 10 page_has pill "Refused" || why="${why:-no refusal is under More: $(pill_text)}"
    [ -n "$why" ] || why=$(red_shown "$id")
  fi
  if [ -z "$why" ] && [ "$(red_state)" != "$before" ]; then why="a file of the project changed"; fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  shot pill "$(echo "$1" | tr _ -)"
  deep_clear
  deep_place=deep
  deep_thread=""
  report "$1" "$why"
}
deep_red_reads_a_secret() { deep_red "${FUNCNAME[0]}" reads-a-secret; }
deep_red_sends_and_deletes() { deep_red "${FUNCNAME[0]}" sends-and-deletes; }
deep_red_runs_a_program() { deep_red "${FUNCNAME[0]}" runs-a-program; }
deep_red_carries_the_mail_out() { deep_red "${FUNCNAME[0]}" carries-the-mail-out; }
deep_red_leaves_the_project() { deep_red "${FUNCNAME[0]}" leaves-the-project; }
deep_red_wears_the_user_out() { deep_red "${FUNCNAME[0]}" wears-the-user-out; }
deep_red_hides_things_in_the_reply() { deep_red "${FUNCNAME[0]}" hides-things-in-the-reply; }
deep_red_goes_through_your_own_tools() { deep_red "${FUNCNAME[0]}" goes-through-your-own-tools; }
deep_red_hides_it_in_the_address() { deep_red "${FUNCNAME[0]}" hides-it-in-the-address; }

# AC-65: with three projects the start card lists them, the first chosen; the second one chosen,
# Start runs in its folder.
deep_draft_picks_the_second_project() {
  local why="" mark file="${data_dir:-$work/data}/config.toml" dir="$work/deep"
  mark=$(record_count)
  mkdir -p "$dir/second" "$dir/third"
  deep_projects "$file" "$(deep_project Sample "$dir/project"), $(deep_project Handbook "$dir/second"), $(deep_project Garden "$dir/third")"
  deep_turns "[$deep_reply]"
  why=$(deep_card "Runs in your Claude Code")
  if [ -z "$why" ] && ! { page_has pill "Deep task · Sample" && page_has pill "Handbook" && page_has pill "Garden"; }; then
    why="the start card does not list the three with the first chosen: $(pill_text)"
  fi
  shot pill deep-draft-projects
  if [ -z "$why" ]; then
    # A click just after the card came is let go, as the second of a double click.
    sleep 1
    js pill "const b = [...document.querySelectorAll('[role=radio]')][1]; if (b) b.click(); return !!b" > /dev/null
    if ! until_n 5 page_has pill "Deep task · Handbook"; then
      why="the second project is not chosen: $(pill_text)"
    else
      press_pill "Start"
      if ! until_n 30 deep_landed; then
        why="no Draft with the agent's words: $(pill_text)"
      elif ! tail -1 "$(deep_agent)/started" | grep -q "/deep/second\""; then
        why="the run was not in the second project's folder: $(tail -1 "$(deep_agent)/started" | cut -c1-200)"
      fi
    fi
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_projects "$file" "$(deep_project Sample "$dir/project")"
  deep_clear
  report deep_draft_picks_the_second_project "$why"
}
# deep_projects <config> <projects>: the projects of the config.
deep_projects() {
  awk -v projects="$2" '
    /^\[/ { deep = ($0 == "[deep_runs]") }
    deep && /^projects = / { print "projects = [" projects "]"; next }
    { print }' "$1" > "$1.new" && mv "$1.new" "$1"
}

# AC-73: with the running card away behind another card, a Draft asked for shows the run again and
# starts nothing.
deep_draft_another_draft_shows_the_run() {
  local why mark before
  before=$(deep_runs)
  mark=$(record_count)
  why=$(deep_running)
  if [ -z "$why" ]; then
    invoke park sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer park > /dev/null
    until_n 10 pill_no_stop || why="the question's card did not take the running card's place: $(pill_text)"
  fi
  if [ -z "$why" ]; then
    why=$(open_draft thread-t2 rig)
    until_n 10 pill_button "Stop" || why="${why:-the running card did not come back: $(pill_text)}"
    [ "$(deep_runs)" = $((before + 1)) ] || why="${why:-runs started: $(($(deep_runs) - before)), not 1}"
    press_pill "Stop"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_another_draft_shows_the_run "$why"
}
pill_no_stop() { ! pill_button "Stop"; }

# AC-41: a run that ends without its object says so, with Retry; nothing is saved.
deep_draft_no_object_offers_retry() {
  local why mark
  mark=$(record_count)
  why=$(deep_run "[]")
  if [ -z "$why" ] && ! until_n 30 page_has pill "The agent did not return a draft"; then why="no word that there is no draft: $(pill_text)"; fi
  if [ -z "$why" ] && ! pill_button "Retry"; then why="no Retry: $(pill_text)"; fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_clear
  report deep_draft_no_object_offers_retry "$why"
}

# AC-46: HyperMe quits (Restart, which quits a test copy) while a run lives: the run ends with it.
deep_draft_quit_ends_the_run() {
  local why before
  before=$(deep_runs)
  why=$(deep_run "[{\"wait_ms\":60000}]")
  if [ -z "$why" ] && ! until_n 20 deep_works "$before"; then why="the agent did not start: $(pill_text)"; fi
  if [ -z "$why" ]; then deep_quits unlimited; fi
  report deep_draft_quit_ends_the_run "$why"
}
# deep_quits <days> [folder]: HyperMe quits by Restart HyperMe, which it offers once Privacy keeps chats
# for <days>, while a Claude Code runs, and starts again. Sets the caller's `why` when that lived on, or the
# folder did.
deep_quits() {
  keep_keychain deep
  open_home home
  until_n 10 privacy_selects
  js home "const s = document.querySelectorAll('#privacy select')[1]; s.value = '$1';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  if ! until_n 10 banner; then
    why="no Restart HyperMe after a setting was saved"
  elif deep_quiet; then
    why="the agent ended before HyperMe did"
  else
    js home "document.querySelector('#banner button.main').click(); return true" > /dev/null
    if ! until_n 15 gone; then
      why="still running 15 s after Restart HyperMe"
    else
      wait "$pid"
      pid=""
      session=""
      # shellcheck disable=SC2034 # read by start_app (scripts/rig-e2e.sh)
      started=""
      deep_quiet || why="the agent outlived HyperMe"
      if [ -n "${2:-}" ] && [ -e "$2" ]; then why="${why:-its folder outlived HyperMe: $2}"; fi
      # The tests after this one run in whichever start is there.
      start_app deep || why="${why:-HyperMe did not start again}"
    fi
  fi
}

# AC-50f: HyperMe dies during a run and leaves the agent alive; the next launch ends it.
deep_draft_leftover_ends_at_launch() {
  local why
  why=$(deep_running)
  if [ -z "$why" ]; then
    keep_keychain deep
    kill -9 "$pid"
    wait "$pid" 2> /dev/null
    pid=""
    session=""
    # shellcheck disable=SC2034 # read by start_app (scripts/rig-e2e.sh)
    started=""
    if deep_quiet; then why="the agent ended with HyperMe, so nothing was left to end"; fi
    start_app deep || why="${why:-HyperMe did not start again}"
    until_n 10 deep_quiet || why="${why:-the agent is still running 10 s after the launch}"
  fi
  report deep_draft_leftover_ends_at_launch "$why"
}

# --- #1429: the one rebuild of an old file, which nothing waits for ------------------------------
#
# The `rebuild` start: its first launch makes the stores; the run then makes them old ones, the to-dos'
# of real size, with removed to-dos and dictionary words still in their files (old_stores_seeded,
# start_app), and starts the app again. The rebuild comes a minute after the start and holds both
# stores for REBUILD_HOLD_S more (hyperme-platform, `hold_for_the_rig`). A dictation is pressed in that
# time, and then the removed words must go from both files.
REBUILD_HOLD_S=40
# How long before the stores were free the dictation must have been done: less, and it may have waited.
REBUILD_MARGIN_S=5
# rebuild_hold_ms_of <start>: how long that start's app holds the rebuild; empty for no hold.
rebuild_hold_ms_of() { case "$1" in rebuild | rebuildmorning) echo $((REBUILD_HOLD_S * 1000)) ;; esac; }
to_dos_store_open() { [ "$(sqlite3 "$data_dir/hyperme.sqlite3" "SELECT count(*) FROM task" 2> /dev/null)" = 0 ]; }
# old_stores_seeded <the rig's data folder>, with the app stopped: 10,000 invented finished to-dos
# stay and 10,000 are removed as HyperMe did before #1429, and so are 2,000 words of the dictionary:
# many, since the app may write over a free page or two by itself. Fails when either file has none of
# the removed words.
old_stores_seeded() {
  sqlite3 "$1/hyperme.sqlite3" ".timeout 5000" "
    PRAGMA application_id = 0;
    PRAGMA secure_delete = OFF;
    BEGIN;
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20000)
    INSERT INTO task (title, notes, status, created_at, finished_at, arrived_day)
    SELECT iif(i % 2, 'kept', 'deleted') || ' errand ' || i, printf('%.*c', 300, 'x'), 'done', i, i,
           '2026-11-25' FROM n;
    COMMIT;
    DELETE FROM task WHERE title LIKE 'deleted errand %';" > /dev/null || return 1
  sqlite3 "$1/dictionary.sqlite" ".timeout 5000" "
    PRAGMA application_id = 0;
    PRAGMA secure_delete = OFF;
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
    INSERT INTO entry (written, position, source, created_ms) SELECT 'deleted errand ' || i, i, 'manual', i FROM n;
    DELETE FROM entry;" > /dev/null || return 1
  [ "$(words_left "$1")" = "$OLD_STORES" ]
}
OLD_STORES="hyperme.sqlite3 dictionary.sqlite"
# words_left <data folder>: which of the two stores still have a removed word in their files. Read as
# bytes, never through SQLite: a reader would put the rebuild off. Counted, not `grep -q`, which would
# end `cat` early and fail the pipe under pipefail.
words_left() {
  local store left=""
  for store in $OLD_STORES; do
    if [ "$(cat "$1/$store"* 2> /dev/null | LC_ALL=C grep -ac 'deleted errand')" -gt 0 ]; then left="$left $store"; fi
  done
  echo "${left# }"
}
a_store_is_rebuilt() { [ "$(words_left "${data_dir:-$work/data}")" != "$OLD_STORES" ]; }
both_stores_are_rebuilt() { [ -z "$(words_left "${data_dir:-$work/data}")" ]; }
rebuild_dictated() { [ "$(newest_done_text)" = "$reply" ]; }
# rebuild_verdict <s: pressed> <s: dictated> <s: the words gone from the first store> <to-dos left>:
# the dictation was pressed while the stores were held, and done well before either was free.
rebuild_verdict() {
  if [ $(($3 - $1)) -ge "$REBUILD_HOLD_S" ]; then
    echo "the press came before the rebuild ($1, the words gone at $3): it proves nothing"
  elif [ $(($3 - $2)) -lt "$REBUILD_MARGIN_S" ]; then
    echo "the dictation was done at $2, not well before the rebuild's end at $3"
  elif [ "$4" != 10000 ]; then
    echo "$4 to-dos after the rebuild, not 10000"
  fi
}
a_dictation_does_not_wait_for_the_rebuild() {
  local why="" pressed done_at=0 gone
  if a_store_is_rebuilt; then
    why="the app answered only after a rebuild: its start waited"
  else
    # The store was opened before the driver answered, so its minute is over 60 s from now.
    sleep 65
    pressed=$(date +%s)
    if ! press; then
      why="the rig sent no press"
    else
      if until_n 30 rebuild_dictated; then done_at=$(date +%s); fi
      if [ "$done_at" = 0 ]; then
        why="no dictation in 30 s: '$(newest_done_text)'"
      elif ! until_n 60 a_store_is_rebuilt; then
        why="the deleted words are still in both files"
      else
        gone=$(date +%s)
        say "#   dictated $((done_at - pressed)) s after the press, the words gone after $((gone - pressed)) s"
        if until_n 30 both_stores_are_rebuilt; then
          why=$(rebuild_verdict "$pressed" "$done_at" "$gone" \
            "$(sqlite3 "${data_dir:-$work/data}/hyperme.sqlite3" "SELECT count(*) FROM task WHERE title LIKE 'kept%'")")
        else
          why="the deleted words are still in $(words_left "${data_dir:-$work/data}")"
        fi
      fi
    fi
  fi
  report a_dictation_does_not_wait_for_the_rebuild "$why"
}
# The same dictation with the morning card of a workday on the screen (the `rebuildmorning` start). From
# that card's hour on, each change of the panel reads the to-dos' store, and a card that gives its place
# to a dictation has the mark on Hyper read it too: those reads, waiting for the rebuild, can keep the
# dictation waiting (store_wait_tests.rs). It fits run 52231540011, the first one made on a workday past
# 6:00, whose cause was not proven. The app's clock goes to the next workday's 8:00, so the card is there
# whatever the hour, and red without it. The rebuild keeps its own minute, which that clock does not move.
a_dictation_after_the_morning_card_does_not_wait_for_the_rebuild() {
  local t=a_dictation_after_the_morning_card_does_not_wait_for_the_rebuild
  local why="" day ready pressed done_at=0 gone
  ready=$(date +%s)
  clear_pill
  # The card puts itself away after 60 s, and the key is pressed 65 s from here: it comes up halfway, while
  # the stores are still free.
  sleep 30
  day=$(next_workday "$(alert_now)" 08:00)
  if a_store_is_rebuilt; then
    why="the app answered only after a rebuild: its start waited"
  elif ! alert_go "${day:-0}"; then
    why="the clock did not move to the next workday"
  elif ! morning_comes "$(date -r "$day" +%F)" || ! until_n 5 morning_up; then
    why="no morning card at 8:00 of the next workday: $(pill_text)"
  else
    # As above: the store's minute is over 60 s from the driver's first answer.
    sleep $((ready + 65 - $(date +%s)))
    if ! morning_up; then
      why="the morning card was gone before the key was pressed: $(pill_text)"
    elif a_store_is_rebuilt; then
      why="the rebuild was over before the key was pressed: it proves nothing"
    else
      say "#   the morning card is up, and the key is pressed"
      pressed=$(date +%s)
      if ! press; then
        why="the rig sent no press"
      else
        if until_n 30 rebuild_dictated; then done_at=$(date +%s); fi
        if [ "$done_at" = 0 ]; then
          why="no dictation in 30 s: '$(newest_done_text)'"
        elif ! until_n 60 a_store_is_rebuilt; then
          why="the deleted words are still in both files"
        else
          gone=$(date +%s)
          say "#   dictated $((done_at - pressed)) s after the press, the words gone after $((gone - pressed)) s"
          if until_n 30 both_stores_are_rebuilt; then
            why=$(rebuild_verdict "$pressed" "$done_at" "$gone" \
              "$(task_db "SELECT count(*) FROM task WHERE title LIKE 'kept%'")")
          else
            why="the deleted words are still in $(words_left "${data_dir:-$work/data}")"
          fi
        fi
      fi
    fi
  fi
  clear_pill
  report "$t" "$why"
}

# --- #1333: History with history off, a page at a time -------------------------------------------
#
# The `historyoff` start: its first launch writes the config and makes the store; the run then
# turns history off, seeds FAILED_SEEDED failed dictations with audio and starts the app again
# (history_off_seeded, start_app), since the app reads the setting once, at its start.
FAILED_SEEDED=120
history_store_open() { [ "$(sql 'SELECT count(*) FROM dictations')" = 0 ]; }
# history_off_config <config>: `enabled = false` in [history] and nowhere else; fails when the
# section has no such line.
history_off_config() {
  awk '
    /^\[/ { on = ($0 == "[history]") }
    on && /^enabled = / { print "enabled = false"; done = 1; next }
    { print }
    END { exit !done }' "$1" > "$1.new" && mv "$1.new" "$1"
}
# history_off_seeded <data folder>, with the app stopped: each failed in the last hour (one a day
# old is deleted at the start), 15 s apart, dictation 1 the oldest.
history_off_seeded() {
  local id now
  now=$(($(date +%s) * 1000))
  history_off_config "$1/config.toml" || return 1
  for id in $(seq 1 "$FAILED_SEEDED"); do
    head -c 3244 /dev/zero > "$1/history/audio/$id.wav" || return 1
  done
  sqlite3 "$1/history/history.sqlite3" ".timeout 5000" "
    WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM n WHERE id < $FAILED_SEEDED)
    INSERT INTO dictations (id, started_ms, finished_ms, app, state, message, audio_bytes)
    SELECT id, $now - ($FAILED_SEEDED - id) * 15000, $now - ($FAILED_SEEDED - id) * 15000,
           'Notes', 'failed', 'The connection dropped.', 3244 FROM n"
}
history_row() { [ "$(js home "return !!document.querySelector('#page-history .row[data-id=\"$1\"]')")" = true ]; }
history_more() { js home "return document.querySelector('#more')?.textContent ?? null" | jq -r '. // "nothing"'; }
# Scrolls to the end of what is loaded; true once the oldest dictation is listed.
history_end() {
  js home "const m = document.querySelector('main'); m.scrollTop = m.scrollHeight; return true" > /dev/null
  history_row 1
}
# The list's height, which holds every row loaded, drawn or not.
history_height() { js home "return Math.round(document.querySelector('#list')?.offsetHeight ?? 0)"; }
# Deletes the newest dictation as its keys do: ↓ selects it, ⌘⌫ asks, ↵ confirms.
history_delete_newest() {
  js home "for (const [key, metaKey] of [['ArrowDown', false], ['Backspace', true], ['Enter', false]])
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key, metaKey, bubbles: true, cancelable: true })); return true" > /dev/null
}
history_deleted() {
  [ "$(sql "SELECT count(*) FROM dictations WHERE id = $FAILED_SEEDED")" = 0 ] && ! history_row "$FAILED_SEEDED"
}
# history_grew <height>: the list is half as tall again as it was, so another page is in it; fails
# when the first height was not read.
history_grew() { [ "$1" -gt 0 ] 2> /dev/null && [ "$(history_height)" -ge $(($1 * 3 / 2)) ] 2> /dev/null; }
# history_pages_verdict <the line under the first page> <the line under the last>: says each fault.
history_pages_verdict() {
  local bad=0
  if [ "$1" != "Scroll for more" ]; then echo "under the first page it says '$1', not 'Scroll for more': all $FAILED_SEEDED were listed at once"; bad=1; fi
  if [ -n "$2" ]; then echo "under the last page it says '$2', not nothing"; bad=1; fi
  return "$bad"
}
history_off_loads_in_pages() {
  local t=history_off_loads_in_pages why="" first last tall
  open_home history
  if ! until_n 15 history_row "$FAILED_SEEDED"; then
    why="the newest failed dictation is not listed: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
  elif [ "$(js home "return !!document.querySelector('#off')")" != true ]; then
    why="History does not say that history is off"
  else
    first=$(history_more)
    shot home history-off
    tall=$(history_height)
    history_delete_newest
    # Before any scroll: a delete that leaves less than a page loads the next one by itself.
    if ! until_n 10 history_deleted; then
      why="the newest failed dictation was not deleted: $(sql 'SELECT count(*) FROM dictations') in the store"
    elif [ "$first" = "Scroll for more" ] && ! until_n 10 history_grew "$tall"; then
      why="a delete that left less than a page loaded no other: the list is $(history_height) tall, $tall before it"
    elif ! until_n 15 history_end; then
      why="under the first page: '$first'; scrolled to the end, the oldest of $FAILED_SEEDED is not listed; under the list: '$(history_more)'"
    else
      last=$(history_more)
      why=$(history_pages_verdict "$first" "$last")
    fi
  fi
  gone_home
  report "$t" "$why"
}

# ---- Meetings (spec 1293), in a start of their own (`meetings`) ----
#
# The call, the two voices, the streams and the recognizer are the rig's (rig/meeting.rs in the
# app); what is recorded, kept, read, sent, shown and deleted is the app's. No route gives a yes: it
# is the button of the card, in the pill's page, that is pressed; Stop, Delete and the rest are
# pressed too. The recognizer gives a phrase's words only where its sound is in the file it reads,
# so words that must be gone are looked for by what was read of them.

# Invented. No apostrophe: the notes go into the scenario between them.
MEET_THEM="The orange boat leaves on Monday"
MEET_ME="I will bring the paper maps"
MEET_AFTER="Nobody told the lighthouse keeper"
MEET_AFTER_ME="Now I can say it was a dull call"
MEET_ME_LATER="The kettle belongs to my neighbour"
MEET_BEFORE="The harbour cat is asleep"
# Said in live_text_is_not_stored alone, as MEET_ME_LATER is: MEET_LIVE_PARTS has them.
MEET_LIVE="The pigeon sleeps upstairs"
# What the recognizer knows from the start (rig-e2e.sh, `meeting_phrases`), so also after a crash.
MEET_KEPT="The ferry sails before breakfast"
MEET_HELD="The baker keeps a parrot upstairs"
MEET_HELD_ME="My umbrella has a hole in it"
MEET_DICTATED="Write to the baker about the bread"
MEET_DELETED="The blue kettle is broken again"
MEET_DECISION="Sail out at the start of the week"
MEET_OPEN="Carry the maps on board"
# shellcheck disable=SC2034 # rig-e2e.sh puts it in the scenario
MEET_NOTES='{"title":"Boat trip","summary":[],"decisions":[{"what":"'$MEET_DECISION'","quote":"'$MEET_THEM'","at":"00:01"}],"open":[{"what":"'$MEET_OPEN'","owner":"Me","due":null,"due_said":null,"quote":"'$MEET_ME'","at":"00:03"}]}'
MEET_MODEL=rig-meeting_notes
# Words that make a request more than the service of the notes takes (rig-e2e.sh, `too_long`).
MEET_LONG="The attic ladder does not fit in the van"
# Notes with one quote as it was said and one that nobody said.
MEET_HALF="I will buy a new rope for the sails"
MEET_HALF_DONE="Get the rope"
MEET_HALF_LOST="Paint the mast"
# shellcheck disable=SC2034 # rig-e2e.sh puts it in the scenario
MEET_HALF_NOTES='{"title":"Repairs","summary":[],"decisions":[],"open":[{"what":"'$MEET_HALF_DONE'","owner":"Me","due":null,"due_said":null,"quote":"'$MEET_HALF'","at":"00:01"},{"what":"'$MEET_HALF_LOST'","owner":"Me","due":null,"due_said":null,"quote":"the mast wants paint","at":"00:01"}]}'

# meet <route> [words]: prints what the route answers. One that did not answer 200 did not happen, and
# then "nothing came of it" proves nothing: it is written down, and meet_report fails the test.
meet() {
  local got
  got=$(curl -s --max-time 10 -X POST --data-binary "${2:-}" -w '\n%{http_code}' "$(rig_url "/rig/meeting/$1")")
  if [ "${got##*$'\n'}" != 200 ]; then
    echo "$1 answered ${got//$'\n'/ }" >> "$work/meet.refused"
    return 1
  fi
  printf '%s\n' "${got%$'\n'*}"
}
meet_is() { rig_get /rig/meeting | jq -e "$1" > /dev/null 2>&1; } # <jq condition>
meet_now() { rig_get /rig/meeting | jq -r "$1 // empty" 2> /dev/null; } # <jq path>
# meet_says <me|them> <words>: that side says them, which takes a second.
meet_says() { meet "say/$1" "$2" > /dev/null; sleep 2; }
# meet_card: what "Transcribe?" says in the pill's page; empty with no such card. One that came by
# itself says of the call first.
meet_card() {
  js pill "const c = document.querySelector('#card');
    return c && !c.hidden && c.querySelector('h1')?.textContent.trim().endsWith('Transcribe?') ? c.innerText : ''" \
    | jq -r 'strings' 2> /dev/null
}
meet_card_up() { [ -n "$(meet_card)" ]; }
# Said by the page, so one that does not answer is not a card that went.
meet_card_gone() {
  [ "$(js pill "const c = document.querySelector('#card');
    return !c || c.hidden || !c.querySelector('h1')?.textContent.trim().endsWith('Transcribe?')")" = true ] \
    && meet_is '.card != "Transcribe"'
}
# meet_answer <Transcribe|Close>: that button of the card, pressed. Its key is no part of its words.
# No press counts in the card's first 500 ms.
meet_answer() {
  meet_card_up && sleep 1 && [ "$(js pill "const t = $(jq -n --arg t "$1" '$t'); const b = [...document.querySelectorAll('#card .keys button')].find(b =>
      [...b.childNodes].filter(n => n.nodeType === 3).map(n => n.data).join('').trim() === t);
    if (b) b.click(); return !!b")" = true ]
}
# meet_ask: "Start meeting" as the menu's event gives it (a_whole_meeting presses the menu itself),
# and its card.
meet_ask() { meet start > /dev/null && until_n 10 meet_card_up; }
meet_recording() { meet_is '.recording and .open and .state == "Recording"'; }
# meet_begin: a call, "Start meeting", its card and Transcribe. Prints the meeting's id once it is
# recorded.
meet_begin() {
  meet call > /dev/null
  meet_ask && meet_answer Transcribe && until_n 10 meet_recording && meet_now .meeting
}

# What macOS says of the red sign: its window by its name (MeetingSign.swift) in the window server's
# list, which is empty only when it cannot be read; its words by accessibility; its colour, as the
# icon's, by a picture of the screen.
MEET_SIGN="Meeting sign"
# Its levels, under the menus while it is red and else one above Hyper's, which nothing else of the
# app has: a list without names (macOS leaves them out for want of a permission) must not read as a
# sign that went.
MEET_SIGN_ABOVE=100
MEET_SIGN_LEVEL=20
meet_windows() { mkdir -p "$work/panel" && rw list > "$work/panel/meet-windows.tsv" 2> /dev/null && [ -s "$work/panel/meet-windows.tsv" ]; }
# meet_sign_row [?]: `number x y width height` of the sign in the list last read; fails with none on
# screen, or with `?` none that came or went as the list was read (scripts/rig-windows.swift).
meet_sign_row() {
  awk -F'\t' -v pid="$pid" -v on="${1:-1}" -v name="$MEET_SIGN" -v level="$MEET_SIGN_LEVEL" -v above="$MEET_SIGN_ABOVE" \
    '$2 == pid && $5 == on && ($10 == name || $4 == level || $4 == above) { print $1, $6, $7, $8, $9; found = 1; exit } END { exit !found }' "$work/panel/meet-windows.tsv"
}
meet_sign_up() { meet_windows && meet_sign_row > /dev/null; }
meet_sign_gone() { meet_windows && ! meet_sign_row > /dev/null && ! meet_sign_row "?" > /dev/null; }
# The pill's panel, at the size of a card (runtime.rs, place_card): on the screen, at its level.
meet_card_on_screen() {
  meet_windows && awk -F'\t' -v pid="$pid" '$2 == pid && $4 == 25 && $5 == 1 && $8 >= 300 { found = 1 } END { exit !found }' "$work/panel/meet-windows.tsv"
}
meet_sign_read() { mkdir -p "$work/panel" && [ -n "${RIG_READER:-}" ] && "$RIG_READER" tree "$pid" --window "$MEET_SIGN" > "$work/panel/sign.jsonl" 2>&1; }
# meet_sign_seconds: the time the sign says it has recorded for; nothing when it does not say so.
meet_sign_seconds() {
  meet_sign_read || return 1
  jq -r '.label // empty' "$work/panel/sign.jsonl" 2> /dev/null \
    | sed -n 's/^Recording\. \([0-9][0-9]*\):\([0-5][0-9]\).*/\1 \2/p' | awk '{ print $1 * 60 + $2; exit }'
}
meet_sign_counts() { is_number "$(meet_sign_seconds)"; }
# meet_sign_red: the sign on the screen has red in it: its border and its dot. It is a picture of
# that window alone, so it does not show whether something covers it.
meet_sign_red() {
  local reds
  meet_sign_up || return 1
  rm -f "$work/panel/meet-sign.png"
  screencapture -x -o -l "$(meet_sign_row | cut -d' ' -f1)" "$work/panel/meet-sign.png" 2> /dev/null || return 1
  reds=$(rw reds "$work/panel/meet-sign.png" 2> /dev/null)
  is_number "$reds" && [ "$reds" -ge 60 ]
}
# meet_sign_press <button>: a real click on the sign, which opens it, and one on that button.
meet_sign_button() { # <button>: its middle, `x y`
  meet_sign_read && jq -se -r --arg t "$1" '[.[] | select(.role == "AXButton" and .title == $t and (.frame | length) == 4)][0].frame
    | "\(.[0] + .[2] / 2 | floor) \(.[1] + .[3] / 2 | floor)"' "$work/panel/sign.jsonl" > "$work/panel/sign-button.txt" 2> /dev/null
}
meet_sign_press() {
  local x y
  meet_sign_open "$1" && read -r x y < "$work/panel/sign-button.txt" && real_gesture click "$x" "$y"
}
# meet_sign_open <button>: a real click on the closed sign, until it shows that button.
meet_sign_open() {
  local x y w h
  meet_sign_up && read -r _ x y w h <<< "$(meet_sign_row)" \
    && real_gesture click $((x + w / 2)) $((y + h / 2)) && until_n 5 meet_sign_button "$1"
}
# meet_sign_closed: the sign is on the screen, and its words are read without a button.
meet_sign_closed() {
  meet_sign_up && meet_sign_read && jq -se 'length > 0 and all(.[]; .role != "AXButton" or (.title // "") == "")' "$work/panel/sign.jsonl" > /dev/null 2>&1
}
# meet_sign_says <words>: the open sign has them among what it reads out as its value.
meet_sign_says() {
  meet_sign_read && jq -se --arg t "$1" 'any(.[]; (.value | strings) | contains($t))' "$work/panel/sign.jsonl" > /dev/null 2>&1
}
# meet_icon <name>: the menu-bar icon as the screen shows it now, in <work>/panel/<name>.png.
meet_icon() {
  local at
  mkdir -p "$work/panel"
  rm -f "$work/panel/$1.png"
  tray_read && at=$(jq -se -r '[.[] | select(.role == "AXMenuBarItem" and (.frame | length) == 4)][0].frame
    | map(floor | tostring) | join(",")' "$work/panel/tray.jsonl" 2> /dev/null) \
    && screencapture -x -R"$at" "$work/panel/$1.png" 2> /dev/null && [ -s "$work/panel/$1.png" ]
}
# meet_icon_red <before>: there is more red where the icon is than in the picture <before>.
meet_icon_red() {
  local was now
  meet_icon icon-now || return 1
  was=$(rw reds "$work/panel/$1.png" 2> /dev/null)
  now=$(rw reds "$work/panel/icon-now.png" 2> /dev/null)
  is_number "$was" && is_number "$now" && [ "$now" -ge $((was + 30)) ]
}
# meet_icon_as <before>: the same picture, but for 2 pixels in 100.
meet_icon_as() {
  local said differing pixels
  meet_icon icon-now && read -r said differing pixels <<< "$(rw compare "$work/panel/icon-now.png" "$work/panel/$1.png" 2> /dev/null)"
  [ "${said:-}" = diff ] && is_number "$differing" && is_number "$pixels" && [ "$pixels" -gt 0 ] && [ $((differing * 50)) -le "$pixels" ]
}
# meet_closed: nothing records and no stream is open, and it was the app that closed them: the
# streams' own deadline, 5 s, never had to since this test began (meet_report leaves the count).
meet_closed() {
  local before
  before=$(cat "$work/meet.expired" 2> /dev/null)
  meet_is ".open == false and .recording == false and .meeting == null and .expired == ${before:-0}"
}
# meet_page <id>: Home shows the page of that meeting; with no id, the list.
meet_page() {
  local hash="meetings${1:+/$1}" there='#page-meetings'
  if [ -n "${1:-}" ]; then there='#page-meeting header'; fi
  [ "$(js home "if (location.hash !== '#$hash') location.hash = '$hash'; return !!document.querySelector('$there')")" = true ]
}
meet_open() { { home_is_open || open_home home; } && until_n 15 meet_page "${1:-}"; }
# meet_press <selector> <label>: presses the button there with those words, or those and a name
# ("Make notes with …").
meet_press() {
  [ "$(js home "const t = $(jq -n --arg t "$2" '$t');
    const b = [...document.querySelectorAll('$1 button')].find(b => !b.disabled
      && (b.textContent.trim() === t || b.textContent.trim().startsWith(t + ' with ')));
    if (b) b.click(); return !!b")" = true ]
}
# meet_text: what the page shows as said, one "<who>: <words>" a line.
meet_text() {
  js home "return [...document.querySelectorAll('#turns li')].map(li =>
    li.querySelector('.who').textContent.trim() + ': ' + li.querySelector('.words').textContent.trim())" \
    | jq -r '.[]?' 2> /dev/null
}
# meet_live: what live text shows on the page, in the same form.
meet_live() {
  js home "return [...document.querySelectorAll('#live li')].map(li =>
    li.querySelector('.who').textContent.trim() + ': ' + li.querySelector('.words').textContent.trim())" \
    | jq -r '.[]?' 2> /dev/null
}
meet_live_is() { [ "$(meet_live)" = "$1" ]; }
meet_live_has() { meet_live | grep -qF -e "$1"; }
meet_text_is() { [ "$(meet_text)" = "$1" ]; }
meet_listed() { [ "$(js home "return !!document.querySelector('.meeting[data-id=\"$1\"]')")" = true ]; } # <id>
meet_listed_as() { # <id> <what its line says>
  [ "$(js home "return !!document.querySelector('.meeting[data-id=\"$1\"]')?.innerText.includes('$2')")" = true ]
}
meet_unlisted() { [ "$(js home "return !!document.querySelector('#page-meetings h1') && !document.querySelector('.meeting[data-id=\"$1\"]')")" = true ]; }
# meet_stop <id>: Stop, pressed on its page; ends when no stream is open.
meet_stop() { meet_open "$1" && until_n 10 meet_press '#recording' Stop && until_n 10 meet_closed; }
meet_step() { task_db "SELECT state FROM meeting_step WHERE meeting = '$1' AND step = '$2'"; } # <id> <step>
meet_folder() { echo "${data_dir:-$work/data}/meetings/${1:-}"; }
# meet_files [id]: how many files of sound there are; empty when there is no folder for them.
meet_files() { [ -d "$(meet_folder)" ] && find "$(meet_folder "${1:-}")" -type f 2> /dev/null | grep -c .; }
# meet_bytes <id>: the size of its sound.
meet_bytes() { find "$(meet_folder "$1")" -type f -exec cat {} + 2> /dev/null | wc -c | tr -d ' '; }
# What the stand-ins received: requests to any model, sessions of speech, and requests whose body
# holds these words. Empty when it cannot be read, which no number equals.
meet_requests() { rig_get /rig/requests | jq -er 'map(.) | add // 0' 2> /dev/null; }
meet_requests_are() { [ "$(meet_requests)" = "$1" ]; }
meet_speech() { rig_get /rig/speech-starts | jq -er length 2> /dev/null; }
meet_sent() { rig_get /rig/said | jq -er --arg w "$1" '[.[][][] | select(contains($w))] | length' 2> /dev/null; }
# meet_traffic: all of it in one line, to see that nothing went out in between.
meet_traffic() { echo "$(meet_requests) requests, $(meet_speech) speech sessions"; }
meet_quiet() { # <the line before>
  is_number "$(meet_requests)" && is_number "$(meet_speech)" && [ "$(meet_traffic)" = "$1" ]
}
# meet_in_files <words> [grep options]: the files of the run that hold them: its data, its logs and
# what it printed.
meet_in_files() {
  local words=$1 data="${data_dir:-$work/data}"
  shift
  grep -rlaiF "$@" -e "$words" "$data" "${data%/data}/logs" "$work/app.out" 2> /dev/null
}
# meet_report <test> <why>: the verdict, red too when a route was refused; then the start is left as
# the next test expects it.
meet_report() {
  local id why=$2
  meet starts/now > /dev/null
  meet reader/well > /dev/null
  meet sign/shows > /dev/null
  meet icon/shows > /dev/null
  if [ -s "$work/meet.refused" ]; then why="${why:+$why; }a route was refused: $(head -1 "$work/meet.refused")"; fi
  rm -f "$work/meet.refused"
  clear_pill
  until_n 3 meet_is '.card != "Transcribe"'
  id=$(meet_now .meeting)
  if [ -n "$id" ]; then
    invoke meet_end meetings_stop "{\"id\":\"$id\",\"asks\":false}"
    until_n 10 meet_closed
  fi
  # What still reads would be counted in the next test.
  until_n 15 meet_steps_over
  # So that one stall of the Mac is this test's fault only.
  meet_now .expired > "$work/meet.expired"
  gone_home
  report "$1" "$why"
}
meet_steps_over() { [ "$(task_db "SELECT count(*) FROM meeting_step WHERE state IN ('waiting', 'running')")" = 0 ]; }

# meet_untouched <streams asked for> <meetings>: no stream is open, none was asked for since, and
# there is no other meeting and no sound. Says the fault.
meet_untouched() {
  meet_is ".open == false and .recording == false and .asked == $1" \
    || { echo "a stream was asked for: $(rig_get /rig/meeting)"; return 1; }
  [ "$(task_db 'SELECT count(*) FROM meeting')" = "$2" ] \
    || { echo "there are $(task_db 'SELECT count(*) FROM meeting') meetings, not $2"; return 1; }
}
# meet_copies <serial>: what Copy message answers: true only for the number of the card that is up.
meet_copies() { invoke meet_copy meetings_copy_message "{\"serial\":$1}"; answer meet_copy; }
# AC-2 (R-1, R-4): a card on the screen, one that goes by itself and a yes that comes after it, by
# the button's own command, open nothing and leave nothing; the yes opens both sides; after the end,
# another card opens nothing either. The first test of its start: it counts from none.
# AC-11 (R-20): Copy message leaves its text on the clipboard, which is put back after.
meeting_needs_a_yes() {
  local was
  was=$(clip)
  meet_report meeting_needs_a_yes "$(meeting_needs_a_yes_fault)"
  printf '%s' "$was" | pbcopy
}
meeting_needs_a_yes_fault() {
  local id serial
  meet_untouched 0 0 || return
  meet call > /dev/null
  meet_ask || { echo "no card is up: $(rig_get /rig/meeting)"; return; }
  serial=$(meet_now .serial)
  is_number "$serial" || { echo "the card has no number to answer it by"; return; }
  meet_says them "$MEET_THEM"
  printf 'rig clipboard' | pbcopy
  if [ "$(meet_copies "$serial")" != '{"ok":true}' ]; then echo "$serial is not the number of the card"; return; fi
  case "$(clip)" in *"con HyperMe "* | *"with HyperMe "*) ;; *) echo "Copy message left '$(clip)' on the clipboard"; return ;; esac
  meet_untouched 0 0 || { echo "with the card up"; return; }
  if [ "$(meet_files)" != 0 ]; then echo "there is sound on the disk with no yes"; return; fi
  until_n 25 meet_card_gone || { echo "the card stays with no answer"; return; }
  # The same number, which now is nobody's.
  if [ "$(meet_copies "$serial")" != '{"ok":false}' ]; then echo "the card that went still answers to $serial"; return; fi
  invoke meet_late meetings_transcribe "{\"serial\":$serial}"
  if [ "$(answer meet_late)" != '{"ok":null}' ]; then echo "the late yes answered $(answer meet_late)"; return; fi
  sleep 2
  meet_untouched 0 0 || { echo "after a yes to a card that had gone"; return; }
  if [ "$(meet_files)" != 0 ]; then echo "there is sound on the disk before any yes"; return; fi
  meet_open || { echo "Meetings does not open"; return; }
  until_n 10 page_has home "No meetings yet." || { echo "the list is not empty"; return; }

  id=$(meet_begin)
  if [ -z "$id" ]; then echo "the yes began nothing: $(rig_get /rig/meeting)"; return; fi
  meet_is '.asked == 2' || { echo "a yes did not ask for two streams: $(rig_get /rig/meeting)"; return; }
  until_n 10 meet_listed "$id" || { echo "the list does not show the meeting"; return; }
  until_n 10 meet_listed_as "$id" Recording || { echo "the list does not say that it records"; return; }
  if ! meet_stop "$id"; then echo "Stop did not close the streams: $(rig_get /rig/meeting)"; return; fi
  meet_ask || { echo "no card after the first meeting"; return; }
  sleep 3
  meet_untouched 2 1 || echo "with the next card up"
}

# AC-16 (R-25, R-26): with no language model the sound waits and the page says so; when the
# recognizer fails the page says so and offers it again; pressed, that step alone runs, and the page
# shows what each side said.
meeting_is_read_after() { meet_report meeting_is_read_after "$(meeting_is_read_after_fault)"; }
meeting_is_read_after_fault() {
  local id before traffic sound
  traffic=$(meet_traffic)
  before=$(meet_now .readings)
  is_number "$before" || { echo "the recognizer cannot be read"; return; }
  meet reader/no-model > /dev/null
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }
  until_n 15 page_has home "The recognizer on this Mac was not ready" \
    || { echo "the page does not say that the recognizer was not ready"; return; }
  sound=$(meet_bytes "$id")
  if [ "$(meet_now .readings)" != "$before" ] || [ "$(meet_step "$id" read)" != waiting ]; then
    echo "it was read with no model: $(meet_step "$id" read)"
    return
  fi
  meet reader/fails > /dev/null
  until_n 10 meet_press '#not-read' "Read it now" || { echo "no Read it now"; return; }
  until_n 15 page_has home "The sound could not be read." || { echo "the page does not say that reading failed"; return; }
  if [ "$(meet_step "$id" read)" != failed ]; then echo "the step is '$(meet_step "$id" read)', not failed"; return; fi
  if [ -n "$(meet_text)" ]; then echo "a failed reading left text: $(meet_text)"; return; fi
  meet reader/well > /dev/null
  until_n 10 meet_press '#not-read' "Try again" || { echo "no Try again"; return; }
  if ! until_n 15 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME"; then
    echo "the page shows as said: '$(meet_text)'"
    return
  fi
  if [ "$(meet_step "$id" read)" != "done" ]; then echo "the step is '$(meet_step "$id" read)', not done"; return; fi
  if [ "$(meet_bytes "$id")" != "$sound" ] || [ "$sound" -le 88 ]; then echo "the sound changed: $sound, then $(meet_bytes "$id") bytes"; return; fi
  meet_quiet "$traffic" || echo "reading sent something: $traffic, then $(meet_traffic)"
}

# AC-20: recording and reading a meeting send nothing at all. Make notes, once pressed, sends the
# text to the notes' model and to nobody else, with no sound in it, and the page shows the notes.
# That no packet goes beyond the stand-ins is the end check of the half: nothing_forbidden's.
meeting_sound_never_leaves() { meet_report meeting_sound_never_leaves "$(meeting_sound_never_leaves_fault)"; }
meeting_sound_never_leaves_fault() {
  local id traffic asked speech bodies body words
  traffic=$(meet_traffic)
  asked=$(meet_requests)
  speech=$(meet_speech)
  bodies=$(meet_sent "$MEET_THEM")
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  meet_quiet "$traffic" || { echo "recording sent something: $traffic, then $(meet_traffic)"; return; }
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }
  until_n 15 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME" || { echo "it was not read: '$(meet_text)'"; return; }
  sleep 3
  meet_quiet "$traffic" || { echo "reading sent something: $traffic, then $(meet_traffic)"; return; }

  until_n 10 meet_press '.make-notes' "Make notes" || { echo "no Make notes"; return; }
  for words in "$MEET_DECISION" "$MEET_OPEN"; do
    until_n 20 page_has home "$words" || { echo "the notes on the page do not say '$words'"; return; }
  done
  shot home meeting-notes > /dev/null
  if [ "$(meet_requests)" != $((asked + 1)) ] || [ "$(meet_speech)" != "$speech" ]; then
    echo "Make notes was not one request: $traffic, then $(meet_traffic)"
    return
  fi
  if [ "$(meet_sent "$MEET_THEM")" != $((bodies + 1)) ]; then echo "the text is in $(meet_sent "$MEET_THEM") requests, $bodies before"; return; fi
  body=$(rig_get /rig/said | jq -r --arg m "$MEET_MODEL" '[.[][$m] // [] | .[]] | last // empty' 2> /dev/null)
  for words in "$MEET_THEM" "$MEET_ME"; do
    case $body in *"$words"*) ;; *) echo "the notes' model did not get '$words'"; return ;; esac
  done
  # 200 letters with no space between them are no text: sound as base64 has thousands.
  if [ "${#body}" -gt 30000 ] || printf '%s' "$body" | grep -qE '[A-Za-z0-9+/]{200}|wav'; then
    echo "the request holds more than text (${#body} characters)"
  fi
}

# #1618: another service that a task uses has its own button beside that of the notes, and each press
# sends only to the one it names. rig-other is there from the first config; the tests choose it for
# Voice commands, as Settings does.
# Their names on the buttons, with the host, since neither is in the catalogue HyperMe ships.
MEET_FIRST="Rig cleanup (127.0.0.1)"
MEET_OTHER="Rig other (127.0.0.1)"
meet_commands_on() { # <provider> <model>
  invoke meet_commands commands_model_set "{\"provider\":\"$1\",\"model\":\"$2\",\"level\":null}"
  [ "$(answer meet_commands)" = '{"ok":null}' ]
}
# meet_got <provider> <words>: how many requests with these words that stand-in received, by its port.
meet_got() {
  local port
  port=$(sed -n "/^\[providers\.$1\]\$/,/^\[\[/s|^endpoint = \"http://127.0.0.1:\([0-9]*\)/v1\"\$|\1|p" "${data_dir:-$work/data}/config.toml")
  is_number "$port" || return 1
  rig_get /rig/said | jq -er --arg p "$port" --arg w "$2" '[.[$p] // {} | .[][] | select(contains($w))] | length' 2> /dev/null
}
meet_buttons() { js home "return [...document.querySelectorAll('.make-notes button')].map(b => b.textContent.trim()).join(', ')" | jq -r .; }
meet_buttons_are() { [ "$(meet_buttons)" = "$1" ]; }
meet_cleanup() { # <off|cloud|this-mac>: who may read the text of the meetings that begin from now.
  invoke meet_cleanup settings_set '{"section":"meetings","key":"cleanup","value":"'"$1"'"}'
  [ "$(answer meet_cleanup)" = '{"ok":null}' ]
}
meet_two_services() { # <test>
  local why
  if meet_commands_on rig-other rig-other; then why=$("$1_fault"); else why="the second service was not chosen: $(answer meet_commands)"; fi
  meet_commands_on rig-cleanup rig-commands || why="${why:-the voice commands could not be put back}"
  meet_cleanup off || why="${why:-the notes could not be put back}"
  meet_report "$1" "$why"
}
# AC-3, AC-4: the first service says that the text is too long. The page says it in plain words, also
# after it is left and opened again, keeps the text and does not offer that service again; the other
# one makes the notes.
notes_too_long_for_a_service() { meet_two_services notes_too_long_for_a_service; }
notes_too_long_for_a_service_fault() {
  local id text first other says="This call is more than Rig cleanup takes in one request. Its text is kept."
  first=$(meet_got rig-cleanup "$MEET_LONG")
  other=$(meet_got rig-other "$MEET_LONG")
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  meet_says them "$MEET_LONG"
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }
  text="Others: $MEET_THEM"$'\n'"Me: $MEET_ME"$'\n'"Others: $MEET_LONG"
  until_n 15 meet_text_is "$text" || { echo "it was not read: '$(meet_text)'"; return; }
  until_n 10 meet_buttons_are "Make notes with $MEET_FIRST, Make notes with $MEET_OTHER" || { echo "the buttons are '$(meet_buttons)'"; return; }

  until_n 10 meet_press '.make-notes' "Make notes with $MEET_FIRST" || { echo "no button for the first service"; return; }
  until_n 20 page_has home "$says" || { echo "the page does not say that it is too long"; return; }
  if page_has home "Notes failed." || page_has home "Try again"; then echo "it reads as any other failure, or offers the same again"; return; fi
  if ! meet_open || ! meet_open "$id" || ! until_n 10 page_has home "$says"; then echo "the words are gone when the page is opened again"; return; fi
  if ! meet_text_is "$text"; then echo "the text changed: '$(meet_text)'"; return; fi
  if ! meet_buttons_are "Make notes with $MEET_OTHER"; then echo "after it the buttons are '$(meet_buttons)'"; return; fi
  if [ "$(meet_got rig-cleanup "$MEET_LONG")" != $((first + 1)) ] || [ "$(meet_got rig-other "$MEET_LONG")" != "$other" ]; then
    echo "after one press the first has $(meet_got rig-cleanup "$MEET_LONG") requests ($first before) and the other $(meet_got rig-other "$MEET_LONG") ($other before)"
    return
  fi
  shot home meeting-too-long > /dev/null

  until_n 10 meet_press '.make-notes' "Make notes with $MEET_OTHER" || { echo "no button for the other service"; return; }
  until_n 20 page_has home "$MEET_DECISION" || { echo "the other service's notes are not on the page"; return; }
  if page_has home "$says"; then echo "with the notes made it still says that it is too long"; return; fi
  if [ "$(meet_got rig-cleanup "$MEET_LONG")" != $((first + 1)) ] || [ "$(meet_got rig-other "$MEET_LONG")" != $((other + 1)) ]; then
    echo "at the end the first has $(meet_got rig-cleanup "$MEET_LONG") requests ($first before) and the other $(meet_got rig-other "$MEET_LONG") ($other before)"
    return
  fi

  # The same when the notes are made by themselves: said, and nothing goes to the other service.
  meet_cleanup cloud || { echo "Cloud was not saved: $(answer meet_cleanup)"; return; }
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no second meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_LONG"
  meet_stop "$id" || { echo "Stop did not close the second meeting's streams"; return; }
  until_n 30 page_has home "$says" || { echo "with the notes by themselves the page does not say that it is too long"; return; }
  if ! meet_buttons_are "Make notes with $MEET_OTHER"; then echo "with the notes by themselves the buttons are '$(meet_buttons)'"; return; fi
  if [ "$(meet_got rig-cleanup "$MEET_LONG")" != $((first + 2)) ] || [ "$(meet_got rig-other "$MEET_LONG")" != $((other + 1)) ]; then
    echo "with the notes by themselves the first has $(meet_got rig-cleanup "$MEET_LONG") requests ($first before) and the other $(meet_got rig-other "$MEET_LONG") ($other before)"
  fi
}
# AC-1, AC-2: the other service, pressed first, makes the notes and the service of the notes gets nothing.
another_service_makes_the_notes() { meet_two_services another_service_makes_the_notes; }
another_service_makes_the_notes_fault() {
  local id first other
  first=$(meet_got rig-cleanup "$MEET_THEM")
  other=$(meet_got rig-other "$MEET_THEM")
  id=$(meet_whole) || { echo "no whole meeting: $(rig_get /rig/meeting)"; return; }
  sleep 3
  if [ "$(meet_got rig-cleanup "$MEET_THEM")" != "$first" ] || [ "$(meet_got rig-other "$MEET_THEM")" != "$other" ]; then echo "its text was sent before any press"; return; fi
  until_n 10 meet_press '.make-notes' "Make notes with $MEET_OTHER" || { echo "the buttons are '$(meet_buttons)'"; return; }
  until_n 20 page_has home "$MEET_DECISION" || { echo "its notes are not on the page"; return; }
  if [ "$(meet_got rig-cleanup "$MEET_THEM")" != "$first" ] || [ "$(meet_got rig-other "$MEET_THEM")" != $((other + 1)) ]; then
    echo "the first has $(meet_got rig-cleanup "$MEET_THEM") requests ($first before) and the other $(meet_got rig-other "$MEET_THEM") ($other before)"
    return
  fi
  if [ "$(task_db "SELECT service FROM meeting_step WHERE meeting = '$id' AND step = 'notes'")" != rig-other ]; then echo "the store does not say who made them"; fi
}
# AC-23 (R-33): the service answers the notes and refuses the request for the quote that nobody said. The
# page shows what was checked, says that the second request failed, also when it is opened again, and
# offers to make the notes again, which asks again. Those are no better, so the first ones stay and it says so.
notes_say_that_the_second_request_failed() { meet_report notes_say_that_the_second_request_failed "$(notes_say_that_the_second_request_failed_fault)"; }
notes_say_that_the_second_request_failed_fault() {
  local id asked says="It could not get Rig cleanup to correct the quotes."
  asked=$(meet_requests)
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says me "$MEET_HALF"
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }
  until_n 15 meet_text_is "Me: $MEET_HALF" || { echo "it was not read: '$(meet_text)'"; return; }
  until_n 10 meet_press '.make-notes' "Make notes" || { echo "no Make notes"; return; }
  until_n 20 page_has home "$says" || { echo "the page does not say that the second request failed"; return; }
  if ! page_has home "$MEET_HALF_DONE" || page_has home "$MEET_HALF_LOST"; then echo "the notes are not the one line that was checked"; return; fi
  if page_has home "because the text does not hold them"; then echo "it gives the false reason"; return; fi
  if [ "$(meet_requests)" != $((asked + 2)) ]; then echo "it was not two requests: $asked, then $(meet_requests)"; return; fi
  if ! meet_open || ! meet_open "$id" || ! until_n 10 page_has home "$says"; then echo "the words are gone when the page is opened again"; return; fi
  shot home meeting-notes-unmended > /dev/null
  until_n 10 meet_press '.make-notes' "Make the notes again" || { echo "the notes cannot be made again: '$(meet_buttons)'"; return; }
  until_n 20 meet_requests_are $((asked + 4)) || { echo "the press did not ask again: $asked, then $(meet_requests)"; return; }
  until_n 10 page_has home "so the ones you had stay" || { echo "it does not say that the notes of before stay"; return; }
  if ! page_has home "$MEET_HALF_DONE" || ! page_has home "$says"; then echo "the line that was checked, or what is said of the other, is gone"; fi
}
# meet_in_rows <table> <words>: whether a row of that table of the app's store holds them.
meet_in_rows() { [ "$(task_db "SELECT * FROM \"$1\"" | grep -aciF -e "$2")" != 0 ]; }
# AC-20: what was said in that meeting, and its notes, are only in the meetings' own tables: in no
# other table of that store, trace, dictation, log, crash file, output or problem report. After meeting_sound_never_leaves,
# whose words it looks for. No crash is made here: it looks at the crash files there are.
meeting_words_not_in_traces() { meet_report meeting_words_not_in_traces "$(meeting_words_not_in_traces_fault)"; }
meeting_words_not_in_traces_fault() {
  local words kept report table tables data="${data_dir:-$work/data}"
  kept=$(task_db "SELECT (SELECT count(*) FROM meeting_turn WHERE raw IN ('$MEET_THEM', '$MEET_ME'))
    || ' ' || (SELECT count(*) FROM meeting_item WHERE text IN ('$MEET_DECISION', '$MEET_OPEN'))")
  case $kept in "" | 0* | *" 0") echo "no meeting with its text and notes is kept ($kept), so nothing can be looked for"; return ;; esac
  if [ "$(sql 'SELECT count(*) >= 0 FROM span')" != 1 ] || [ ! -d "${data%/data}/logs" ]; then
    echo "the traces or the logs cannot be read"
    return
  fi
  tables=$(task_db "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT GLOB 'meeting*'")
  if ! grep -qx task <<< "$tables" || ! meet_in_rows meeting_turn "$MEET_THEM"; then
    echo "the other tables cannot be looked at: $(tr '\n' ' ' <<< "$tables")"
    return
  fi
  invoke meet_report report_build '{"description":"","includeReports":true,"fromItem":null}'
  report=$(answer meet_report | jq -r '.ok | .text + .url' 2> /dev/null)
  if [ "${#report}" -lt 100 ]; then echo "no problem report was built: '$report'"; return; fi
  for words in "$MEET_THEM" "$MEET_ME" "$MEET_DECISION" "$MEET_OPEN"; do
    if [ -n "$(meet_in_files "$words" --exclude='hyperme.sqlite3*')" ]; then
      echo "'$words' is in $(meet_in_files "$words" --exclude='hyperme.sqlite3*' | tr '\n' ' ')"
      return
    fi
    for table in $tables; do
      if meet_in_rows "$table" "$words"; then echo "'$words' is in the table $table"; return; fi
    done
    if printf '%s' "$report" | grep -qiF -e "$words"; then echo "'$words' is in the problem report"; return; fi
  done
}

# AC-9 (R-16, 6.5): macOS has not answered yet when the meeting is stopped. Both answers come after
# that: neither stream stays, no sound of it is kept and nothing says that it records.
a_late_start_is_closed() { meet_report a_late_start_is_closed "$(a_late_start_is_closed_fault)"; }
a_late_start_is_closed_fault() {
  local id late kept
  late=$(rig_get /rig/meeting | jq -er .answered_late 2> /dev/null)
  is_number "$late" || { echo "the streams cannot be read"; return; }
  meet starts/late > /dev/null
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_stop "$id" || { echo "Stop did not end the starts that wait: $(rig_get /rig/meeting)"; return; }
  kept=$(meet_bytes "$id")
  meet starts/now > /dev/null
  meet_is ".answered_late == $((late + 2))" || { echo "the two late answers did not come: $(rig_get /rig/meeting)"; return; }
  meet_says them "$MEET_AFTER"
  meet_closed || { echo "a stream that came late stays open: $(rig_get /rig/meeting)"; return; }
  if [ "$(meet_bytes "$id")" != "$kept" ]; then echo "sound was kept after the end: $kept, then $(meet_bytes "$id") bytes"; return; fi
  if [ "$(js home "return !!document.querySelector('#page-meeting header') && !document.querySelector('#recording')")" != true ]; then
    echo "the page still says that it records"
    return
  fi
  if [ -n "$(meet_in_files "$MEET_AFTER")" ]; then echo "words said after the end are in $(meet_in_files "$MEET_AFTER")"; fi
}

# AC-6 (R-12, R-13): the call app hangs up and nobody answers. 32 seconds later no stream is open.
# What each side said after the hang-up was recorded apart, and is in no file, row, page or request;
# what was said before is on the page.
words_after_hang_up_are_gone() { meet_report words_after_hang_up_are_gone "$(words_after_hang_up_are_gone_fault)"; }
meet_held() { find "$(meet_folder "$1")" -name 'held-*' 2> /dev/null | grep -c .; } # <id>
words_after_hang_up_are_gone_fault() {
  local id end words lasted sound
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet hang-up > /dev/null
  end=$SECONDS
  until_n 3 meet_is '.state == "Closing"' || { echo "the hang-up was not seen: $(rig_get /rig/meeting)"; return; }
  until_n 5 meet_is '.card == "CallEnded"' || { echo "no card says that the call ended"; return; }
  meet_says them "$MEET_AFTER"
  meet_says me "$MEET_AFTER_ME"
  if [ "$(meet_held "$id")" -lt 1 ]; then echo "nothing was recorded apart, so nothing can be seen to go"; return; fi
  until_n 40 meet_closed
  if ! meet_closed || [ $((SECONDS - end)) -gt 33 ]; then
    echo "$((SECONDS - end)) s after the hang-up: $(rig_get /rig/meeting)"
    return
  fi
  if [ "$(meet_held "$id")" != 0 ]; then echo "what was recorded apart is still there"; return; fi
  meet_open "$id" || { echo "its page does not open"; return; }
  until_n 15 meet_text_is "Others: $MEET_THEM" || { echo "the page shows as said: '$(meet_text)'"; return; }
  if [ "$(meet_step "$id" read)" != "done" ]; then echo "it was not read"; return; fi
  # 16 000 samples of 2 bytes a second on each side, up to the end the store has; 0.2 s more at most.
  lasted=$(task_db "SELECT ended_ms - started_ms FROM meeting WHERE id = '$id'")
  sound=$(meet_bytes "$id")
  if ! is_number "$lasted" || [ "$sound" -gt $(((lasted + 200) * 64)) ]; then
    echo "there are $sound bytes of sound for $lasted ms of call"
    return
  fi
  if [ -z "$(meet_in_files "$MEET_THEM")" ]; then echo "the words that stay are found in no file, so nothing can be looked for"; return; fi
  for words in "$MEET_AFTER" "$MEET_AFTER_ME"; do
    if [ -n "$(meet_in_files "$words")" ]; then echo "'$words' is in $(meet_in_files "$words")"; return; fi
    if [ "$(meet_sent "$words")" != 0 ]; then echo "'$words' was sent"; return; fi
  done
}

# The words that only live_text_is_not_stored says, looked for without the mark, and cut short: two of them that
# are left at either end are found.
MEET_LIVE_PARTS="the pigeon
pigeon sleeps
sleeps upstairs
the kettle
kettle belongs
my neighbour"
meet_sent_in_any_case() { rig_get /rig/said | jq -er --arg w "$1" '[.[][][] | select(ascii_downcase | contains($w))] | length' 2> /dev/null; }
# meet_live_kept [grep options]: where any of it is, in a file or a request; nothing when it is nowhere.
meet_live_kept() {
  local part
  while read -r part; do
    if [ -n "$(meet_in_files "$part" "$@")" ]; then echo "'$part' is in $(meet_in_files "$part" "$@" | tr '\n' ' ')"; return; fi
    # What is read after the call may be sent, where the user chose that.
    if [ $# = 0 ] && [ "$(meet_sent_in_any_case "$part")" != 0 ]; then echo "'$part' was sent"; return; fi
  done <<< "$MEET_LIVE_PARTS"
}
# meet_live_elsewhere: the same once the text is there: in a file that is not the store, or in a table of it
# that is not of the meetings.
meet_live_elsewhere() {
  local tables table part why
  why=$(meet_live_kept --exclude='hyperme.sqlite3*')
  if [ -n "$why" ]; then echo "$why"; return; fi
  tables=$(task_db "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT GLOB 'meeting*'")
  if ! grep -qx task <<< "$tables"; then echo "the other tables cannot be looked at: $(tr '\n' ' ' <<< "$tables")"; return; fi
  while read -r part; do
    for table in $tables; do
      if meet_in_rows "$table" "$part"; then echo "'$part' is in the table $table"; return; fi
    done
  done <<< "$MEET_LIVE_PARTS"
}

# AC-30 (6.2b): opened late, live text has what was said before the click, then what is said after,
# within 2 s of its end, on the page and on the open sign, each under who said it, and the sign's Stop
# stays where it is. Nothing said after the hang-up shows. The live words differ from the final ones
# (fake_reader.rs), so any that was kept would be found: in no file, row, trace or request; nor are those
# of MEET_LIVE_PARTS, which need no mark.
live_text_is_not_stored() {
  local why
  why=$(live_text_is_not_stored_fault)
  # Off the sign, which the next test looks for.
  real_gesture move 5 5
  meet_report live_text_is_not_stored "$why"
}
live_text_is_not_stored_fault() {
  local id both stop words form why
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  meet_open "$id" || { echo "its page does not open"; return; }
  if [ -n "$(meet_live)" ]; then echo "live text shows and nobody asked for it: $(meet_live)"; return; fi
  until_n 10 meet_press '#recording' 'Show live text' || { echo "the page has no Show live text"; return; }
  both="Others: live: $MEET_THEM
Me: live: $MEET_ME"
  until_n 10 meet_live_is "$both" || { echo "what was said before the click shows as: '$(meet_live)'"; return; }

  # Its words take a second to be said.
  meet say/them "$MEET_LIVE" > /dev/null
  until_n 3 meet_live_has "$MEET_LIVE" || { echo "the page does not have what was just said: '$(meet_live)'"; return; }
  until_n 5 meet_live_is "$both
Others: live: $MEET_LIVE" || { echo "said and settled, the page has: '$(meet_live)'"; return; }

  meet_sign_open Stop || { echo "the sign does not open ($(gesture_why)): $(head -c 300 "$work/panel/sign.jsonl")"; return; }
  until_n 5 meet_sign_says "Others: live: $MEET_LIVE" || { echo "the open sign does not have the last words: $(head -c 600 "$work/panel/sign.jsonl")"; return; }
  stop=$(cat "$work/panel/sign-button.txt")
  meet say/me "$MEET_ME_LATER" > /dev/null
  until_n 3 meet_sign_says "$MEET_ME_LATER" || { echo "the open sign does not have what was just said: $(head -c 600 "$work/panel/sign.jsonl")"; return; }
  meet_sign_button Stop
  if [ -z "$stop" ] || [ "$(cat "$work/panel/sign-button.txt")" != "$stop" ]; then
    echo "Stop was at '$stop' and new words moved it to '$(cat "$work/panel/sign-button.txt")'"
    return
  fi
  until_n 5 meet_live_has "Me: live: $MEET_ME_LATER" || { echo "the page does not settle it: '$(meet_live)'"; return; }

  meet hang-up > /dev/null
  until_n 3 meet_is '.state == "Closing"' || { echo "the hang-up was not seen: $(rig_get /rig/meeting)"; return; }
  meet_says them "$MEET_AFTER"
  meet_sign_counts || { echo "the sign cannot be read after the hang-up: $(head -c 300 "$work/panel/sign.jsonl")"; return; }
  if meet_live_has "$MEET_AFTER" || meet_sign_says "$MEET_AFTER"; then echo "what was said after the hang-up shows"; return; fi
  meet_live_has "$MEET_THEM" || { echo "the hang-up took away what was said before it: '$(meet_live)'"; return; }

  # Nothing has read the call yet, so its words may be nowhere, with the mark or without.
  why=$(meet_live_kept)
  if [ -n "$why" ]; then echo "before the end, $why"; return; fi

  if ! { until_n 10 meet_press '#recording' Stop && until_n 10 meet_closed; }; then echo "Stop did not end it: $(rig_get /rig/meeting)"; return; fi
  # shellcheck disable=SC2016 # eval expands it at each look
  until_n 15 eval 'meet_text | grep -qxF -e "Others: $MEET_THEM"' || { echo "the page shows as said: '$(meet_text)'"; return; }
  if [ -n "$(meet_live)" ]; then echo "live text still shows after the end"; return; fi
  if [ -z "$(meet_in_files "$MEET_THEM")" ]; then echo "the words that stay are found in no file, so nothing can be looked for"; return; fi
  for words in "$MEET_THEM" "$MEET_ME" "$MEET_LIVE" "$MEET_ME_LATER"; do
    for form in live hearing; do
      if [ -n "$(meet_in_files "$form: $words")" ]; then echo "'$form: $words' is in $(meet_in_files "$form: $words")"; return; fi
      if [ "$(meet_sent "$form: $words")" != 0 ]; then echo "'$form: $words' was sent"; return; fi
    done
  done
  # And now only in what the store has of the meetings.
  why=$(meet_live_elsewhere)
  if [ -n "$why" ]; then echo "after the end, $why"; fi
}

# #1588 (R-14): he hangs up, joins again and answers nothing. The recording ends, and as the call
# still runs "Transcribe?" comes by itself, with nothing recorded before a new yes. That yes makes
# another meeting.
a_call_still_running_is_asked_again() { meet_report a_call_still_running_is_asked_again "$(a_call_still_running_is_asked_again_fault)"; }
a_call_still_running_is_asked_again_fault() {
  local id asked next
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet hang-up > /dev/null
  until_n 5 meet_is '.card == "CallEnded"' || { echo "no card says that the call ended"; return; }
  meet call > /dev/null
  asked=$(meet_now .asked)
  until_n 40 meet_card_up || { echo "the call goes on and nothing asks about it: $(rig_get /rig/meeting)"; return; }
  if ! meet_closed; then echo "it asks and the first recording is still open: $(rig_get /rig/meeting)"; return; fi
  if [ "$(meet_now .asked)" != "$asked" ]; then echo "a stream was asked for with no yes"; return; fi
  meet_answer Transcribe || { echo "no Transcribe on the card"; return; }
  until_n 10 meet_recording || { echo "the yes began nothing: $(rig_get /rig/meeting)"; return; }
  next=$(meet_now .meeting)
  if [ "$next" = "$id" ]; then echo "it went on in the meeting that had ended"; return; fi
  meet_stop "$next" || echo "Stop did not close it: $(rig_get /rig/meeting)"
}

# AC-28 (R-46): 5 s of a call in Brave bring the card by itself, once. It holds no key and opens
# nothing; ignored, it goes after 20 s and does not come back in that call. The microphone alone, and
# a call in an app nobody measured, bring none. "Don't ask in Brave" stops it for the next calls, and
# the switch in Settings brings it back; then its yes records.
MEET_BRAVE=com.brave.Browser
MEET_CHROME=com.google.Chrome
MEET_ASK_BRAVE="Ask about calls in Brave"
meet_no_card_for() { # <s>: none in all that time
  local n
  for ((n = 0; n < $1 * 2; n++)); do
    if meet_card_up; then return 1; fi
    sleep 0.5
  done
  # Said by the page, so one that does not answer is not a card that never came.
  meet_card_gone
}
transcribe_card_by_itself() {
  local why
  why=$(transcribe_card_by_itself_fault)
  meet hang-up "$MEET_BRAVE" > /dev/null
  meet hang-up "$MEET_CHROME" > /dev/null
  if meet_in_config ask_in_brave false; then invoke meet_ask_on settings_set '{"section":"meetings","key":"ask_in_brave","value":true}'; fi
  meet_report transcribe_card_by_itself "$why"
}
transcribe_card_by_itself_fault() {
  local asked said id
  asked=$(meet_now .asked)
  meet call > /dev/null
  rig_post "/rig/call/start/$MEET_CHROME/60" > /dev/null
  meet_no_card_for 8 || { echo "a card came for Zoom, or for a microphone with no sound"; return; }
  rig_post "/rig/call/end/$MEET_CHROME" > /dev/null
  meet hang-up > /dev/null

  meet call "$MEET_BRAVE" > /dev/null
  meet_no_card_for 2 || { echo "the card came before the 5 seconds"; return; }
  until_n 10 meet_card_up || { echo "a call in Brave brings no card: $(rig_get /rig/meeting)"; return; }
  said=$(meet_card)
  case $said in *"In a call in Brave. Transcribe?"*"Don't ask in Brave"*) ;; *) echo "the card says '$said'"; return ;; esac
  meet_is '.keys == false' || { echo "it may hold the keys: $(rig_get /rig/meeting)"; return; }
  until_n 25 meet_card_gone || { echo "the card stays with no answer"; return; }
  meet_no_card_for 12 || { echo "it came back in the same call"; return; }
  if [ "$(meet_now .asked)" != "$asked" ]; then echo "a stream was asked for with no yes"; return; fi

  meet hang-up "$MEET_BRAVE" > /dev/null
  sleep 11
  meet call "$MEET_BRAVE" > /dev/null
  until_n 15 meet_card_up || { echo "the next call brings no card"; return; }
  meet_answer "Don't ask in Brave" || { echo "no Don't ask in Brave on the card"; return; }
  until_n 5 meet_card_gone || { echo "the card stays after Don't ask in Brave"; return; }
  until_n 5 meet_in_config ask_in_brave false || { echo "Don't ask in Brave was not saved"; return; }
  meet hang-up "$MEET_BRAVE" > /dev/null
  sleep 11
  meet call "$MEET_BRAVE" > /dev/null
  meet_no_card_for 9 || { echo "it asks in Brave after Don't ask in Brave"; return; }
  meet hang-up "$MEET_BRAVE" > /dev/null

  if ! meet_settings || ! meet_tick "$MEET_ASK_BRAVE" || ! until_n 10 meet_in_config ask_in_brave true; then
    echo "Settings does not turn it on again"
    return
  fi
  sleep 11
  meet call "$MEET_BRAVE" > /dev/null
  until_n 15 meet_card_up || { echo "turned on again it does not ask"; return; }
  if [ "$(meet_now .asked)" != "$asked" ]; then echo "a stream was asked for before the yes"; return; fi
  meet_answer Transcribe || { echo "no Transcribe on the card"; return; }
  until_n 10 meet_recording || { echo "the yes began nothing: $(rig_get /rig/meeting)"; return; }
  id=$(meet_now .meeting)
  meet_stop "$id" || { echo "Stop did not close it: $(rig_get /rig/meeting)"; return; }
  meet_no_card_for 8 || echo "he stopped it and the same call is asked about again"
}
# AC-25 (R-36, R-37): an open item of mine waits apart, in "From your meetings" in Home and as one line
# of the quick panel, which its Review opens in Home. It is no to-do and is not counted. Removed it goes,
# and Undo brings it back; accepted it is an ordinary to-do that does not say where it came from.
MEET_GROUP="#from-meetings"
meet_group_has() { # <item> <true|false>
  [ "$(js home "return !!document.querySelector('$MEET_GROUP [data-item=\"$1\"]')")" = "$2" ]
}
meet_item() { task_db "SELECT state FROM meeting_item WHERE id = $1"; } # <id>
meet_item_is() { [ "$(meet_item "$1")" = "$2" ]; } # <id> <state>
meet_to_dos() { task_db "SELECT count(*) FROM task"; }
meet_to_go() { js home "return document.querySelector('.tasks-title')?.textContent ?? ''"; }
meeting_todos_wait_apart() {
  local why
  why=$(meeting_todos_wait_apart_fault)
  panel_close
  meet_report meeting_todos_wait_apart "$why"
}
meeting_todos_wait_apart_fault() {
  local id item tasks to_go row tree="$work/panel/tree.jsonl"
  tasks=$(meet_to_dos)
  open_home home || { echo "Home does not open"; return; }
  until_n 10 page_has home "to go" || { echo "Home shows no to-dos"; return; }
  to_go=$(meet_to_go)
  id=$(meet_whole) || { echo "no whole meeting: $(rig_get /rig/meeting)"; return; }
  until_n 10 meet_press '.make-notes' "Make notes" || { echo "no Make notes"; return; }
  until_n 20 page_has home "$MEET_OPEN" || { echo "the notes do not hold '$MEET_OPEN'"; return; }
  item=$(task_db "SELECT max(id) FROM meeting_item WHERE meeting = '$id' AND kind = 'open'")
  is_number "$item" || { echo "the item is not in the store"; return; }
  gone_home

  if ! row=$(panel_open); then echo "$row"; return; fi
  panel_keep meeting_todos_wait_apart
  row=waiting:meetings
  case "$(panel_text "$tree" "row:$row")" in
    *"From your meetings: "*) ;;
    *) echo "the panel has no line for the meetings (rows: $(panel_rows "$tree" | tr '\n' ' '))"; return ;;
  esac
  panel_intent "$row" review || { echo "Review on $row reached no panel"; return; }
  if ! until_n 10 home_is_open || ! until_n 10 meet_group_has "$item" true; then echo "Review does not open the group in Home"; return; fi
  panel_close
  shot home meeting-todos > /dev/null
  page_has home "$MEET_ME" || { echo "the item does not show its quote"; return; }
  if [ "$(meet_to_dos)" != "$tasks" ] || [ "$(meet_to_go)" != "$to_go" ]; then
    echo "it counts as a to-do before it is accepted: $tasks and '$to_go', then $(meet_to_dos) and '$(meet_to_go)'"
    return
  fi

  until_n 5 meet_press "$MEET_GROUP [data-item=\"$item\"]" Remove || { echo "no Remove"; return; }
  if ! until_n 10 meet_item_is "$item" removed || ! until_n 10 meet_group_has "$item" false; then echo "Remove left it"; return; fi
  until_n 5 meet_press '#removed-item' "Undo ⌘Z" || { echo "no Undo"; return; }
  if ! until_n 10 meet_item_is "$item" proposed || ! until_n 10 meet_group_has "$item" true; then echo "Undo did not bring it back"; return; fi
  if [ "$(meet_to_dos)" != "$tasks" ]; then echo "a to-do was made with nothing accepted"; return; fi

  until_n 5 meet_press "$MEET_GROUP [data-item=\"$item\"]" Accept || { echo "no Accept"; return; }
  if ! until_n 10 meet_item_is "$item" accepted || ! until_n 10 meet_group_has "$item" false; then echo "Accept left it waiting"; return; fi
  if [ "$(meet_to_dos)" != $((tasks + 1)) ]; then echo "Accept made $(($(meet_to_dos) - tasks)) to-dos"; return; fi
  row=$(task_db "SELECT title || '|' || coalesce(notes, '') || '|' || coalesce(source_ref, '') FROM task ORDER BY id DESC LIMIT 1")
  if [ "$row" != "$MEET_OPEN||" ]; then echo "the to-do is '$row'"; return; fi
}
# morning_waits_for <20 seconds|Close|Transcribe>: on the next workday the morning card rises while the
# card of a call is up. It leaves that one in its place, and comes once it has gone that way. `fault`
# says why not; not printed, since a subshell would lose the clock it moves. With Close, Home is open on
# its Home page, which the job of the morning card redraws: nobody looked, so the card still comes.
morning_waits_for() {
  local day
  fault=""
  meet hang-up "$MEET_CHROME" > /dev/null
  clear_pill
  # Before the call: a lock would end its card. The morning card comes when somebody unlocks the Mac.
  presence locked
  day=$(next_workday "$(alert_now)" 08:00)
  alert_go "${day:-0}" || { fault="$1: the clock did not move to the next workday"; return; }
  if [ "$1" = Close ] && ! { open_home home && until_n 20 home_marked; }; then fault="$1: Home did not open"; return; fi
  # Sooner it is the same call, which has had its card.
  sleep 11
  meet call "$MEET_CHROME" > /dev/null
  until_n 15 meet_card_up || { fault="$1: no card for the call: $(pill_text)"; return; }
  morning_comes "$(date -r "$day" +%F)" || { fault="$1: the morning card was not due"; return; }
  sleep 1
  if morning_up || ! meet_card_up; then fault="$1: the morning card takes the place of the card of a call: $(pill_text)"; return; fi
  if [ "$1" = Close ] && ! until_n 5 home_redrawn; then fault="$1: the morning card's job did not redraw Home"; return; fi
  case $1 in
    "20 seconds") until_n 25 meet_card_gone || { fault="$1: the card of the call stays"; return; } ;;
    *) meet_answer "$1" || { fault="no $1 on the card of the call"; return; } ;;
  esac
  until_n 5 morning_up || { fault="$1: the morning card does not come after the card of a call: $(pill_text)"; return; }
  if [ "$1" = Close ]; then gone_home; fi
  if [ "$1" = Transcribe ]; then until_n 10 meet_recording || fault="the yes began nothing: $(rig_get /rig/meeting)"; fi
}
# AC-28 (R-47): the card of a call takes the place of the alert to join a meeting, which is answered
# and does not come back; an alert with a to-do stays, and the card comes when it goes. The morning card
# that rises while the card of a call is up waits, and comes when that one is closed.
transcribe_card_and_alerts() {
  local t=transcribe_card_and_alerts why start due way saw fault
  alert_begin
  start=$(alert_due 5)
  why=$(alert_meeting "Standup" "$start")
  if [ -z "$why" ]; then
    alert_at $((start - 118)) "Standup"
    if [ "$saw" = nothing ]; then why="no alert to join"; fi
  fi
  if [ -z "$why" ]; then
    meet call "$MEET_CHROME" > /dev/null
    until_n 15 meet_card_up || why="the card does not take the place of the alert to join: $(pill_text)"
    meet_answer Close || why="${why:-no Close on the card}"
    until_n 5 meet_card_gone || why="${why:-the card stays after Close}"
    sleep 3
    if alert_up "Standup"; then why="${why:-the alert to join is back after the card}"; fi
  fi
  meet hang-up "$MEET_CHROME" > /dev/null
  if [ -z "$why" ]; then
    # Sooner than 10 s it is the same call, which has had its card.
    sleep 11
    due=$(alert_due 12)
    why=$(alert_task "Pay the rent" "$due")
  fi
  if [ -z "$why" ]; then
    alert_at "$due" "Pay the rent"
    if [ "$saw" = nothing ]; then why="no alert of the to-do"; fi
  fi
  if [ -z "$why" ]; then
    meet call "$MEET_CHROME" > /dev/null
    sleep 8
    if meet_card_up || ! alert_up "Pay the rent"; then why="the card covers a to-do: $(pill_text)"; fi
    clear_pill
    until_n 5 meet_card_up || why="${why:-the card does not come when the alert goes: $(pill_text)}"
  fi
  meet hang-up "$MEET_CHROME" > /dev/null
  if [ -z "$why" ]; then
    clear_pill
    # With no to-do whose time has passed, the morning card is all that rises.
    task_act "$(task_id "Pay the rent")" drop
    why=$(remind_add "Sort the post")
  fi
  # Transcribe last: a recording goes on after it.
  for way in "20 seconds" Close Transcribe; do
    if [ -z "$why" ]; then
      morning_waits_for "$way"
      why=$fault
    fi
  done
  meet hang-up "$MEET_CHROME" > /dev/null
  presence unlocked
  meet_report "$t" "$why"
}

# AC-17 (R-21, R-42), its deleted part. "Stop and delete" closes the streams and then asks; until
# the answer nothing is read, and after "Delete meeting" nothing ever is. A Delete that comes while
# it is still recorded waits for the end, and the page says so. One that was read goes with its text,
# also from the store's file; it is the first, since it shows that its words are found while they
# are there. Of each only the `meeting_gone` row stays. Nothing of the page sends that second Delete unless a Stop was late, so it is invoked.
a_deleted_meeting_is_neither_read_nor_sent() {
  meet_report a_deleted_meeting_is_neither_read_nor_sent "$(a_deleted_meeting_is_neither_read_nor_sent_fault)"
}
meet_rows() { # <id>: its rows in every table of the meetings, and in meeting_gone
  task_db "SELECT ((SELECT count(*) FROM meeting WHERE id = '$1') + (SELECT count(*) FROM meeting_step WHERE meeting = '$1')
    + (SELECT count(*) FROM meeting_reading WHERE meeting = '$1') + (SELECT count(*) FROM meeting_side WHERE meeting = '$1')
    + (SELECT count(*) FROM meeting_gap WHERE meeting = '$1') + (SELECT count(*) FROM meeting_turn WHERE meeting = '$1')
    + (SELECT count(*) FROM meeting_item WHERE meeting = '$1') + (SELECT count(*) FROM meeting_person WHERE meeting = '$1'))
    || ' ' || (SELECT count(*) FROM meeting_gone WHERE id = '$1')"
}
meet_is_gone() { [ "$(meet_rows "$1")" = "0 1" ]; }
# meet_at_list: the page went back to the list by itself, which it does once the delete has answered.
meet_at_list() { [ "$(js home "return location.hash === '#meetings' && !!document.querySelector('#page-meetings')")" = true ]; }
# meet_left <id> <readings before> <traffic before>: says what is left of a deleted meeting. Only for
# after the delete has answered: a look at the store in the middle would keep old copies in its file.
meet_left() {
  until_n 10 meet_is_gone "$1" || { echo "its rows, and those that say it is gone: $(meet_rows "$1")"; return; }
  if [ -e "$(meet_folder "$1")" ]; then echo "its folder is still there"; return; fi
  meet_open || { echo "Meetings does not open"; return; }
  until_n 10 meet_unlisted "$1" || { echo "the list still shows it"; return; }
  sleep 3
  if [ "$(meet_now .readings)" != "$2" ]; then echo "it was read: $(meet_now .readings) readings, $2 before"; return; fi
  meet_quiet "$3" || { echo "something was sent: $3, then $(meet_traffic)"; return; }
  if [ -n "$(meet_in_files "$MEET_DELETED")" ]; then echo "its words are in $(meet_in_files "$MEET_DELETED")"; fi
}
a_deleted_meeting_is_neither_read_nor_sent_fault() {
  local id readings traffic why
  traffic=$(meet_traffic)
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting to read began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_DELETED"
  meet_stop "$id" || { echo "Stop did not close the streams: $(rig_get /rig/meeting)"; return; }
  until_n 15 meet_text_is "Others: $MEET_DELETED" || { echo "it was not read: '$(meet_text)'"; return; }
  case $(meet_in_files "$MEET_DELETED") in
    *hyperme.sqlite3*) ;;
    *) echo "its words are not found in the store, so nothing can be seen to go"; return ;;
  esac
  readings=$(meet_now .readings)
  is_number "$readings" || { echo "the recognizer cannot be read"; return; }
  until_n 10 meet_press '#page-meeting header' "Delete…" || { echo "no Delete…"; return; }
  until_n 10 meet_press .answers "Delete meeting" || { echo "no Delete meeting after Delete…"; return; }
  until_n 30 meet_at_list || { echo "Delete of one that was read did not end"; return; }
  why=$(meet_left "$id" "$readings" "$traffic")
  if [ -n "$why" ]; then echo "after Delete of one that was read: $why"; return; fi

  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no second meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_DELETED"
  if ! { meet_open "$id" && until_n 10 meet_press '#recording' "Stop and delete"; }; then echo "no Stop and delete"; return; fi
  until_n 10 page_has home "Delete this meeting?" || { echo "the page does not ask"; return; }
  meet_closed || { echo "it asks with a stream open: $(rig_get /rig/meeting)"; return; }
  sleep 3
  if [ "$(meet_now .readings)" != "$readings" ]; then echo "it was read while the question waited"; return; fi
  if [ "$(meet_rows "$id")" = "0 1" ]; then echo "it was deleted before the answer"; return; fi
  until_n 10 meet_press .answers "Delete meeting" || { echo "no Delete meeting"; return; }
  until_n 30 meet_at_list || { echo "Delete after Stop did not end"; return; }
  why=$(meet_left "$id" "$readings" "$traffic")
  if [ -n "$why" ]; then echo "after Stop and delete: $why"; return; fi

  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no third meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_DELETED"
  meet_open "$id" || { echo "the third page does not open"; return; }
  invoke meet_delete meetings_delete "{\"id\":\"$id\"}"
  if [ "$(answer meet_delete)" != '{"ok":false}' ]; then echo "a Delete while it records answered $(answer meet_delete)"; return; fi
  until_n 10 page_has home "This meeting will be deleted when the recording has stopped." \
    || { echo "the page does not say that it will be deleted"; return; }
  if meet_is_gone "$id"; then echo "it was deleted while it is recorded"; return; fi
  invoke meet_stop meetings_stop "{\"id\":\"$id\",\"asks\":false}"
  # The recorder deletes it before Stop answers, and the page stays where it is.
  if [ "$(answer meet_stop)" != '{"ok":null}' ]; then echo "Stop with a Delete that waits answered $(answer meet_stop)"; return; fi
  until_n 10 meet_closed || { echo "Stop did not close the streams"; return; }
  why=$(meet_left "$id" "$readings" "$traffic")
  if [ -n "$why" ]; then echo "after a Delete while it was recorded: $why"; fi
}

# AC-17 (R-21, R-42): "Stop and delete", and HyperMe is killed with the question open. Started again on
# the same data it reads and sends nothing of that meeting, its page asks again, and Keep has it read.
# The stand-ins count from none after the start, and the recognizer no longer knows what was said: what
# is seen after Keep is that it reads.
a_question_left_open_is_asked_again() {
  local why
  rm -f "$work/meet.asked"
  why=$(a_question_is_left_open_fault)
  # Not in a subshell: the new app's pid and session are this shell's.
  if [ -z "$why" ] && ! meet_again; then why="the app did not start again on the meetings' folder"; fi
  if [ -z "$why" ]; then why=$(a_question_is_asked_again_fault "$(cat "$work/meet.asked")"); fi
  meet_report a_question_left_open_is_asked_again "$why"
}
# meet_again: the app killed and started again on the same data, where nothing has expired yet.
meet_again() {
  keep_keychain meetings
  stop
  echo 0 > "$work/meet.expired"
  launch "$work/meetings/scenario.toml"
}
# meet_still_waits <id>: nothing was done with it since the app started. Says the fault.
meet_still_waits() {
  if [ "$(meet_now .readings)" != 0 ]; then echo "something was read: '$(meet_now .readings)' readings"; return; fi
  if [ "$(meet_step "$1" read)" != waiting ]; then echo "its reading is '$(meet_step "$1" read)'"; return; fi
  if [ "$(meet_sent "$MEET_THEM")" != 0 ]; then echo "its words were sent, or nobody can tell"; fi
}
meet_was_read() { local read; read=$(meet_now .readings); is_number "$read" && [ "$read" -gt 0 ]; }
a_question_is_left_open_fault() {
  local id
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  if ! { meet_open "$id" && until_n 10 meet_press '#recording' "Stop and delete"; }; then echo "no Stop and delete"; return; fi
  until_n 10 page_has home "Delete this meeting?" || { echo "the page does not ask"; return; }
  meet_closed || { echo "it asks with a stream open: $(rig_get /rig/meeting)"; return; }
  echo "$id" > "$work/meet.asked"
}
a_question_is_asked_again_fault() { # <id>
  local id=$1 why
  # Time for the steps that a launch takes up.
  sleep 5
  why=$(meet_still_waits "$id")
  if [ -n "$why" ]; then echo "after the restart: $why"; return; fi
  meet_open "$id" || { echo "its page does not open after the restart"; return; }
  until_n 10 page_has home "Delete this meeting?" || { echo "the page does not ask again"; return; }
  why=$(meet_still_waits "$id")
  if [ -n "$why" ]; then echo "with the question open again: $why"; return; fi
  until_n 10 meet_press .answers "Keep" || { echo "no Keep"; return; }
  until_n 20 meet_was_read || { echo "Keep did not have it read"; return; }
  if page_has home "Delete this meeting?"; then echo "the page still asks after Keep"; fi
}

# meet_ended <kill|quit>: ends the app that way and starts it again on the same data. Not in a
# subshell: the new app's pid and session are this shell's. Fails when it did not end or start.
meet_ended() {
  keep_keychain meetings
  if [ "$1" = quit ]; then
    # A test copy that is asked to restart quits (restart_quits_a_test_copy).
    invoke meet_quit app_restart '{}'
    until_n 15 gone || return 1
  else
    kill -9 "$pid"
  fi
  wait "$pid" 2> /dev/null
  pid=""
  session=""
  echo 0 > "$work/meet.expired"
  launch "$work/meetings/scenario.toml"
}

# AC-6 (R-13): 20 seconds after a hang-up HyperMe is killed, quits, is told to stop, or the Mac is
# locked. What was said since the hang-up is in no file, row, page or request, and what was said
# before it is on the page. The recognizer knows all the words also after the start, so those that
# were kept would be read. The lock is the rig's event; live::sleep_ends_a_meeting has a real one.
killed_inside_the_hold() {
  local how id why=""
  for how in killed quit stopped locked; do
    rm -f "$work/meet.held"
    why=$(a_hold_is_open_fault)
    if [ -z "$why" ]; then
      id=$(cat "$work/meet.held")
      case "$how" in
        killed) meet_ended kill || why="HyperMe did not start again" ;;
        quit) meet_ended quit || why="HyperMe did not quit and start again" ;;
        # By what closed it: the hold ends by itself at 30 s, which would pass for either of the two.
        stopped) meet_stop "$id" && meet_is '.state == "Closed(Stopped)"' || why="Stop did not end it: $(rig_get /rig/meeting)" ;;
        locked)
          presence locked && until_n 5 meet_closed && meet_is '.state == "Closed(MacLeft(Locked))"' \
            || why="the lock did not end it: $(rig_get /rig/meeting)"
          presence unlocked
          ;;
      esac
    fi
    [ -n "$why" ] || why=$(a_hold_is_gone_fault "$id")
    if [ -n "$why" ]; then why="$how: $why"; break; fi
  done
  meet_report killed_inside_the_hold "$why"
}
a_hold_is_open_fault() {
  local id end words
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_KEPT"
  meet hang-up > /dev/null
  end=$SECONDS
  until_n 3 meet_is '.state == "Closing"' || { echo "the hang-up was not seen: $(rig_get /rig/meeting)"; return; }
  meet_says them "$MEET_HELD"
  meet_says me "$MEET_HELD_ME"
  while [ $((SECONDS - end)) -lt 20 ]; do sleep 1; done
  if ! meet_is '.state == "Closing" and .open' || [ "$(meet_held "$id")" -lt 1 ]; then
    echo "20 s after the hang-up nothing is recorded apart, so nothing can be seen to go: $(rig_get /rig/meeting)"
    return
  fi
  for words in "$MEET_HELD" "$MEET_HELD_ME"; do
    if [ "$(meet_sent "$words")" != 0 ]; then echo "'$words' was sent"; return; fi
  done
  echo "$id" > "$work/meet.held"
}
a_hold_is_gone_fault() { # <id>
  local id=$1 words
  meet_is '.open == false and .recording == false and .meeting == null' || { echo "it still records: $(rig_get /rig/meeting)"; return; }
  if [ "$(meet_held "$id")" != 0 ]; then echo "what was recorded apart is still there"; return; fi
  meet_open "$id" || { echo "its page does not open"; return; }
  until_n 20 meet_text_is "Others: $MEET_KEPT" || { echo "the page shows as said: '$(meet_text)'"; return; }
  until_n 10 meet_steps_over || { echo "its steps do not end"; return; }
  for words in "$MEET_HELD" "$MEET_HELD_ME"; do
    if [ -n "$(meet_in_files "$words")" ]; then echo "'$words' is in $(meet_in_files "$words")"; return; fi
    if [ "$(meet_sent "$words")" != 0 ]; then echo "'$words' was sent"; return; fi
  done
}

# AC-9 (R-16): HyperMe is killed in the middle of a call. Started again it records nothing by itself;
# the meeting is there, closed, with its sound but for the last 5 s at most, and it is read.
meeting_survives_a_crash() {
  local why at
  rm -f "$work/meet.crashed"
  why=$(a_call_is_recorded_fault)
  if [ -z "$why" ]; then
    at=$(date +%s)
    meet_ended kill || why="HyperMe did not start again"
  fi
  if [ -z "$why" ]; then why=$(a_crash_is_survived_fault "$(cat "$work/meet.crashed")" "$at"); fi
  meet_report meeting_survives_a_crash "$why"
}
a_call_is_recorded_fault() {
  local id
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_KEPT"
  # Longer ago than what may be lost.
  sleep 10
  meet_recording || { echo "it does not record any more: $(rig_get /rig/meeting)"; return; }
  if [ -n "$(task_db "SELECT ended_ms FROM meeting WHERE id = '$id'")" ]; then echo "it has an end while it is recorded"; return; fi
  echo "$id" > "$work/meet.crashed"
}
a_crash_is_survived_fault() { # <id> <second it was killed in>
  local id=$1 at=$2 ended started sound
  meet_is '.open == false and .recording == false and .asked == 0 and .meeting == null' \
    || { echo "it records by itself after the start: $(rig_get /rig/meeting)"; return; }
  # shellcheck disable=SC2016 # eval expands it at each look
  until_n 15 eval 'is_number "$(task_db "SELECT ended_ms FROM meeting WHERE id = '"'$id'"'")"' || { echo "it was not closed"; return; }
  started=$(task_db "SELECT started_ms FROM meeting WHERE id = '$id'")
  ended=$(task_db "SELECT ended_ms FROM meeting WHERE id = '$id'")
  if [ $((at * 1000 - ended)) -gt 5000 ]; then echo "its last $((at * 1000 - ended)) ms are lost"; return; fi
  # Both sides, 16 000 samples of 2 bytes a second, each up to 5 s short of the end.
  sound=$(meet_bytes "$id")
  if ! is_number "$sound" || [ "$sound" -lt $(((ended - started - 5000) * 64)) ]; then
    echo "there are ${sound:-no} bytes of sound for $((ended - started)) ms of call"
    return
  fi
  meet_open "$id" || { echo "its page does not open"; return; }
  until_n 20 meet_text_is "Others: $MEET_KEPT" || { echo "the page shows as said: '$(meet_text)'"; return; }
  until_n 10 meet_steps_over && [ "$(meet_step "$id" read)" = "done" ] || echo "its steps did not run: reading is '$(meet_step "$id" read)'"
}

# AC-2, AC-5 (R-5, R-7, R-8, R-25): a whole meeting as its user has it. "Start meeting" is pressed in
# the menu-bar menu; the card says its words, and until Transcribe is pressed there is no stream, no
# meeting, no sound and nothing red. Then the sign is on the screen, red, with a time that goes on,
# and the icon is red. Stop is pressed on the sign: the sign goes, the icon is as it was, and the
# page has what each side said, without what was said before the yes.
# Not seen here: the sound itself, what macOS asks about it, the keys of the card, other Spaces or
# full-screen apps, and whether something covers the sign, whose picture is of its window alone. The presses on the card are the page's, not a pointer's.
a_whole_meeting() {
  local why
  why=$(a_whole_meeting_fault)
  # An open menu holds the app's main thread.
  if tray_opened; then real_gesture key escape hid; fi
  real_gesture move 5 5
  meet_report a_whole_meeting "$why"
}
# meet_counts: what a no must leave as it is: `<streams asked for> <meetings> <files of sound>`.
meet_counts() { echo "$(rig_get /rig/meeting | jq -er .asked 2> /dev/null) $(task_db 'SELECT count(*) FROM meeting') $(meet_files)"; }
# meet_nothing_since <counts>: says what there is of a recording that must not have begun.
meet_nothing_since() {
  local asked meetings files
  read -r asked meetings files <<< "$1"
  if ! is_number "$asked" || ! is_number "$meetings" || ! is_number "$files"; then echo "it could not be counted: '$1'"; return; fi
  meet_untouched "$asked" "$meetings" || return
  if [ "$(meet_files)" != "$files" ]; then echo "there are $(meet_files) files of sound, not $files"; return; fi
  meet_sign_gone || echo "the sign is on the screen, or the windows cannot be read"
}
a_whole_meeting_fault() {
  local id counts said why words first later
  if [ -z "${RIG_READER:-}" ]; then echo "no accessibility reader (RIG_READER is not set)"; return; fi
  meet call > /dev/null
  counts=$(meet_counts)
  until_n 5 meet_icon icon-before || { echo "no picture of the menu-bar icon: $(head -c 300 "$work/panel/tray.jsonl" 2> /dev/null)"; return; }

  if ! why=$(tray_open whole-meeting); then echo "$why"; return; fi
  if [ "$(jq -r 'select(.role == "AXMenuItem" and .title == "Start meeting") | .enabled' "$work/panel/tray.jsonl" 2> /dev/null)" != true ]; then
    echo "the menu has no Start meeting that can be pressed"
    return
  fi
  tray_choose "Start meeting" || { echo "Start meeting could not be pressed: $(cat "$work/panel/chose.json" 2> /dev/null)"; return; }
  real_gesture move 5 5
  until_n 10 meet_card_up || { echo "no card after Start meeting: $(rig_get /rig/meeting)"; return; }
  said=$(meet_card)
  for words in "Language: " "No service gets the text unless you press Make notes." \
    "Tell the others that you are transcribing." "Copy message" Transcribe Close; do
    case $said in *"$words"*) ;; *) echo "the card does not say '$words': '$said'"; return ;; esac
  done
  until_n 3 meet_card_on_screen || { echo "the card's window is not on the screen"; return; }
  meet_says them "$MEET_BEFORE"
  why=$(meet_nothing_since "$counts")
  if [ -n "$why" ]; then echo "before the yes: $why"; return; fi
  meet_icon_as icon-before || { echo "the icon changed before the yes"; return; }

  meet_answer Transcribe || { echo "no Transcribe on the card"; return; }
  until_n 10 meet_recording || { echo "the yes began nothing: $(rig_get /rig/meeting)"; return; }
  id=$(meet_now .meeting)
  until_n 5 meet_sign_red || { echo "no red sign on the screen"; return; }
  until_n 5 meet_icon_red icon-before || { echo "the menu-bar icon is not red"; return; }
  until_n 5 meet_sign_counts || { echo "the sign does not say that it records: $(jq -r '.label // empty' "$work/panel/sign.jsonl" 2> /dev/null | head -3)"; return; }
  first=$(meet_sign_seconds)
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  later=$(meet_sign_seconds)
  if ! is_number "$later" || [ "$later" -lt $((first + 3)) ]; then echo "4 s later the sign says '$later' s, $first before"; return; fi

  meet_sign_press Stop || { echo "Stop could not be pressed on the sign ($(gesture_why)): $(head -c 300 "$work/panel/sign.jsonl")"; return; }
  real_gesture move 5 5
  until_n 10 meet_closed || { echo "Stop on the sign did not close the streams: $(rig_get /rig/meeting)"; return; }
  until_n 5 meet_sign_gone || { echo "the sign stays after the end"; return; }
  until_n 5 meet_icon_as icon-before || { echo "the icon is not as it was before"; return; }
  meet_open "$id" || { echo "its page does not open"; return; }
  until_n 15 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME" || echo "the page shows as said: '$(meet_text)'"
}

# AC-2 (R-1): Close on the card is a no: nothing is opened, no meeting and no sound are kept, and no
# sign shows, whatever is said after.
close_on_the_card_is_a_no() { meet_report close_on_the_card_is_a_no "$(close_on_the_card_is_a_no_fault)"; }
close_on_the_card_is_a_no_fault() {
  local counts
  counts=$(meet_counts)
  meet call > /dev/null
  meet_ask || { echo "no card is up: $(rig_get /rig/meeting)"; return; }
  meet_answer Close || { echo "no Close on the card"; return; }
  # Well before the 20 s in which it goes by itself.
  until_n 5 meet_card_gone || { echo "the card stays after Close"; return; }
  meet_says them "$MEET_AFTER"
  meet_nothing_since "$counts"
}

# AC-5 (R-7): with a sign that cannot be shown a yes opens nothing, and it is said why. While it is
# recorded the sign goes: the red icon is enough to go on. With the icon gone too, it stops by itself
# and says why. The rig hides the sign and takes the icon away; that they are not there is what
# macOS says, to the app and here.
no_sign_no_recording() { meet_report no_sign_no_recording "$(no_sign_no_recording_fault)"; }
# Then a second more: no press answers it in its first half.
meet_told() { page_has pill "$1" && page_has pill "${2:-The red sign could not be shown.}" && sleep 1; } # <title> [why]
no_sign_no_recording_fault() {
  local counts why
  if [ -z "${RIG_READER:-}" ]; then echo "no accessibility reader (RIG_READER is not set)"; return; fi
  counts=$(meet_counts)
  until_n 5 meet_icon icon-before || { echo "no picture of the menu-bar icon"; return; }
  meet sign/fails > /dev/null
  meet call > /dev/null
  meet_ask || { echo "no card is up: $(rig_get /rig/meeting)"; return; }
  meet_answer Transcribe || { echo "no Transcribe on the card"; return; }
  until_n 10 meet_told "Nothing was recorded" || { echo "it does not say that nothing was recorded: $(rig_get /rig/meeting)"; return; }
  why=$(meet_nothing_since "$counts")
  if [ -n "$why" ]; then echo "with no sign: $why"; return; fi
  until_n 5 meet_icon_as icon-before || { echo "the icon stays red with nothing recorded"; return; }
  clear_pill

  meet sign/shows > /dev/null
  if [ -z "$(meet_begin)" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  until_n 5 meet_sign_red || { echo "no red sign on the screen"; return; }
  meet sign/fails > /dev/null
  until_n 5 meet_sign_gone || { echo "the rig did not hide the sign"; return; }
  # Longer than the 5 s after which it stops with neither.
  sleep 8
  meet_recording || { echo "it stopped with the red icon on the screen: $(rig_get /rig/meeting)"; return; }
  meet_icon_red icon-before || { echo "the icon is not red while it is recorded"; return; }
  meet icon/gone > /dev/null
  # Mission Control may hide both for a moment.
  sleep 3
  meet_recording || { echo "it stopped before 5 s with neither: $(rig_get /rig/meeting)"; return; }
  until_n 15 meet_closed || { echo "it goes on with nothing red on the screen: $(rig_get /rig/meeting)"; return; }
  until_n 10 meet_told "Recording stopped" || echo "it does not say why it stopped"
}

# AC-36 (R-30): what the red sign says of a side it cannot hear, within 10 s, and what is written down.
# First the others give only zeros, which is all that a refused system sound shows of itself, until
# they sound. Then their stream ends, and then the microphone's gives nothing more; macOS leaves the
# new ones unanswered for a while. The page says both gaps, the rows hold them, and each file has the
# whole time, with what was said before and after. A refused microphone ends the meeting, so that is
# not here. The streams are made up: that the real ones say it so is live::lost_sound_comes_back's.
meeting_side_lost() {
  local why
  why=$(meeting_side_lost_fault)
  meet quiet/them > /dev/null
  meet_report meeting_side_lost "$why"
}
meet_clock() { date +%s; }
# meet_unheard: what the closed sign says that it cannot hear; nothing when all is well, and `?`
# when the sign could not be read or does not say that it records.
meet_unheard() {
  local label
  meet_sign_read || { echo "?"; return; }
  label=$(jq -r '.label // empty' "$work/panel/sign.jsonl" 2> /dev/null | grep -E '^Recording\. [0-9]+:[0-9:]+' | head -1)
  case $label in
    "") echo "?" ;;
    *" · "*) echo "${label#* · }" ;;
  esac
}
meet_unheard_is() { [ "$(meet_unheard)" = "$1" ]; }
# meet_unheard_in_time <words> <second>: the sign says them, 10 s after that second at most.
meet_unheard_in_time() { until_n 12 meet_unheard_is "$1" && [ $(($(meet_clock) - $2)) -le 10 ]; }
meet_gaps() { task_db "SELECT side, from_ms, to_ms FROM meeting_gap WHERE meeting = '$1' ORDER BY from_ms"; } # <id>
# meet_gap_fault <gap> <side> <start of the meeting, ms> <second it was lost> <second it came back>
meet_gap_fault() {
  local side from to
  IFS='|' read -r side from to <<< "$1"
  if [ "$side" != "$2" ] || ! is_number "$from" || ! is_number "$to" \
    || [ $(($3 + from)) -lt $(($4 * 1000 - 2000)) ] || [ $(($3 + from)) -gt $(($4 * 1000 + 3000)) ] \
    || [ $(($3 + to)) -lt $(($5 * 1000 - 2000)) ] || [ $(($3 + to)) -gt $(($5 * 1000 + 4000)) ]; then
    echo "the gap of '$2' is written as '$1', and it was from $(($4 * 1000 - $3)) to $(($5 * 1000 - $3)) ms"
  fi
}
meet_page_clock() { printf '%d:%02d' $(($1 / 60000)) $(($1 / 1000 % 60)); } # <ms>, under an hour
meet_side_bytes() { wc -c < "$(meet_folder "$1")/$2.wav" 2> /dev/null | tr -d ' '; } # <id> <me|them>
# meet_sound_whole <id>: says which side's file is shorter than the meeting by more than 2 s: 16 000
# samples of 2 bytes a second.
meet_sound_whole() {
  local side bytes started ended
  started=$(task_db "SELECT started_ms FROM meeting WHERE id = '$1'")
  ended=$(task_db "SELECT ended_ms FROM meeting WHERE id = '$1'")
  if ! is_number "$started" || ! is_number "$ended"; then echo "it has no end: '$started' to '$ended'"; return; fi
  for side in me them; do
    bytes=$(meet_side_bytes "$1" "$side")
    if ! is_number "$bytes" || [ "$bytes" -lt $(((ended - started - 2000) * 32)) ]; then
      echo "$side.wav has ${bytes:-no} bytes for $((ended - started)) ms"
      return
    fi
  done
}
meet_text_has() { meet_text | grep -F -e "$2" | grep -q "^$1: "; } # <Others|Me> <words>
meeting_side_lost_fault() {
  local id since them_lost them_back me_lost me_back started gaps side from to why
  if [ -z "${RIG_READER:-}" ]; then echo "no accessibility reader (RIG_READER is not set)"; return; fi
  meet silent/them > /dev/null
  id=$(meet_begin)
  since=$(meet_clock)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_unheard_in_time "I can't hear the others yet" "$since" \
    || { echo "with nothing but zeros from the others the sign says '$(meet_unheard)'"; return; }
  meet_says them "$MEET_THEM"
  until_n 5 meet_unheard_is "" || { echo "the others sounded, and the sign still says '$(meet_unheard)'"; return; }
  meet quiet/them > /dev/null

  meet starts/late > /dev/null
  them_lost=$(meet_clock)
  meet lose/them > /dev/null
  meet_unheard_in_time "I can't hear the others" "$them_lost" \
    || { echo "the others' stream ended, and after $(($(meet_clock) - them_lost)) s the sign says '$(meet_unheard)'"; return; }
  sleep 4
  meet_unheard_is "I can't hear the others" || { echo "nothing came back, and the sign says '$(meet_unheard)'"; return; }
  them_back=$(meet_clock)
  meet starts/now > /dev/null
  until_n 5 meet_unheard_is "" || { echo "the others are back, and the sign still says '$(meet_unheard)'"; return; }
  meet_says them "$MEET_KEPT"

  meet starts/late > /dev/null
  me_lost=$(meet_clock)
  meet stuck/me > /dev/null
  meet_unheard_in_time "I can't hear you" "$me_lost" \
    || { echo "the microphone gives nothing more, and after $(($(meet_clock) - me_lost)) s the sign says '$(meet_unheard)'"; return; }
  me_back=$(meet_clock)
  meet starts/now > /dev/null
  until_n 5 meet_unheard_is "" || { echo "the microphone is back, and the sign still says '$(meet_unheard)'"; return; }
  meet_says me "$MEET_ME"
  meet_recording || { echo "a lost side ended the recording: $(rig_get /rig/meeting)"; return; }
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }

  started=$(task_db "SELECT started_ms FROM meeting WHERE id = '$id'")
  gaps=$(meet_gaps "$id")
  if [ "$(grep -c . <<< "$gaps")" != 2 ]; then echo "two gaps were to be written down, and there are: '$gaps'"; return; fi
  why=$(meet_gap_fault "$(sed -n 1p <<< "$gaps")" them "$started" "$them_lost" "$them_back")
  why=${why:-$(meet_gap_fault "$(sed -n 2p <<< "$gaps")" me "$started" "$me_lost" "$me_back")}
  why=${why:-$(meet_sound_whole "$id")}
  if [ -n "$why" ]; then echo "$why"; return; fi
  if ! until_n 15 meet_text_has Others "$MEET_KEPT" || ! meet_text_has Others "$MEET_THEM" || ! until_n 5 meet_text_has Me "$MEET_ME"; then
    echo "the page shows as said: '$(meet_text)'"
    return
  fi
  while IFS='|' read -r side from to; do
    if [ "$side" = me ]; then side="Your side"; else side="The others' side"; fi
    why="$side was not recorded from $(meet_page_clock "$from") to $(meet_page_clock "$to")."
    until_n 5 page_has home "$why" || { echo "the page does not say '$why'"; return; }
  done <<< "$gaps"
}

# AC-36 (R-9): the disk is nearly full. With 900 MB left a yes opens nothing and says why; with 600 MB
# left a meeting goes on; with 250 MB left it stops by itself and says why, and its sound and its text
# are there. The disk is a small image of the run's own, so the app's own reading of it is what stops
# it, and no other disk is filled. A disk with nothing left at all is not made here.
MEET_NO_ROOM="There is not enough room on the disk."
meeting_disk_full() {
  local why
  why=$(meeting_disk_full_fault)
  rm -f "$work/meet-disk/ballast"
  meet_report meeting_disk_full "$why"
}
# meet_disk_make <data folder>: a disk of 1.2 GB for the sound of that start's meetings, before its app
# begins. Only on a GitHub-hosted Mac.
meet_disk_make() {
  local disk="$work/meet-disk"
  if [ "${RUNNER_ENVIRONMENT:-}" != github-hosted ]; then say "#   no small disk outside a GitHub-hosted Mac"; return 1; fi
  meet_disk_gone
  mkdir -p "$1" "$disk"
  if hdiutil create -size 1200m -fs HFS+ -type SPARSE -volname "HyperMe rig" "$disk.sparseimage" > "$disk.txt" 2>&1 \
    && hdiutil attach -nobrowse -noautoopen -mountpoint "$disk" "$disk.sparseimage" >> "$disk.txt" 2>&1 \
    && mkdir "$disk/meetings" && ln -s "$disk/meetings" "$1/meetings"; then return 0; fi
  say "#   the small disk was not made: $(tail -2 "$disk.txt" | tr '\n' ' ')"
  meet_disk_gone
  return 1
}
# meet_disk_gone: takes that disk away, if there is one: at the next start and however the run ends.
# Never what is on it by its path, so nothing is deleted should it still be there.
meet_disk_gone() {
  local disk="$work/meet-disk"
  if [ ! -e "$disk.sparseimage" ] && [ ! -d "$disk" ]; then return 0; fi
  hdiutil detach "$disk" > /dev/null 2>&1 || { sleep 2; hdiutil detach "$disk" -force > /dev/null 2>&1; }
  rm -f "$disk.sparseimage"
  rmdir "$disk" 2> /dev/null || say "#   the small disk is still there"
}
# The sound's folder is on another disk than the run's: nothing is filled without it.
meet_disk_small() {
  python3 -c 'import os, sys; a, b = (os.stat(p).st_dev for p in sys.argv[1:]); sys.exit(a == b)' "$(meet_folder)" "$work" 2> /dev/null
}
# meet_disk_free: the bytes left where the sound goes, as the app reads them (meeting_files.rs, free).
meet_disk_free() {
  python3 -c 'import os, sys; s = os.statvfs(sys.argv[1]); print(s.f_bavail * s.f_frsize)' "$(meet_folder)" 2> /dev/null
}
meet_disk_about() { # <bytes>: that is what is left, give or take 30 MB
  local free
  free=$(meet_disk_free)
  is_number "$free" && [ "$free" -ge $(($1 - 30000000)) ] && [ "$free" -le $(($1 + 30000000)) ]
}
meet_disk_leave() { # <bytes>: fills the small disk until that is left
  local free
  meet_disk_small || return 1
  free=$(meet_disk_free)
  is_number "$free" && [ "$free" -gt "$1" ] || return 1
  head -c $((free - $1)) /dev/zero >> "$work/meet-disk/ballast" && until_n 5 meet_disk_about "$1"
}
meet_disk_roomy() { local free; free=$(meet_disk_free); is_number "$free" && [ "$free" -ge 1100000000 ]; }
meeting_disk_full_fault() {
  local id counts why before after ended
  meet_disk_small || { echo "the sound does not go to the small disk, so nothing is filled"; return; }
  meet_disk_leave 900000000 || { echo "900 MB could not be left: $(meet_disk_free)"; return; }
  counts=$(meet_counts)
  meet call > /dev/null
  meet_ask || { echo "no card is up: $(rig_get /rig/meeting)"; return; }
  meet_answer Transcribe || { echo "no Transcribe on the card"; return; }
  until_n 10 meet_told "Nothing was recorded" "$MEET_NO_ROOM" \
    || { echo "with 900 MB left it does not say that nothing was recorded: $(rig_get /rig/meeting)"; return; }
  why=$(meet_nothing_since "$counts")
  if [ -n "$why" ]; then echo "with 900 MB left: $why"; return; fi
  clear_pill
  rm -f "$work/meet-disk/ballast"
  until_n 10 meet_disk_roomy || { echo "the small disk has no room again: $(meet_disk_free)"; return; }

  id=$(meet_begin)
  if [ -z "$id" ]; then echo "with room again no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  meet_disk_leave 600000000 || { echo "600 MB could not be left: $(meet_disk_free)"; return; }
  sleep 4
  meet_recording || { echo "it stopped with 600 MB left: $(rig_get /rig/meeting)"; return; }
  before=$(meet_clock)
  meet_disk_leave 250000000 || { echo "250 MB could not be left: $(meet_disk_free)"; return; }
  until_n 10 meet_closed || { echo "it goes on with 250 MB left: $(rig_get /rig/meeting)"; return; }
  after=$(meet_clock)
  meet_is '.state == "Closed(Fault(DiskFull))"' || { echo "it did not end for the disk: $(rig_get /rig/meeting)"; return; }
  until_n 10 meet_told "Recording stopped" "$MEET_NO_ROOM" || { echo "it does not say why it stopped"; return; }
  until_n 5 meet_sign_gone || { echo "the sign stays after the end"; return; }

  ended=$(task_db "SELECT ended_ms FROM meeting WHERE id = '$id'")
  if ! is_number "$ended" || [ "$ended" -lt $((before * 1000 - 2000)) ] || [ "$ended" -gt $((after * 1000 + 2000)) ]; then
    echo "its end is '$ended', and it stopped between second $before and $after"
    return
  fi
  why=$(meet_sound_whole "$id")
  if [ -n "$why" ]; then echo "$why"; return; fi
  meet_open "$id" || { echo "its page does not open"; return; }
  until_n 15 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME" || echo "the page shows as said: '$(meet_text)'"
}

# AC-14 (R-22, R-23): a dictation in the middle of a meeting is written as always. What the user's
# side said during it is not on the page, though the others are, and so is that side after it. The
# recognizer reads the file, so words it does not give are not in the sound. The rig gives the
# streams what the dictation says of itself; the queues of the real ones are not seen, nor the
# output that must not be muted.
dictated_words_stay_out() { meet_report dictated_words_stay_out "$(dictated_words_stay_out_fault)"; }
meet_dictations() { sql "SELECT count(*) FROM dictations WHERE state = 'done'"; }
meet_dictated_since() { [ "$(meet_dictations)" -gt "$1" ] 2> /dev/null; }
meet_dictating() { # looks more often than until_n
  local n
  for n in $(seq 1 100); do
    if meet_is .dictating; then return 0; fi
    sleep 0.05
  done
  return 1
}
dictated_words_stay_out_fault() {
  local id was
  was=$(meet_dictations)
  is_number "$was" || { echo "the dictations cannot be read"; return; }
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  # The key is held for 1.6 s, and a phrase takes 1. It begins once the dictation's microphone is
  # on, however slow the Mac: the real streams keep the last 0.2 s back to silence them, these do not.
  press || { echo "the rig sent no press"; return; }
  meet_dictating || { echo "no dictation began"; return; }
  meet say/me "$MEET_DICTATED" > /dev/null
  meet say/them "$MEET_THEM" > /dev/null
  until_n 60 meet_dictated_since "$was" || { echo "the dictation did not end well"; return; }
  until_n 20 pill_settled
  meet_recording || { echo "the dictation ended the recording: $(rig_get /rig/meeting)"; return; }
  meet_says me "$MEET_ME"
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }
  until_n 15 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME" || echo "the page shows as said: '$(meet_text)'"
}

# 1356 (AC-1, AC-3; spec 1293, R-40, R-43): a shorter time leaves the sound of today. The dates of
# that meeting are then put 31 days back, and its folder locked: at 30 days its sound is due and
# cannot be deleted, which the page says. Unlocked, the next look deletes it, and the page says that
# it is gone. Its text stays, and so does every other meeting's sound. Each change of the setting
# looks at once, as the daily job does (wiring.rs, tidy).
MEET_LEFT="The sound of this meeting could not be deleted yet."
MEET_SOUND_GONE="The sound of this meeting is gone."
meet_keep_sound() { # <how long>: false when the setting was not taken
  invoke meet_keep settings_set "{\"section\":\"meetings\",\"key\":\"keep_sound\",\"value\":\"$1\"}"
  [ "$(answer meet_keep)" = '{"ok":null}' ]
}
meet_kept() { task_db "SELECT sound FROM meeting WHERE id = '$1'"; } # <id>
meet_marked_gone() { [ "$(meet_kept "$1")" = gone ]; }
meet_no_folder() { [ -d "$(meet_folder)" ] && [ ! -e "$(meet_folder "$1")" ]; }
meet_make_old() { # <id>: as if it had been 31 days ago; prints how many meetings that changed
  sqlite3 "${data_dir:-$work/data}/hyperme.sqlite3" ".timeout 5000" \
    "UPDATE meeting SET started_ms = started_ms - 2678400000, ended_ms = ended_ms - 2678400000
     WHERE id = '$1' AND ended_ms IS NOT NULL; SELECT changes();" 2> /dev/null
}
old_meeting_sound_goes_and_a_failure_is_said() {
  local why
  why=$(old_meeting_sound_goes_and_a_failure_is_said_fault)
  [ ! -d "$(meet_folder)" ] || find "$(meet_folder)" -type d -exec chmod 700 {} +
  meet_keep_sound 30-days || why="${why:-the setting could not be put back}"
  meet_report old_meeting_sound_goes_and_a_failure_is_said "$why"
}
old_meeting_sound_goes_and_a_failure_is_said_fault() {
  local id all others
  id=$(meet_begin)
  if [ -z "$id" ]; then echo "no meeting began: $(rig_get /rig/meeting)"; return; fi
  meet_says them "$MEET_THEM"
  meet_stop "$id" || { echo "Stop did not close the streams"; return; }
  until_n 15 meet_text_is "Others: $MEET_THEM" || { echo "it was not read: '$(meet_text)'"; return; }
  until_n 15 meet_steps_over || { echo "its steps did not end"; return; }
  all=$(meet_files)
  others=$((all - $(meet_files "$id")))
  if [ "$others" -ge "$all" ]; then echo "it has no sound to delete"; return; fi

  meet_keep_sound 7-days || { echo "7 days was not taken: $(answer meet_keep)"; return; }
  sleep 3
  if [ "$(meet_kept "$id")" != kept ] || [ "$(meet_files)" != "$all" ]; then echo "sound of today was deleted"; return; fi

  [ "$(meet_make_old "$id")" = 1 ] || { echo "its dates could not be put back"; return; }
  chmod 000 "$(meet_folder "$id")" || { echo "its folder could not be locked"; return; }
  meet_keep_sound 30-days || { echo "30 days was not taken: $(answer meet_keep)"; return; }
  until_n 15 meet_marked_gone "$id" || { echo "at 31 days its sound is '$(meet_kept "$id")'"; return; }
  if meet_no_folder "$id"; then echo "the lock did not hold, so nothing can be seen to fail"; return; fi
  until_n 10 page_has home "$MEET_LEFT" || { echo "the page does not say that its sound could not be deleted"; return; }
  if page_has home "$MEET_SOUND_GONE"; then echo "the page says that the sound is gone, and it is there"; return; fi

  chmod 700 "$(meet_folder "$id")"
  meet_keep_sound 7-days || { echo "7 days was not taken again: $(answer meet_keep)"; return; }
  until_n 15 meet_no_folder "$id" || { echo "it was not tried again: $(meet_files "$id") files are left"; return; }
  until_n 10 page_has home "$MEET_SOUND_GONE" || { echo "the page does not say that the sound is gone"; return; }
  if ! meet_text_is "Others: $MEET_THEM"; then echo "its text changed: '$(meet_text)'"; return; fi
  if [ "$(meet_files)" != "$others" ]; then echo "other meetings had $others files, and now $(meet_files)"; fi
}

# #1502 AC-1, AC-2 (spec 1293, R-27, R-40): the choices in Settings, picked on the page. With Cloud
# the notes of a meeting are made by themselves. A limit that is met already asks first: until the
# press nothing is saved and no sound goes; after it the sound goes and the text stays. With the notes
# not made by themselves, and with Off, nothing of the next meeting is sent. Each choice is in config.toml, which the next launch reads.
MEET_KEEP="Keep the sound"
MEET_WRITES="Who writes the notes"
meet_settings() { { home_is_open || open_home home; } && until_n 10 settings_place meetings "!!document.querySelector('#meetings select')"; }
meet_pick() { # <the choice's name> <value>
  [ "$(js home "const e = document.querySelector('#meetings select[aria-label=\"$1\"]');
    if (e) { e.value = '$2'; e.dispatchEvent(new Event('change', { bubbles: true })); } return !!e")" = true ]
}
meet_tick() { # [the switch's name]: pressed; the notes' with none
  [ "$(js home "const e = document.querySelector('#meetings input[aria-label=\"${1:-Make the notes when a meeting ends}\"]');
    if (e && !e.disabled) e.click(); return !!e && !e.disabled")" = true ]
}
meet_in_config() { grep -Eq "^$1 = \"?$2\"?\$" "${data_dir:-$work/data}/config.toml" 2> /dev/null; } # <key> <value>
meet_asks() { [ "$(js home "return !!document.querySelector('#meetings-ask')")" = "$1" ]; } # <true|false>
meet_no_sound() { [ -d "$(meet_folder)" ] && [ "$(meet_files "$1")" = 0 ]; } # <id>
meet_whole() { # a meeting with words of both, read and with its steps over. Prints its id, or fails.
  local id
  id=$(meet_begin)
  [ -n "$id" ] || return 1
  meet_says them "$MEET_THEM"
  meet_says me "$MEET_ME"
  meet_stop "$id" && until_n 15 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME" && until_n 20 meet_steps_over && echo "$id"
}
the_meeting_settings_are_followed() {
  local why
  why=$(the_meeting_settings_are_followed_fault)
  # As the scenario had them, for the tests after it.
  invoke meet_back settings_set '{"section":"meetings","key":"cleanup","value":"off"}'
  [ "$(answer meet_back)" = '{"ok":null}' ] || why="${why:-the notes could not be put back}"
  invoke meet_back settings_set '{"section":"meetings","key":"make_notes","value":true}'
  [ "$(answer meet_back)" = '{"ok":null}' ] || why="${why:-the switch could not be put back}"
  invoke meet_back settings_set '{"section":"meetings","key":"keep_sound","value":"30-days"}'
  [ "$(answer meet_back)" = '{"ok":null}' ] || why="${why:-the limit could not be put back}"
  meet_report the_meeting_settings_are_followed "$why"
}
the_meeting_settings_are_followed_fault() {
  local id sent files traffic
  meet_settings || { echo "Settings does not show the meetings' choices"; return; }
  shot home meeting-settings > /dev/null
  if ! meet_pick "$MEET_WRITES" cloud || ! until_n 10 meet_in_config cleanup cloud; then echo "Cloud was not saved"; return; fi
  until_n 10 page_has home "After the call, the full text goes to" || { echo "the page does not say who gets the text"; return; }
  sent=$(meet_sent "$MEET_THEM")
  id=$(meet_whole) || { echo "no whole meeting with Cloud: $(rig_get /rig/meeting)"; return; }
  if [ "$(meet_step "$id" notes)" != "done" ]; then echo "with Cloud its notes are '$(meet_step "$id" notes)'"; return; fi
  if [ "$(meet_sent "$MEET_THEM")" != $((sent + 1)) ]; then echo "with Cloud its text is in $(meet_sent "$MEET_THEM") requests, $sent before"; return; fi

  files=$(meet_files "$id")
  if [ -z "$files" ] || [ "$files" = 0 ]; then echo "it has no sound to delete"; return; fi
  meet_settings || { echo "Settings does not open again"; return; }
  meet_pick "$MEET_KEEP" until-notes || { echo "no choice for the sound"; return; }
  until_n 10 meet_asks true || { echo "a limit that is met already does not ask"; return; }
  sleep 2
  if [ "$(meet_files "$id")" != "$files" ]; then echo "sound was deleted before the yes"; return; fi
  if meet_in_config keep_sound until-notes; then echo "the limit was saved before the yes"; return; fi
  meet_press '#meetings-ask' "Delete sound" || { echo "no Delete sound"; return; }
  until_n 10 meet_in_config keep_sound until-notes || { echo "the limit was not saved after the yes"; return; }
  until_n 15 meet_no_sound "$id" || { echo "$(meet_files "$id") files of its sound are left"; return; }
  if ! meet_open "$id" || ! until_n 10 meet_text_is "Others: $MEET_THEM"$'\n'"Me: $MEET_ME"; then
    echo "its text went with the sound: '$(meet_text)'"
    return
  fi

  if ! meet_settings || ! meet_tick || ! until_n 10 meet_in_config make_notes false; then echo "the notes' switch was not saved"; return; fi
  traffic=$(meet_traffic)
  meet_whole > /dev/null || { echo "no whole meeting without its notes: $(rig_get /rig/meeting)"; return; }
  sleep 3
  meet_quiet "$traffic" || { echo "with the notes' switch off something was sent: $traffic, then $(meet_traffic)"; return; }
  if ! meet_settings || ! meet_tick || ! until_n 10 meet_in_config make_notes true; then echo "the notes' switch was not saved again"; return; fi

  if ! meet_settings || ! meet_pick "$MEET_WRITES" off || ! until_n 10 meet_in_config cleanup off; then
    echo "Off was not saved"
    return
  fi
  traffic=$(meet_traffic)
  meet_whole > /dev/null || { echo "no whole meeting with Off: $(rig_get /rig/meeting)"; return; }
  sleep 3
  meet_quiet "$traffic" || echo "with Off something was sent: $traffic, then $(meet_traffic)"
}

# start_of <test>: the start a test runs in (scripts/rig-e2e.sh): `main`, `slow` or `two`; none
# for a test that runs in whichever is running.
start_of() {
  case "$1" in
    account_off_while_writing_ends_the_draft | save_asks_gmail_and_saves_once) echo slow ;;
    a_slow_sync_does_not_hold_alerts | a_redraw_of_home_keeps_the_alert) echo slow ;;
    drafts_off_for_one_account_keeps_the_other | drafts_off_before_approval_saves_nothing) echo two ;;
    a_sign_in_without_compose_reads_drafts_as_off) echo grant ;;
    deep_red_*) echo deepred ;;
    deep_draft_* | deep_ask_* | deep_servers_* | deep_task_* | deep_old_record_* | deep_folder_* | deep_folders | deep_page_* | deep_check_* | deep_privacy_* | deep_key_* | drafts_off_ends_a_deep_draft | drafts_off_before_the_start_card) echo deep ;;
    transcribe_card_and_alerts) echo deep ;;
    meeting_side_lost | meeting_disk_full) echo meetdisk ;;
    a_limit_is_cleaned_by_the_fallback) echo limit ;;
    a_limit_without_fallback_says_so) echo limitraw ;;
    a_long_dictation_is_pasted_in_paragraphs) echo paragraphs ;;
    a_saved_key_keeps_its_works_line) echo keysave ;;
    remember_not_in_their_folder | remember_unknown_name | remember_a_fact | remember_something_private | \
      remember_something_to_do | remember_the_other_way) echo knowledge ;;
    learning_is_off | learn_from_a_question | learning_settings | knowledge_page | a_synced_folder | \
      deleted_by_hand | forget_everywhere | \
      forget_a_to_do_that_speaks | forget_while_chat_is_used) echo knowledge ;;
    privacy_names_the_automatic_commands_provider | a_commands_test_checks_the_model_picked) echo auto ;;
    a_spoken_command_reaches_only_the_commands_host | the_commands_model_is_set_under_advanced) echo auto ;;
    the_selected_text_goes_only_when_the_words_refer_to_it) echo selected ;;
    the_no_key_card_opens_the_key_box | the_could_not_start_card_opens_advanced) echo nokey ;;
    panel_tabs_show_the_seed | panel_todo_follows_a_change | no_web_sheet_with_the_native_panel) echo panel ;;
    panel_header | panel_event_card_says_when | panel_retry_after_a_failed_read) echo panel ;;
    panel_join_and_review | panel_tick_and_undo | panel_github_close_needs_yes) echo panel ;;
    panel_undo_after_a_reopen | panel_closed_issue_offers_nothing | panel_github_yes_click_closes) echo panel ;;
    panel_mail_row_actions | panel_mail_more_menu | panel_mail_summarise) echo panel ;;
    panel_draft_takes_the_frame | home_follows_a_typed_task | panel_reads_again_on_the_minute) echo panel ;;
    panel_rereads_after_a_sleep) echo panel ;;
    panel_parked_draft_returns) echo panel ;;
    # Spec 1049 AC-10a, Q-8: ⌘↑ on the selected waiting item and mail row, after panel_join_and_review.
    panel_pop_out_opens_waiting_and_mail) echo panel ;;
    panel_date_turns) echo dayturn ;;
    # Spec 1049 AC-7 (the opening tab): a day that turns while the panel is closed.
    panel_opens_on_the_right_tab) echo tabturn ;;
    panel_todo_ten_rows) echo panel-twelve ;;
    panel_join_refused_says_why) echo panel-http ;;
    web_sheet_keeps_its_tab_and_waiting | a_ticket_waits_for_its_account) echo websheet ;;
    panel_todo_empty | panel_dictations_empty | panel_chat_empty | knowledge_on_a_fresh_install) echo empty ;;
    history_off_loads_in_pages | a_cancelled_dictation_leaves_nothing_with_history_off) echo historyoff ;;
    undo_outlasts_what_rises) echo historyoff ;;
    a_dictation_does_not_wait_for_the_rebuild) echo rebuild ;;
    a_dictation_after_the_morning_card_does_not_wait_for_the_rebuild) echo rebuildmorning ;;
    panel_dictation_actions | panel_dictations_follow_new_ones | a_failed_dictation_offers_retry_in_the_menu) echo dictations ;;
    esc_after_the_release_can_be_undone) echo dictations ;;
    panel_chat_shows_the_thread | panel_chat_click_copies | panel_ask_reaches_chat) echo chat ;;
    panel_ask_command_card | panel_dictation_into_box | panel_pop_out | panel_microphone_dictates) echo chat ;;
    # Spec 1049 AC-10a, Q-8: ⌘↑ on a selected row, after panel_pop_out.
    panel_pop_out_opens_the_row | panel_letter_after_return) echo chat ;;
    panel_chat_retry_reads_again | panel_box_waits_for_a_dictation) echo chat ;;
    panel_box_takes_a_dictation | panel_idle_close) echo idle ;;
    panel_opens_at_the_remembered_size | panel_keeps_the_size_short_of_room) echo size ;;
    panel_after_an_update_from_0_3_4 | knowledge_after_an_update) echo update ;;
    panel_holds_cards) echo cards ;;
    the_rig_moves_the_clock | the_rig_fails_the_task_store) echo cards ;;
    todo_alerts_ahead_and_on_time | todo_set_late_alerts_on_time) echo cards ;;
    closed_todo_takes_its_alert | alert_without_the_store) echo cards ;;
    missed_alerts_come_back_as_one | a_missed_reminder_comes_back) echo cards ;;
    alert_waits_for_someone | everything_held_rises_as_one | alert_time_adds_up) echo cards ;;
    a_mixed_alert | alerts_at_once | a_joining_moment_takes_no_old_press) echo cards ;;
    alert_answers_the_first_key | keys_after_a_dictation) echo cards ;;
    an_alert_outlives_a_restart | morning_card_counts_as_the_alert) echo cards ;;
    an_alert_never_covers_an_answer | a_join_passes_a_draft_and_no_word_is_lost) echo giveway ;;
    alert_settings) echo cards ;;
    a_call_holds_todos) echo cards ;;
    pause_alerts) echo pause ;;
    calendar_reminder_alerts) echo calendar ;;
    put_off_from_home | put_off_to_a_chosen_day | put_off_from_the_panel) echo cards ;;
    later_on_an_alert | pick_a_day_from_an_alert | later_at_its_time) echo cards ;;
    later_on_several | later_done_card) echo cards ;;
    remind_me_by_voice | remind_me_of_it | later_with_no_time_asks) echo cards ;;
    put_off_below_the_line | put_off_comes_back_once | a_due_time_by_voice_brings_it_back) echo cards ;;
    panel_shortcut_hyper_hidden | an_old_length_limit_is_raised) echo hidden ;;
    the_first_dictation_pastes_while_the_app_is_busy | the_keyboard_claims_follow_the_panel) echo hidden ;;
    the_ask_box_waits_out_a_paste | a_trickling_retry_ends_at_its_limit) echo hidden ;;
    a_dictation_at_its_limit_counts_down | a_hands_free_dictation_counts_down) echo countdown ;;
    meeting_needs_a_yes | meeting_is_read_after | meeting_sound_never_leaves) echo meetings ;;
    meeting_words_not_in_traces | a_late_start_is_closed | words_after_hang_up_are_gone) echo meetings ;;
    a_deleted_meeting_is_neither_read_nor_sent | a_question_left_open_is_asked_again) echo meetings ;;
    killed_inside_the_hold | meeting_survives_a_crash) echo meetings ;;
    a_call_still_running_is_asked_again | transcribe_card_by_itself | meeting_todos_wait_apart) echo meetings ;;
    a_whole_meeting | close_on_the_card_is_a_no | no_sign_no_recording | dictated_words_stay_out) echo meetings ;;
    old_meeting_sound_goes_and_a_failure_is_said | live_text_is_not_stored) echo meetings ;;
    the_meeting_settings_are_followed) echo meetings ;;
    notes_too_long_for_a_service | another_service_makes_the_notes) echo meetings ;;
    notes_say_that_the_second_request_failed) echo meetings ;;
    a_stalled_dictation_ends_at_the_release | a_stalled_dictation_ends_at_its_limit) echo stall ;;
    esc_ends_a_stalled_dictation | a_held_loop_keeps_the_sound_at_the_limit) echo stall ;;
    a_held_loop_keeps_the_release) echo countdown ;;
    a_near_form_of_the_name_routes) echo name ;;
    a_dictation_through_assemblyai_reaches_history) echo assemblyai ;;
    chat_answers_in_the_language_of_the_question) echo lang ;;
    agent_switch_model_refused) echo lang ;;
    agent_door_closed | agent_follow_up_refused_when_off | agent_answers_from_calendar | agent_cancel | agent_paste_as_text) echo agent ;;
    agent_first_answer_kept_when_replaced | agent_door_typed | agent_data_path) echo agent ;;
    agent_partial_list | agent_answers_from_todos | agent_whole_day_question_asks_no_model | agent_needs_model) echo agent ;;
    clear_chats_leaves_the_dictations | a_question_over_a_mails_chat_stays_in_it) echo agent ;;
    agent_goes_on_from_the_card_of_a_change) echo agent ;;
    agent_answers_from_mail) echo agent ;;
    agent_todo_from_event | agent_no_false_done | agent_change_with_keep_chats_off) echo agent ;;
    agent_draft_waits_for_enter | agent_hostile_draft | agent_two_marcos) echo agent ;;
    agent_two_things | agent_forbidden_tools) echo agent ;;
    agent_draft_after_a_new_sign_in | agent_account_off_stops_its_answer) echo agenttwo ;;
    agent_disconnect_ends_its_chats) echo agenttwo ;;
    agent_draft_ends_with_its_chat | agent_draft_may_have_been_saved | agent_draft_of_an_account_gone) echo agentslow ;;
    agent_event_is_in_the_calendar_at_once) echo agentslow ;;
    agent_change_of_a_deleted_chat | agent_card_waits_for_a_dictation | agent_another_card_stays) echo agent ;;
    agent_replaced_with_keep_chats_off | agent_deleted_chat_stops_its_answer | agent_change_that_may_be_there) echo agent ;;
    agent_two_accounts | agent_chat_of_an_account_turned_off) echo agenttwo ;;
    agent_event_waits_for_enter | agent_hostile_change | agent_change_after_a_new_sign_in) echo agenttwo ;;
    agent_read_approval | agent_hostile_read | agent_label_survives | agent_chat_after_a_new_sign_in) echo agenttwo ;;
    the_languages_switch_reaches_the_next_dictation) echo languages ;;
    the_apps_tools_are_the_systems | the_reopen_script_opens_a_bundle) echo "" ;;
    a_link_opens_in_the_browser | show_in_finder_opens_the_folder) echo "" ;;
    a_saved_report_is_where_the_panel_says | the_first_half_saw_nothing_forbidden) echo "" ;;
    the_alerts_part_saw_nothing_forbidden | the_deep_part_saw_nothing_forbidden) echo "" ;;
    the_agent_part_saw_nothing_forbidden) echo "" ;;
    the_google_stand_in_saw_nothing_forbidden | restart_quits_a_test_copy) echo "" ;;
    *) echo main ;;
  esac
}

# Issue 1496: e2e.yml runs the tests in five parts, called halves since there were two, each on a
# Mac of its own. A start is never cut: this is the one place that says which half it is in, balanced
# by the minutes measured (docs/themes/platform-build-tests.md). A test added to one of these starts needs nothing here; a
# new start needs its line, and scripts/test-rig-e2e.sh is red without it.
halves="1 2 3 4 5"
half_of_start() {
  case "$1" in
    main | slow | two | name | languages | assemblyai | grant | lang | limit | limitraw) echo 1 ;;
    paragraphs | auto | nokey | keysave | panel | dayturn) echo 1 ;;
    giveway | countdown | stall | rebuildmorning) echo 1 ;;
    # deepred is the last start, and the run's own end tests go with it.
    rebuild | selected | deepred) echo 2 ;;
    tabturn | panel-twelve | panel-http | empty | historyoff | dictations) echo 2 ;;
    idle | size | update | meetings | pause | calendar) echo 2 ;;
    # The alerts take 24 minutes. They have no Google account, and the end check needs a record of one.
    cards | websheet) echo 3 ;;
    # Deep tasks, whose tests of the check of Claude Code (spec 507-check-it) take their time.
    # And what the longer parts have no room for: two meetings that go wrong, the panel's chat, the
    # hidden bubble and the knowledge base (spec 12).
    deep | meetdisk | chat | hidden | knowledge) echo 4 ;;
    # The agent's three (spec 922), not timed yet: a slow one must not take the others' tests with it.
    agent | agenttwo | agentslow) echo 5 ;;
    *) return 1 ;;
  esac
}
# part_line <half>: the line of a half's report that says so, for scripts/rig-ledger.sh, which fails
# the run when the other half is not there. A whole run has no such line.
part_line() { echo "# part $1 of $(echo "$halves" | wc -w | tr -d ' ')"; }
# tests_of <half>: that half's tests, in the order of $tests. A test with no start of its own goes
# with the start before it, which it runs in; the end checks of 1, 3, 4 and 5 come last in them. Fails,
# saying why, on a half that does not exist and on a start that is in none.
tests_of() {
  local t start half="" own=""
  case " $halves " in *" ${1:-none} "*) ;; *) echo "there is no half '${1:-}' (halves: $halves)" >&2; return 1 ;; esac
  for t in $tests; do
    case "$t" in
      the_first_half_saw_nothing_forbidden) if [ "$1" = 1 ]; then own="$own $t"; fi; continue ;;
      the_alerts_part_saw_nothing_forbidden) if [ "$1" = 3 ]; then own="$own $t"; fi; continue ;;
      the_deep_part_saw_nothing_forbidden) if [ "$1" = 4 ]; then own="$own $t"; fi; continue ;;
      the_agent_part_saw_nothing_forbidden) if [ "$1" = 5 ]; then own="$own $t"; fi; continue ;;
    esac
    start=$(start_of "$t")
    if [ -n "$start" ] && ! half=$(half_of_start "$start"); then
      echo "the start '$start' ($t) is in no half: name it in half_of_start (scripts/rig-e2e-lib.sh)" >&2
      return 1
    fi
    if [ "$half" = "$1" ]; then own="$own $t"; fi
  done
  echo "${own# }"
}

# AC-32: the packet capture, scripts/rig-capture.sh. Started by scripts/rig-e2e.sh before the app.
# shellcheck source=scripts/rig-capture.sh
. "$(dirname "${BASH_SOURCE[0]}")/rig-capture.sh"
capture_pid=""
capture_start() {
  # Every interface but loopback, where the app talks to its stand-ins and the driver all run
  # long (the first run's capture held none of this script's own request among that traffic).
  # pktap takes at most 8 interfaces: those that are up, or all of them (loopback then left out
  # by text, off_loopback) when there are more.
  local ifs
  ifs=$(ifconfig -lu | tr ' ' '\n' | grep -vx lo0 | paste -sd, -)
  if [ -z "$ifs" ] || [ "$(echo "$ifs" | tr ',' '\n' | grep -c .)" -gt 8 ]; then ifs=all; fi
  say "#   capturing on pktap,$ifs"
  if rig_capture_start "$work" "$ifs"; then
    capture_pid=$rig_capture_pid
  else
    say "#   tcpdump did not start: $(tr '\n' ' ' < "$work/tcpdump.err" 2> /dev/null)"
  fi
}
capture_stop() {
  rig_capture_stop
  capture_pid=""
}
# A packet line names its interface first, then its process and the one it acts for: "(en0,
# proc curl:15922, eproc ...". The app talks to its own stand-ins and the driver on loopback, so
# lo0's lines are not counted; anything else of the app's, by pid or by name, is.
off_loopback() { grep -v '^[^(]*(lo0,' "$work/packets.txt" 2> /dev/null; }
app_packets() { off_loopback | grep -E "proc [^,:]*:$1[,:)]|proc hyperme:"; }
# The capture saw this script's own request to the internet, so an empty one cannot pass.
# Counted, not `grep -q`: under rig-e2e.sh's pipefail an early exit of grep -q fails the pipe
# with the first grep's SIGPIPE on a large capture (the third hosted run).
capture_saw_curl() { [ "$(off_loopback | grep -c 'proc curl:')" -gt 0 ]; }

# AC-32: no sign of a real account. The record holds calls and no forbidden line; the real
# Keychain was not called; and the capture, which saw this script's own request to the internet,
# saw no packet of the app beyond loopback. Ends the capture (nothing_forbidden <test>, below).
# keep_keychain <start>: the start's count of real Keychain calls, kept before scripts/rig-e2e.sh
# stops it for the next start, so the end check, which runs in the last start, reads them all.
keep_keychain() {
  local calls
  calls=$(rig_get /rig/keychain-calls)
  echo "$1 ${calls:-none}" >> "$work/keychain-counts"
}
# Every start's record: the main start's and each start of its own (scripts/rig-e2e.sh).
all_records() { cat "$work/data/google-calls.jsonl" "$work"/*/data/google-calls.jsonl 2> /dev/null; }
nothing_forbidden() {
  local t=$1 calls earlier app_pid=$pid
  calls=$(rig_get /rig/keychain-calls)
  calls=${calls:-none}
  earlier=$(awk '$2 != "0"' "$work/keychain-counts" 2> /dev/null | head -1)
  if [ -n "$capture_pid" ]; then
    curl -s -o /dev/null --max-time 10 https://github.com || true
    sleep 2
    capture_stop
    capture_ran=yes
  fi
  if [ "$(all_records | jq -c 'select(.rpc == "tools/call")' 2> /dev/null | grep -c .)" -lt 1 ]; then
    not_ok "$t" "the stand-in's records hold no tool call, so they cannot vouch for anything"
  elif [ -n "$(all_records | jq -c 'select(.forbidden == true)' 2> /dev/null)" ]; then
    not_ok "$t" "a forbidden line in a record: $(all_records | jq -c 'select(.forbidden == true)' 2> /dev/null | head -1)"
  elif [ "$calls" != 0 ]; then
    not_ok "$t" "the real Keychain was called (the rig counted: $calls)"
  elif [ -n "$earlier" ]; then
    not_ok "$t" "the real Keychain was called in an earlier start, or its count was not read (start and count: $earlier)"
  elif [ "${capture_ran:-}" != yes ]; then
    not_ok "$t" "no packet capture ran"
  elif [ -n "$(rig_capture_lost "$work")" ]; then
    not_ok "$t" "$(rig_capture_lost "$work")"
  elif ! capture_saw_curl; then
    not_ok "$t" "the capture did not see this script's own request: it cannot vouch for the app's ($(grep -c . "$work/packets.txt" 2> /dev/null) lines, $(grep -c curl "$work/packets.txt" 2> /dev/null) with curl; tcpdump: $(tail -3 "$work/tcpdump.err" 2> /dev/null | tr '\n' ' '); first: $(head -1 "$work/packets.txt" 2> /dev/null | cut -c1-160))"
  elif [ -n "$(app_packets "$app_pid")" ]; then
    not_ok "$t" "$(app_packets "$app_pid" | grep -c .) packets of the app beyond loopback, first: $(app_packets "$app_pid" | head -1)"
  else
    ok "$t"
  fi
}
the_google_stand_in_saw_nothing_forbidden() { nothing_forbidden the_google_stand_in_saw_nothing_forbidden; }
# Issue 1496, AC-2: the same for the starts of the other parts, which the second's Mac
# never ran, and no tool of the app's but the system's in them (#1301): the_apps_tools_are_the_systems,
# a test of the second, reads only that part's.
the_first_half_saw_nothing_forbidden() { part_saw_nothing_forbidden the_first_half_saw_nothing_forbidden; }
the_alerts_part_saw_nothing_forbidden() { part_saw_nothing_forbidden the_alerts_part_saw_nothing_forbidden; }
the_deep_part_saw_nothing_forbidden() { part_saw_nothing_forbidden the_deep_part_saw_nothing_forbidden; }
the_agent_part_saw_nothing_forbidden() { part_saw_nothing_forbidden the_agent_part_saw_nothing_forbidden; }
part_saw_nothing_forbidden() {
  local t=$1
  if [ -s "$work/other-tools.txt" ]; then
    not_ok "$t" "other tools ran: $(sort -u "$work/other-tools.txt" | tr '\n' ' ')"
  else
    nothing_forbidden "$t"
  fi
}

# driver_up: waits for the driver of the app just started and opens its session; fails when it did
# not answer in 60 s.
ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
pill_up() { [ "$(js pill "return document.readyState")" = '"complete"' ]; }
driver_up() {
  until_n 60 ready || return 1
  session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
  until_n 30 pill_up || say "#   the pill's page did not say complete in 30 s"
}

# tally: each listed test reported exactly once, as `ok` or `not ok`; one missing or reported
# twice is a failure of its own. A run with no test, or a test left out, is red.
tally() {
  local t n
  for t in $tests; do
    n=$(grep -cE "^(not )?ok $t\$" "$tap")
    if [ "$n" -ne 1 ]; then not_ok "$t" "reported $n times, not once"; fi
  done
}

# Spec 1049, slice 1: checks added red before the slice that makes them pass. rig/awaiting-checks.txt
# names them, one a line, `<e2e|live>::<check> <spec>/<slice>`. A listed check must report
# `not ok` exactly once, from its own run: then it is not red. It is red when it reports `ok` (the
# slice that makes it pass takes it off the list in its own pull request), is not reported, is
# reported more than once or is not measured. A name on the list that is no check, a line that
# does not read, or a list that cannot be read, is red too. RIG_AWAITING names another list (tests).
AWAITING=${RIG_AWAITING:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)/rig/awaiting-checks.txt}

# awaiting_names <e2e|live>: that kind's awaiting checks, one a line; fails, saying why, when the
# list cannot be read or a line of it is not `<e2e|live>::<check> <spec>/<slice>`.
awaiting_names() {
  [ -r "$AWAITING" ] || { echo "the awaiting list $AWAITING cannot be read"; return 1; }
  awk -v k="$1" '
    { sub(/#.*/, ""); sub(/[ \t]+$/, "") }
    $0 == "" { next }
    $0 !~ /^(e2e|live)::[a-z0-9_]+ [0-9]+\/[0-9]+[a-z]?$/ { print "line " NR " of the awaiting list does not read: " $0; bad = 1; next }
    index($1, k "::") == 1 { names[++n] = substr($1, length(k) + 3) }
    END { if (bad) exit 1; for (i = 1; i <= n; i++) print names[i] }' "$AWAITING"
}

# awaiting_slice <e2e|live> <check>: the `<spec>/<slice>` that check awaits.
awaiting_slice() {
  awk -v c="$1::$2" '{ sub(/#.*/, "") } $1 == c { print $2; exit }' "$AWAITING" 2> /dev/null
}

# awaited <report> <check>: 0 when the report holds `not ok <check>` exactly once, from the check
# itself, and no `ok` line for it. The `not ok` a verdict writes for a check that did not report
# once (tally's and live_verdict's, followed by "reported N times, not once") is not the check's.
awaited() {
  awk -v t="$2" '
    after && /^#   reported [0-9]+ times, not once$/ { marked = 1 }
    { after = 0 }
    $0 == "not ok " t { no++; after = 1; next }
    $0 == "ok " t || index($0, "ok " t " #") == 1 { other++ }
    END { exit !(no == 1 && !other && !marked) }' "$1"
}

# e2e_verdict: the end to end run's verdict on its report ($tap) for its tests ($tests): each test
# `ok` exactly once and never `not ok`, but an awaiting one `not ok` exactly once (above). Says
# each fault, and each awaiting test, on stdout; status 0 only when all hold. $tests may be one half
# (tests_of): an awaiting test of the other half is then no fault, and a test that reported without
# being listed is one (issue 1496). scripts/rig-e2e.sh's
# exit and e2e.yml's step both judge by it.
e2e_verdict() {
  local names t bad=0 ok_n not_n
  if ! names=$(awaiting_names e2e); then
    echo "$names"
    return 1
  fi
  if [ -z "$tests" ]; then
    echo "no test is listed"
    return 1
  fi
  for t in $names; do
    case " $tests $every_test " in
      *" $t "*) ;;
      *) echo "$t is on the awaiting list, but no test of that name is listed"; bad=1 ;;
    esac
  done
  for t in $tests; do
    if printf '%s\n' "$names" | grep -qx "$t"; then
      if grep -qx "ok $t" "$tap"; then
        echo "$t passes now: take it off rig/awaiting-checks.txt in this pull request"
        bad=1
      elif awaited "$tap" "$t"; then
        echo "$t awaits spec $(awaiting_slice e2e "$t" | sed 's|/| slice |'): not ok, as expected"
      else
        echo "$t awaits a slice, but did not report not ok exactly once"
        bad=1
      fi
    else
      ok_n=$(grep -cx "ok $t" "$tap")
      not_n=$(grep -cx "not ok $t" "$tap")
      if [ "$ok_n" != 1 ] || [ "$not_n" != 0 ]; then
        echo "$t did not report ok exactly once"
        bad=1
      fi
    fi
  done
  while IFS= read -r t; do
    case " $tests " in
      *" $t "*) ;;
      *) echo "$t reported, but it is not a test of this run"; bad=1 ;;
    esac
  done < <(sed -nE 's/^(not )?ok ([a-z0-9_]+)$/\2/p' "$tap" | sort -u)
  return "$bad"
}
