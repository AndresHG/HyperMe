#!/bin/bash
# Issue 507: a program downloaded with Homebrew keeps macOS's mark of a download. When an app starts
# such a program and nobody has agreed to open it yet, does macOS ask, does it hold the program
# meanwhile, does Open end the question for good, what does Cancel give the app, and does a time
# limit end it cleanly while it waits? Run by the `downloaded` job of .github/workflows/rig-probe.yml on a
# GitHub-hosted Mac, never on a person's: it answers macOS's questions (rig/probe/guard.sh).
#
#   rig/probe/run-downloaded.sh OUT
#
# The app is Downloaded.swift in a bundle, started by `open`. The program is 1Password's `op`, signed
# by its maker and notarised, asked for its version only. Nothing is judged: summary.md says what
# happened, and the evidence of each row is beside it.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/guard.sh"
[ "${1:-}" = --table ] || rig_hosted_guard run-downloaded.sh

url=https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_darwin_arm64_v2.44.0.zip
sum=b15f25d35c8738532ea9e3cc3fbdc53d69540e4bd7b54d2074fd561451a25f59
limit=20

# row NAME WAY DIR: one line of the table, from the files in DIR.
row() {
  local dir="$3"
  # shellcheck disable=SC2016 # jq's own variables
  local asks='if (.texts | length) > 0 then (.texts[0] + " [" + (.buttons | join(", ")) + "]") elif .read and .windows == 0 and (.buttons | length) == 0 then "nothing" else empty end'
  printf '| %s | %s | %s | %s | ' "$1" "$2" "$(cat "$dir/copy.txt" 2> /dev/null)" "$(cat "$dir/mark.txt" 2> /dev/null)"
  jq -ej "$asks" -r "$dir/question.json" 2> /dev/null || printf '?'
  printf ' | %s | ' "$(jq -r '.pressed // "none"' "$dir/question.json" 2> /dev/null || echo '?')"
  jq -erj 'if .error then "not started: \(.error)" else "\(.status), \(.how), after \(.after_ms) ms; the start took \(.start_ms) ms" + (if .group_left then "; something of it is left" else "" end) end' "$dir/result.json" 2> /dev/null || printf 'no answer from the app'
  printf ' | %s | ' "$(if [ -f "$dir/errors.txt" ]; then tr '\n|' '  ' < "$dir/errors.txt" | cut -c1-120 | grep . || echo none; else echo '?'; fi)"
  jq -ej "$asks" -r "$dir/later.json" 2> /dev/null || printf '?'
  printf ' |\n'
}
if [ "${1:-}" = --table ]; then row "${@:2}"; exit; fi

out="${1:?usage: run-downloaded.sh OUT}"
if [ -n "$(ls -A "$out" 2> /dev/null)" ]; then echo "$out is not empty" >&2; exit 2; fi
mkdir -p "$out/bin/program/first" "$out/bin/program/ordinary" "$out/bin/program/next"
out="$(cd "$out" && pwd)"
bin="$out/bin"
summary="$out/summary.md"

echo "== build"
set -e
app="$bin/Starter.app"
mkdir -p "$app/Contents/MacOS"
swiftc -O "$here/Downloaded.swift" -o "$bin/downloaded"
cp "$bin/downloaded" "$app/Contents/MacOS/Starter"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.hyperme.rig.starter</string>
<key>CFBundleExecutable</key><string>Starter</string>
<key>CFBundleName</key><string>Starter</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$app"

echo "== the program, with the mark Homebrew leaves"
curl -fsSL "$url" -o "$bin/op.zip"
echo "$sum  $bin/op.zip" | shasum -a 256 -c -
unzip -q "$bin/op.zip" op -d "$bin/program/first"
cp "$bin/program/first/op" "$bin/program/ordinary/op"
cp "$bin/program/first/op" "$bin/program/next/op"
for one in first ordinary next; do
  xattr -w com.apple.quarantine "0381;$(printf %x "$(date +%s)");;$(uuidgen)" "$bin/program/$one/op"
done
set +e

mark_of() { xattr -p com.apple.quarantine "$1" 2> /dev/null | cut -d';' -f1 | grep . || echo none; }

# try NAME WAY COPY [BUTTON]: starts the copy, answers after 8 seconds or not at all, adds a row.
try() {
  local dir="$out/$1" program="$bin/program/$3/op" before since opened
  echo "== $1"
  mkdir -p "$dir"
  echo "$3" > "$dir/copy.txt"
  before="$(mark_of "$program")"
  since="$(date '+%Y-%m-%d %H:%M:%S')"
  perl -e 'alarm shift; exec @ARGV' 60 open -n -W --env GITHUB_ACTIONS=true \
    --env RUNNER_ENVIRONMENT=github-hosted --env "ImageOS=${ImageOS:-}" \
    "$app" --args start "$2" "$limit" "$dir" "$program" --version &
  opened=$!
  sleep 8
  screencapture -x "$dir/question.png"
  "$bin/downloaded" question "$dir/question.json" ${4:+"$4"}
  wait "$opened"
  # Before the question is taken away, which may count as an answer.
  cp "$dir/app.json" "$dir/result.json" 2> /dev/null
  echo "$before to $(mark_of "$program")" > "$dir/mark.txt"
  # A question that is on its way out is not one that stays.
  sleep 5
  ps -axo pid,stat,etime,command > "$dir/processes.txt"
  "$bin/downloaded" question "$dir/later.json"
  screencapture -x "$dir/later.png"
  log show --start "$since" --info --predicate 'process == "syspolicyd" OR process == "CoreServicesUIAgent"' 2> /dev/null |
    grep -iE 'prompt|evaluateScanResult|response' | grep -v CFNetwork > "$dir/log.txt"
  row "$1" "$2" "$dir" >> "$summary"
  pkill -9 -f "^$app/"
  pkill -9 -f "^$program"
  # A question nobody answered would sit over the next.
  sudo killall CoreServicesUIAgent 2> /dev/null
  sleep 2
}

{
  echo "# A downloaded program that an app starts (issue 507)"
  echo
  echo "$(sw_vers -productName) $(sw_vers -productVersion), image ${ImageOS:-?} ${ImageVersion:-?}. The time limit is $limit s."
  echo
  echo "The rows ran in this order, on three copies of one program, so each may depend on those above it: macOS may remember the"
  echo "maker or the file. After each row the process that shows the question is ended, so a question nobody answered goes with it."
  echo "\"?\" is a question that could not be read, never \"nothing\"."
  echo
  echo "| Start | Way | Copy | Its mark | macOS asks | Answer | How it ended | Its errors | Asked still, 5 s after |"
  echo "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"
} > "$summary"
# The first is on a copy nothing has looked at: what macOS remembers may follow the maker.
try "no answer" own first
try "ordinary, no answer" ordinary ordinary
try "cancelled" own first Cancel
try "opened after a cancel" own first Open
try "again after open" own first
try "another copy after open" own next
{
  echo
  echo '```'
  spctl --assess --type install -vv "$bin/program/first/op" 2>&1
  codesign -dvv "$bin/program/first/op" 2>&1 | grep -E '^(Authority|TeamIdentifier)'
  echo '```'
} >> "$summary"
cat "$summary"
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && cat "$summary" >> "$GITHUB_STEP_SUMMARY"
# Green when every row has an answer from the app; what the answers are is for a person to read.
[ "$(find "$out" -name result.json | wc -l)" -eq 6 ]
