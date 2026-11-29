#!/bin/sh
# Spec 151, AC-17: key release to replaced for voice edits, from the timing log of the installed
# app. Numbers only: the log never holds text.
#
#   scripts/measure-voice-edits.sh [--since UNIX_MS] [--max-words N] [--log FILE]
#
# Before: turn on Settings → Privacy → Timing log, and the 0.2 preview (Settings → General →
# Show advanced → Advanced). Note the time with `date +%s000` and pass it as --since. Then do 30
# edits ("Hyper, make this shorter", "Hyper, translate to English", ...) over selections of up to
# 100 words, across TextEdit, Notes, Mail, Safari, Chrome, Slack and VS Code.
#
# Prints, for the Accessibility path and the copy path apart: the count, and the median and 90th
# percentile of key release to replaced (`paste_ms`), the first token (`first_ms`) and the
# selection read (`selection_read_ms`). AC-17's targets: Accessibility under 1.0 s median and 1.5
# s at p90; the copy path adds at most 150 ms. Paste the table into docs/results/ with the date,
# machine and network.
set -eu

since=0
max_words=100
log="$HOME/Library/Logs/HyperMe/timing.tsv"
while [ $# -gt 0 ]; do
  case "$1" in
    --since) since="$2"; shift 2 ;;
    --max-words) max_words="$2"; shift 2 ;;
    --log) log="$2"; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
[ -f "$log" ] || { echo "no timing log at $log: turn on Settings → Privacy → Timing log" >&2; exit 1; }

# The columns are found by name in the header, so an older file with fewer columns still reads.
awk -F '\t' -v since="$since" -v max_words="$max_words" '
function pct(list, n, p,    i, j, t, k) {
  for (i = 2; i <= n; i++) { t = list[i]; for (j = i - 1; j >= 1 && list[j] > t; j--) list[j + 1] = list[j]; list[j + 1] = t }
  k = int((p / 100) * n + 0.999999); if (k < 1) k = 1; if (k > n) k = n
  return list[k]
}
NR == 1 { for (i = 1; i <= NF; i++) col[$i] = i; next }
!("edit_read" in col) { next }
{
  read = $col["edit_read"]
  if (read == "-" || $col["unix_ms"] + 0 < since + 0 || $col["selection_words"] + 0 > max_words + 0) next
  n[read]++
  paste[read, n[read]] = $col["paste_ms"] + 0
  if ($col["first_ms"] != "-") { nf[read]++; first[read, nf[read]] = $col["first_ms"] + 0 }
  sel[read, n[read]] = $col["selection_read_ms"] + 0
}
END {
  if (!("edit_read" in col)) { print "this timing log has no edit columns yet: update HyperMe" > "/dev/stderr"; exit 1 }
  print "| Read path | Edits | Release to replaced p50 / p90 ms | First token p50 / p90 ms | Selection read p50 / p90 ms |"
  print "| --- | --- | --- | --- | --- |"
  split("ax copy", paths, " ")
  for (k = 1; k <= 2; k++) {
    r = paths[k]; m = n[r] + 0
    if (m == 0) { printf "| %s | 0 | - | - | - |\n", r; continue }
    delete a; delete b; delete c
    for (i = 1; i <= m; i++) { a[i] = paste[r, i]; c[i] = sel[r, i] }
    mf = nf[r] + 0; for (i = 1; i <= mf; i++) b[i] = first[r, i]
    p50 = pct(a, m, 50); p90 = pct(a, m, 90)
    f50 = mf ? pct(b, mf, 50) : "-"; f90 = mf ? pct(b, mf, 90) : "-"
    s50 = pct(c, m, 50); s90 = pct(c, m, 90)
    printf "| %s | %d | %s / %s | %s / %s | %s / %s |\n", r, m, p50, p90, f50, f90, s50, s90
  }
}' "$log"
