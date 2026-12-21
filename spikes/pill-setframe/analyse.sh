# shellcheck shell=bash
# Spec 1192, slice 0, the spike's analysis (never merged), sourced by run.sh and test-analyse.sh.
#
# The rule, written down before the rerun (coordinator, 21 December 2026). A pin's sample is
# CONCLUSIVE only when both hold:
#   1. after every step, at least SPIKE_RUN consecutive complete frames (no idle frame between
#      them) fall within SPIKE_AFTER_MS of it;
#   2. no gap over SPIKE_GAP_MS between any two lines the stream sent, idle ones included, from
#      its first line to the end of the sample (the stream's own start is left out).
# Otherwise it is INCONCLUSIVE, whatever it saw: a glitch could have fallen in what was not seen.
# Conclusive or not is said apart from the counts of displaced, blank, cut and lag frames, which
# are the spike's answer only when the sample is conclusive.
#
# SPIKE_RUN is 3: at 60 Hz, 50 ms holds three display frames (0, 16.7 and 33.3 ms after the
# step), the first two of which are where one setFrame:display: would show an old layout; three in
# a row with no idle between them means each of those frames was seen.
SPIKE_RUN=3
SPIKE_AFTER_MS=50
SPIKE_GAP_MS=20

# spike_pin <pin> <samples.tsv> <steps file>: one table row on stdout, `conclusive` or
# `inconclusive (...)` in its last cell; each displaced or blank frame on stderr.
# Columns: pin, mode, lines, complete, displaced, worst pt, blank, cut, lag, steps, the fewest
# consecutive complete frames after a step, the longest gap between lines in ms, the display's
# ticks a second and its longest gap (from `# vsync`), and the verdict.
spike_pin() {
  awk -F'\t' -v pin="$1" -v steps="$3" -v need="$SPIKE_RUN" -v after="$SPIKE_AFTER_MS" -v maxgap="$SPIKE_GAP_MS" '
    function abs(v) { return v < 0 ? -v : v }
    BEGIN {
      while ((getline l < steps) > 0) if (l ~ /^step /) { split(l, a, " "); stepns[++ns] = a[2] }
      m = "-"; vps = "-"; vgap = "-"
    }
    /^# pixels / {
      m = $0; sub(/.* mode=/, "", m); sub(/ .*/, "", m)
      s = $0; sub(/.* start_ns=/, "", s); sub(/ .*/, "", s); start = s + 0
      next
    }
    /^# vsync / {
      v = $0; sub(/.* per_second=/, "", v); sub(/ .*/, "", v); vps = v
      v = $0; sub(/.* longest_gap_ms=/, "", v); sub(/ .*/, "", v); vgap = v
      next
    }
    /^# cost / { v = $0; sub(/.* seconds=/, "", v); sub(/ .*/, "", v); endms = v * 1000; next }
    /^#/ { next }
    {
      lines++
      t[lines] = $1 + 0; st[lines] = $2
      if (lines > 1 && t[lines] - t[lines - 1] > gap) gap = t[lines] - t[lines - 1]
    }
    $2 != "complete" || NF < 18 { next }
    {
      complete++
      ww = $5; wh = $6; cw = $7; ch = $8; bx = $10; by = $11; bw = $12; bh = $13; cut = $18
      if (abs(ww - cw) > 0.5 || abs(wh - ch) > 0.5) lag++
      if (cut == 1) cuts++
      if (bx == "-") { blank++; printf "%s\t%.1f\tblank: no capsule in a %sx%s image\n", pin, $1, cw, ch > "/dev/stderr"; next }
      ex = (pin == "start") ? 4 : (pin == "end") ? cw - 164 : (cw - 160) / 2
      ey = (pin == "top") ? 4 : (pin == "bottom") ? ch - 44 : (ch - 40) / 2
      d = abs(bx - ex) > abs(by - ey) ? abs(bx - ex) : abs(by - ey)
      if (d > 1) { displaced++; printf "%s\t%.1f\tdisplaced %.1f pt: box %s,%s %sx%s in a %sx%s image (window %sx%s)\n", pin, $1, d, bx, by, bw, bh, cw, ch, ww, wh > "/dev/stderr" }
      if (d > worst) worst = d
    }
    END {
      # The tail: a stream that went quiet before the end of the sample is a gap too.
      if (lines > 0 && endms > 0 && endms - t[lines] > gap) gap = endms - t[lines]
      fewest = -1
      for (i = 1; i <= ns; i++) {
        s0 = (stepns[i] - start) / 1e6; run = 0; best = 0
        for (j = 1; j <= lines; j++) {
          if (t[j] <= s0 || t[j] > s0 + after) continue
          if (st[j] == "complete") { run++; if (run > best) best = run } else run = 0
        }
        if (fewest < 0 || best < fewest) fewest = best
      }
      why = ""
      if (m != "sck") why = why "; mode " m
      if (lines == 0) why = why "; no line"
      if (ns == 0) why = why "; no step"
      if (ns > 0 && fewest < need) why = why sprintf("; a step with %d consecutive complete frames in %d ms, under %d", fewest, after, need)
      if (gap > maxgap) why = why sprintf("; a gap of %.1f ms between lines, over %d", gap, maxgap)
      verdict = why == "" ? "conclusive" : "inconclusive (" substr(why, 3) ")"
      printf "| %s | %s | %d | %d | %d | %.1f | %d | %d | %d | %d | %d | %.1f | %s | %s | %s |\n", \
        pin, m, lines, complete, displaced, worst, blank, cuts, lag, ns, (fewest < 0 ? 0 : fewest), gap, vps, vgap, verdict
    }' "$2"
}

# spike_overall <report rows...>: `conclusive` when every pin's row ends conclusive, else
# `inconclusive`; and, only when conclusive, `clean` or `not clean` from the counts.
spike_overall() {
  awk -F'|' '
    /^\| (start|centre|end|top|bottom) / {
      n++
      if ($16 !~ /^ conclusive /) inc++
      if ($6 + 0 > 0 || $8 + 0 > 0 || $9 + 0 > 0) dirty++
    }
    END {
      if (n < 5 || inc) { printf "inconclusive: %d of %d pins conclusive\n", n - inc, 5; exit 1 }
      print (dirty ? "conclusive: not clean (a pin saw a displaced, blank or cut frame)" : "conclusive: clean (no displaced, blank or cut frame)")
    }'
}
