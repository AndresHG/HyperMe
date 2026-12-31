#!/bin/bash
# How live.yml judges a run of the live checks (spec 671, design 9.3): each part on its own Mac, then one word
# and one report for both. It reads and writes files only. The rules are scripts/rig-live-lib.sh's, and
# scripts/test-rig-live-parts.sh runs all of this offline.
#
#   rig-live-verdict.sh begin <part> <folder>                    the part's list and the quarantined checks
#   rig-live-verdict.sh needs-retry <folder> <first report>      status 0 when the first try is to run again
#   rig-live-verdict.sh judge <part> <folder> <first> <retry> <lock>
#       <folder>/night.txt (red, green or unreliable), body.md (the tracking issue's words) and live.tap (the
#       merged report); status 1 when red. The lock's report is read for the part that has it, `long`.
#   rig-live-verdict.sh night <folder> <part>=<its folder>...    the same three files, of all parts
#
# NO_SOAK=true: a hand start that left the soak out. BY_HAND=true: a run started by hand, in which a check that
# was red at the first try is red, whatever its retry says; at night it is `unreliable` (R-10). PARTS: how the
# parts' jobs ended together, as GitHub says it (`needs.live.result`).
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"
all=${LIVE_CHECKS:-$root/rig/live-checks.txt}
no_soak=${NO_SOAK:-false}

usage() {
  sed -n 's/^#   rig-live-verdict.sh/usage: rig-live-verdict.sh/p' "$0" >&2
  exit 2
}

begin() { # <part> <folder>
  mkdir -p "$2"
  : > "$2/broken.txt"
  live_ask_part "$all" "$1" "$2/checks.txt" "$2/awaiting.txt" || exit 2
  # R-10: a list that fails its own check makes the night red.
  if ! sh "${LIVE_QUARANTINE:-$root/scripts/ci-quarantine.sh}" live > "$2/quarantined.txt"; then
    echo "The quarantine list fails its check (scripts/ci-quarantine.sh check)."
    : > "$2/quarantined.txt"
    echo "live::quarantine_list" > "$2/broken.txt"
  fi
}

# of_part <folder>: the awaiting list that `begin` wrote; none when the list could not be read, which is red.
of_part() { if [ -e "$1/awaiting.txt" ]; then AWAITING="$1/awaiting.txt"; fi; }

retry() { # <folder> <first report>
  of_part "$1"
  # Judged on a copy: a verdict appends its reasons, and a line for each check that did not report once.
  cat "$2" > "$1/first-judged.tap" 2> /dev/null
  needs_retry "$1/checks.txt" "$1/first-judged.tap" "$(cat "$1/quarantined.txt")" || return 1
  : > "$1/retried"
}

judge() { # <part> <folder> <first> <retry> <lock>
  local v=$2 quarantined judged first=$3 word
  of_part "$v"
  quarantined=$(cat "$v/quarantined.txt")
  judged=$(judged_quarantine "$no_soak" "$quarantined")
  cat "$first" > "$v/live.tap" 2> /dev/null
  : > "$v/unreliable.txt"
  if [ -e "$v/retried" ]; then
    # A try that was cut short left no report: an empty one, which passes nothing.
    [ -r "$first" ] || first=/dev/null
    cat "$4" > "$v/retry.tap" 2> /dev/null
    merge_reports "$v/checks.txt" "$first" "$v/retry.tap" "$no_soak" > "$v/live.tap"
    if [ "${BY_HAND:-false}" = true ]; then
      # The judged copy: a check that said nothing, or spoke twice, at the first try was red there too.
      unreliable_checks "$v/first-judged.tap" "$v/retry.tap" > "$v/unreliable.txt"
      red_by_hand "$v/live.tap" "$v/unreliable.txt" "$quarantined"
    else
      unreliable_checks "$first" "$v/retry.tap" > "$v/unreliable.txt"
    fi
  fi
  if [ "$1" = long ]; then with_lock "$5" "$v/live.tap"; fi
  cat "$v/live.tap" > "$v/judge.tap"
  word=$(night_word "$v/checks.txt" "$v/judge.tap" "$v/unreliable.txt" "$judged")
  [ ! -s "$v/broken.txt" ] || word=red
  tracking_body "$v/live.tap" "$v/unreliable.txt" "$v/broken.txt" > "$v/body.md"
  echo "$word" > "$v/night.txt"
  [ "$word" != red ]
}

night() { # <folder> <part>=<its folder>...
  local out=$1 word=green said dir part t n whole=1 exits=0
  shift
  mkdir -p "$out"
  echo "# live" > "$out/live.tap"
  : > "$out/names.txt"
  for part in "$@"; do
    dir=${part#*=} part=${part%%=*}
    said=$(cat "$dir/night.txt" 2> /dev/null)
    case "$said" in
      green) ;;
      unreliable) [ "$word" = red ] || word=unreliable ;;
      red) word=red ;;
      *)
        word=red whole=0 exits=1
        echo "- the part \"$part\" gave no word: it stopped before its checks were judged" >> "$out/names.txt"
        ;;
    esac
    grep -vE '^# (live|exit .*)$' "$dir/live.tap" >> "$out/live.tap" 2> /dev/null
    grep -qx "# exit 0" "$dir/live.tap" 2> /dev/null || exits=1
    grep '^- ' "$dir/body.md" >> "$out/names.txt" 2> /dev/null
  done
  # Each check of the list, by one part and once.
  if [ "$whole" = 1 ]; then
    for t in $(live_names "$all" | sort -u); do
      n=$(grep -cE "^(not )?ok $t( # SKIP .*)?\$" "$out/live.tap")
      if [ "$n" -ne 1 ]; then
        echo "- live::$t: failed (reported $n times by the two parts, not once)" >> "$out/names.txt"
        word=red exits=1
      fi
    done
  fi
  echo "# exit $exits" >> "$out/live.tap"
  {
    cat "$out/names.txt"
    printf '\n%d of %d checks ok\n' "$(grep -cE '^ok [^ ]+$' "$out/live.tap")" "$(grep -cE '^(not )?ok ' "$out/live.tap")"
  } > "$out/body.md"
  echo "$word" > "$out/night.txt"
  # A part that is red or was cut short is red by itself. This job then passes: a part that no Mac took is
  # run again only when every other job passed (scripts/ci-rerun-cancelled.sh).
  [ "$word" != red ] || [ "${PARTS:-success}" != success ]
}

case "${1:-} $#" in
  "begin 3") begin "$2" "$3" ;;
  "needs-retry 3") retry "$2" "$3" ;;
  "judge 6") judge "$2" "$3" "$4" "$5" "$6" ;;
  "night "[3-9]) shift; night "$@" ;;
  *) usage ;;
esac
