#!/bin/bash
# Spec 1293, 0.8 and 0.9 on the owner's Mac: about 19 minutes, 2 of them his. Keeps no sound and no words.
#   sitting.sh VOICES.wav OUT          the real one: macOS asks for the microphone and for system sound
#   sitting.sh VOICES.wav OUT dry      no microphone, no system sound, nothing played; every part a tenth as long
# VOICES.wav: invented speech, 16 kHz, one channel. Ctrl-C ends it at any moment; it ends by itself after 20 minutes.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
voices="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
mkdir -p "$2"; out="$(cd "$2" && pwd)"
app="$out/HyperMe call test.app"
# Built once: another build would be another program for macOS, and it would ask again.
if [ ! -d "$app" ]; then
  mkdir -p "$app/Contents/MacOS"
  swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$here/apple/sitting.swift" -o "$app/Contents/MacOS/sitting"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.hyperme.calltest</string>
<key>CFBundleExecutable</key><string>sitting</string>
<key>CFBundleName</key><string>HyperMe call test</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Measures how loud and how fast. No sound is kept.</string>
<key>NSAudioCaptureUsageDescription</key><string>Measures how loud the other side is. No sound is kept.</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app" 2> /dev/null
fi
exec python3 -B "$here/sitting.py" "$app" "$voices" "$out" "${3:-real}"
