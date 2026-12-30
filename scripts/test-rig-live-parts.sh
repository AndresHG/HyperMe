#!/bin/bash
# shellcheck disable=SC2016 # the scripts', the workflow's and jq's own words, written as they are
# The live job in two parts (spec 671, design 9.3), offline: which part runs which check, how each part's
# first try, retry and lock are judged (scripts/rig-live-verdict.sh), and the one word and one report that
# both parts give. Reports are made up; nothing is started, nothing posts input, no network.
#
#   bash scripts/test-rig-live-parts.sh
set -u
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch" "$offline_dir"' EXIT
total=0
expect() { # <0|1> <case> <cmd...>
  local want=$1 name=$2 got
  shift 2
  if (cd "$scratch" && "$@") > "$scratch/out" 2>&1; then got=0; else got=1; fi
  if [ "$got" = "$want" ]; then echo "ok $name"; else
    echo "not ok $name (status $got; it said: $(tr '\n' ' ' < "$scratch/out" | head -c 300))"
    total=$((total + 1))
  fi
}
printf '# nothing awaits\n' > "$scratch/awaiting-none.txt"
export RIG_AWAITING="$scratch/awaiting-none.txt"
tap="$scratch/live.tap"
RIG_E2E_TICK=0
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"
wf="$root/.github/workflows/live.yml"
list="$root/rig/live-checks.txt"
live="$root/scripts/rig-live.sh"
meetings="$root/scripts/rig-live-meetings.sh"

# --- Every check in exactly one part ---------------------------------------------------------------

# The parts live.yml starts a Mac for.
parts_of() { sed -n "s/^ *part: .*|| '\[\(.*\)\]') }}\$/\1/p" "$1" | tr -d '"' | tr ',' ' '; }
# one_part_each <list> <workflow>: what the parts run, together, is the list, each check once.
one_part_each() {
  local p names
  names=$(for p in $(parts_of "$2"); do live_part "$1" "$p" | sed 's/^live:://'; done | sort)
  [ -n "$names" ] || { echo "the parts run nothing"; return 1; }
  [ -z "$(uniq -d <<< "$names")" ] || { echo "in two parts: $(uniq -d <<< "$names")"; return 1; }
  [ "$names" = "$(live_names "$1" | sort)" ] || { echo "in no part: $(comm -3 <(echo "$names") <(live_names "$1" | sort))"; return 1; }
}
expect 0 "every check of rig/live-checks.txt is run by exactly one part of live.yml" one_part_each "$list" "$wf"
awk '/^# == part/ && !n++ { next } { print }' "$list" > "$scratch/no-part.txt"
expect 1 "a check that stands before any part is caught" one_part_each "$scratch/no-part.txt" "$wf"
{ cat "$list"; echo "live::focus_stays"; } > "$scratch/twice.txt"
expect 1 "a check in both parts is caught" one_part_each "$scratch/twice.txt" "$wf"
{ cat "$list"; printf '# == part other\nlive::a_new_check\n'; } > "$scratch/other.txt"
expect 1 "a check in a part that live.yml does not start is caught" one_part_each "$scratch/other.txt" "$wf"
sed "s/\"desk\",\"long\"/\"desk\"/" "$wf" > "$scratch/one.yml"
expect 1 "a part that live.yml forgets is caught" one_part_each "$list" "$scratch/one.yml"
two_parts() { [ "$(parts_of "$wf")" = "desk long" ]; }
expect 0 "live.yml starts the two parts" two_parts

# A part makes the starts its own checks stand on. By section of the script: between two headings, the
# starts made and the checks reported are of one part, so no check is left without its start.
sections_whole() { # <rig-live.sh>
  local heading="" part="" line name p bad=0
  while IFS= read -r line; do
    case "$line" in
      "# --- "*) heading=$line part="" ; continue ;;
      *start_app\ *) name=${line#*start_app }; name=${name%% *}; name=${name//\"/}; name=${name%;}
        # $name: a start of run 2g.
        case "$name" in run1 | sense-* | busy-* | *\<*) continue ;; '$name') name="open-ms-web-1" ;; esac
        p=$(live_part_of_start "$name") ;;
      "report_check "* | "  report_check "*) name=${line#*report_check }; name=${name%% *}
        live_names "$list" | grep -qx "$name" || continue
        p=$(for p in desk long; do live_part "$list" "$p" | grep -qx "live::$name" && echo "$p"; done) ;;
      meetings_with_real_streams) p=$(live_part_of_start real-streams) ;;
      meeting_gets_its_sound_back) p=$(live_part_of_start real-freeze) ;;
      *) continue ;;
    esac
    [ -z "$part" ] || [ "$p" = "$part" ] || { echo "$heading: $name is of '$p', not '$part'"; bad=1; }
    part=$p
  done < <(grep -v '^ *#[^ -]' "$1" | sed 's/^if .*start_app /start_app /; s/^elif .*start_app /start_app /; s/^ *if .*start_app /start_app /')
  return "$bad"
}
expect 0 "each section of rig-live.sh, its starts and its checks, is of one part" sections_whole "$live"
awk '/^live::panel_look$/ { held = $0; next } { print } END { print held }' "$list" > "$scratch/split.txt"
split_section() { local list="$scratch/split.txt"; sections_whole "$live"; }
expect 1 "a check put in the part that does not make its start is caught" split_section
part_starts() ( # <part> <start>
  live_ask_part "$list" "$1" "$scratch/part.txt" "$scratch/part-awaiting.txt" > /dev/null && start_wanted "$2"
)
for s in run1 real-freeze real-streams-killed run3 open-ms-native-6; do expect 0 "the long part makes the start $s" part_starts long "$s"; done
for s in run1 ask-box black-pill run2i; do expect 0 "the desk part makes the start $s" part_starts desk "$s"; done
expect 1 "the long part leaves out a start of the other" part_starts long ask-box
expect 1 "the desk part leaves out the soak" part_starts desk run3
expect 1 "a part that is on no list is refused" part_starts lang run1
part_wants() ( live_ask_part "$list" "$1" "$scratch/part.txt" "$scratch/part-awaiting.txt" > /dev/null && check_wanted "$2" )
expect 0 "a part reports its own check" part_wants long lost_sound_comes_back
expect 1 "a part does not report a check of the other" part_wants desk lost_sound_comes_back
part_in_script() {
  grep -qF 'live_ask_part "$checks" "$6" "$work/part-checks.txt" "$work/part-awaiting.txt" || exit 2' "$live" \
    && grep -qx 'if check_wanted closing_keys_lose_no_click; then' "$live" \
    && grep -qx 'if check_wanted call_is_noticed && \[ -x "$work/call-app" \]; then' "$live"
}
expect 0 "rig-live.sh takes the part, and what stands on no start asks whether it is wanted" part_in_script
takes() { bash -c "$(sed -n '/^case "\$# /,/^esac/p' "$live"); exit 0" rig-live "$@" 2> /dev/null; }
expect 0 "rig-live.sh takes a part" takes a b c d --part desk
expect 0 "rig-live.sh takes a part without the soak" takes a b c d --part long --no-soak
expect 1 "rig-live.sh refuses --part without a name" takes a b c d --part
expect 1 "rig-live.sh refuses another word after a part" takes a b c d --part long --lock
expect 1 "rig-live.sh refuses --no-soak with a name" takes a b c d --no-soak long

# An awaiting check is awaited by its own part, and a name of no check stays red in both.
part_awaits() ( # <part> <awaiting lines (|)> <what the part's list then holds (|)>
  tr '|' '\n' <<< "$2" > "$scratch/aw.txt"
  AWAITING="$scratch/aw.txt"
  live_ask_part "$list" "$1" "$scratch/part.txt" "$scratch/part-awaiting.txt" > /dev/null || exit 1
  [ "$(grep . "$AWAITING" | tr '\n' '|')" = "$3" ]
)
expect 0 "a part awaits its own check" part_awaits desk "live::panel_look 1/2" "live::panel_look 1/2|"
expect 0 "a part leaves out what the other awaits" part_awaits long "live::panel_look 1/2" ""
expect 0 "an awaiting name of no check is kept, and is red" part_awaits long "live::no_check 1/2" "live::no_check 1/2|"

# The crash files of a part with no soak: the soak's verdict counted them for the whole job.
crash_said() ( # <count> <the report's lines (|)>
  tap="$scratch/crash.tap" failures=0
  : > "$tap"
  no_crash_files "$1" > /dev/null
  [ "$(grep -v '^#' "$tap" | tr '\n' '|')" = "$2" ]
)
expect 0 "no crash file says nothing" crash_said 0 ""
expect 0 "a crash file in the part without the soak is red" crash_said 2 "not ok crash_files|"
expect 0 "crash files that could not be counted are red" crash_said "" "not ok crash_files|"
crash_asked() { grep -qx '  if \[ "\$crash_line" = 1 \]; then no_crash_files "\$(crash_count)"; fi' "$live" && [ "$(grep -c 'crash_line=1' "$live")" = 1 ]; }
expect 0 "rig-live.sh asks it at its end" crash_asked

# --- How a part is judged ----------------------------------------------------------------------------

printf '# == part desk\nlive::one\nlive::two\n# == part long\nlive::soak\nlive::idle\nlive::budgets\nlive::three\n' > "$scratch/checks.txt"
verdict() { LIVE_CHECKS="$scratch/checks.txt" bash "$root/scripts/rig-live-verdict.sh" "$@"; }
lines() { printf '# live\n%s\n' "$(tr '|' '\n' <<< "$1")"; }
good_long="ok soak|ok idle|ok budgets|ok three"
# judged <part> <first (|)> <retry (|), - for none expected> <lock (|), - for none> <word>, with BY_HAND and
# NO_SOAK as the workflow sets them, and QUARANTINED for the list: the steps of one part, as live.yml has them.
judged() {
  local v="$scratch/v" status=0
  rm -rf "$scratch/v" "$scratch/live" "$scratch/live-retry" "$scratch/live-lock"
  mkdir -p "$scratch/live" "$scratch/live-lock"
  cat > "$scratch/quarantine" <<Q
#!/bin/sh
echo "${QUARANTINED:-}"
exit ${QUARANTINE_EXIT:-0}
Q
  LIVE_QUARANTINE="$scratch/quarantine" verdict begin "$1" "$v" || return 1
  [ "$2" = none ] || lines "$2" > "$scratch/live/live.tap"
  if verdict needs-retry "$v" "$scratch/live/live.tap"; then
    [ "$3" != - ] || { echo "a retry nobody expected"; return 1; }
    if [ "$3" != none ]; then mkdir -p "$scratch/live-retry"; lines "$3" > "$scratch/live-retry/live.tap"; fi
  else
    [ "$3" = - ] || { echo "no retry"; return 1; }
  fi
  if [ "$4" != - ]; then lines "$4" > "$scratch/live-lock/live.tap"; fi
  verdict judge "$1" "$v" "$scratch/live/live.tap" "$scratch/live-retry/live.tap" "$scratch/live-lock/live.tap" || status=$?
  [ "$(cat "$v/night.txt")" = "$5" ] || { echo "the word is $(cat "$v/night.txt")"; cat "$v/live.tap"; return 1; }
  if [ "$5" = red ]; then [ "$status" -ne 0 ]; else [ "$status" -eq 0 ]; fi
}
lock_ok="ok sleep_ends_a_meeting"
expect 0 "a part that is ok is green, with no retry" judged desk "ok one|ok two" - - green
expect 0 "a red check starts the part's own retry, and is red when red again" judged desk "ok one|not ok two" "ok one|not ok two" - red
expect 0 "R-10: at night a check red, then ok, is unreliable and the part is not red" judged desk "ok one|not ok two" "ok one|ok two" - unreliable
expect 0 "a part whose first try left no report is red when its retry is too" judged desk none none - red
expect 0 "the lock is judged in the long part" judged long "$good_long" - "$lock_ok" green
expect 0 "a red lock makes the long part red" judged long "$good_long" - "not ok sleep_ends_a_meeting" red
expect 0 "a lock that said nothing makes the long part red" judged long "$good_long" - - red
expect 0 "the desk part asks for no lock" judged desk "ok one|ok two" - - green
expect 0 "a red soak starts no retry and is red" judged long "not ok soak|ok idle|ok budgets|ok three" - "$lock_ok" red
expect 0 "a crash file starts no retry and is red" judged desk "ok one|ok two|not ok crash_files" - - red
expect 0 "a crash file stays red after a retry that is ok" judged desk "ok one|not ok two|not ok crash_files" "ok one|ok two" - red
no_soak() { NO_SOAK=true BY_HAND=true judged long "ok soak # SKIP n|ok idle # SKIP n|ok budgets # SKIP n|ok three" - "$lock_ok" green; }
expect 0 "a hand start without the soak is judged without its three checks" no_soak
night_no_soak() { judged long "ok soak # SKIP n|ok idle # SKIP n|ok budgets # SKIP n|ok three" - "$lock_ok" red; }
expect 0 "a night whose soak was not measured is red" night_no_soak
broken_quarantine() { QUARANTINE_EXIT=1 judged desk "ok one|ok two" - - red && grep -q 'live::quarantine_list: failed' "$scratch/v/body.md"; }
expect 0 "a broken quarantine list makes a part red, and is named" broken_quarantine

# By hand no retry turns a red into a pass.
by_hand() { BY_HAND=true judged "$@"; }
expect 0 "by hand: a check red, then ok on the retry, is red" by_hand desk "ok one|not ok two" "ok one|ok two" - red
named() {
  by_hand desk "ok one|not ok two" "ok one|ok two" - red > "$scratch/said" || return 1
  grep -qx '::error::live::two was red at the first try and ok on the retry: red on a run started by hand' "$scratch/said" \
    && [ "$(tr '\n' '|' < "$scratch/v/live.tap")" = "# live|ok one|not ok two|#   red at the first try and ok on the retry: red on a run started by hand|# exit 1|" ] \
    && grep -qx -- '- live::two: failed' "$scratch/v/body.md" && grep -qx -- '- live::two: unreliable (red, then ok on the retry)' "$scratch/v/body.md"
}
expect 0 "by hand: that check is named, in the log, the report and the words" named
expect 0 "by hand: one not measured at first, then ok, is red" by_hand desk "ok one|ok two # SKIP n" "ok one|ok two" - red
expect 0 "by hand: one that said nothing at first, then ok, is red" by_hand desk "ok one" "ok one|ok two" - red
expect 0 "by hand: one that said ok twice at first, then ok, is red" by_hand desk "ok one|ok two|ok two" "ok one|ok two" - red
expect 0 "by hand: every check ok at the first try is green" by_hand desk "ok one|ok two" - - green
expect 0 "by hand: a check ok at first and red on the retry of another keeps its ok, and the other is red" by_hand desk "ok one|not ok two" "not ok one|ok two" - red
quarantined_by_hand() { QUARANTINED=two by_hand desk "not ok one|not ok two" "not ok one|ok two" - red && ! grep -qx "not ok two" "$scratch/v/live.tap"; }
expect 0 "by hand: a quarantined check is not made red (R-10)" quarantined_by_hand
awaited_by_hand() ( # an awaiting check that passed on the retry is red as it is: `not ok` would be expected
  echo "live::two 1/2" > "$scratch/aw.txt"
  export RIG_AWAITING="$scratch/aw.txt"
  by_hand desk "not ok one|not ok two" "ok one|ok two" - red && grep -qx "ok two" "$scratch/v/live.tap"
)
expect 0 "by hand: an awaiting check that passes on the retry stays red" awaited_by_hand

# --- One word and one report from both ---------------------------------------------------------------

part_said() { # <part> <word> <report (|)>
  mkdir -p "$scratch/said-$1"
  [ "$2" = none ] || echo "$2" > "$scratch/said-$1/night.txt"
  { lines "$3"; echo "# exit $([ "$2" = red ] && echo 1 || echo 0)"; } > "$scratch/said-$1/live.tap"
  (: > "$scratch/no.txt"; tracking_body "$scratch/said-$1/live.tap" "${4:-$scratch/no.txt}" > "$scratch/said-$1/body.md")
}
# night <desk's word> <long's word> <how the parts ended> <word> <0|1 the job's end>
night() {
  local status=0 desk="ok one|ok two" long="$good_long|$lock_ok"
  rm -rf "$scratch/said-desk" "$scratch/said-long" "$scratch/n"
  [ "$1" != red ] || desk="ok one|not ok two"
  [ "$2" != red ] || long="$good_long|not ok sleep_ends_a_meeting"
  part_said desk "$1" "${DESK:-$desk}"
  part_said long "$2" "$long"
  [ "$1" != none ] || rm -rf "$scratch/said-desk"
  [ "$2" != none ] || rm -rf "$scratch/said-long"
  PARTS=$3 verdict night "$scratch/n" "desk=$scratch/said-desk" "long=$scratch/said-long" || status=$?
  [ "$(cat "$scratch/n/night.txt")" = "$4" ] && [ "$status" -eq "$5" ]
}
expect 0 "both green is a green night" night green green success green 0
expect 0 "one unreliable is an unreliable night" night green unreliable success unreliable 0
expect 0 "a red desk part is a red night" night red green failure red 0
expect 0 "a red long part is a red night" night unreliable red failure red 0
expect 0 "a part that gave no word is a red night, said by a job that passed: its own is not green" night green none cancelled red 0
expect 0 "a red word with both parts passed ends the job red" night red green success red 1
odd_word() { night green green success green 0 && echo maybe > "$scratch/said-long/night.txt" && ! PARTS=success verdict night "$scratch/n" "desk=$scratch/said-desk" "long=$scratch/said-long" && [ "$(cat "$scratch/n/night.txt")" = red ]; }
expect 0 "a word that is none of the three is red" odd_word
one_report() {
  night green green success green 0 \
    && [ "$(tr '\n' '|' < "$scratch/n/live.tap")" = "# live|ok one|ok two|ok soak|ok idle|ok budgets|ok three|ok sleep_ends_a_meeting|# exit 0|" ] \
    && [ "$(cat "$scratch/n/body.md")" = "$(printf '\n7 of 7 checks ok')" ]
}
expect 0 "one report and one count from both" one_report
red_report() {
  night red green failure red 0 && [ "$(tail -1 "$scratch/n/live.tap")" = "# exit 1" ] \
    && [ "$(cat "$scratch/n/body.md")" = "$(printf -- '- live::two: failed\n\n6 of 7 checks ok')" ]
}
expect 0 "the red check is named once, with one count" red_report
missing_report() {
  night green none cancelled red 0 && [ "$(tail -1 "$scratch/n/live.tap")" = "# exit 1" ] \
    && grep -qx -- '- the part "long" gave no word: it stopped before its checks were judged' "$scratch/n/body.md"
}
expect 0 "a part that gave no word is named" missing_report
in_neither() { DESK="ok one" night green green success red 1 && grep -qx -- '- live::two: failed (reported 0 times by the two parts, not once)' "$scratch/n/body.md"; }
expect 0 "a check that neither part reported makes the night red, and is named" in_neither
in_both() { DESK="ok one|ok two|ok three" night green green success red 1; }
expect 0 "a check that both parts reported makes the night red" in_both
report_reads() ( # the words live-report.sh reads for R-10 are still whole lines
  echo two > "$scratch/unr.txt"
  part_said desk unreliable "ok one|ok two" "$scratch/unr.txt"
  part_said long green "$good_long|$lock_ok"
  PARTS=success verdict night "$scratch/n" "desk=$scratch/said-desk" "long=$scratch/said-long" > /dev/null
  grep -qx -- '- live::two: unreliable (red, then ok on the retry)' "$scratch/n/body.md"
)
expect 0 "R-10: the unreliable check is named as live-report.sh reads it" report_reads

# --- live.yml ------------------------------------------------------------------------------------------

# The YAML as JSON, read by Ruby, as scripts/ci-wiring.sh reads it.
json() { ruby -ryaml -rjson -e 'puts JSON.generate(YAML.safe_load(File.read(ARGV[0]), aliases: true))' "$1"; }
holds() { json "$1" | jq -e "$2" > /dev/null; }
steps='.jobs.live.steps as $s | ([$s[].name // ""]) as $n'
limits() { holds "$1" "$steps"' | .jobs.live["timeout-minutes"] == 150 and ([$s[]["timeout-minutes"] // 0] | add) <= 130
  and all($s[] | select((.run // "") | test("--part|--lock \\|\\| true")); (.["timeout-minutes"] // 0) > 0 and .["continue-on-error"] == true)'; }
expect 0 "the first try, the retry and the lock have limits of their own, 20 minutes under the job's 150" limits "$wf"
sed 's/^        timeout-minutes: 50$/        timeout-minutes: 90/' "$wf" > "$scratch/long.yml"
expect 1 "a retry that could take the lock's time is caught" limits "$scratch/long.yml"
sed 's/^    timeout-minutes: 150$/    timeout-minutes: 180/' "$wf" > "$scratch/raised.yml"
expect 1 "a raised limit is caught" limits "$scratch/raised.yml"
order() { holds "$1" "$steps"' | def at($t): [range($s | length) | select(($s[.].run // "") | contains($t))];
  at("/live\" --part \"$PART\"") as $f | at("/live-retry\" --part \"$PART\" --no-soak") as $r | at("/live-lock\" --lock || true") as $l | at("rig-live-verdict.sh judge") as $j
  | ([$f, $r, $l, $j] | all(length == 1)) and $f[0] < $r[0] and $r[0] < $l[0] and $l[0] < $j[0]
  and ($s[$l[0]].if | contains("matrix.part == '"'long'"'")) and ($s[$r[0]].run | contains("rig-live-verdict.sh needs-retry"))'; }
expect 0 "the lock comes last, in one part, after that part's retry" order "$wf"
sed "s/matrix.part == 'long'/matrix.part != 'alone'/" "$wf" > "$scratch/locks.yml"
expect 1 "a lock in both parts is caught" order "$scratch/locks.yml"
matrix() { holds "$1" '.jobs.live.strategy["fail-fast"] == false and (.jobs.live.strategy | has("max-parallel") | not)
  and .jobs.live.strategy.matrix.part == "${{ fromJSON((inputs.sense_starts || inputs.meeting_budgets || inputs.busy_starts || inputs.sitting || inputs.only) && '"'[\\\"alone\\\"]' || '[\\\"desk\\\",\\\"long\\\"]'"') }}"'; }
expect 0 "a red part does not stop the other, and what runs alone takes one Mac" matrix "$wf"
sed 's/fail-fast: false/fail-fast: true/' "$wf" > "$scratch/fast.yml"
expect 1 "a part that a red one would stop is caught" matrix "$scratch/fast.yml"
word_job() { holds "$1" '.jobs.night as $j | $j.needs == "live" and ($j.if | contains("always()")) and ($j["runs-on"] == "ubuntu-latest")
  and any($j.steps[]; (.run // "") | contains("rig-live-verdict.sh night"))
  and ([$j.steps[] | select((.uses // "") | startswith("actions/download-artifact@")) | .with.name] == ["live-verdict-desk", "live-verdict-long"])
  and all($j.steps[] | select((.uses // "") | startswith("actions/download-artifact@")); .["continue-on-error"] == true)
  and ([$j.steps[] | select((.uses // "") | startswith("actions/upload-artifact@")) | .with | [.name, .overwrite]] == [["live-verdict", true], ["rig-reports-live", true]])
  and any($j.steps[]; .env.PARTS == "${{ needs.live.result }}")'; }
expect 0 "one job gives the night's word and report from both parts, under the names their readers know" word_job "$wf"
# An artifact's name is taken once in a run.
own_names() { holds "$1" '[.jobs.live.steps[] | select((.uses // "") | startswith("actions/upload-artifact@")) | .with.name] | length == 3 and all(endswith("-${{ matrix.part }}"))'; }
expect 0 "each part keeps its evidence under its own name" own_names "$wf"
by_hand_said() { holds "$1" '[.jobs.live.steps[] | select((.run // "") | contains("rig-live-verdict.sh judge")) | .env] | length == 1
  and .[0].BY_HAND == "${{ github.event_name == '"'workflow_dispatch'"' }}"'; }
expect 0 "the verdict knows a run started by hand" by_hand_said "$wf"
sed "s/^          BY_HAND: .*/          BY_HAND: false/" "$wf" > "$scratch/night.yml"
expect 1 "a hand start judged as a night is caught" by_hand_said "$scratch/night.yml"
soaks() { holds "$1" '[.jobs.live.steps[] | .env.NO_SOAK // empty] | length >= 1 and all(. == "${{ github.event_name == '"'workflow_dispatch'"' && !inputs.soak }}")' \
  && [ "$(grep -c -- 'if \[ "\$NO_SOAK" = true \]; then soak_arg=(--no-soak); else soak_arg=(); fi' "$1")" = 1 ]; }
expect 0 "only a hand start that asks leaves the soak out" soaks "$wf"
sed "s/github.event_name == 'workflow_dispatch' \&\& !inputs.soak/!inputs.soak/" "$wf" > "$scratch/soakless.yml"
expect 1 "a night without its soak is caught" soaks "$scratch/soakless.yml"

echo "# $total failed"
[ "$total" -eq 0 ]
