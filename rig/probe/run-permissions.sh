#!/bin/bash
# Spec 671, slice 5: the permission questions of the probe (design.md section 8), run by
# .github/workflows/rig-probe.yml on a GitHub-hosted Mac runner. Never on a person's Mac: it
# posts clicks and key presses, installs an audio driver and restarts the audio daemon, writes
# TCC.db and changes the keychain search list, so it stops unless rig/probe/guard.sh finds a
# GitHub-hosted macOS runner (the two variables, and the user `runner` with ImageOS macos*).
#
#   rig/probe/run-permissions.sh OUT
#
# Every probe runs even when one fails. OUT gets each probe's own JSON line (results.jsonl),
# the fixture's logs, the captures and summary.md, where each answer is computed from what the
# fixture logged or the image showed, never from what the probe says it sent.
set -uo pipefail

# shellcheck source=rig/probe/guard.sh
. "$(dirname "$0")/guard.sh" || exit 2
rig_hosted_guard run-permissions.sh

out="${1:?usage: run-permissions.sh OUT}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"
results="$out/results.jsonl"
summary="$out/summary.md"
: > "$results"
: > "$summary"

# A command with a time limit (macOS has no `timeout`): the alarm survives the exec.
limit() { local seconds="$1"; shift; perl -e 'alarm shift; exec @ARGV' "$seconds" "$@"; }

# Tags the last JSON line a probe wrote with who ran it, and keeps it.
keep() { # launcher file
  if [ -s "$2" ]; then
    tail -n 1 "$2" | jq -c --arg l "$1" '. + {launcher: $l}' >> "$results"
  else
    jq -cn --arg l "$1" --arg f "$2" '{launcher: $l, error: ("no output in " + $f)}' >> "$results"
  fi
}

answer() { # question answer evidence
  printf '| %s | %s | %s |\n' "$1" "$2" "$3" >> "$summary"
}

section() { printf '\n## %s\n\n| Question | Answer | Evidence |\n| --- | --- | --- |\n' "$1" >> "$summary"; }

echo "== the runner"
{
  sw_vers
  uname -m
  echo "ImageOS=${ImageOS:-} ImageVersion=${ImageVersion:-}"
  csrutil status
  echo "user=$(id -un) uid=$(id -u)"
} 2>&1 | tee "$out/runner.txt"

echo "== what TCC already grants (the image's own entries)"
for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do
  echo "-- $db"
  sudo sqlite3 "$db" "select service, client, auth_value from access where service in ('kTCCServiceAccessibility','kTCCServicePostEvent','kTCCServiceListenEvent','kTCCServiceScreenCapture','kTCCServiceMicrophone') order by service, client;" 2>&1
done | tee "$out/tcc.txt"

echo "== build the probes"
swiftc -O "$here/Fixture.swift" -o "$bin/fixture"
swiftc -O "$here/Probe.swift" -o "$bin/probe"
cargo build --release --locked --manifest-path "$here/mic/Cargo.toml"
cp "$here/mic/target/release/rig-probe-mic" "$bin/mic"

# An app bundle around a binary, as HyperMe.app is: LSUIElement, a microphone usage text, an
# ad-hoc signature.
bundle() { # name executable identifier
  local app="$bin/$1.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$2" "$app/Contents/MacOS/$1"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$3</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Spec 671 probe</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app"
}
bundle Probe "$bin/probe" org.hyperme.rig.probe
bundle Mic "$bin/mic" org.hyperme.rig.mic

echo "== a self-signed identity, as the owner's \"HyperMe Local Signing\""
signed=no
(
  set -e
  work="$(mktemp -d)"
  cat > "$work/req.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = Rig Probe Signing
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CNF
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -config "$work/req.cnf" \
    -keyout "$work/key.pem" -out "$work/cert.pem"
  /usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
    -out "$work/id.p12" -passout pass:rig
  security create-keychain -p rig "$work/rig.keychain"
  security unlock-keychain -p rig "$work/rig.keychain"
  security import "$work/id.p12" -k "$work/rig.keychain" -P rig -T /usr/bin/codesign
  security set-key-partition-list -S apple-tool:,apple: -s -k rig "$work/rig.keychain" > /dev/null
  sudo security add-trusted-cert -d -r trustRoot -p codeSign \
    -k /Library/Keychains/System.keychain "$work/cert.pem" || echo "trusting the certificate failed"
  # codesign finds an identity only in a keychain on the search list; sign by the certificate's
  # hash, which does not need it to be trusted.
  security list-keychains -d user -s "$work/rig.keychain" login.keychain
  hash="$(/usr/bin/openssl x509 -in "$work/cert.pem" -noout -fingerprint -sha1 | cut -d= -f2 | tr -d :)"
  security find-identity -p codesigning "$work/rig.keychain"
  for name in probe mic; do
    cp "$bin/$name" "$bin/$name-signed"
    codesign --force --keychain "$work/rig.keychain" --sign "$hash" "$bin/$name-signed"
  done
) 2>&1 | tee "$out/signing.txt"
if grep -q "Authority=Rig Probe Signing" <<< "$(codesign -dvv "$bin/probe-signed" 2>&1)"; then signed=yes; fi
codesign -dvv "$bin/probe" "$bin/probe-signed" "$bin/Probe.app" 2>&1 | grep -E "^(Executable|Signature|Authority|TeamIdentifier)" | tee -a "$out/signing.txt"

fixture_pid=""
fixture() { # log
  [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
  "$bin/fixture" "$1" &
  fixture_pid=$!
  for _ in $(seq 1 40); do
    grep -q '^ready ' "$1" 2> /dev/null && return 0
    sleep 0.25
  done
  echo "the fixture did not start" >&2
}

# Runs `probe ARGS` as LAUNCHER: the bare binary from this shell, the self-signed copy, or the
# app bundle through `open`, which LaunchServices starts outside this shell's process tree.
run_probe() { # launcher file args...
  local launcher="$1" file="$2"
  shift 2
  case "$launcher" in
    shell) limit 30 "$bin/probe" "$@" --out "$file" > /dev/null ;;
    signed) limit 30 "$bin/probe-signed" "$@" --out "$file" > /dev/null ;;
    bundle | bundle-granted)
      limit 60 open -n -W --env GITHUB_ACTIONS=true --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=$ImageOS" \
        "$bin/Probe.app" --args "$@" --out "$file"
      ;;
  esac
}

# Every plain probe runs before anything is granted below: a probe that ran after the grant
# would answer for the granted bundle, not the plain one.
echo "== the microphone before any virtual device"
limit 30 "$bin/mic" --out "$out/mic-before.json"
keep shell "$out/mic-before.json"

echo "== a virtual input: BlackHole by Homebrew, the default set by switchaudio-osx"
start=$(date +%s)
brew install --cask blackhole-2ch 2>&1 | tail -n 5
brew install switchaudio-osx 2>&1 | tail -n 2
installed=$(( $(date +%s) - start ))
SwitchAudioSource -a -t input > "$out/inputs-before-restart.txt" 2>&1
sudo killall coreaudiod
sleep 5
SwitchAudioSource -a -t input > "$out/inputs-after-restart.txt" 2>&1
SwitchAudioSource -t input -s "BlackHole 2ch" 2>&1
SwitchAudioSource -t output -s "BlackHole 2ch" 2>&1
SwitchAudioSource -c -t input > "$out/default-input.txt" 2>&1
SwitchAudioSource -c -t output > "$out/default-output.txt" 2>&1
cat "$out"/inputs-*.txt "$out"/default-*.txt

echo "== the microphone with a tone looped through BlackHole"
limit 30 "$bin/mic" --tone --out "$out/mic-shell.json"
keep shell "$out/mic-shell.json"
if [ "$signed" = yes ]; then
  limit 30 "$bin/mic-signed" --tone --out "$out/mic-signed.json"
  keep signed "$out/mic-signed.json"
fi
# The fallback for an app bundle: SIP is off on the image, which grants its own tools by writing
# TCC's databases; grant the two probe bundles the same way and ask again as "bundle-granted".
grant() { # bundle-identifier
  local now
  now=$(date +%s)
  for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do
    for service in kTCCServiceAccessibility kTCCServicePostEvent kTCCServiceListenEvent kTCCServiceScreenCapture kTCCServiceMicrophone; do
      sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('$service', '$1', 0, 2, 4, 1, 'UNUSED', 0, $now);" 2>&1
    done
  done
}
launchers="shell bundle"
[ "$signed" = yes ] && launchers="shell signed bundle"
launchers="$launchers bundle-granted"

for launcher in $launchers; do
  if [ "$launcher" = bundle-granted ]; then
    # The plain bundle's microphone, last before the grant: in the first run it waited on a
    # permission prompt nobody answers, so it goes after the other plain probes, and whatever it
    # left (the process, the prompt) is closed before the granted pass.
    limit 60 open -n -W --env GITHUB_ACTIONS=true --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=$ImageOS" \
      "$bin/Mic.app" --args --tone --out "$out/mic-bundle.json"
    keep bundle "$out/mic-bundle.json"
    pgrep -fl "Mic.app/Contents/MacOS/Mic" | tee "$out/mic-bundle-left.txt"
    pkill -f "Mic.app/Contents/MacOS/Mic"
    sudo killall UserNotificationCenter 2> /dev/null
    echo "== grant the probe bundles in TCC.db"
    grant org.hyperme.rig.probe
    grant org.hyperme.rig.mic
    sudo killall tccd 2> /dev/null
    sleep 2
    sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value from access where client like 'org.hyperme.rig.%';" | tee "$out/tcc-granted.txt"
    limit 60 open -n -W --env GITHUB_ACTIONS=true --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=$ImageOS" \
      "$bin/Mic.app" --args --tone --out "$out/mic-bundle-granted.json"
    keep bundle-granted "$out/mic-bundle-granted.json"
  fi
  echo "== probes as: $launcher"
  dir="$out/$launcher"
  mkdir -p "$dir"
  run_probe "$launcher" "$dir/trust.jsonl" trust
  keep "$launcher" "$dir/trust.jsonl"

  fixture "$dir/fixture.log"
  run_probe "$launcher" "$dir/post.jsonl" post "$dir/fixture.log"
  keep "$launcher" "$dir/post.jsonl"
  sleep 1
  run_probe "$launcher" "$dir/ax.jsonl" ax "$dir/fixture.log"
  keep "$launcher" "$dir/ax.jsonl"
  run_probe "$launcher" "$dir/tap.jsonl" tap
  keep "$launcher" "$dir/tap.jsonl"
  run_probe "$launcher" "$dir/capture.jsonl" capture "$dir/fixture.log" "$dir"
  keep "$launcher" "$dir/capture.jsonl"
  cp "$dir/fixture.log" "$dir/fixture-final.log"
done
[ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null

echo "== answers"
pick() { jq -c --arg l "$1" --arg c "$2" 'select(.launcher == $l and .command == $c)' "$results" | tail -n 1; }
mic() { jq -c --arg l "$1" 'select(.launcher == $l and has("callbacks") and .tone == true)' "$results" | tail -n 1; }

{
  echo "# Rig probe, permissions"
  echo
  echo "Runner: $(sw_vers -productName) $(sw_vers -productVersion) ($(sw_vers -buildVersion)), $(uname -m), image ${ImageOS:-?} ${ImageVersion:-?}. Self-signed copy made: $signed."
} >> "$summary"

for launcher in $launchers; do
  section "Launched as: $launcher"
  dir="$out/$launcher"
  trust="$(pick "$launcher" trust)"
  answer "Permission checks the app makes" "recorded" "\`$(echo "$trust" | jq -c '{ax_trusted, preflight_post, preflight_listen, preflight_screen_capture, microphone_status}')\`"

  if grep -qx 'click' "$dir/fixture-final.log" && grep -qx 'text rig42' "$dir/fixture-final.log"; then a=yes
  elif grep -qx 'click' "$dir/fixture-final.log" || grep -q '^text ' "$dir/fixture-final.log"; then a=partly
  else a=no; fi
  answer "Posted click and keys land in another app" "$a" "fixture log: $(grep -cx click "$dir/fixture-final.log") click, last text \`$(grep '^text ' "$dir/fixture-final.log" | tail -n 1)\`"

  ax="$(pick "$launcher" ax)"
  if [ "$(echo "$ax" | jq -r '.value')" = "rig42" ]; then a=yes
  elif [ "$(echo "$ax" | jq -r '.focused_app_error')" = "0" ]; then a=partly
  else a=no; fi
  answer "Reads another app's focus and text through Accessibility" "$a" "\`$(echo "$ax" | jq -c '{ax_trusted, focused_app_error, focused_app_pid, fixture_pid, focused_element_error, value}')\`"

  tap="$(pick "$launcher" tap)"
  if [ "$(echo "$tap" | jq -r '.created and .received >= .posted and .posted > 0')" = "true" ]; then a=yes
  elif [ "$(echo "$tap" | jq -r '.created')" = "true" ]; then a=partly
  else a=no; fi
  answer "Global key tap (the hotkey's) sees posted keys" "$a" "\`$(echo "$tap" | jq -c '{created, enabled, posted, received}')\`"

  cap="$(pick "$launcher" capture)"
  if [ "$(echo "$cap" | jq -r '.window_red')" = "true" ]; then a=yes
  elif [ "$(echo "$cap" | jq -r '.window_image')" = "true" ]; then a=partly
  else a=no; fi
  answer "Captures another process's window (screencapture -l)" "$a" "\`$(echo "$cap" | jq -c '{window_listed, window_name_visible, window_pixel, full_pixel, full_red}')\`"

  m="$(mic "$launcher")"
  if [ -z "$m" ]; then
    answer "Records the tone from the default input (cpal)" "no" "no output within 60 s (\`$(jq -c --arg l "$launcher" 'select(.launcher == $l and (.error // "" | test("mic")))' "$results" | tail -n 1)\`)"
  else
    if [ "$(echo "$m" | jq -r '.callbacks > 0 and .loud_samples > 0 and .peak > 0.2 and .peak < 0.4')" = "true" ]; then a=yes
    elif [ "$(echo "$m" | jq -r '.callbacks > 0')" = "true" ]; then a="no (silence)"
    else a=no; fi
    answer "Records the tone from the default input (cpal)" "$a" "\`$(echo "$m" | jq -c '{default_input, callbacks, samples, loud_samples, peak, error}')\`"
  fi
done

section "Devices"
before="$(jq -c 'select(has("callbacks") and .tone == false)' "$results" | tail -n 1)"
answer "Input devices before BlackHole" "recorded" "\`$(echo "$before" | jq -c '{default_input, inputs, callbacks, loud_samples, error}')\`"
if grep -q "BlackHole 2ch" "$out/inputs-before-restart.txt"; then restart="no"; else restart="yes (audio daemon only)"; fi
if grep -qx "BlackHole 2ch" "$out/default-input.txt"; then a=yes; else a=no; fi
answer "Virtual input installs without a reboot and becomes the default" "$a" "install ${installed} s; listed before the audio daemon restart: $(grep -c "BlackHole" "$out/inputs-before-restart.txt"); daemon restart needed: $restart; default input \`$(cat "$out/default-input.txt")\`"
metal="$(pick shell trust | jq -r '.metal_device')"
if [ -n "$metal" ]; then a=yes; else a=no; fi
answer "A Metal device is present" "$a" "\`$metal\`"

cat "$summary"
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
exit 0
