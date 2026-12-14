#!/bin/sh
# The nightly budget report on the owner's Mac (spec 671, R-21, design 4.5; docs/BUDGETS.md).
#
#   scripts/budget-nightly.sh [--db FILE] [--tool FILE] [--out-dir DIR] [--app PATH]
#                             [--sample-seconds N]
#   scripts/budget-nightly.sh --check [--tool FILE] [--out-dir DIR] [--max-age-hours N]
#
# Reads the installed app's trace store read-only with `hyperme-quality budgets` (a release build
# kept outside any worktree, so no build runs at night), samples the running app's memory and
# processor time when it is running, and writes <out-dir>/<date>.md and latest.json. It opens no
# window, plays no sound, uses no network, and sends the app nothing: it starts the report and
# the samplers (pgrep, ps, footprint, swift for the helpers' responsible process) and no other
# program that could touch the app. Results older than 60 days are removed from <out-dir>.
#
# --check is the coordinator's morning read: it prints green, red or no data, and exits 0 only
# for a green result written in the last 36 hours (1 red or stale, 3 no data). --max-age-hours
# changes the 36: the version gate asks with 60 and 36 to tell red from late (T-12, R-3).
set -eu
# shellcheck source=scripts/sample-lib.sh
. "$(dirname "$0")/sample-lib.sh"

db="$HOME/Library/Application Support/HyperMe/history/history.sqlite3"
tool="$HOME/Library/Application Support/HyperMe Dev/tools/hyperme-quality"
out="$HOME/Library/Logs/HyperMe/budgets"
app="$HOME/Applications/HyperMe.app"
sample_seconds=60
check=0
max_age=36
while [ $# -gt 0 ]; do
  case "$1" in
    --check) check=1; shift ;;
    --db|--tool|--out-dir|--app|--sample-seconds|--max-age-hours)
      [ $# -ge 2 ] || { echo "$1 needs a value" >&2; exit 2; }
      case "$1" in
        --db) db="$2" ;;
        --tool) tool="$2" ;;
        --out-dir) out="$2" ;;
        --app) app="$2" ;;
        --sample-seconds) sample_seconds="$2" ;;
        --max-age-hours) max_age="$2" ;;
      esac
      shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
case "$sample_seconds" in ''|*[!0-9]*|0) echo "--sample-seconds takes a whole number above 0" >&2; exit 2 ;; esac
case "$max_age" in ''|*[!0-9]*|0) echo "--max-age-hours takes a whole number above 0" >&2; exit 2 ;; esac
[ -x "$tool" ] || { echo "no report tool at $tool (docs/BUDGETS.md says how to put one there)" >&2; exit 2; }

if [ "$check" = 1 ]; then
  exec "$tool" budgets --check "$out/latest.json" --max-age-hours "$max_age"
fi

mkdir -p "$out"
day=$(date +%Y-%m-%d)
now_ms="$(date +%s)000"
md="$out/$day.md"
tmp="$out/.latest.json.tmp"

if [ ! -f "$db" ]; then
  # "Keep timing traces" off or no install: nothing to read, which is not green.
  printf '{"verdict":"no_data","lines":["No data: no trace store."],"generated_ms":%s}\n' "$now_ms" > "$tmp"
  printf '# Budget report\n\nVerdict: no data\n\n- No data: no trace store.\n' > "$md"
  mv "$tmp" "$out/latest.json"
  exit 0
fi

# The running app, by its own executable's path, and the processes it is responsible for.
idle=""
pid=$(pgrep -o -f "^$app/Contents/MacOS/" || true)
if [ -n "$pid" ]; then
  pids=$( { echo "$pid"; pgrep -P "$pid" || true; hm_responsible_pids "$pid" || true; } | sort -u | tr '\n' ' ')
  # shellcheck disable=SC2086 # one argument per pid
  cpu_before=$(hm_cpu_seconds $pids)
  sleep "$sample_seconds"
  # shellcheck disable=SC2086
  cpu_after=$(hm_cpu_seconds $pids)
  kib=0
  for p in $pids; do
    k=$(hm_footprint_kib "$p")
    kib=$((kib + ${k:-0}))
  done
  # A reading ps could not take is empty, and a second sum below the first means a process left
  # during the window: either way the sample is not measured, never 0% (issue 987).
  cpu=""
  if [ -n "$cpu_before" ] && [ -n "$cpu_after" ]; then
    cpu=$(awk -v a="$cpu_before" -v b="$cpu_after" -v s="$sample_seconds" 'BEGIN { d = b - a; if (d >= 0) printf "%.3f", d * 100 / s }')
  fi
  if [ -z "$cpu" ]; then
    echo "budget-nightly: the idle sample was not measured (processor time unreadable: '$cpu_before' then '$cpu_after')" >&2
  elif [ "$kib" -gt 0 ]; then
    idle="--idle-memory-kib $kib --idle-cpu-percent $cpu"
  fi
fi

# A result left by an earlier run that died before its mv must never stand in for tonight's.
rm -f "$tmp"
set +e
# shellcheck disable=SC2086 # $idle is empty or four words
"$tool" budgets --db "$db" --days 7 --utc-offset "$(date +%z)" --now-ms "$now_ms" \
  --out "$md" --json "$tmp" $idle > /dev/null
status=$?
set -e
# The report exits 0 green, 1 red, 3 no data. Any other status (2 could not read, or a run that
# died: killed, panicked) or no result written reads as could not read, never as the result.
case "$status" in 0|1|3) ;; *) rm -f "$tmp" ;; esac
if [ ! -s "$tmp" ]; then
  printf '{"verdict":"could_not_read","generated_ms":%s}\n' "$now_ms" > "$tmp"
  printf '# Budget report\n\nVerdict: could not read the store\n' > "$md"
fi
mv "$tmp" "$out/latest.json"

find "$out" -name '????-??-??.md' -mtime +60 -exec rm -f {} +
exit 0
