#!/bin/sh
# Spec 271, AC-13: key release to the answer's first word for spoken questions, from the local
# trace store of the installed app (spec 182). Numbers only: traces never hold text.
#
#   scripts/measure-questions.sh --start
#   scripts/measure-questions.sh [--each] [--since UNIX_MS] [--db FILE]
#
# --start marks now as the start of a run; later calls read questions from that mark on.
# --each lists every question since the mark, one line each (release to first word, tokens,
# outcome). Without it, prints the count, the median and the 90th percentile of release to first
# word for answered questions, and how many failed. AC-13's target: under 1.5 s at the median.
#
# Release is the end of the capture of the dictation that asked (its trace's outcome is
# `answered`, within 30 s before the question); the first word is the `first_token` event of the
# question trace's `answer` span. Questions typed in Chat have no such dictation and are left out.
# Needs "Keep timing traces" (Settings → Privacy, on by default) and sqlite3 (part of macOS).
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
# It goes into SQL below: digits only.
case "$since" in ''|*[!0-9]*) echo "--since must be a Unix time in ms (digits only)" >&2; exit 2 ;; esac

rows=$(sqlite3 -readonly -separator ' ' "$db" "
WITH d AS (
  SELECT t.started_ms + (s.start_us + s.duration_us) / 1000 AS released
  FROM trace t JOIN span s ON s.trace_id = t.id AND s.name = 'capture'
  WHERE t.kind = 'dictation' AND t.outcome = 'answered' AND t.started_ms >= $since - 60000
),
q AS (
  SELECT t.id, t.started_ms AS started, t.outcome,
         json_extract(a.events, '\$.first_token') AS first_us,
         coalesce(json_extract(a.fields, '\$.tokens_out'), 0) AS tokens
  FROM trace t LEFT JOIN span a ON a.trace_id = t.id AND a.name = 'answer'
  WHERE t.kind = 'question' AND t.started_ms >= $since
)
-- Only spoken questions: a typed one (in Chat) has no dictation just before it.
SELECT q.outcome,
       CASE WHEN q.first_us IS NULL THEN -1
            ELSE q.started + q.first_us / 1000 - r.released
       END,
       q.tokens
FROM q JOIN (
  SELECT q2.id, (SELECT max(released) FROM d
                 WHERE d.released <= q2.started AND d.released >= q2.started - 30000) AS released
  FROM q q2
) r ON r.id = q.id AND r.released IS NOT NULL
ORDER BY q.started;")

if [ "$each" = 1 ]; then
  echo "$rows" | awk 'NF { n++; if ($2 < 0) printf "%2d  %-9s  no first word\n", n, $1; else printf "%2d  %-9s  first word %5d ms  %4d tokens out\n", n, $1, $2, $3 } END { if (!n) print "no questions since the start mark" }'
  exit 0
fi

echo "$rows" | awk '
  NF && $1 == "answered" && $2 >= 0 { v[++n] = $2 }
  NF && $1 != "answered" { failed++ }
  END {
    if (!n) { print "no answered questions since the start mark"; exit }
    for (i = 1; i <= n; i++) for (j = i + 1; j <= n; j++) if (v[j] < v[i]) { t = v[i]; v[i] = v[j]; v[j] = t }
    p50 = v[int((n + 1) / 2)]; p90 = v[int(n * 0.9 + 0.999)]
    print "| Questions | Release to first word, p50 ms | p90 ms | Failed or cancelled |"
    print "| --- | --- | --- | --- |"
    printf "| %d | %d | %d | %d |\n", n, p50, p90, failed + 0
  }'
