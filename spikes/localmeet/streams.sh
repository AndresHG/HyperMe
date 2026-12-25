#!/bin/bash
# Spec 1293: the meeting's own streams (crates/hyperme-platform/examples/meeting_capture.rs) in a small app of their own, so that
# macOS asks about "HyperMe sound test" and not about the terminal. It prints times and levels, never words, and keeps no sound.
# Stopping this script, with Ctrl-C or by its pid, ends the app too and so closes what it had open.
#   streams.sh OUT dry     all of it on a made-up tone: no microphone, no system sound, no question
#   streams.sh OUT mic     the microphone, 20 s. The owner is there and has said yes
#   streams.sh OUT both    the microphone and the Mac's sound, 60 s. The same
# To take back what macOS was told: tccutil reset All org.hyperme.soundtest
set -euo pipefail
case "${2-}" in
  dry) flags=(--made-up-sound --and-system-sound 20) ;;
  mic) flags=(--open-the-microphone 20) ;; # from the first sound, with 90 s for the answer
  both) flags=(--open-the-microphone --and-system-sound 60) ;;
  *) sed -n '2,9p' "$0"; exit 2 ;;
esac
root="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$1"; out="$(cd "$1" && pwd)"
app="$out/HyperMe sound test.app"
# Built once: another build would be another program for macOS, and it would ask again.
code="$(git -C "$root" rev-parse --short HEAD:crates)"
[ -z "$(git -C "$root" status --porcelain -- crates)" ] || code="$code-changed"
made="$(defaults read "$app/Contents/Info" HyperMeCode 2> /dev/null || true)"
if [ "$made" != "$code" ]; then
  [ "$2" = dry ] || { echo "the app is not of this code (${made:-none}, not $code): run dry first"; exit 2; }
  rm -rf "$app"
  cd "$root"
  cargo build --locked --release -p hyperme-platform --example meeting_capture
  stage="$(mktemp -d)/HyperMe sound test.app"
  mkdir -p "$stage/Contents/MacOS"
  cp "${CARGO_TARGET_DIR:-target}/release/examples/meeting_capture" "$stage/Contents/MacOS/meeting_capture"
  cat > "$stage/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.hyperme.soundtest</string>
<key>CFBundleExecutable</key><string>meeting_capture</string>
<key>CFBundleName</key><string>HyperMe sound test</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>HyperMeCode</key><string>$code</string>
<key>NSMicrophoneUsageDescription</key><string>Measures how loud your side is. No sound is kept.</string>
<key>NSAudioCaptureUsageDescription</key><string>Measures how loud the other side is. No sound is kept.</string>
</dict></plist>
PLIST
  codesign --force --sign - "$stage"
  mv "$stage" "$app"
fi
said="$out/$2.txt"
: > "$said"
tail -f "$said" & shown=$!
running() { pgrep -f "^$app/Contents/MacOS/meeting_capture"; }
opener=
end() {
  kill "$shown" $opener 2> /dev/null || true
  # For 2 s even when it is not there: macOS may still be about to start an app that it was asked for.
  for try in 1 2 3 4 5 6 7 8 9 10; do
    how=TERM; [ "$try" -lt 6 ] || how=KILL
    for pid in $(running); do kill -s "$how" "$pid" 2> /dev/null || true; done
    sleep 0.2
  done
  if running; then echo "IT STILL RUNS"; fi
}
trap end EXIT
trap 'exit 130' INT TERM
# In the background, since bash would hear a signal only after it.
open -n -g -W --stdout "$said" --stderr "$said" "$app" --args "${flags[@]}" & opener=$!
wait "$opener"
opener=
sleep 1
# "Me: sound 1000 ms in 100 pieces, peak 6553, level 4633"
python3 -B - "$2" "$said" <<'PY'
import re, sys
mode, text = sys.argv[1], open(sys.argv[2]).read()
heard = {"Me": [], "Them": []}
for side, ms, level in re.findall(r"^(Me|Them): sound (\d+) ms .* level (\d+)$", text, re.M):
    heard[side].append((int(ms), int(level)))
loud = {side: [level for _, level in lines if level > 0] for side, lines in heard.items()}
wrong = []
if "no answer" in text: wrong.append("no answer to macOS's question in time")
if not re.search(r"^closed after \d+ ms, open: false$", text, re.M): wrong.append("it did not close")
if mode == "dry":
    if re.search("lost|refuses", text): wrong.append("a side was lost or refused")
    for side, tone in (("Me", 4633), ("Them", 2317)):
        good = [1 for ms, level in heard[side] if 900 <= ms <= 1100 and abs(level - tone) < tone * 0.05]
        if len(good) < 15: wrong.append(f"{side}: {len(good)} good seconds, not 15")
else:
    for side, least in (("Me", 10),) if mode == "mic" else (("Me", 20), ("Them", 10)):
        if len(loud[side]) < least: wrong.append(f"{side}: {len(loud[side])} seconds with sound, not {least}")
print("NOT PASSED: " + "; ".join(wrong) if wrong else "PASSED")
sys.exit(bool(wrong))
PY
