#!/bin/sh
# Spec 271, AC-13: key release to the answer's first word for spoken questions, from the local
# trace store of the installed app (spec 182). Numbers only: traces never hold text.
#
#   scripts/measure-questions.sh --start
#   scripts/measure-questions.sh [--each] [--since UNIX_MS] [--db FILE]
#
# --start marks now as the start of a run; later calls read questions from that mark on.
# --each lists every question since the mark, one line each (outcome and release to first
# word). Without it, prints the count, the median and the 90th percentile of release to first
# word for answered questions, and how many failed. AC-13's target: under 1.5 s at the median.
#
# Release is the end of the capture of the dictation that asked (its trace's outcome is
# `answered`, within 30 s before the question); the first word is the `first_token` event of the
# question trace's `answer` span. Questions typed in Chat have no such dictation and are left out.
# Needs "Keep timing traces" (Settings → Privacy, on by default). The rows come from
# `hyperme-quality budgets --each first_word`, which opens the store read-only (spec 671).
set -eu

since=""
each=0
db="$HOME/Library/Application Support/HyperMe/history/history.sqlite3"
mark="$HOME/Library/Logs/HyperMe/questions-start"
while [ $# -gt 0 ]; do
  case "$1" in
    --start)
      mkdir -p "$(dirname "$mark")"
      date +%s000 > "$mark"
      echo "Start marked. Ask the questions, then run: scripts/measure-questions.sh (or --each)"
      exit 0 ;;
    --each) each=1; shift ;;
    --since) since="$2"; shift 2 ;;
    --db) db="$2"; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
[ -f "$db" ] || { echo "no trace store at $db" >&2; exit 1; }
if [ -z "$since" ]; then
  if [ -f "$mark" ]; then since=$(cat "$mark"); else since=0; fi
fi
# Digits only.
case "$since" in ''|*[!0-9]*) echo "--since must be a Unix time in ms (digits only)" >&2; exit 2 ;; esac

# The report tool, read-only (spec 671 slice 2 holds this measure's query): the nightly's copy,
# or a build in this checkout.
tool="${HYPERME_QUALITY:-}"
if [ -z "$tool" ]; then
  for t in "$HOME/Library/Application Support/HyperMe Dev/tools/hyperme-quality" \
           target/release/hyperme-quality target/debug/hyperme-quality; do
    [ -x "$t" ] && { tool="$t"; break; }
  done
fi
if [ -z "$tool" ] || [ ! -x "$tool" ]; then
  echo "no hyperme-quality: run 'cargo build --release -p hyperme-quality' or set HYPERME_QUALITY" >&2
  exit 1
fi
# One line per spoken question: its outcome, and release to first word in ms or "-".
rows=$("$tool" budgets --db "$db" --since-ms "$since" --each first_word)

if [ "$each" = 1 ]; then
  echo "$rows" | awk 'NF { n++; if ($2 == "-") printf "%2d  %-9s  no first word\n", n, $1; else printf "%2d  %-9s  first word %5d ms\n", n, $1, $2 } END { if (!n) print "no questions since the start mark" }'
  exit 0
fi

echo "$rows" | awk '
  NF && $1 == "answered" && $2 != "-" { v[++n] = $2 }
  NF && $1 != "answered" { failed++ }
  END {
    if (!n) { print "no answered questions since the start mark"; exit }
    for (i = 1; i <= n; i++) for (j = i + 1; j <= n; j++) if (v[j] < v[i]) { t = v[i]; v[i] = v[j]; v[j] = t }
    p50 = v[int((n + 1) / 2)]; p90 = v[int(n * 0.9 + 0.999)]
    print "| Questions | Release to first word, p50 ms | p90 ms | Failed or cancelled |"
    print "| --- | --- | --- | --- |"
    printf "| %d | %d | %d | %d |\n", n, p50, p90, failed + 0
  }'
