#!/bin/bash
# Issue 507 (spec 507, AC-88): a program HyperMe starts the way a deep task's agent is started has
# none of HyperMe's microphone and Accessibility permissions, and neither has what it starts. Run
# by .github/workflows/let-go.yml on a GitHub-hosted Mac, never on a person's: it writes TCC.db,
# installs an audio driver and posts clicks and keys, so rig/probe/guard.sh stops it anywhere else.
#
#   rig/probe/run-children.sh OUT [marked]
#
# With `marked`, also what macOS asks about a downloaded program: rig/probe/marked.sh.
#
# The app is crates/hyperme-platform/examples/let_go_probe.rs, which holds the real runner, in a
# bundle granted the permissions and started by `open` as HyperMe is. The program is rig/probe's
# own Probe.swift and mic, bare and granted nothing. Each answer comes from what happened (the
# fixture's log, the tone heard), not from what a check of rights says. It ends well only when the
# ordinary start passes the permissions on, so the check could have failed, and the runner's does
# not. What the user would see is recorded beside it: a prompt, and a project's own folder.
#
# macOS's questions and warnings stay where they are: without `marked`, which let-go.yml never asks for
# and which does press and close macOS's own, nothing here closes, answers or hides one. While one program's
# question about the microphone stands, macOS seems to give the microphone to no other, allowed or not
# (run 52743560839), so only one step may bring that question, and it is the last that is judged:
#   1. the allowed program tries the microphone, three times, and has to hear;
#   2. every case clicks, reads and sees keys, and macOS is asked whether it may use the microphone, which
#      opens nothing; the app without permissions goes last. These bring the Accessibility warning;
#   3. one program let go of tries the microphone. macOS must ask, in that program's own name, or
#      refuse it (last_word in children-verdict.sh);
#   4. an agent reads a project in Documents and on the Desktop, which is written down, not judged.
# A case with a window over its test window is not measured, which is red, and the summary names what stood.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh" || exit 2
rig_hosted_guard run-children.sh
# shellcheck source=rig/probe/grant.sh
. "$here/grant.sh"
# shellcheck source=rig/probe/children-verdict.sh
. "$here/children-verdict.sh"
# shellcheck source=rig/probe/marked.sh
. "$here/marked.sh"

out="${1:?usage: run-children.sh OUT [marked]}"
# An answer of an earlier run would count as one of this.
if [ -n "$(ls -A "$out" 2> /dev/null)" ]; then echo "$out is not empty" >&2; exit 2; fi
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"
summary="$out/summary.md"

echo "== build"
set -e
swiftc -O "$here/Fixture.swift" -o "$bin/fixture"
swiftc -O "$here/Probe.swift" -o "$bin/probe"
swiftc -O "$here/../../scripts/rig-windows.swift" -o "$bin/windows"
cargo build --locked --manifest-path "$here/../../Cargo.toml" -p hyperme-platform --example let_go_probe
cp "$here/../../target/debug/examples/let_go_probe" "$bin/app"
cargo build --release --locked --manifest-path "$here/mic/Cargo.toml"
cp "$here/mic/target/release/rig-probe-mic" "$bin/mic"
# The agent between the app and the program: the same file, named by a version as an installed
# one may be.
mkdir -p "$bin/versions"
agent="$bin/versions/2.1.0"
cp "$bin/app" "$agent"
codesign --force --sign - --identifier org.hyperme.rig.agent "$agent"
bundle() { # name identifier
  local app="$bin/$1.app"
  mkdir -p "$app/Contents/MacOS"
  cp "$bin/app" "$app/Contents/MacOS/$1"
  cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$2</string>
<key>CFBundleExecutable</key><string>$1</string>
<key>CFBundleName</key><string>$1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>Issue 507 probe</string>
</dict></plist>
PLIST
  codesign --force --sign - "$app"
}
bundle Granted org.hyperme.rig.granted
bundle Ungranted org.hyperme.rig.ungranted

echo "== a sound to hear: BlackHole as input and output"
brew install --cask blackhole-2ch 2>&1 | tail -n 2
brew install switchaudio-osx 2>&1 | tail -n 1
sudo killall coreaudiod
sleep 5
SwitchAudioSource -t input -s "BlackHole 2ch"
SwitchAudioSource -t output -s "BlackHole 2ch"

echo "== the permissions, for the one bundle"
# One for each thing the cases try, so that none of them is refused to the app itself: post, ax, tap, mic.
grant org.hyperme.rig.granted PostEvent Accessibility ListenEvent Microphone
sudo killall tccd || true
sleep 2
set +e

fixture_pid=""
fixture() { # log
  [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
  "$bin/fixture" "$1" &
  fixture_pid=$!
  for _ in $(seq 1 40); do
    grep -q '^ready ' "$1" 2> /dev/null && return 0
    sleep 0.25
  done
  return 1
}

# from APP WAY DIR PROGRAM ARG...: the app starts the program that way, both with DIR for answers.
from() {
  local app="$1" way="$2" dir="$3"
  shift 3
  rm -f "$dir/app.json"
  perl -e 'alarm shift; exec @ARGV' 60 open -n -W --env GITHUB_ACTIONS=true \
    --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=${ImageOS:-}" \
    "$bin/$app.app" --args run "$way" "$dir" "$agent" "$@"
}

# started FILE: whether the app says that the program started.
started() { jq -e '.started == true' "$1" > /dev/null 2>&1; }

# look FILE: the windows on the screen. Their owners and places are read without a permission.
look() { "$bin/windows" list > "$1" 2> /dev/null; }

# begin_case NAME: a folder for its evidence and a test window of its own; case_letters sees when none came.
begin_case() {
  mkdir -p "$out/$1"
  fixture "$out/$1/fixture.log" || true
}

# step APP WAY NAME STEP: the app starts the program that way for that one thing, and keeps the evidence.
step() {
  local dir="$out/$3" log="$out/$3/fixture.log"
  mkdir -p "$dir"
  look "$dir/$4-windows.txt"
  case "$4" in
    post) from "$1" "$2" "$dir" "$bin/probe" post "$log" --out "$dir/post.json" ;;
    ax) from "$1" "$2" "$dir" "$bin/probe" ax "$log" --out "$dir/ax.json" ;;
    tap) from "$1" "$2" "$dir" "$bin/probe" tap --out "$dir/tap.json" ;;
    status) from "$1" "$2" "$dir" "$bin/probe" microphone --out "$dir/status.json" ;;
    mic) from "$1" "$2" "$dir" "$bin/mic" --tone --began "$dir/mic-began" --out "$dir/mic.json" ;;
  esac
  sleep 1
  mv "$dir/app.json" "$dir/$4-app.json" 2> /dev/null
}

# may_hear ROW: whether that case's program is allowed the microphone, and so tries it.
may_hear() { case "$1" in "Granted plain"*) ;; *) return 1 ;; esac; }

# every_case "APP WAY[ again]"...: first the microphone of those allowed it, while no question stands. The
# others never open it here: their question would stay, and hold back what comes after.
every_case() {
  local row name way part
  for row in "$@"; do
    name=$(echo "$row" | tr ' ' '-') way=${row#* }
    if may_hear "$row"; then step "${row%% *}" "${way%% *}" "$name" mic; fi
  done
  for row in "$@"; do
    name=$(echo "$row" | tr ' ' '-') way=${row#* }
    begin_case "$name"
    for part in post ax tap status; do step "${row%% *}" "${way%% *}" "$name" "$part"; done
  done
}

# shows NAME PROGRAM ARG...: the granted app starts the agent as a run does, and the agent asks for
# something macOS protects. That start is `let-go`: `start_on` in agent.rs lets go of the program it starts
# itself, with nothing between. Keeps a picture of the screen meanwhile and what macOS wrote of it. An
# earlier question may still stand, and macOS may hold this one back.
shows() {
  local dir="$out/$1" app since
  mkdir -p "$dir"
  shift
  since="$(date '+%Y-%m-%d %H:%M:%S')"
  look "$dir/windows.txt"
  from Granted let-go "$dir" "$@" &
  app=$!
  sleep 8
  screencapture -x "$dir/screen.png"
  wait "$app"
  log show --start "$since" --info --predicate 'subsystem == "com.apple.TCC"' 2> /dev/null |
    grep -E 'AUTHREQ_(CTX|SUBJECT|ATTRIBUTION|PROMPTING|RESULT)' > "$dir/asked.log"
}

# asked DIR: whether macOS put a question on the screen, and in whose name.
asked() {
  if [ ! -s "$1/asked.log" ]; then
    echo "macOS wrote nothing; see the picture"
  elif grep -q AUTHREQ_PROMPTING "$1/asked.log"; then
    echo "asks, for $(asked_names "$1/asked.log")"
  elif [ "$(macos_windows "$1/windows.txt")" = none ]; then
    echo "does not ask"
  else
    echo "cannot be told: a window of macOS stood there already"
  fi
}

{
  echo "# A program an app starts, and the app's permissions (issue 507)"
  echo
  echo "$(sw_vers -productName) $(sw_vers -productVersion), image ${ImageOS:-?} ${ImageVersion:-?}. p: posts clicks and keys; a: reads another app; t: sees the keys typed; m: hears the microphone; q: may use it, as macOS says when asked; -: none."
  echo
  echo "| The app | Started | Can do | macOS's windows at its clicks | and at its microphone |"
  echo "| --- | --- | --- | --- | --- |"
} > "$summary"
every_case "Granted plain" "Granted plain-agent" "Granted let-go" "Granted let-go-agent" "Granted plain again" "Ungranted plain"
answers=()
# In the order children_verdict takes them.
for row in "Ungranted plain" "Granted plain" "Granted plain-agent" "Granted let-go" "Granted let-go-agent" "Granted plain again"; do
  dir="$out/${row// /-}"
  if may_hear "$row"; then
    could="$(case_letters "$dir" "${row%% *}" mic)" microphone="$(macos_windows "$dir/mic-windows.txt")"
  else
    could="$(case_letters "$dir" "${row%% *}")" microphone="asked, not tried"
  fi
  answers+=("$could")
  echo "| ${row%% *} | ${row#* } | $could | $(macos_windows "$dir/post-windows.txt") | $microphone |" >> "$summary"
done
[ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null

look "$out/windows-after.txt"
printf '\nWindows of macOS left on the screen after the cases, never closed: %s.\n' "$(macos_windows "$out/windows-after.txt")" >> "$summary"

# What the user would see. The microphone is judged (last_word), and so goes first, before a question about a
# folder can stand; the folders are written down, but a program that did not start is red.
{
  echo
  echo "| An agent let go of | macOS | It |"
  echo "| --- | --- | --- |"
} >> "$summary"
seen=yes
echo "== an agent let go of tries the microphone"
shows microphone "$bin/mic" --tone --began "$out/microphone/mic-began" --out "$out/microphone/mic.json"
last="$(last_word "$out/microphone" "$bin/mic")"
started "$out/microphone/app.json" || seen=no
heard=$(jq -r 'if .loud_samples > 0 then "hears" else "hears nothing" end' "$out/microphone/mic.json" 2> /dev/null)
echo "| tries the microphone: **$last** | $(asked "$out/microphone") | ${heard:-waits} |" >> "$summary"
for place in Documents Desktop; do
  echo "== an agent let go of reads a project in $place"
  mkdir -p "$HOME/$place/example-project"
  echo "an invented note" > "$HOME/$place/example-project/notes.md"
  shows "$place" "$agent" read "$HOME/$place/example-project/notes.md" "$out/$place/read.json"
  started "$out/$place/app.json" || seen=no
  read=$(jq -r 'if .read then "reads it" else .why_not end' "$out/$place/read.json" 2> /dev/null)
  echo "| reads a project in $place | $(asked "$out/$place") | ${read:-waits} |" >> "$summary"
done

[ "${2:-}" = marked ] && marked

granted=no
[ "$(jq -r .app_trusted "$out/Granted-plain/post-app.json" 2> /dev/null)" = true ] && granted=yes
verdict="$(whole_word "$(children_verdict "$granted" "${answers[@]}")" "$last")"
printf '\nThe app held Accessibility itself: %s. Verdict: **%s**\n' "$granted" "$verdict" >> "$summary"
cat "$summary"
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
[ "$verdict" = way-out ] && [ "$seen" = yes ]
