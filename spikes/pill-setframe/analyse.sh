# shellcheck shell=bash
# Spec 1192, slice 0, the spike's analysis (never merged), sourced by run.sh and test-analyse.sh.
#
# The rule, written down before the rerun (reviews of 1eface2 and 511dcda, accepted by the
# coordinator on 21 December 2026; the last change to it). Each step has two times from the
# spike: `step` just before `setFrame:display:` and `stepped` just after it returned. B, the
# time between them, is how long the main thread (and so the marker) was blocked. A frame that
# was composed and dropped within B, or at the first tick after it, cannot be seen. The display's
# period P is 1000 / its ticks a second (`# vsync`). A step's window runs from `step` to
# SPIKE_WINDOW_MS after `stepped`.
#
# A pin's sample is CONCLUSIVE only when all of these hold; otherwise it is INCONCLUSIVE, whatever
# it saw, and the verdict names the cause:
#   1. The display. 55 to 65 ticks a second over the whole sample, and, inside every step's
#      window, no gap between two ticks (`# vsync_ms`) over 20 ms. A miss names the display.
#   2. Every frame after every step, complete frames only (idle lines never count). The first
#      complete frame after `stepped` comes at or before the second display tick after it (from
#      `# vsync_ms`), plus 0.5 ms for rounding: the resize may miss the first tick, never two.
#      From that frame to SPIKE_WINDOW_MS after `stepped`, no gap between complete frames over
#      1.25 P. A miss names the stream. The tick the first frame came on (1 or 2) is reported.
#   3. The steps and the stops. Exactly eight steps, grow and shrink in turn, from grow, each
#      with its `stepped`; the spike exited 0 (`exit 0`, which run.sh appends to the steps file);
#      the sampler's mode line is ScreenCaptureKit's and has no `stopped=`.
#   4. The pinned point. Measured once, from the window server's frame of the first complete
#      frame before the first step: maxX - 164 for end, midX - 80 for centre and for top and
#      bottom, minX + 4 for start; minY + 4 for top, maxY - 44 for bottom, midY - 20 for the
#      others (top-left points, as the screen rect). Every complete frame before the first step
#      has its capsule on screen (screen rect plus box) within 1 pt of it; otherwise the two do
#      not share coordinates and nothing on screen can be judged.
# Conclusive or not is said apart from the counts, which answer R-7 only when every pin is
# conclusive. From the first step on, a frame is not clean when it is:
#   displaced  its box is more than 1 pt from where the pin puts it in an image of its own size;
#   misplaced  its capsule on screen is more than 1 pt from the pinned point (lag frames too: a
#              frame of the old size is clean only when it is on the pinned point; no screen rect
#              is misplaced);
#   blank      no capsule; or
#   cut        an opaque pixel on an edge;
# and a step is not clean when B is over P ("blocked"): a block longer than one display frame is
# the stall the spike looks for, never an allowance.
# Frames before the first step are counted apart ("before"), never in the counts. The longest gap
# between complete frames outside the steps' windows is reported, and never judged.
SPIKE_STEPS=8
SPIKE_WINDOW_MS=100
SPIKE_HZ_MIN=55
SPIKE_HZ_MAX=65
SPIKE_TICK_GAP_MS=20

# spike_pin <pin> <samples.tsv> <steps file>: one table row on stdout, `conclusive` or
# `inconclusive (...)` in its last cell; each frame or step that is not clean on stderr.
# Columns: pin, mode, lines, complete, displaced, worst pt, blank, cut, misplaced, blocked, lag,
# not clean before the first step, steps, B of each step (ms), the largest B, the tick after
# `stepped` each step's first complete frame came on (1 or 2; - when after the second), the slowest first
# complete frame after `stepped` (ms), the longest gap between complete frames in a window (ms),
# the longest outside the windows (ms, not judged), the limit 1.25 P (ms), the display's ticks a
# second, its longest tick gap in a window (ms), and the verdict.
spike_pin() {
  awk -F'\t' -v pin="$1" -v steps="$3" -v need="$SPIKE_STEPS" -v win="$SPIKE_WINDOW_MS" \
    -v hzmin="$SPIKE_HZ_MIN" -v hzmax="$SPIKE_HZ_MAX" -v tickgap="$SPIKE_TICK_GAP_MS" '
    function abs(v) { return v < 0 ? -v : v }
    function bad(kind, detail) {
      if (t0 <= firststep) { before++; printf "%s\t%.1f\tbefore step 1: %s: %s\n", pin, t0, kind, detail > "/dev/stderr"; return }
      printf "%s\t%.1f\t%s: %s\n", pin, t0, kind, detail > "/dev/stderr"
    }
    # The pinned point of a window frame, top-left points.
    function px(x, w) { return pin == "start" ? x + 4 : pin == "end" ? x + w - 164 : x + w / 2 - 80 }
    function py(y, h) { return pin == "top" ? y + 4 : pin == "bottom" ? y + h - 44 : y + h / 2 - 20 }
    BEGIN {
      why = ""; exitcode = "none"; order = ""; nb = 0
      while ((getline l < steps) > 0) {
        split(l, a, " ")
        if (a[1] == "step") { stepns[++ns] = a[2]; kind[ns] = a[3] }
        if (a[1] == "stepped" && ns > 0 && !(ns in backns)) { backns[ns] = a[2]; nb++ }
        if (a[1] == "exit") exitcode = a[2]
      }
      for (i = 1; i <= ns; i++) if (kind[i] != (i % 2 ? "grow" : "shrink")) order = order " " i ":" kind[i]
      m = "-"; vps = "-"; stopped = 0; start = -1; nt = 0; havepin = 0
    }
    /^# pixels / {
      m = $0; sub(/.* mode=/, "", m); sub(/ .*/, "", m)
      if ($0 ~ / start_ns=/) { s = $0; sub(/.* start_ns=/, "", s); sub(/ .*/, "", s); start = s + 0 }
      if ($0 ~ / stopped=/) stopped = 1
      firststep = ns > 0 && start >= 0 ? (stepns[1] - start) / 1e6 : 1e18
      next
    }
    /^# vsync / { v = $0; sub(/.* per_second=/, "", v); sub(/ .*/, "", v); vps = v; next }
    /^# vsync_ms / { nt = split(substr($0, 12), tick, " "); next }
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
      if (t0 <= firststep && !havepin) { havepin = 1; PX = px(wx, ww); PY = py(wy, wh) }
      if (t0 > firststep && (abs(ww - cw) > 0.5 || abs(wh - ch) > 0.5)) lag++
      if (cut == 1) { if (t0 > firststep) cuts++; bad("cut", sprintf("an opaque pixel on an edge of a %sx%s image", cw, ch)) }
      if (bx == "-") { if (t0 > firststep) blank++; bad("blank", sprintf("no capsule in a %sx%s image", cw, ch)); next }
      # Where the pin puts the capsule in an image of this size.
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
      if (!havepin) next
      e = abs(sx + bx - PX) > abs(sy + by - PY) ? abs(sx + bx - PX) : abs(sy + by - PY)
      if (t0 <= firststep) { prestep++; if (e > 1) offscreen++; next }
      if (e > 1) { misplaced++; bad("misplaced", sprintf("%.1f pt on screen: capsule at %.1f,%.1f, the pinned point is %.1f,%.1f (image %sx%s at %s,%s; window %sx%s at %s,%s)", e, sx + bx, sy + by, PX, PY, cw, ch, sx, sy, ww, wh, wx, wy)) }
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
      if (nb != ns) why = why sprintf("; %d of %d steps without a stepped line", ns - nb, ns)
      if (exitcode != "0") why = why "; the spike exited " exitcode
      hz = vps + 0
      limit = hz > 0 ? 1.25 * 1000 / hz : 0
      period = hz > 0 ? 1000 / hz : 0
      # 4. The pinned point, before the first step.
      if (prestep == 0) why = why "; no complete frame with a screen rect before the first step"
      if (offscreen) why = why sprintf("; %d of %d frames before the first step off the pinned point on screen (the screen rect and the window frame disagree)", offscreen, prestep)
      if (noscreen) why = why sprintf("; %d frames before the first step without a screen rect", noscreen)
      # The windows, B, and the blocked steps.
      bs = ""; bmax = 0; blocked = 0
      for (i = 1; i <= ns; i++) {
        s0[i] = start >= 0 ? (stepns[i] - start) / 1e6 : 0
        s1[i] = (i in backns) && start >= 0 ? (backns[i] - start) / 1e6 : s0[i]
        b = s1[i] - s0[i]; bs = bs sprintf("%s%.1f", i > 1 ? "," : "", b); if (b > bmax) bmax = b
        if (period > 0 && b > period) { blocked++; printf "%s\t%.1f\tblocked: step %d blocked %.1f ms > P %.1f\n", pin, s0[i], i, b, period > "/dev/stderr" }
      }
      if (bs == "") bs = "-"
      # 1. The display: the rate over the sample, the tick gaps inside the windows.
      tgmax = 0; dmiss = ""
      if (vps == "-") dmiss = "display: no # vsync line"
      else if (hz < hzmin || hz > hzmax) dmiss = sprintf("display: %s ticks a second (needs %d to %d)", vps, hzmin, hzmax)
      else if (nt == 0) dmiss = "display: no # vsync_ms line"
      for (i = 1; i <= ns && dmiss == "" && start >= 0; i++) {
        a0 = s0[i]; a1 = s1[i] + win
        if (tick[1] + 0 > a0 || tick[nt] + 0 < a1) { dmiss = sprintf("display: no tick around step %d window (%.1f to %.1f ms)", i, a0, a1); break }
        for (j = 2; j <= nt; j++) {
          ta = tick[j - 1] + 0; tb = tick[j] + 0
          if (tb <= a0 || ta >= a1) continue
          if (tb - ta > tgmax) tgmax = tb - ta
          if (tb - ta > tickgap && dmiss == "") dmiss = sprintf("display: step %d, a tick gap of %.1f ms in its window, over %d", i, tb - ta, tickgap)
        }
      }
      if (dmiss != "") why = why "; " dmiss
      # 2. Coverage, complete frames only, from stepped.
      slow = 0; gapmax = 0; miss = ""; tk = ""
      for (i = 1; i <= ns && limit > 0 && start >= 0; i++) {
        prev = -1; covered = 0; T1 = -1; T2 = -1; on = "-"
        for (j = 1; j <= nt; j++) if (tick[j] + 0 > s1[i]) { T1 = tick[j] + 0; T2 = (j < nt) ? tick[j + 1] + 0 : -1; break }
        if (T2 < 0 && miss == "") miss = sprintf("stream: step %d, no second tick after setFrame returned", i)
        for (j = 1; j <= nc; j++) {
          if (ct[j] <= s1[i]) continue
          if (prev < 0) {
            f = ct[j] - s1[i]; if (f > slow) slow = f
            if (T1 >= 0 && ct[j] <= T1 + 0.5) on = "1"; else if (T2 >= 0 && ct[j] <= T2 + 0.5) on = "2"
            if (T2 >= 0 && ct[j] > T2 + 0.5 && miss == "") miss = sprintf("stream: step %d, its first complete frame at %.1f ms after setFrame returned (B %.1f), after the second tick (%.1f)", i, f, s1[i] - s0[i], T2 - s1[i])
          } else {
            g = ct[j] - prev; if (g > gapmax) gapmax = g
            if (g > limit && miss == "") miss = sprintf("stream: step %d, a gap between complete frames of %.1f ms (%.1f to %.1f ms after setFrame returned), over %.1f", i, g, prev - s1[i], ct[j] - s1[i], limit)
          }
          prev = ct[j]
          if (ct[j] >= s1[i] + win) { covered = 1; break }
        }
        if (!covered && miss == "") miss = sprintf("stream: step %d, no complete frame %d ms after setFrame returned", i, win)
        tk = tk (i > 1 ? "," : "") on
      }
      if (tk == "") tk = "-"
      if (miss != "") why = why "; " miss
      # Not judged: the longest gap between complete frames outside every window.
      outmax = 0
      for (j = 2; j <= nc; j++) {
        inwin = 0
        for (i = 1; i <= ns; i++) if (ct[j] > s0[i] && ct[j - 1] < s1[i] + win) inwin = 1
        if (!inwin && ct[j] - ct[j - 1] > outmax) outmax = ct[j] - ct[j - 1]
      }
      verdict = why == "" ? "conclusive" : "inconclusive (" substr(why, 3) ")"
      printf "| %s | %s | %d | %d | %d | %.1f | %d | %d | %d | %d | %d | %d | %d | %s | %.1f | %s | %.1f | %.1f | %.1f | %.1f | %s | %.1f | %s |\n", \
        pin, m, lines, complete, displaced, worst, blank, cuts, misplaced, blocked, lag, before, ns, bs, bmax, tk, slow, gapmax, outmax, limit, vps, tgmax, verdict
    }' "$2"
}

# spike_overall <report rows...>: `conclusive` when the five pins each have one row and every row
# ends conclusive, else `inconclusive`; and, only when conclusive, `clean` or `not clean` from the
# counts, naming the frames not clean (displaced, misplaced, blank, cut) apart from the steps
# blocked over a display period.
spike_overall() {
  awk -F'|' '
    /^\| / {
      p = $2; gsub(/ /, "", p)
      if (p !~ /^(start|centre|end|top|bottom)$/) next
      rows[p]++
      if ($(NF - 1) !~ /^ conclusive /) inc[p] = 1
      split("displaced - blank cut misplaced", name, " ")
      for (c = 6; c <= 10; c++) if (c != 7 && $c + 0 > 0) frames = frames sprintf(", %s: %d %s", p, $c, name[c - 5])
      if ($11 + 0 > 0) steps = steps sprintf(", %s: %d", p, $11)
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
      if (frames == "" && steps == "") { print "conclusive: clean (no displaced, misplaced, blank or cut frame; no step blocked over a display period)"; exit }
      printf "conclusive: not clean (frames: %s; steps blocked over a display period: %s)\n", (frames == "" ? "none" : substr(frames, 3)), (steps == "" ? "none" : substr(steps, 3))
    }'
}
