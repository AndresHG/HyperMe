# shellcheck shell=bash
# Spec 1192, slice 0, the spike's analysis (never merged), sourced by run.sh and test-analyse.sh.
#
# The rule, written down before the rerun (review of 1eface2, accepted by the coordinator on
# 21 December 2026). A pin's sample is CONCLUSIVE only when all of these hold; otherwise it is
# INCONCLUSIVE, whatever it saw, and the verdict names the cause:
#   1. The display. The sampler's `# vsync` line (the captured display's own ticks) says 55 to 65
#      ticks a second and no gap between ticks over 20 ms. Its period P is 1000 / ticks a second.
#      A display that fails this is named as the cause ("display: ...").
#   2. Every frame after every step, complete frames only (idle lines never count). For each step:
#      the first complete frame comes within 1.25 P of the step, and no gap between two complete
#      frames exceeds 1.25 P from the step to SPIKE_WINDOW_MS after it, the gap across the step
#      itself (from the last complete frame before it to the first after) included: a frame the
#      display drew just after the step and the stream did not send is a gap. A miss is the
#      stream's ("stream: ...").
#   3. The steps and the stops. Exactly eight steps, grow and shrink in turn, from grow; the spike
#      exited 0 (`exit 0`, which run.sh appends to the steps file); the sampler's mode line is
#      ScreenCaptureKit's and has no `stopped=`.
#   4. The screen rect. Before the first step, where nothing moves, each complete frame's capsule
#      on screen (the frame's screen rect plus its box) is where the window server's frame puts
#      it, within 1 pt; otherwise the two do not share coordinates and nothing on screen can be
#      judged.
# Conclusive or not is said apart from the counts, which answer R-7 only when every pin is
# conclusive. From the first step on, a complete frame is not clean when it is:
#   displaced  its box is more than 1 pt from where the pin puts it in an image of its own size;
#   misplaced  its capsule on screen is more than 1 pt from where the pin puts it in the window
#              server's frame (so a frame of the old size, "lag", is clean only when its screen
#              rect puts it right, and not clean when it has no screen rect);
#   blank      no capsule; or
#   cut        an opaque pixel on an edge.
# Frames before the first step are counted apart ("before"), never in the counts.
SPIKE_STEPS=8
SPIKE_WINDOW_MS=100
SPIKE_HZ_MIN=55
SPIKE_HZ_MAX=65
SPIKE_TICK_GAP_MS=20

# spike_pin <pin> <samples.tsv> <steps file>: one table row on stdout, `conclusive` or
# `inconclusive (...)` in its last cell; each frame that is not clean on stderr.
# Columns: pin, mode, lines, complete, displaced, worst pt, blank, cut, misplaced, lag, not clean
# before the first step, steps, the slowest first complete frame after a step (ms), the longest
# gap between complete frames in a step's window, the one across the step included (ms), the limit 1.25 P (ms), the display's ticks
# a second and its longest gap (ms), and the verdict.
spike_pin() {
  awk -F'\t' -v pin="$1" -v steps="$3" -v need="$SPIKE_STEPS" -v win="$SPIKE_WINDOW_MS" \
    -v hzmin="$SPIKE_HZ_MIN" -v hzmax="$SPIKE_HZ_MAX" -v tickgap="$SPIKE_TICK_GAP_MS" '
    function abs(v) { return v < 0 ? -v : v }
    function bad(kind, detail) {
      if (t0 <= firststep) { before++; printf "%s\t%.1f\tbefore step 1: %s: %s\n", pin, t0, kind, detail > "/dev/stderr"; return }
      printf "%s\t%.1f\t%s: %s\n", pin, t0, kind, detail > "/dev/stderr"
    }
    BEGIN {
      why = ""; exitcode = "none"; order = ""
      while ((getline l < steps) > 0) {
        split(l, a, " ")
        if (a[1] == "step") { stepns[++ns] = a[2]; kind[ns] = a[3] }
        if (a[1] == "exit") exitcode = a[2]
      }
      for (i = 1; i <= ns; i++) if (kind[i] != (i % 2 ? "grow" : "shrink")) order = order " " i ":" kind[i]
      m = "-"; vps = "-"; vgap = "-"; stopped = 0; start = -1
    }
    /^# pixels / {
      m = $0; sub(/.* mode=/, "", m); sub(/ .*/, "", m)
      if ($0 ~ / start_ns=/) { s = $0; sub(/.* start_ns=/, "", s); sub(/ .*/, "", s); start = s + 0 }
      if ($0 ~ / stopped=/) stopped = 1
      # The step times are on the same clock from here.
      firststep = ns > 0 && start >= 0 ? (stepns[1] - start) / 1e6 : 1e18
      next
    }
    /^# vsync / {
      v = $0; sub(/.* per_second=/, "", v); sub(/ .*/, "", v); vps = v
      v = $0; sub(/.* longest_gap_ms=/, "", v); sub(/ .*/, "", v); vgap = v
      next
    }
    /^#/ { next }
    {
      lines++
      t0 = $1 + 0
      if (lines > 1 && t0 < last) backwards++
      last = t0
    }
    $2 != "complete" { next }
    NF < 22 { short++; next }
    {
      complete++
      ct[++nc] = t0
      wx = $3; wy = $4; ww = $5; wh = $6; cw = $7; ch = $8; bx = $10; by = $11; bw = $12; bh = $13; cut = $18
      sx = $19; sy = $20
      if (t0 > firststep && (abs(ww - cw) > 0.5 || abs(wh - ch) > 0.5)) lag++
      if (cut == 1) { if (t0 > firststep) cuts++; bad("cut", sprintf("an opaque pixel on an edge of a %sx%s image", cw, ch)) }
      if (bx == "-") { if (t0 > firststep) blank++; bad("blank", sprintf("no capsule in a %sx%s image", cw, ch)); next }
      # Where the pin puts the capsule in an image of this size, and on screen in the window
      # server frame (top-left points, as the screen rect).
      ex = (pin == "start") ? 4 : (pin == "end") ? cw - 164 : (cw - 160) / 2
      ey = (pin == "top") ? 4 : (pin == "bottom") ? ch - 44 : (ch - 40) / 2
      d = abs(bx - ex) > abs(by - ey) ? abs(bx - ex) : abs(by - ey)
      if (d > 1) {
        if (t0 > firststep) displaced++
        bad("displaced", sprintf("%.1f pt: box %s,%s %sx%s in a %sx%s image (window %sx%s)", d, bx, by, bw, bh, cw, ch, ww, wh))
      }
      if (t0 > firststep && d > worst) worst = d
      if (sx == "-" || sy == "-") {
        if (t0 <= firststep) noscreen++
        else { misplaced++; bad("misplaced", "no screen rect") }
        next
      }
      qx = wx + ((pin == "start") ? 4 : (pin == "end") ? ww - 164 : (ww - 160) / 2)
      qy = wy + ((pin == "top") ? 4 : (pin == "bottom") ? wh - 44 : (wh - 40) / 2)
      e = abs(sx + bx - qx) > abs(sy + by - qy) ? abs(sx + bx - qx) : abs(sy + by - qy)
      if (t0 <= firststep) { prestep++; if (e > 1) offscreen++; next }
      if (e > 1) { misplaced++; bad("misplaced", sprintf("%.1f pt on screen: capsule at %.1f,%.1f, the window frame puts it at %.1f,%.1f (image %sx%s, window %sx%s)", e, sx + bx, sy + by, qx, qy, cw, ch, ww, wh)) }
    }
    END {
      if (m != "sck") why = why "; mode " m
      if (stopped) why = why "; the stream stopped (stopped=)"
      if (start < 0) why = why "; no start_ns"
      if (lines == 0) why = why "; no line"
      if (backwards) why = why sprintf("; %d lines out of time order", backwards)
      if (short) why = why sprintf("; %d complete lines without a screen rect column", short)
      if (ns != need) why = why sprintf("; %d steps, not %d", ns, need)
      if (order != "") why = why "; steps not grow and shrink in turn (" substr(order, 2) ")"
      if (exitcode != "0") why = why "; the spike exited " exitcode
      # 1. The display.
      hz = vps + 0
      if (vps == "-") why = why "; display: no # vsync line"
      else if (hz < hzmin || hz > hzmax || vgap + 0 > tickgap)
        why = why sprintf("; display: %s ticks a second, longest gap %s ms (needs %d to %d, gap at most %d)", vps, vgap, hzmin, hzmax, tickgap)
      limit = hz > 0 ? 1.25 * 1000 / hz : 0
      # 4. The screen rect against the window frame, before the first step.
      if (prestep == 0) why = why "; no complete frame with a screen rect before the first step"
      if (offscreen) why = why sprintf("; %d of %d frames before the first step off the window frame on screen (the screen rect and the window frame disagree)", offscreen, prestep)
      if (noscreen) why = why sprintf("; %d frames before the first step without a screen rect", noscreen)
      # 2. Coverage, complete frames only.
      slow = 0; gapmax = 0; miss = ""
      for (i = 1; i <= ns && limit > 0 && start >= 0; i++) {
        s0 = (stepns[i] - start) / 1e6; prev = s0; covered = 0; first = -1
        for (j = 1; j <= nc; j++) if (ct[j] <= s0) prev = ct[j]
        for (j = 1; j <= nc; j++) {
          if (ct[j] <= s0) continue
          g = ct[j] - prev
          if (first < 0) {
            first = ct[j] - s0; if (first > slow) slow = first
            if (first > limit && miss == "") miss = sprintf("stream: step %d, its first complete frame at %.1f ms, over %.1f", i, first, limit)
          }
          if (g > gapmax) gapmax = g
          if (g > limit && miss == "") miss = sprintf("stream: step %d, a gap between complete frames of %.1f ms (%.1f to %.1f ms after it), over %.1f", i, g, prev - s0, ct[j] - s0, limit)
          prev = ct[j]
          if (ct[j] >= s0 + win) { covered = 1; break }
        }
        if (!covered && miss == "") miss = sprintf("stream: step %d, no complete frame %d ms after it (the last at %.1f ms after)", i, win, prev - s0)
      }
      if (miss != "") why = why "; " miss
      verdict = why == "" ? "conclusive" : "inconclusive (" substr(why, 3) ")"
      printf "| %s | %s | %d | %d | %d | %.1f | %d | %d | %d | %d | %d | %d | %.1f | %.1f | %.1f | %s | %s | %s |\n", \
        pin, m, lines, complete, displaced, worst, blank, cuts, misplaced, lag, before, ns, slow, gapmax, limit, vps, vgap, verdict
    }' "$2"
}

# spike_overall <report rows...>: `conclusive` when the five pins each have one row and every row
# ends conclusive, else `inconclusive`; and, only when conclusive, `clean` or `not clean` from the
# counts (displaced, blank, cut, misplaced).
spike_overall() {
  awk -F'|' '
    /^\| / {
      p = $2; gsub(/ /, "", p)
      if (p !~ /^(start|centre|end|top|bottom)$/) next
      rows[p]++
      if ($(NF - 1) !~ /^ conclusive /) inc[p] = 1
      if ($6 + 0 > 0 || $8 + 0 > 0 || $9 + 0 > 0 || $10 + 0 > 0) dirty++
    }
    END {
      split("start centre end top bottom", all, " ")
      ok = 0; why = ""
      for (k = 1; k <= 5; k++) {
        p = all[k]
        if (!(p in rows)) why = why ", " p " missing"
        else if (rows[p] > 1) why = why ", " p " reported " rows[p] " times"
        else if (inc[p]) why = why ", " p " inconclusive"
        else ok++
      }
      if (ok < 5) { printf "inconclusive: %d of 5 pins conclusive (%s)\n", ok, substr(why, 3); exit 1 }
      print (dirty ? "conclusive: not clean (a pin saw a displaced, misplaced, blank or cut frame)" : "conclusive: clean (no displaced, misplaced, blank or cut frame)")
    }'
}
