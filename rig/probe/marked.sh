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
  local dir="$out/marked-$1" way="$2" program="$3" button="${4:-}" app before after since
  echo "== marked: $1"
  mkdir -p "$dir/asked"
  before="$(mark_of "$program")"
  since="$(date '+%Y-%m-%d %H:%M:%S')"
  from Granted "$way" "$dir" "$program" --version > "$dir/said.txt" 2>&1 &
  app=$!
  sleep 8
  screencapture -x "$dir/screen.png"
  asked_by_macos "$dir/asked" ${button:+"$button"}
  wait "$app"
  # All of this before the question is taken away, which may count as an answer to it. An app that
  # has not come back by now is held itself, and what it would say later is not of this row.
  if [ ! -s "$dir/app.json" ]; then
    if pgrep -f "^$bin/Granted.app/" > /dev/null; then echo '{"held":true}'; else echo '{"lost":true}'; fi > "$dir/app.json"
  fi
  cp "$dir/app.json" "$dir/result.json"
  after="$(mark_of "$program")"
  # Its first word is the program: the app that started it names it too, further on.
  pgrep -fl "^$program" > "$dir/left.txt"
  screencapture -x "$dir/after.png"
  log show --start "$since" --info --predicate 'process == "syspolicyd" OR process == "CoreServicesUIAgent"' 2> /dev/null |
    grep -iE 'prompt|evaluateScanResult|response' | grep -v CFNetwork > "$dir/log.txt"
  pkill -9 -f "^$bin/Granted.app/"
  pkill -9 -f "^$program"
  # A question nobody answered would sit over the next.
  sudo killall CoreServicesUIAgent 2> /dev/null
  sleep 2
  {
    printf '| %s | %s | %s to %s | ' "$1" "$way" "${before:-none}" "${after:-none}"
    jq -erj 'if .will_ask == null then "?" else .will_ask end | "\(.) | "' "$dir/result.json" 2> /dev/null || printf '? | '
    jq -ersj '.[-1] | if (.texts | length) > 0 then (.texts[0] + " [" + (.buttons | join(", ")) + "]") elif .found and .ax_trusted then "nothing" else empty end' "$dir/asked/prompt.json" 2> /dev/null || printf '?'
    printf ' | %s (%s) | ' "${button:-none}" "$(jq -rs '.[-1].pressed' "$dir/asked/prompt.json" 2> /dev/null)"
    jq -erj 'if .held then "the app is held with it" elif .lost then "no answer from the app" elif .started | not then "did not start: \(.why_not)" elif .waited then "waits until its time is up" else "ends: \(.ended)" end' "$dir/result.json" 2> /dev/null || printf '?'
    printf ' | %s |\n' "$([ -s "$dir/left.txt" ] && echo "still there" || echo gone)"
  } >> "$summary"
}

marked() {
  local program="$bin/marked/op" one
  mkdir -p "$bin/marked/ordinary" "$bin/marked/next"
  if ! curl -fsSL "$marked_url" -o "$bin/marked/op.zip" ||
    ! echo "$marked_sum  $bin/marked/op.zip" | shasum -a 256 -c - ||
    ! unzip -q "$bin/marked/op.zip" op -d "$bin/marked"; then
    printf '\nThe downloaded program could not be fetched, so nothing is known of it.\n' >> "$summary"
    return
  fi
  cp "$program" "$bin/marked/ordinary/op"
  cp "$program" "$bin/marked/next/op"
  for one in "$program" "$bin/marked/ordinary/op" "$bin/marked/next/op"; do
    xattr -w com.apple.quarantine "0381;$(printf %x "$(date +%s)");;$(uuidgen)" "$one"
  done
  {
    echo
    echo "| A downloaded program | Started | Its mark | HyperMe expects a question | macOS asks | Answer (result) | It | After |"
    echo "| --- | --- | --- | --- | --- | --- | --- | --- |"
  } >> "$summary"
  # The first is on a file nothing has looked at: what macOS remembers may follow the maker.
  marked_start "no answer" let-go "$program"
  marked_start "ordinary, no answer" plain "$bin/marked/ordinary/op"
  marked_start "cancelled" let-go "$program" Cancel
  marked_start "after cancel, opened" let-go "$program" Open
  marked_start "after open" let-go "$program"
  marked_start "another copy after open" let-go "$bin/marked/next/op"
  # Last, for the same reason.
  spctl --assess --type install -vv "$program" > "$out/marked-assessed.txt" 2>&1
  codesign -dvv "$program" >> "$out/marked-assessed.txt" 2>&1
}
