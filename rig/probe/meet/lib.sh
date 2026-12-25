# shellcheck shell=bash
# Spec 1293, slice 0: what the meetings probes share, sourced after rig/probe/guard.sh has said this
# is a GitHub-hosted Mac. Needs `out` (where the evidence goes) and `bin` (the built programs).
: "${out:?}" "${bin:?}" "${ImageOS:?}"
rig_hosted_guard "${0##*/}" || exit 2

# One app bundle for each state of the permission, so that no answer leaks from one to another.
bundle() { # name
  local app="$bin/$1.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$bin/meet" "$app/Contents/MacOS/$1"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.hyperme.rig.$1</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Spec 1293 probe</string>
<key>NSAudioCaptureUsageDescription</key><string>Spec 1293 probe</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app"
}

# Starts a bundle outside this shell's process tree, so that macOS asks for the bundle and not
# for the runner's shell, which the image has already allowed.
start() { # bundle log args...
  local name="$1" log="$2"
  shift 2
  open -n -W --env GITHUB_ACTIONS=true --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=$ImageOS" \
    "$bin/$name.app" --args "$@" --log "$out/$log.jsonl" &
}
grant() { grant_id "$1" "org.hyperme.rig.$2" "$3"; } # service bundle answer(0 refused, 2 allowed)
grant_id() { # service bundle-identifier answer
  local db
  for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do
    sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('$1', '$2', 0, $3, 4, 1, 'UNUSED', 0, $(date +%s));" 2>&1
  done
}
screen() { screencapture -x "$out/$1.png" 2>&1; }

# macOS asks one question at a time, and one nobody answered stays in front of the next, also when
# its program has ended.
questions() { # the words and buttons of what macOS is asking now
  osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to get {value of every static text, name of every button} of every window' 2>&1 | tr '\n|' '  '
}
press() { # button: on the question in front, however its window is built
  osascript -e "tell application \"System Events\" to tell process \"UserNotificationCenter\" to click button \"$1\" of window 1" 2>&1
}
clear_questions() {
  local i
  for i in 1 2 3 4 5 6; do
    case "$(questions)" in *Allow*) echo "left open, refused now: $(questions)"; press "Don’t Allow"; sleep 2 ;; *) return ;; esac
  done
  screen "questions-left-$i"
}
