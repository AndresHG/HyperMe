# shellcheck shell=bash
# shellcheck disable=SC2154
# Issue 507 (R-72): what macOS does when a run starts a program that was downloaded and that nobody
# has agreed to open yet. Sourced by rig/probe/run-children.sh, which gives it the app, its
# permissions, `from`, $bin, $out and $summary; so it runs on a hosted Mac only, where it answers
# macOS's question itself. It is written down, not judged.
#
# The program is one its maker signed and Apple notarised, as Claude Code is, with the mark that
# Homebrew leaves: 1Password's `op`, asked for its version only.

marked_url=https://cache.agilebits.com/dist/1P/op2/pkg/v2.44.0/op_darwin_arm64_v2.44.0.zip
marked_sum=b15f25d35c8738532ea9e3cc3fbdc53d69540e4bd7b54d2074fd561451a25f59

mark_of() { xattr -p com.apple.quarantine "$1" 2> /dev/null | cut -d';' -f1; }

# asked_by_macos DIR [BUTTON]: reads macOS's question, and answers it.
asked_by_macos() { from Granted plain "$1" "$bin/probe" prompt "${@:2}" --out "$1/prompt.json"; }

# marked_start NAME WAY PROGRAM [BUTTON]: starts it, answers with BUTTON after 8 seconds or not at
# all, and adds a row.
marked_start() {
  local dir="$out/marked-$1" way="$2" program="$3" button="${4:-}" app before
  echo "== marked: $1"
  mkdir -p "$dir/asked"
  before="$(mark_of "$program")"
  from Granted "$way" "$dir" "$program" --version > "$dir/said.txt" 2>&1 &
  app=$!
  sleep 8
  screencapture -x "$dir/screen.png"
  asked_by_macos "$dir/asked" ${button:+"$button"}
  wait "$app"
  sleep 1
  pgrep -fl "$program" > "$dir/left.txt"
  screencapture -x "$dir/after.png"
  log show --last 1m --info --predicate 'process == "syspolicyd" OR process == "CoreServicesUIAgent"' 2> /dev/null |
    grep -iE 'prompt|evaluateScanResult|response' | grep -v CFNetwork > "$dir/log.txt"
  # A question nobody answered would sit over the next.
  sudo killall CoreServicesUIAgent 2> /dev/null
  sleep 2
  {
    printf '| %s | %s | %s to %s | ' "$1" "$way" "${before:-none}" "$(mark_of "$program" | grep . || echo none)"
    jq -erj '"\(.will_ask) | "' "$dir/app.json" 2> /dev/null || printf '? | '
    jq -ersj '.[-1] | if (.texts | length) > 0 then (.texts[0] + " [" + (.buttons | join(", ")) + "]") else "nothing" end' "$dir/asked/prompt.json" 2> /dev/null || printf '?'
    printf ' | %s (%s) | ' "${button:-none}" "$(jq -rs '.[-1].pressed' "$dir/asked/prompt.json" 2> /dev/null)"
    jq -erj 'if .started | not then "did not start: \(.why_not)" elif .waited then "waits until its time is up" elif .said == false then "ends, says nothing" else "runs" end' "$dir/app.json" 2> /dev/null || printf '?'
    printf ' | %s |\n' "$([ -s "$dir/left.txt" ] && echo "still there" || echo gone)"
  } >> "$summary"
}

marked() {
  local program="$bin/marked/op"
  mkdir -p "$bin/marked/next"
  if ! curl -fsSL "$marked_url" -o "$bin/marked/op.zip" ||
    ! echo "$marked_sum  $bin/marked/op.zip" | shasum -a 256 -c - ||
    ! unzip -q "$bin/marked/op.zip" op -d "$bin/marked"; then
    printf '\nThe downloaded program could not be fetched, so nothing is known of it.\n' >> "$summary"
    return
  fi
  cp "$program" "$bin/marked/next/op"
  for one in "$program" "$bin/marked/next/op"; do
    xattr -w com.apple.quarantine "0381;$(printf %x "$(date +%s)");;$(uuidgen)" "$one"
  done
  spctl --assess --type install -vv "$program" > "$out/marked-assessed.txt" 2>&1
  codesign -dvv "$program" >> "$out/marked-assessed.txt" 2>&1
  {
    echo
    echo "| A downloaded program | Started | Its mark | HyperMe expects a question | macOS asks | Answer (result) | It | After |"
    echo "| --- | --- | --- | --- | --- | --- | --- | --- |"
  } >> "$summary"
  marked_start "ordinary, no answer" plain "$program"
  marked_start "no answer" let-go "$program"
  marked_start "cancelled" let-go "$program" Cancel
  marked_start "after cancel, opened" let-go "$program" Open
  marked_start "after open" let-go "$program"
  marked_start "another copy after open" let-go "$bin/marked/next/op"
}
