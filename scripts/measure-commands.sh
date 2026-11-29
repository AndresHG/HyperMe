#!/bin/sh
# Spec 27, AC-15: key release to the card for spoken commands, from the local trace store of the
# installed app (spec 182). Numbers only: traces never hold text.
#
#   scripts/measure-commands.sh --start
#   scripts/measure-commands.sh [--each] [--since UNIX_MS] [--db FILE]
#
# --start marks now as the start of a run; later calls read commands from that mark on.
# --each lists every command since the mark, one line each (release to card). Without it, prints
# the count, the median and the 90th percentile of release to card. AC-15's target: under
# 1000 ms at the median and 1500 ms at p90.
#
# A command is a dictation whose trace ends `acted`: the command handler took it and handed its
# card over. Release is the end of the trace's `capture` span; the card is the end of the trace,
# when the engine hands it over (the card shows in the same frame; a task saved at once adds one
# local write). Questions are measured by scripts/measure-questions.sh.
# Needs "Keep timing traces" (Settings → Privacy, on by default) and sqlite3 (part of macOS).
set -eu

since=""
each=0
db="$HOME/Library/Application Support/HyperMe/history/history.sqlite3"
mark="$HOME/Library/Logs/HyperMe/commands-start"
while [ $# -gt 0 ]; do
  case "$1" in
    --start)
      mkdir -p "$(dirname "$mark")"
      date +%s000 > "$mark"
      echo "Start marked. Give the commands, then run: scripts/measure-commands.sh (or --each)"
      exit 0 ;;
    --each) each=1; shift ;;
    --since|--db)
      [ $# -ge 2 ] || { echo "$1 needs a value" >&2; exit 2; }
      if [ "$1" = --since ]; then since="$2"; else db="$2"; fi
      shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
[ -f "$db" ] || { echo "no trace store at $db" >&2; exit 1; }
if [ -z "$since" ]; then
  if [ -f "$mark" ]; then since=$(cat "$mark"); else since=0; fi
fi
# It goes into SQL below: digits only.
case "$since" in ''|*[!0-9]*) echo "--since must be a Unix time in ms (digits only)" >&2; exit 2 ;; esac

rows=$(sqlite3 -readonly -separator ' ' "$db" "
SELECT (t.duration_us - (s.start_us + s.duration_us)) / 1000
FROM trace t JOIN span s ON s.trace_id = t.id AND s.name = 'capture'
WHERE t.kind = 'dictation' AND t.outcome = 'acted' AND t.started_ms >= $since
ORDER BY t.started_ms;")

if [ "$each" = 1 ]; then
  echo "$rows" | awk 'NF { n++; printf "%2d  release to card %5d ms\n", n, $1 } END { if (!n) print "no commands since the start mark" }'
  exit 0
fi

echo "$rows" | awk '
  NF { v[++n] = $1 }
  END {
    if (!n) { print "no commands since the start mark"; exit }
    for (i = 1; i <= n; i++) for (j = i + 1; j <= n; j++) if (v[j] < v[i]) { t = v[i]; v[i] = v[j]; v[j] = t }
    p50 = v[int((n + 1) / 2)]; p90 = v[int(n * 0.9 + 0.999)]
    print "| Commands | Release to card, p50 ms | p90 ms |"
    print "| --- | --- | --- |"
    printf "| %d | %d | %d |\n", n, p50, p90
  }'
