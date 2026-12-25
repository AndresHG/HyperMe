#!/bin/bash
# Spec 1293: the meeting's own streams (crates/hyperme-platform/examples/meeting_capture.rs) in a small app of their own, so that
# macOS asks about "HyperMe sound test" and not about the terminal. It prints times and levels, never words, and keeps no sound.
#   streams.sh OUT dry     all of it on a made-up tone: no microphone, no system sound, no question
#   streams.sh OUT mic     the microphone, 20 s. The owner is there and has said yes
#   streams.sh OUT both    the microphone and the Mac's sound, 60 s. The same
# To take back what macOS was told: tccutil reset All org.hyperme.soundtest
set -euo pipefail
case "${2-}" in
  dry) flags=(--made-up-sound --and-system-sound 20) ;;
  mic) flags=(--open-the-microphone 20) ;;
  both) flags=(--open-the-microphone --and-system-sound 60) ;;
  *) sed -n '2,8p' "$0"; exit 2 ;;
esac
root="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$1"; out="$(cd "$1" && pwd)"
app="$out/HyperMe sound test.app"
# Built once: another build would be another program for macOS, and it would ask again.
if [ ! -d "$app" ]; then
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
trap 'kill $shown 2>/dev/null || true' EXIT
open -n -g -W --stdout "$said" --stderr "$said" "$app" --args "${flags[@]}"
sleep 1
grep -q '^closed after .* open: false$' "$said" || { echo "IT DID NOT CLOSE"; exit 1; }
