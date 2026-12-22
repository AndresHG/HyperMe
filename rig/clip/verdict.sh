# shellcheck shell=sh
# Spec 1192, slice 0b (b): the verdict on what rig/clip/Clip.swift wrote (its header says the
# format). The rule is the spec's, fixed before the run ("Slice 0b", (b)):
#
#   - a step fails on an unpainted strip (points of the first frame after its block that are
#     transparent, or opaque but not the pattern) or a misaligned frame (the pattern more than
#     1 pt from its place);
#   - a case fails on any of its steps failing, on a `resize` event in the page during it, or on a
#     change of innerWidth or innerHeight from the one before the first case;
#   - a step is inconclusive, never clean, when its first frame was displayed more than two
#     display ticks after the block, when no frame came, or when the frame shows the old window or
#     another size (whose offset is a guess, so only a strip fails it), or when the frame was shown
#     at or before the block's end; a case is inconclusive when a step is, when it has not exactly
#     its four steps, or when the page size was not read at its end;
#   - a strip or misalignment seen in a late frame is still seen: it fails, timing only keeps a
#     step from being clean;
#   - the whole run is inconclusive, never clean, when the harness did not finish (no `# end`) or
#     was refused; what it saw before that still counts;
#   - when the header's display tick is missing or outside 4 to 42 ms, or the page size before the
#     first case was not read, the run is not judged either;
#   - when the baseline frame (before any block) does not read the pattern cleanly, the capture's
#     colours cannot be trusted: no step is judged, and only what the page itself reported
#     (resize, inner size) can fail a case.
#
# clip_verdict FILE: one line a case, `case NAME clean|fail|inconclusive[: why; why]`, then
# `overall clean|fail|inconclusive[: why]`. Exit 0 clean, 1 fail, 2 inconclusive.
clip_verdict() {
  [ -r "$1" ] || { echo "overall inconclusive: no results file $1"; return 2; }
  awk -F '\t' '
    BEGIN { split("centre end clamp switch drag", order, " "); ncase = 5; tick = 0 }
    /^# clip / { if (match($0, /tick_ms=[0-9.]+/)) tick = substr($0, RSTART + 8, RLENGTH - 8) + 0; next }
    /^# refused/ { refused = substr($0, 3); next }
    /^# end/ { ended = 1; next }
    /^#/ { next }
    $1 == "inner" && $2 == "-" { if ($3 ~ /^[0-9]+$/ && $4 ~ /^[0-9]+$/) { w0 = $3; h0 = $4; sized = 1 }; next }
    $1 == "inner" {
      read_[$2] = 1
      if ($3 !~ /^[0-9]+$/ || $4 !~ /^[0-9]+$/) unread[$2] = 1
      else if (sized && ($3 != w0 || $4 != h0)) page[$2] = page[$2] "; innerWidth or innerHeight changed (" $3 "x" $4 ")"
      next
    }
    $1 == "resize" && $2 != "-" { page[$2] = page[$2] "; resize (" $3 "x" $4 ")"; next }
    $1 == "baseline" { based = 1; if ($2 + $3 + $4 > 0) badbase = 1; next }
    $1 == "step" {
      c = $2; steps[c]++
      if ($5 == "-") { inc[c] = inc[c] "; step " $3 " no frame"; next }
      if ($7 + $8 > 0) { fail[c] = fail[c] "; step " $3 " unpainted strip (" $7 " transparent, " $8 " not the pattern)"; next }
      # Another size: the offset it was read against is a guess, so only a strip counts.
      if ($6 != "new" && $6 != "old") { inc[c] = inc[c] "; step " $3 " shows another size"; next }
      if ($9 > 0) { fail[c] = fail[c] "; step " $3 " misaligned (" $9 " points, worst " $10 " pt)"; next }
      late = $5 - $4
      # A frame shown at or before the end of its block cannot show the block.
      if (late <= 0 || late > 2 * tick) { inc[c] = inc[c] sprintf("; step %s frame %.1f ms after the block", $3, late); next }
      if ($6 == "old") { inc[c] = inc[c] "; step " $3 " shows the old frame"; next }
      next
    }
    END {
      # A display tick outside 4 to 42 ms (240 to 24 frames a second) would stretch or shrink
      # "two ticks" past meaning: the run cannot be judged.
      ticked = tick >= 4 && tick <= 42
      trusted = based && !badbase && ticked && sized
      worst = "clean"
      for (i = 1; i <= ncase; i++) {
        c = order[i]
        if (steps[c] != 4) inc[c] = inc[c] "; " (steps[c] + 0) " of 4 steps"
        if (!read_[c] || unread[c]) inc[c] = inc[c] "; page size not read"
        why_f = page[c]; why_i = ""
        if (trusted) { why_f = why_f fail[c]; why_i = inc[c] }
        else why_i = "; not judged: the capture cannot be trusted"
        if (why_f != "") { v = "fail"; why = why_f } else if (why_i != "") { v = "inconclusive"; why = why_i } else { v = "clean"; why = "" }
        printf "case %s %s%s\n", c, v, (why == "" ? "" : ": " substr(why, 3))
        if (v == "fail") worst = "fail"; else if (v == "inconclusive" && worst == "clean") worst = "inconclusive"
      }
      reason = ""
      if (refused != "") reason = reason "; " refused
      if (!ended) reason = reason "; the harness did not finish"
      if (!based) reason = reason "; no baseline frame"
      if (badbase) reason = reason "; the baseline frame does not read the pattern"
      if (tick <= 0) reason = reason "; no display tick in the header"
      else if (!ticked) reason = reason sprintf("; display tick %.2f ms is out of range (4 to 42 ms)", tick)
      if (!sized) reason = reason "; no page size before the first case"
      if (worst == "clean" && reason != "") worst = "inconclusive"
      printf "overall %s%s\n", worst, (reason == "" ? "" : ": " substr(reason, 3))
      exit (worst == "clean" ? 0 : worst == "fail" ? 1 : 2)
    }
  ' "$1"
}
