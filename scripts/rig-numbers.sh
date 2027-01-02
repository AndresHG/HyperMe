#!/bin/bash
# Throwaway branch, never merged. Runs single end to end tests by number, each in a fresh start of the app:
#   bash scripts/rig-numbers.sh <rig build with the driver> <work folder> <part>
# The rows of rig/numbers.tsv with that part: number, start, test, the transcript it starts from, the test to run
# before it, how many runs must agree, and how the first sentence of a red begins (after ~, what it holds; | between
# two). A test runs with number 0 before its first row. What is printed and kept is the number, the test and the result.
# Made from scripts/rig-e2e.sh.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/rig-numbers.sh

if [ $# -ne 3 ]; then
  echo "usage: bash scripts/rig-numbers.sh <rig build with the driver> <work folder> <part>" >&2
  exit 2
fi
# Absolute, as a restart would start it (current_exe), so the Restart test can look for it.
binary="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
mkdir -p "$2"
work=$(cd "$2" && pwd -P)
# #820: an installed HyperMe reached by any path refuses to start.
export HYPERME_REQUIRE_TEST_COPY=1

# Spec 1049 AC-7: HyperMe's day starts at 04:00 (spec 92), so a run that starts between midnight and
# 04:00 would see the day before's date and calendar, and the seed's event later today (rig/google.rs,
# `later_today`) would fall outside it. The hosted runner keeps UTC; the run takes a fixed zone in
# which it starts near noon, for the app, the stand-ins and the checks' own `date` alike, so its
# day is the calendar day for hours. How To do behaves between midnight and 04:00 is a question for
# Home's Today, not this run.
utc_hour=$((10#$(date -u +%H)))
offset=$((12 - utc_hour))
if [ "$offset" -gt 0 ]; then export TZ="Etc/GMT-${offset}"; else export TZ="Etc/GMT+$((-offset))"; fi
echo "# local zone for this run: $TZ ($(date '+%F %H:%M'))"

# A port of this run's own, so another server on a fixed port cannot answer for the driver.
port=$((20000 + RANDOM % 20000))
base="http://127.0.0.1:$port"
cleaned="Remind me to water the plants on Friday."
question="Hyper, what is a leap year?"
# Issue 1021, AC-5: a dictation whose transcript opens with a near form of the name no list
# holds, then a command (not a question, which takes another path), in a start of its own
# (`name`).
near_name="Kyper, add buy oat milk to my list"
near_name_cleaned="Kyper, add buy oat milk to my list."
# The words of a Draft in slice 4's own starts (the cleanup stand-in's answer).
reply="Thanks, Thursday at one works."
tap="$work/e2e.tap"
pid=""
session=""
baseline=0
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
nr_top=$work
nr_part=$3
nr_number=0
nr_launches=0
trap 'stop; meet_disk_gone' EXIT

# scenario <start>: writes that start's scenario and prints its path. `main`: the scripted press
# (20 s after the start, before any window is opened, so nothing of the app's own is in front when
# its words are pasted) and one Google account. `name` (issue 1021, AC-5): the same press, with a
# transcript that opens with a near form of the name no list holds. `languages` (issue 1025): plain
# words pressed twice, at 20 s and at 110 s, so the page can turn the languages switch off between
# the two. Spec 975 slice 4's own starts, each with its own
# folders: `slow`, get_thread answering after 4 s and create_draft asking Gmail's approval once
# (AC-25, AC-28); `two`, a second account and create_draft asking once (AC-29, AC-30); `grant`,
# every sign-in granted mail and calendar but not compose (#990); `lang`, the cleanup stand-in
# answering by the language Chat's rules name (#971). Their cleanup words are a reply, which a
# Draft's preview shows. Issue #1036's `limit` (two presses, the cleanup model answering
# 429, a cleanup fallback) and `limitraw` (one press, no fallback). Issue 1179's `paragraphs`: one
# press whose cleanup answers a long block, which the app pastes in paragraphs. Spec 1049's `panel`, no press:
# the quick panel's tests click Hyper, which must not leave a sheet open for another start's
# tests. Its seed is To do's of AC-7 (panel_seed_ready waits for it): rig/google/panel.toml (one
# thread waiting, an event later today with a meeting link), a second Google account `work` whose
# calendar asks for an OK the app never gives ("Needs your OK"), the stand-in GitHub issues server
# with one open issue (rig/github/panel.toml) and one overdue task. `panel-twelve` is the same
# with eight more tasks for today: twelve rows. `panel-http` is `panel` with the event's meeting
# link on plain http:// (rig/google/panel-http.toml), which Join refuses (7.6's red line).
# `websheet` is `panel` launched with HYPERME_NATIVE_PANEL=0: the web quick sheet, the way back
# until 0.4 removes it. `update`, no press and no Google account: its test leaves the folder as
# 0.3.4 did and starts the app again, as an update does. `empty`, no press and no Google account: To do has
# nothing (AC-7's empty line). `dayturn`, no press, no Google account and one overdue task, with
# the day starting 3 to 4 minutes after the scenario is written (the header's date turn).
# `tabturn`, no press, no Google account and no task, with the day starting 2 to 3 minutes after
# the scenario is written (the opening tab at a new day, AC-7). `hidden`, no timed press (its tests press, /rig/press), with Hyper hidden ("Show while
# idle" off, AC-10b) and the length limit as 0.3.2 wrote it (#1233). `countdown` (#1233), Hyper
# hidden: one press held past a limit of 30 s, then a double tap left to reach it. `stall` (#1481),
# Hyper hidden, no timed press and a limit of 18 s: its tests hold the key while speech reads nothing. Spec 1037's
# `auto`, no timed press: its config is made Automatic after its first launch (start_app), and its
# command is pressed when its test asks (/rig/press). Spec 1037's `nokey`, no press: Automatic's
# config as `auto`'s, whose scored stand-in's key is never saved; its test picks that stand-in while
# the app runs (the rig refuses to start on a task sent elsewhere than the cleanup stand-in), so a
# typed command shows "Commands have no key" (#1086). Spec 12's `knowledge`, no press and no Google
# account: the calls of "remember" and the facts of one question. #1146's `keysave`, no press: the same
# Automatic config, whose scored stand-in's key its one test saves on the Language model page.
# Spec 1049's `dictations` (AC-7, slice 4), no timed press and no Google account: its test presses
# three times (/rig/press); the speech stand-in answers the first two sessions with the short and
# the long words and later ones with the retried words, 3 s after each end of speech so
# "Retrying…" stays long enough to read, and the cleanup stand-in answers each by its words
# (`said_has`, newest first, since a request may also carry the text before the cursor, an earlier
# dictation's). Spec 1049's `chat` (slice 5), no timed press and no Google account: its first test
# asks three questions through the box's command, and the cleanup stand-in answers each by its
# words (newest first: a request carries the thread's earlier turns), the fourth question's answer
# streamed a word at a time (`piece_ms`), and a dictation's words; the speech stand-in says
# BOX_SAID 1.5 s after each end of speech, so the box's "Writing…" can be read. `cards`, no press
# and no Google account: one task due 11 to 12 minutes after the scenario is written (`due_at`),
# whose nudge rises ten minutes before, at the time in cards/nudge.at; it keeps the quiet time of
# two minutes, since its panel stays open about a minute. #1333's `historyoff`, no press of its own and no
# Google account: history is off over a store of failed dictations (start_app). #1429's `rebuild`, no
# timed press: its second launch is over old stores (start_app); `rebuildmorning` is the same, for the test
# with the morning card. `idle` is `chat`
# with no thread and a quiet time of PANEL_IDLE_S (HYPERME_RIG_SHEET_IDLE_MS). `size` (spec 1049
# slice 6), no press, no Google account and no task: its test saves the panel's size and starts the
# app again on the same folder. `pause` (spec 1291 slice 7), the same: its test pauses the alerts and
# starts the app again; no morning card comes (no_morning_card). `calendar` (AC-27), no press: one account
# with only a calendar, whose events have reminders (rig/google/reminders.toml).
# Spec 507's `deep`, no press: the small stand-in for Claude Code
# (fake_agent, built beside the app) in deep/agent, an invented project in deep/project, and Gmail
# saving without asking; meetings are scripted as in `meetings` (#1587). `deepred`, no press: the same with the invented mails, project and agent of
# the red team (rig/deep/attacks.json).
# Spec 1293's `meetings`, one press and no Google account: its
# streams and recognizer are made up, and the cleanup stand-in answers with notes a request that
# holds what was said. `meetdisk` is the same, and its sound goes to a small disk of its own
# (meet_disk_make), which its second test fills.
# Spec 922's `agent`, no timed press: its config gets a
# model that may run the agent after its first launch (agent_config); its tests press in the order
# of AGENT_SPOKEN, one transcript a press; the models' calls and words are the lib's
# (agent_script), and its calendar and mail are rig/google/agent.toml (agent_seeds); a test that reads a step holds the
# calendar or the model until it has (hold_back, let_go). `agenttwo` is the same with a second
# account, with other mail (rig/google/agent-studio.toml) that asks for an OK before a thread is
# opened, and no press. `agentslow` is `agent` with a Gmail that takes its time and then fails, and no press.
# Every start scripts the two add_tasks calls of #1027.
scenario() {
  local dir="$work" text="$cleaned" said="remind me to water the plants on friday" delay=120 lead label hour
  if [ "$1" != main ]; then
    dir="$work/$1"
    text="$reply"
  fi
  if [ "$1" = assemblyai ]; then text="$cleaned"; fi
  # Issue #1036: the cleanup model at its limit; `limit` with a fallback, `limitraw` without.
  case "$1" in limit | limitraw) said="please send the numbers to the team" ;; esac
  # Issue 1179: a long dictation whose cleanup comes back as one block.
  if [ "$1" = paragraphs ]; then
    said=$PARAGRAPHS_SAID
    text=$PARAGRAPHS_BLOCK
  fi
  if [ "$1" = name ]; then
    said="$near_name"
    text="$near_name_cleaned"
  fi
  # Spec 1037 AC-10: a command stage 1 cannot decide, said with the name.
  if [ "$1" = auto ]; then said="Hyper, pasa lo del seguro del coche al lunes"; fi
  # Spec 1291 AC-11: an edit of the words selected, whose answer is the start's reply.
  if [ "$1" = giveway ]; then said="Hyper, make this shorter"; fi
  # #1567: four commands over the same selected text; the last one's words come after the list.
  if [ "$1" = selected ]; then said="Hyper, add a task to $SELECTED_THIS"; fi
  if [ "$1" = languages ]; then
    said="the light in the kitchen is warm"
    text="The light in the kitchen is warm."
  fi
  # Spec 12 AC-96: the dictation of forget_everywhere.
  if [ "$1" = knowledge ]; then said="and alex example $FORGET_FACT on sundays"; fi
  if [ "$1" = dictations ]; then
    said="meet me at the harbour at six"
    delay=3000
  fi
  if [ "$1" = chat ] || [ "$1" = idle ]; then
    said=$BOX_SAID
    delay=1500
  fi
  mkdir -p "$dir"
  if [ "$1" = deep ] || [ "$1" = deepred ]; then deep_set_up "$dir" "$(dirname "$binary")"; fi
  case "$1" in agent | agenttwo | agentslow) agent_seeds "$root/rig/google" "$dir" ;; esac
  if [ "$1" = deepred ]; then
    red_folders "$dir"
    red_seed "$root/rig/google/two-threads.toml" > "$dir/seed.toml"
  fi
  {
    echo "data_dir = \"$dir/data\""
    echo "logs_dir = \"$dir/logs\""
    if [ "$1" = hidden ]; then printf 'hide_hyper = true\nold_max_length = true\n'; fi
    if [ "$1" = countdown ]; then printf 'hide_hyper = true\nmax_length_s = 30\n'; fi
    if [ "$1" = meetings ] || [ "$1" = meetdisk ] || [ "$1" = deep ]; then echo 'meetings = true'; fi
    # AC-6, AC-9: words that a recognizer started again after a crash still knows.
    if [ "$1" = meetings ]; then printf 'meeting_phrases = ["%s", "%s", "%s"]\n' "$MEET_KEPT" "$MEET_HELD" "$MEET_HELD_ME"; fi
    # Spec 12, AC-57 (`knowledge`): ten minutes of quiet in a chat is too long for a test.
    if [ "$1" = knowledge ]; then echo "learn_quiet_s = $LEARN_QUIET_S"; fi
    if [ "$1" = stall ]; then printf 'hide_hyper = true\nmax_length_s = 18\n'; fi
    # Spec 1049 AC-7 (`dayturn`): the day starts on a whole minute 3 to 4 minutes from now, local,
    # so the panel's header can be seen to turn; panel_date_turns reads the time from turn.at.
    # `tabturn`'s starts 2 to 3 minutes from now: its panel is closed across the turn, so it needs
    # no minute open before it; panel_opens_on_the_right_tab reads the time from turn.at.
    if [ "$1" = dayturn ] || [ "$1" = tabturn ]; then
      lead=180
      if [ "$1" = tabturn ]; then lead=120; fi
      turn=$((($(date +%s) + lead) / 60 * 60 + 60))
      echo "$turn" > "$dir/turn.at"
      echo "day_start = \"$(python3 -c 'import sys, time; print(time.strftime("%H:%M", time.localtime(int(sys.argv[1]))))' "$turn")\""
    fi
    # Spec 1037 AC-10: `auto` dictates with nothing selected, whatever the runner's screen holds.
    if [ "$1" = auto ] || [ "$1" = agent ]; then echo 'selection = ""'; fi
    if [ "$1" = giveway ]; then echo 'selection = "Thank you for the kind invitation, Thursday at one works well for me."'; fi
    if [ "$1" = selected ]; then echo "selection = \"$SELECTED_TEXT\""; fi
    echo "[speech]"
    echo "transcript = \"$said\""
    if [ "$1" = dictations ]; then
      printf 'transcripts = ["the lighthouse keeper waved", "%s"]\n' \
        "$(echo "$DICTATION_LONG" | tr '[:upper:]' '[:lower:]' | tr -d '.,')"
    fi
    if [ "$1" = agent ]; then echo "transcripts = $(jq -c ".[$((nr_from - 1)):]" <<< "$AGENT_SPOKEN")"; fi
    if [ "$1" = agenttwo ]; then echo 'transcripts = ["yes"]'; fi
    if [ "$1" = selected ]; then
      printf 'transcripts = ["Hyper, add a task to %s", "Hyper, add a task to %s", "Hyper, add a task to %s"]\n' \
        "$SELECTED_NONE" "$SELECTED_MAYBE" "$SELECTED_LOST"
    fi
    echo "delay_ms = $delay"
    if [ "$1" = assemblyai ]; then echo 'protocol = "assemblyai"'; fi
    echo "[cleanup]"
    echo "text = \"$text\""
    case "$1" in
      limit) printf 'limited = true\nfallback = "Sent by the fallback: the numbers, to the team."\n' ;;
      limitraw) echo "limited = true" ;;
      # #1618: a text more than the notes' service takes in one request, and a second service.
      # And the request that asks for quotes again is refused (spec 1293, R-33).
      meetings) printf 'too_long = "%s"\nlimited_has = "<untrusted_quotes_"\n' "$MEET_LONG" ;;
    esac
    if [ "$1" = name ] || [ "$1" = limitraw ] || [ "$1" = languages ] || [ "$1" = assemblyai ] || [ "$1" = paragraphs ]; then
      printf '[[keys]]\nat_ms = 20000\nhold_ms = 1600\n'
    fi
    if [ "$1" = dictations ]; then
      printf '[[cleanup.replies]]\nsaid_has = "harbour"\ntext = "%s"\n' "$DICTATION_RETRIED"
      printf '[[cleanup.replies]]\nsaid_has = "quarterly"\ntext = "%s"\n' "$DICTATION_LONG"
      printf '[[cleanup.replies]]\nsaid_has = "lighthouse"\ntext = "%s"\n' "$DICTATION_SHORT"
    fi
    if [ "$1" = knowledge ]; then
      printf '[[cleanup.replies]]\nsaid_has = "on sundays"\ntext = "And Alex Example %s on Sundays."\n' "$FORGET_FACT"
    fi
    if [ "$1" = chat ] || [ "$1" = idle ]; then
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$BOX_SAID" "$BOX_WORDS"
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\npiece_ms = %s\n' "$CHAT_STREAM_Q" "$CHAT_STREAM_A" "$CHAT_PIECE_MS"
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$CHAT_Q5" "$CHAT_A5"
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$CHAT_Q4" "$CHAT_A4"
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$CHAT_Q3" "$CHAT_A3"
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$CHAT_Q2" "$CHAT_A2"
      printf '[[cleanup.replies]]\nsaid_has = "%s"\ntext = "%s"\n' "$CHAT_Q1" "$CHAT_A1"
    fi
    if [ "$1" = meetings ] || [ "$1" = meetdisk ]; then
      printf "[[cleanup.replies]]\nsaid_has = \"%s\"\ntext = '%s'\n" "$MEET_THEM" "$MEET_NOTES"
      printf "[[cleanup.replies]]\nsaid_has = \"%s\"\ntext = '%s'\n" "$MEET_HALF" "$MEET_HALF_NOTES"
    fi
    if [ "$1" = lang ]; then
      printf '[[cleanup.replies]]\nsystem_has = "%s"\ntext = "%s"\n' "$english_rule" "$english_answer"
      printf '[[cleanup.replies]]\nsystem_has = "%s"\ntext = "%s"\n' "$spanish_rule" "$spanish_answer"
    fi
    case "$1" in agent | agenttwo | agentslow) agent_script ;; esac
    if [ "$1" = languages ]; then
      printf '[[keys]]\nat_ms = 110000\nhold_ms = 1600\n'
    fi
    # #1233: held past the limit of 30 s, so the limit ends the dictation and not the release;
    # then hands-free (two taps), which only the limit ends.
    if [ "$1" = countdown ]; then
      printf '[[keys]]\nat_ms = 20000\nhold_ms = 40000\n'
      printf '[[keys]]\nat_ms = 80000\nhold_ms = 80\n[[keys]]\nat_ms = 80250\nhold_ms = 80\n'
    fi
    if [ "$1" = limit ]; then
      printf '[[keys]]\nat_ms = 20000\nhold_ms = 1600\n[[keys]]\nat_ms = 30000\nhold_ms = 1600\n'
    fi
    # #1027: the commands stand-in's add_tasks calls for the typed tasks, titles lower-case.
    printf "[[commands]]\nwhen = \"call the bank\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
      '{"tasks":[{"title":"call the bank"}]}'
    printf "[[commands]]\nwhen = \"llamar al banco\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
      '{"tasks":[{"title":"llamar al banco"}]}'
    # Spec 922 (`main`): a summary typed in Chat, and a question typed in its chat.
    if [ "$1" = main ]; then
      printf "[[commands]]\nwhen = \"from Sam Rivera\"\ntool = \"summarize_mail\"\narguments = '%s'\n" \
        '{"thread":"Sam Rivera"}'
      printf "[[commands]]\nwhen = \"what day does it say\"\ntool = \"answer\"\narguments = '%s'\n" \
        '{"question":"what day does it say?"}'
    fi
    # Spec 12 (`knowledge`): what the model calls for each sentence of its tests.
    if [ "$1" = knowledge ]; then
      for fact in "likes tea" "prefers a call" "is on sick leave" "$FORGET_FACT"; do
        case "$fact" in *sick*) private=true kind=status ;; *) private=false kind=preference ;; esac
        printf "[[commands]]\nwhen = \"%s\"\ntool = \"remember\"\narguments = '%s'\n" "$fact" \
          "{\"sentence\":\"$fact\",\"about\":{\"said\":\"Alex Example\",\"whole\":\"Alex Example\",\"other\":\"\"},\"kind\":\"$kind\",\"sensitive\":$private}"
      done
      # Offered `remember`, the model would take it: something to do must not offer it (R-132).
      printf "[[commands]]\nwhen = \"llamar a Ana el jueves\"\ntool = \"remember\"\narguments = '%s'\n" \
        '{"sentence":"llamar a Ana el jueves","about":{"said":"Ana"},"kind":"event","sensitive":false}'
      printf "[[commands]]\nwhen = \"llamar a Ana el jueves\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
        '{"tasks":[{"title":"llamar a Ana","day":"el jueves"}]}'
      # The model calls it a fact: that it is a to-do is the app's to say.
      printf "[[commands]]\nwhen = \"mañana entregamos el informe\"\ntool = \"remember\"\narguments = '%s'\n" \
        '{"sentence":"entregamos el informe mañana","about":{"said":"nosotros"},"kind":"commitment","sensitive":false,"due":"mañana"}'
      # AC-57: what the model finds in the question of learn_from_a_question.
      printf "[[commands]]\nwhen = \"%s\"\ntool = \"save_facts\"\narguments = '%s'\n" "$LEARN_FACT" \
        "{\"facts\":[{\"sentence\":\"$LEARN_FACT\",\"about\":{\"said\":\"Alex Example\",\"whole\":\"Alex Example\",\"other\":\"\"},\"kind\":\"role\",\"sensitive\":false,\"piece\":1,\"quote\":\"now that Alex Example $LEARN_FACT\",\"matters\":2}]}"
    fi
    # Issue 1361: the three done cards.
    printf "[[commands]]\nwhen = \"feed the cat\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
      '{"tasks":[{"title":"feed the cat"}]}'
    printf "[[commands]]\nwhen = \"water the plants\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
      '{"tasks":[{"title":"water the plants"}]}'
    printf "[[commands]]\nwhen = \"buy the stamps\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
      '{"tasks":[{"title":"buy the stamps"}]}'
    # #1345: the first day and due time a task gets, for the undo on the Commands page.
    printf "[[commands]]\nwhen = \"the tax form\"\ntool = \"update_task\"\narguments = '%s'\n" \
      '{"task":"the tax form","day":"tomorrow","due":"tomorrow at 10"}'
    # Spec 1291 AC-17 (`cards`): a due time given to a put-off to-do, today on whichever whole hour
    # the test's clock has ahead, or past the Monday it is put off to.
    if [ "$1" = cards ]; then
      for hour in $(seq -w 0 23); do
        printf "[[commands]]\nwhen = \"library card, due today at %s:00\"\ntool = \"update_task\"\narguments = '%s'\n" \
          "$hour" "{\"task\":\"the library card\",\"due\":\"today at $hour:00\"}"
      done
      printf "[[commands]]\nwhen = \"the garden tools\"\ntool = \"update_task\"\narguments = '%s'\n" \
        '{"task":"the garden tools","due":"in two weeks at 17:00"}'
      # Spec 1291 AC-23 to AC-25: reminders by voice. As a model may answer: one hour under `due`,
      # with the wrong half of the day, and one time and one "later" left out.
      while IFS='|' read -r words tool arguments; do
        printf "[[commands]]\nwhen = \"%s\"\ntool = \"%s\"\narguments = '%s'\n" "$words" "$tool" "$arguments"
      done << 'CALLS'
remind me to ring Ana on Thursday|add_tasks|{"tasks":[{"title":"ring Ana","remind":"on Thursday"}]}
recuérdame a las 5 regar la menta|add_tasks|{"tasks":[{"title":"regar la menta","due":"a las 5","due_iso":"2026-11-27T05:00"}]}
remind me at 5 to fold the maps|add_tasks|{"tasks":[{"title":"fold the maps"}]}
remind me at 5 to sort the stamps|add_tasks|{"tasks":[{"title":"sort the stamps","remind":"at 5"}]}
recuérdame lo del informe el lunes|add_tasks|{"tasks":[{"title":"lo del informe","remind":"el lunes"}]}
remind me of the budget in half an hour|update_task|{"task":"the budget","remind":"in half an hour"}
recuérdamelo el jueves|update_task|{"task":"it","remind":"el jueves"}
remind me of it tomorrow|update_task|{"task":"it","remind":"tomorrow"}
add a task to wash the car|add_tasks|{"tasks":[{"title":"wash the car"}]}
add a task to ring the baker|add_tasks|{"tasks":[{"title":"ring the baker"}]}
remind me of it in an hour|update_task|{"task":"it","remind":"in an hour"}
remind me of it on Friday|update_task|{"task":"it","remind":"on Friday"}
recuérdame pintar la valla luego|add_tasks|{"tasks":[{"title":"pintar la valla"}]}
remind me of the fence this afternoon|update_task|{"task":"the fence","remind":"this afternoon"}
CALLS
    fi
    # #1567: what the commands stand-in answers to the four commands; the lost one it takes for
    # dictation, which is the "Didn't understand" card.
    if [ "$1" = selected ]; then
      for title in "$SELECTED_NONE" "$SELECTED_MAYBE" "$SELECTED_THIS"; do
        printf "[[commands]]\nwhen = \"%s\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
          "$title" "{\"tasks\":[{\"title\":\"$title\"}]}"
      done
      printf "[[commands]]\nwhen = \"%s\"\ntool = \"just_dictation\"\narguments = '{}'\n" "$SELECTED_LOST"
    fi
    # Spec 1037 R-16: the tool call Settings' Test asks the Commands model for (check_commands).
    if [ "$1" = auto ]; then
      printf "[[commands]]\nwhen = \"<command>test</command>\"\ntool = \"just_dictation\"\narguments = '{}'\n"
      # Spec 1037 AC-10: the scored stand-in's answer to the joined call, and nothing selected.
      printf "[[commands]]\nwhen = \"seguro del coche\"\ntool = \"add_tasks\"\narguments = '%s'\n" \
        '{"tasks":[{"title":"seguro del coche"}]}'
    fi
    # Spec 1049 AC-7: To do's tasks, put in the store at the first start (rig.rs, [[tasks]]).
    case "$1" in panel | panel-twelve | panel-http | websheet)
      printf '[[tasks]]\ntitle = "Renew the passport"\ndue_days = -2\n'
      printf '[github]\nseed = "%s"\nlabel = "rig"\n' "$root/rig/github/panel.toml"
      ;;
    esac
    # Issue 639 (`websheet`): the ticket of a_ticket_waits_for_its_account.
    if [ "$1" = websheet ]; then
      printf "[[commands]]\nwhen = \"the search page is slow\"\ntool = \"create_ticket\"\narguments = '%s'\n" \
        "{\"title\":\"$TICKET_TITLE\"}"
    fi
    if [ "$1" = panel-twelve ]; then
      for title in "Water the plants" "Book the dentist" "Pay the electricity bill" "Buy oat milk" \
        "Send the slides" "Plan the sprint" "Fix the bike" "Call the plumber"; do
        printf '[[tasks]]\ntitle = "%s"\n' "$title"
      done
    fi
    # Spec 1049 AC-7 (`dayturn`): one overdue task and nothing with an "in …" line or a mail age,
    # so the only time To do reads again by itself is the day's turn.
    if [ "$1" = dayturn ]; then printf '[[tasks]]\ntitle = "Renew the passport"\ndue_days = -2\n'; fi
    # Spec 1049 AC-10a (`cards`): a task due on a whole minute 11 to 12 minutes from now, whose
    # nudge rises ten minutes before it (tasks::nudges), 1 to 2 minutes after the start;
    # panel_holds_cards reads that time.
    if [ "$1" = cards ]; then
      due=$((($(date +%s) + 720) / 60 * 60))
      echo $((due - 600)) > "$dir/nudge.at"
      printf '[[tasks]]\ntitle = "%s"\ndue_at = %s\n' "$CARD_TASK" "$due"
    fi
    # Spec 1049 AC-7's empty To do (`empty`): no Google account, so no event, no mail and nothing
    # waiting; no task either. Nor `pause`'s, `dayturn`'s, `tabturn`'s, `dictations`', `chat`'s, `idle`'s,
    # `cards`', `historyoff`'s, `rebuild`'s and `rebuildmorning`'s (a mail would add to-dos to its store), `size`'s, `update`'s,
    # `meetings`', `meetdisk`'s or `knowledge`'s.
    if [ "$1" != empty ] && [ "$1" != dayturn ] && [ "$1" != tabturn ] && [ "$1" != dictations ] && [ "$1" != chat ] && [ "$1" != idle ] && [ "$1" != cards ] && [ "$1" != historyoff ] && [ "$1" != rebuild ] && [ "$1" != rebuildmorning ] && [ "$1" != size ] && [ "$1" != update ] && [ "$1" != meetings ] && [ "$1" != meetdisk ] && [ "$1" != pause ] && [ "$1" != knowledge ]; then
    echo "[google]"
    case "$1" in
      panel | panel-twelve | websheet) echo "seed = \"$root/rig/google/panel.toml\"" ;;
      panel-http) echo "seed = \"$root/rig/google/panel-http.toml\"" ;;
      agent | agenttwo | agentslow | deepred) echo "seed = \"$dir/seed.toml\"" ;;
      calendar) echo "seed = \"$root/rig/google/reminders.toml\"" ;;
      *) echo "seed = \"$root/rig/google/two-threads.toml\"" ;;
    esac
    if [ "$1" = two ]; then
      printf '[[google.accounts]]\nlabel = "other"\nfeatures = ["gmail", "gmail.drafts", "calendar"]\n'
    fi
    # Spec 922 AC-16: `agent`'s account has a name of its own, which no model may get; `agenttwo` has
    # another one too.
    case "$1" in agent | agenttwo | agentslow) label=$AGENT_LABEL ;; *) label=rig ;; esac
    if [ "$1" = agenttwo ]; then
      printf '[[google.accounts]]\nlabel = "%s"\nfeatures = ["gmail", "calendar"]\nseed = "%s"\n' "$AGENT_SECOND" "$dir/studio.toml"
      printf '[[google.scripts]]\ntool = "get_thread"\napproval = 1\naccount = "%s"\n' "$AGENT_SECOND"
    fi
    # Spec 1291 AC-11 (`giveway`): no calendar, so its only meetings are the test's own. AC-27
    # (`calendar`): no mail, which would bring to-dos.
    case "$1" in
      giveway) printf '[[google.accounts]]\nlabel = "rig"\nfeatures = ["gmail", "gmail.drafts"]\n' ;;
      calendar) printf '[[google.accounts]]\nlabel = "rig"\nfeatures = ["calendar"]\n' ;;
      *) printf '[[google.accounts]]\nlabel = "%s"\nfeatures = ["gmail", "gmail.drafts", "calendar"]\n' "$label" ;;
    esac
    if [ "$1" != main ] && [ "$1" != deep ] && [ "$1" != deepred ] && [ "$1" != agentslow ]; then
      printf '[[google.scripts]]\ntool = "create_draft"\napproval = 1\n'
    fi
    # Spec 1049 AC-7: `work`'s calendar waits for an OK; `rig`'s is read as usual.
    case "$1" in panel | panel-twelve | panel-http | websheet)
      printf '[[google.accounts]]\nlabel = "work"\nfeatures = ["calendar"]\n'
      printf '[[google.scripts]]\ntool = "list_events"\napproval = 1\naccount = "work"\n'
      ;;
    esac
    # Spec 922 AC-24: the first event Google is told of in `agent` takes its time and gets no answer.
    if [ "$1" = agent ]; then
      printf '[[google.scripts]]\ntool = "create_event"\ndelay_ms = 5000\n'
      printf '[[google.scripts]]\ntool = "create_event"\nfail = 1\n'
    fi
    # Spec 922, R-33: in `agentslow` a mail takes its time to open, and the first two drafts get no answer.
    if [ "$1" = agentslow ]; then
      printf '[[google.scripts]]\ntool = "get_thread"\ndelay_ms = 4000\n'
      printf '[[google.scripts]]\ntool = "create_draft"\nfail = 2\n'
    fi
    if [ "$1" = slow ]; then
      printf '[[google.scripts]]\ntool = "get_thread"\ndelay_ms = 4000\n'
      # Spec 1291 AC-6: a calendar sync that takes longer than an alert may (10 s).
      printf '[[google.scripts]]\ntool = "list_events"\ndelay_ms = 25000\n'
    fi
    if [ "$1" = grant ]; then
      printf '[[google.scripts]]\nsign_in = "grant_only"\nscopes = ["%s", "%s", "%s", "%s"]\n' \
        https://www.googleapis.com/auth/gmail.readonly \
        https://www.googleapis.com/auth/calendar.calendarlist.readonly \
        https://www.googleapis.com/auth/calendar.events.readonly \
        https://www.googleapis.com/auth/calendar.events
    fi
    fi
  } > "$dir/scenario.toml"
  echo "$dir/scenario.toml"
}

# start_app <start>: stops the app running, starts it under that start's scenario and opens the
# driver's session; the lib's reads (record, stores, config) follow its data folder. Fails when
# the driver did not answer in 60 s.
started=""
start_app() {
  local file
  if [ -n "$started" ]; then keep_keychain "$started"; fi
  stop
  meet_disk_gone
  file=$(scenario "$1")
  if [ "$1" = main ]; then data_dir="$work/data"; else data_dir="$work/$1/data"; fi
  if [ "$1" = main ]; then draft_words=$cleaned; else draft_words=$reply; fi
  started=$1
  # Its clock is the Mac's again (/rig/clock).
  # shellcheck disable=SC2034 # read by the lib's alert_now
  alert_ahead=0
  say "#   start: $1"
  # Without it the test that needs it says so, and the other one runs.
  if [ "$1" = meetdisk ]; then meet_disk_make "$data_dir"; fi
  launch "$file" || return 1
  # Spec 1037, AC-6c: `auto`'s first launch writes the rig's config; it is made Automatic
  # (automatic_config) and the app starts again on it, as a restart keeps a config (rig.rs).
  if [ "$1" = auto ] || [ "$1" = nokey ] || [ "$1" = keysave ]; then
    keep_keychain "$1"
    stop
    automatic_config "$data_dir/config.toml" || { say "#   no cleanup stand-in in $data_dir/config.toml"; return 1; }
    launch "$file" || return 1
  fi
  # #1429: `rebuild` and `rebuildmorning` start again over files with to-dos and words that HyperMe removed before the fix.
  if [ "$1" = rebuild ] || [ "$1" = rebuildmorning ]; then
    until_n 30 to_dos_store_open || { say "#   no empty store of to-dos in $data_dir"; return 1; }
    keep_keychain "$1"
    stop
    old_stores_seeded "$data_dir" || { say "#   the old stores were not seeded in $data_dir"; return 1; }
    launch "$file" || return 1
  fi
  # Spec 1291 slice 7: `pause` runs at any hour, so its days never have a morning card.
  if [ "$1" = pause ]; then
    keep_keychain "$1"
    stop
    no_morning_card "$data_dir/config.toml" || { say "#   no workdays in $data_dir/config.toml"; return 1; }
    launch "$file" || return 1
  fi
  # #1333: `historyoff` starts again with history off, over a store of failed dictations.
  if [ "$1" = historyoff ]; then
    until_n 30 history_store_open || { say "#   no empty history store in $data_dir"; return 1; }
    keep_keychain "$1"
    stop
    history_off_seeded "$data_dir" || { say "#   the failed dictations were not seeded in $data_dir"; return 1; }
    launch "$file" || return 1
  fi
  # Spec 922 (slice 1c-3): `agent`, `agenttwo` and `agentslow`, the same way, get a model that may run the agent.
  if [ "$1" = agent ] || [ "$1" = agenttwo ] || [ "$1" = agentslow ]; then
    keep_keychain "$1"
    stop
    agent_config "$data_dir/config.toml" || { say "#   no commands model of the rig's in $data_dir/config.toml"; return 1; }
    date +%s > "$work/$1/dated.at"
    launch "$file" || return 1
  fi
}
# launch <scenario>: starts the app under it and opens the driver's session.
launch() {
  # No walkthrough when the app is opened again: the runner grants no permission (#1028).
  # Spec 1049 R-17a: the quick panel users have, with nothing set; the web sheet, the way back, in
  # `websheet` and while a test sets `web_panel`.
  # Spec 1049 R-11: the perf marks (`drawn draft`, `panel left …`) panel_draft_takes_the_frame reads.
  local idle_ms idle_env=() hold_ms
  unset HYPERME_NATIVE_PANEL
  if [ "$started" = websheet ] || [ "${web_panel:-}" = 1 ]; then export HYPERME_NATIVE_PANEL=0; fi
  # Spec 1049 AC-10a: the `idle` start's quiet time (sheet_idle_ms_of), read once by a rig build;
  # every other start keeps two minutes.
  idle_ms=$(sheet_idle_ms_of "$started")
  if [ -n "$idle_ms" ]; then idle_env=("HYPERME_RIG_SHEET_IDLE_MS=$idle_ms"); fi
  # #1429: the rebuild of `rebuild` and `rebuildmorning` is made long.
  hold_ms=$(rebuild_hold_ms_of "$started")
  if [ -n "$hold_ms" ]; then idle_env+=("HYPERME_RIG_REBUILD_HOLD_MS=$hold_ms"); fi
  # Spec 507-check-it, AC-18a: a key of the shell HyperMe was started from, which Claude Code never gets.
  if [ "$started" = deep ]; then idle_env+=("ANTHROPIC_API_KEY=$deep_shell_key"); fi
  # #1301: stand-ins for the tools the app starts, none of which may run.
  other_tools "$work/other-tools" "$work/other-tools.txt"
  # A new app counts from none (meet_closed).
  rm -f "$work/meet.expired"
  env ${idle_env[@]+"${idle_env[@]}"} PATH="$work/other-tools:$PATH" HYPERME_PERF_LOG="$work/perf.log" HYPERME_NO_WALKTHROUGH=1 HYPERME_NUMBER="$nr_number" HYPERME_RIG="$1" TAURI_WEBDRIVER_PORT=$port "$binary" >> "$work/app.out" 2>&1 &
  pid=$!
  nr_launches=$((nr_launches + 1))
  driver_up || return 1
  baseline=$(windows)
  say "#   windows before Home: $baseline"
}

# Spec 1049 AC-10b: the window server's list of windows (whether Hyper's is on screen), as the
# live job reads it.
swiftc -O "$root/scripts/rig-windows.swift" -o "$nr_top/rig-windows" 2> "$nr_top/rig-windows-build.txt" \
  || say "#   scripts/rig-windows.swift did not compile; Hyper's window is not looked for"
# shellcheck disable=SC2329 # called by the lib's tests
rw() { "$nr_top/rig-windows" "$@"; }
# Spec 1049 slice 5: the live job's gesture helper, for the one real click an end to end check
# makes (a click on a Chat question, which Swift alone tells apart; panel_chat_click_copies).
if swiftc -O "$root/rig/fixture/Gesture.swift" -o "$nr_top/gesture" 2> "$nr_top/gesture-build.txt"; then
  export RIG_GESTURE="$nr_top/gesture"
else
  say "#   rig/fixture/Gesture.swift did not compile; no real click is made"
fi
# The app in front as words are said.
if swiftc -O "$root/rig/fixture/Fixture.swift" -o "$nr_top/fixture" 2> "$nr_top/fixture-build.txt"; then
  export RIG_FIXTURE="$nr_top/fixture"
else
  say "#   rig/fixture/Fixture.swift did not compile; no app to say words in"
fi

# as_written <first sentence> <how it begins, | between two>
as_written() {
  local one rest=$2
  while [ -n "$rest" ]; do
    one=${rest%%|*}
    if [ "$one" = "$rest" ]; then rest=""; else rest=${rest#*|}; fi
    case "$one" in
      "~"*) case "$1" in *"${one#\~}"*) return 0 ;; esac ;;
      *) case "$1" in "$one"*) return 0 ;; esac ;;
    esac
  done
  return 1
}

# run_number <number> <start> <test> <from> <before>: a fresh start and that test alone; sets `nr_said` to green, red or
# a void one's reason, and `nr_why` to the red's sentence.
run_number() {
  local nr_test=$3 nr_before=$5 nr_logged
  nr_number=$1
  nr_from=$4
  if [ "$nr_from" = - ]; then nr_from=1; fi
  work="$nr_top/$nr_number-$nr_test"
  rm -rf "$work"
  mkdir -p "$work"
  tap="$work/e2e.tap"
  : > "$tap"
  nr_launches=0
  started=""
  nr_why=""
  nr_said="void: the app did not start"
  start_app "$2" || { stop; return; }
  # The morning card comes on workdays only.
  if [ "$(date +%u)" -le 5 ] && until_n 10 page_has pill "Good morning"; then clear_pill; fi
  if [ "$nr_before" != - ]; then
    "$nr_before"
    if ! grep -qx "ok $nr_before" "$tap"; then nr_said="void: the test before it was not green"; stop; return; fi
  fi
  "$nr_test"
  stop
  # The app says its number once in each start: another, or none, and the run says nothing.
  nr_logged=$(grep '^rig number ' "$work/app.out" | sort | uniq -c | awk '{print $1, $4}')
  if [ "$nr_logged" != "$nr_launches $nr_number" ]; then nr_said="void: the app did not log its number once in each start"; return; fi
  if grep -qx "ok $nr_test" "$tap"; then nr_said=green; return; fi
  nr_why=$(grep -A1 -x "not ok $nr_test" "$tap" | sed -n '2s/^#   //p')
  if [ -n "$nr_why" ]; then nr_said=red; else nr_said="void: the test reported nothing"; fi
}

nr_table="$nr_top/numbers.md"
printf '| Number | Test | Result | Seconds |\n| --- | --- | --- | --- |\n' > "$nr_table"
row() { # result
  printf '| %s | %s | %s | %s |\n' "$nr_number" "$nr_test" "$1" "$((SECONDS - nr_began))" | tee -a "$nr_table"
}
nr_code=0
nr_zeros=""
nr_rows=0
while IFS=$'\t' read -r nr_its nr_n nr_start nr_test nr_from nr_before nr_times nr_expected <&3; do
  [ "$nr_its" = "$nr_part" ] || continue
  nr_rows=$((nr_rows + 1))
  case "$nr_zeros" in
    *" $nr_test:"*) ;;
    *)
      nr_began=$SECONDS
      # What the tests print stays on the machine.
      run_number 0 "$nr_start" "$nr_test" "$nr_from" "$nr_before" > "$nr_top/tests.txt" 2>&1
      row "$nr_said"
      if [ "$nr_said" = green ]; then nr_zeros="$nr_zeros $nr_test:green "; else nr_zeros="$nr_zeros $nr_test:no "; nr_code=1; fi
      ;;
  esac
  nr_began=$SECONDS
  nr_number=$nr_n
  case "$nr_zeros" in
    *" $nr_test:green "*) ;;
    *) row "not run: its number 0 was not green"; nr_code=1; continue ;;
  esac
  for ((nr_run = 1; nr_run <= nr_times; nr_run++)); do
    run_number "$nr_n" "$nr_start" "$nr_test" "$nr_from" "$nr_before" > "$nr_top/tests.txt" 2>&1
    if [ "$nr_said" != red ]; then break; fi
    if as_written "$nr_why" "$nr_expected"; then nr_said="red as written"; else nr_said="not proved: red with another sentence"; break; fi
  done
  row "$nr_said"
  if [ "$nr_said" != "red as written" ]; then nr_code=1; fi
done 3< "$root/rig/numbers.tsv"
if [ "$nr_rows" = 0 ]; then echo "no row has the part '$nr_part'" >&2; nr_code=2; fi
exit "$nr_code"
