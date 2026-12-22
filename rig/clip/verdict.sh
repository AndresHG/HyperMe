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
#   - the run is not judged either when the header's display rate is missing or under 24 a second,
#     or its display tick is missing or outside 4 to 42 ms; when the stream stopped (`# stopped`);
#     when the page size before the first case was not read, came after a step or a case's page
#     size, or came twice; or when the baseline line is malformed;
#   - the display tick must be 1000 / fps to 0.1 ms, or the run is not judged; nor when the
#     `screenrect` lines matched readings of more than one kind;
#   - a step `unread` (a frame displayed after its block that the harness could not read) is
#     inconclusive: the first frame after the block was not judged;
#   - an `idle` line (an idle frame after a block's start) is evidence only and never read;
#   - a `during` line (a frame shown during a block, after its start and at or before its end) is
#     evidence only: a strip or misalignment in it is printed as an `evidence:` line for the gates
#     and never changes a verdict, since the rule fixed before the run reads the first frame after
#     each block;
#   - an `inner` line that is not four fields with whole numbers leaves that case's page size not
#     read, and the case inconclusive; `screenrect` lines are otherwise evidence only;
#   - a step line that is not ten fields with numbers where numbers go, or a step seen twice, makes
#     its case inconclusive; a frame of the right size whose place on screen was not read
#     (`unplaced`) is inconclusive like another size;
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
    /^# clip / {
      if (match($0, /tick_ms=[0-9.]+/)) tick = substr($0, RSTART + 8, RLENGTH - 8) + 0
      if (match($0, / fps=[0-9]+/)) { fps = substr($0, RSTART + 5, RLENGTH - 5) + 0; hasfps = 1 }
      next
    }
    /^# stopped/ { stopped = substr($0, 3); next }
    /^# refused/ { refused = substr($0, 3); next }
    /^# end/ { ended = 1; next }
    /^#/ { next }
    # The page size before the first case counts only when it is read once and before any step
    # or case page size: one that came late may already hide a change.
    $1 == "inner" && $2 == "-" {
      if (begun || firsts++) { latesize = 1; next }
      if (NF == 4 && $3 ~ /^[0-9]+$/ && $4 ~ /^[0-9]+$/) { w0 = $3; h0 = $4; sized = 1 }
      next
    }
    $1 == "inner" {
      begun = 1; read_[$2] = 1
      if (NF != 4 || $3 !~ /^[0-9]+$/ || $4 !~ /^[0-9]+$/) unread[$2] = 1
      else if (sized && ($3 != w0 || $4 != h0)) page[$2] = page[$2] "; innerWidth or innerHeight changed (" $3 "x" $4 ")"
      next
    }
    # A frame shown during a block (after its start, at or before its end): evidence for the
    # gates, never judged, since the rule fixed before the run reads the first frame after it.
    # Idle frames ("nothing changed" from the stream, no new image): evidence for the report only.
    $1 == "idle" { next }
    $1 == "during" {
      if ($6 + $7 > 0) evidence = evidence "\nevidence: strip seen during the block in case " $2 " step " $3
      if ($8 > 0) evidence = evidence "\nevidence: misaligned frame seen during the block in case " $2 " step " $3
      next
    }
    # Which reading of screenRect placed each step: two kinds in one run mean one of them matched
    # by coincidence, so no old or new label can be trusted. Only a whole line (8 fields) holds one.
    $1 == "screenrect" { if (NF == 8 && $8 != "none") { if (!($8 in kinds)) nkinds++; kinds[$8] = 1 }; next }
    $1 == "resize" && $2 != "-" { page[$2] = page[$2] "; resize (" $3 "x" $4 ")"; next }
    $1 == "baseline" {
      based = 1
      if (NF != 5 || $2 !~ /^[0-9]+$/ || $3 !~ /^[0-9]+$/ || $4 !~ /^[0-9]+$/ || $5 !~ /^[0-9]+$/ || $2 + $3 + $4 > 0) badbase = 1
      next
    }
    $1 == "step" {
      c = $2; begun = 1
      num = "^-?[0-9]+([.][0-9]+)?$"
      ok = NF == 10 && $3 ~ /^[1-4]$/ && $4 ~ num
      if (ok && $5 == "-") ok = $6 == "-" && $7 == "-" && $8 == "-" && $9 == "-" && $10 == "-"
      else if (ok && $6 == "unread") ok = $5 ~ num && $7 == "-" && $8 == "-" && $9 == "-" && $10 == "-"
      else if (ok) ok = $5 ~ num && $6 ~ /^[a-z]+$/ && $7 ~ /^[0-9]+$/ && $8 ~ /^[0-9]+$/ && $9 ~ /^[0-9]+$/ && $10 ~ /^[0-9]+$/
      if (!ok) { inc[c] = inc[c] "; a malformed step line"; next }
      if (seen[c, $3]++) { inc[c] = inc[c] "; step " $3 " twice"; next }
      steps[c]++
      if ($5 == "-") { inc[c] = inc[c] "; step " $3 " no frame"; next }
      # The harness saw that a frame was displayed after the block but could not read it (it came
      # while the end of the block was not yet known and the during slot was full, or it was blank,
      # any status but complete and idle, or had no pixels or content rect to read): the judged
      # frame is missing.
      if ($6 == "unread") { inc[c] = inc[c] "; step " $3 " first frame after the block not read"; next }
      if ($7 + $8 > 0) { fail[c] = fail[c] "; step " $3 " unpainted strip (" $7 " transparent, " $8 " not the pattern)"; next }
      # A frame of the right size whose place on screen was not read, or another size: the
      # offset it was read against is a guess, so only a strip counts.
      if ($6 == "unplaced") { inc[c] = inc[c] "; step " $3 " shows a frame whose place was not read"; next }
      if ($6 != "new" && $6 != "old") { inc[c] = inc[c] "; step " $3 " shows another size"; next }
      late = $5 - $4
      # A frame shown at or before the end of its block cannot show the block.
      if (late <= 0) { inc[c] = inc[c] sprintf("; step %s frame %.1f ms after the block", $3, late); next }
      if ($9 > 0) { fail[c] = fail[c] "; step " $3 " misaligned (" $9 " points, worst " $10 " pt)"; next }
      if (late > 2 * tick) { inc[c] = inc[c] sprintf("; step %s frame %.1f ms after the block", $3, late); next }
      if ($6 == "old") { inc[c] = inc[c] "; step " $3 " shows the old frame"; next }
      next
    }
    END {
      # A display tick outside 4 to 42 ms (240 to 24 frames a second) would stretch or shrink
      # "two ticks" past meaning: the run cannot be judged.
      ticked = tick >= 4 && tick <= 42
      # The tick must come from a display rate of 24 a second or more (Clip.swift writes 0 when
      # not), and a stream that stopped may have missed frames: neither run is judged.
      rated = hasfps && fps >= 24
      # The tick must be the one of that rate: 1000 / fps ms, to 0.1 ms.
      matched = rated && tick - 1000 / fps < 0.1 && 1000 / fps - tick < 0.1
      trusted = based && !badbase && ticked && rated && matched && sized && nkinds < 2 && !latesize && stopped == ""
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
      if (!hasfps) reason = reason "; no display rate in the header"
      else if (!rated) reason = reason "; display rate " fps " a second is under 24"
      else if (!matched) reason = reason sprintf("; display tick %.2f ms is not 1000 / %d", tick, fps)
      if (nkinds > 1) reason = reason "; the screen rect readings mix kinds (" nkinds ")"
      if (stopped != "") reason = reason "; the stream stopped (" stopped ")"
      if (latesize) reason = reason "; the page size before the first case came late"
      else if (!sized) reason = reason "; no page size before the first case"
      if (worst == "clean" && reason != "") worst = "inconclusive"
      if (evidence != "") print substr(evidence, 2)
      printf "overall %s%s\n", worst, (reason == "" ? "" : ": " substr(reason, 3))
      exit (worst == "clean" ? 0 : worst == "fail" ? 1 : 2)
    }
  ' "$1"
}
