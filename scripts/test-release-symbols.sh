#!/bin/sh
# shellcheck disable=SC2016
# Tests scripts/release-symbols.sh (spec 671 AC-6, issue 702) on made-up symbol lists. The costly
# mistake is a check that passes a binary holding replay code, or a stripped binary it cannot see.
#
#   sh scripts/test-release-symbols.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
failures=0

# expect <pass|fail> <name> <symbol lines...>
expect() {
  want=$1 name=$2
  shift 2
  if printf '%s\n' "$@" | sh "$root/scripts/release-symbols.sh" - > /dev/null 2>&1; then
    got=pass
  else
    got=fail
  fi
  if [ "$got" != "$want" ]; then
    echo "FAIL: $name: expected $want, got $got" >&2
    failures=$((failures + 1))
  fi
}

# Symbols are made-up nm lines; `$LT$` is Rust's own spelling of `<`, kept literal (SC2016).
cpal='0000000100abc000 t __ZN16hyperme_platform10microphone4cpal10CpalBackend6inputs17h0123456789abcdefE'
generic='0000000100abc100 t __ZN16hyperme_platform10microphone7Capture$LT$hyperme_platform..microphone..cpal..CpalBackend$GT$5start17h0123456789abcdefE'
v0='0000000100abc200 t __RNvNtNtCs1a2b3c_16hyperme_platform10microphone4cpal6inputs'
other='0000000100abc300 t __ZN4core3ptr13drop_in_place17h0123456789abcdefE'

expect pass "the microphone's own symbols" "$cpal" "$generic" "$other"
expect pass "v0 names" "$v0" "$other"
expect fail "stripped: no known symbol" "$other"
expect fail "empty listing" ""
expect fail "a replay function" "$cpal" \
  '0000000100abd000 t __ZN16hyperme_platform10microphone6replay13ReplayBackend7advance17h0123456789abcdefE'
expect fail "the clips module" "$cpal" \
  '0000000100abd100 t __ZN16hyperme_platform10microphone5clips5heard17h0123456789abcdefE'
expect fail "replay inside a generic type" "$cpal" \
  '0000000100abd200 t __ZN16hyperme_platform10microphone7Capture$LT$hyperme_platform..microphone..replay..ReplayBackend$GT$5start17h0123456789abcdefE'
expect fail "a v0 replay name" "$v0" \
  '0000000100abd300 t __RNvNtNtCs1a2b3c_16hyperme_platform10microphone6replay7advance'
expect fail "a v0 replay type after a back-reference" "$v0" \
  '0000000100abd310 t __RINvNtCs1a2b3c_16hyperme_platform10microphone7CaptureNtNtB2_6replay13ReplayBackendE'
# A module whose name only starts like one of them is not one.
expect pass "replayed is not replay" "$cpal" \
  '0000000100abd400 t __ZN16hyperme_platform10microphone8replayed3foo17h0123456789abcdefE'
expect pass "replayed is not replay, inside a generic type" "$cpal" \
  '0000000100abd500 t __ZN4core3ptr13drop_in_place$LT$hyperme_platform..microphone..replayed..Foo$GT$17h0123456789abcdefE'

# The rig build (spec 671, slice 6): the app crate's `rig` module and the keychain in memory.
expect fail "a rig function" "$cpal" \
  '0000000100abe000 t __ZN7hyperme3rig5begin17h0123456789abcdefE'
expect fail "a v0 rig function" "$v0" \
  '0000000100abe100 t __RNvNtCs1a2b3c_7hyperme3rig5begin'
expect fail "a v0 rig type after a back-reference" "$v0" \
  '0000000100abe200 t __RINvNtCs1a2b3c_7hyperme3rig4loadNtB2_8ScenarioE'
expect fail "rig inside a generic type" "$cpal" \
  '0000000100abe300 t __ZN4core3ptr13drop_in_place$LT$hyperme..rig..Scenario$GT$17h0123456789abcdefE'
expect fail "the keychain in memory" "$cpal" \
  '0000000100abe400 t __ZN16hyperme_platform8keychain13KeychainStore9in_memory17h0123456789abcdefE'
expect fail "the count of keychain calls" "$v0" \
  '0000000100abe500 t __RNvNtCs1a2b3c_16hyperme_platform8keychain14keychain_calls'
# #1630: the key that opens the real microphone, and what holds its streams, wherever they are.
expect fail "the key of the real streams" "$cpal" \
  '0000000100abe600 t __ZN5serde12real_streams17h0123456789abcdefE'
expect fail "what holds the real streams" "$v0" \
  '0000000100abe610 t __RNvXs_NtB4_7meetingINtB4_10OnlyHostedpE4open'
expect fail "what holds the meeting's loop" "$v0" \
  '0000000100abe620 t __RNvMNtB4_7meetingNtB4_8LoopHold11stand_still'
expect fail "what holds a Forget" "$v0" \
  '0000000100abe630 t __RNvNtB2_3foo11hold_forget'
expect fail "the hold of a Forget" "$v0" \
  '0000000100abe640 b __RNvNtB2_3foo11HOLD_FORGET'
# In the binary's own bytes: nm says nothing of a string.
named=$(mktemp -d)
printf '#!/bin/sh\necho "%s"\n' "$cpal" > "$named/nm"
chmod +x "$named/nm"
bytes() { # <want> <what the binary holds>
  printf '\000\001%s\000' "$2" > "$named/binary"
  got=pass
  PATH="$named:$PATH" sh "$root/scripts/release-symbols.sh" "$named/binary" > /dev/null 2>&1 || got=fail
  if [ "$got" != "$1" ]; then
    echo "FAIL: a binary that holds '$2': expected $1, got $got" >&2
    failures=$((failures + 1))
  fi
}
bytes pass "real_time"
bytes fail "real_streams"
bytes pass "loop/held"
bytes fail "loop/holds"
bytes fail "the meeting's loop is held once in a run"
bytes fail "POST /rig/hold-forget/"
# #1435: each of the rig's two marks of the dictation pill.
bytes pass "drawn pill"
bytes fail "pill turned back"
bytes fail "pill window gone"
rm -rf "$named"
# Spec 1291, slice 1a: the clock a test moves, the wake it posts and the task store that fails.
expect fail "the rig's clock" "$v0" \
  '0000000100abe510 t __RNvNtNtCs1a2b3c_7hyperme3rig5clock7request'
expect fail "the rig's clock after a back-reference" "$v0" \
  '0000000100abe520 t __RNvXs_NtNtB6_3rig5clockNtB4_8RigClockNtB8_5Clock3now'
expect fail "the wake a test posts" "$v0" \
  '0000000100abe530 t __RNvNtCs1a2b3c_16hyperme_platform8presence13rig_post_wake'
expect fail "the switch of the failing task store" "$cpal" \
  '0000000100abe540 t __ZN16hyperme_platform10task_store15SqliteTaskStore14rig_fail_calls17h0123456789abcdefE'
expect fail "the failing task store's database" "$v0" \
  '0000000100abe550 d __RNvNtCs1a2b3c_16hyperme_platform10task_store10RIG_BROKEN'
# The real clock and the real store are in every release.
expect pass "the Mac's clock and the task store" "$v0" \
  '0000000100abe560 t __RNvXs_NtCs1a2b3c_16hyperme_platform8presenceNtB4_8MacClockNtNt_5Clock3now' \
  '0000000100abe570 t __RNvMs_NtCs1a2b3c_16hyperme_platform10task_storeNtB4_15SqliteTaskStore4open'
expect fail "the end-to-end driver" "$v0" \
  '0000000100abe700 t __RNvNtCs1a2b3c_29tauri_plugin_wdio_webdriver6server5start'
expect fail "the stand-in" "$v0" \
  '0000000100abe800 t __RNvNtCs1a2b3c_15hyperme_standin6google4call'
expect fail "rmcp's server handler" "$cpal" \
  '0000000100abe900 t __ZN4rmcp7handler6server13ServerHandler4ping17h0123456789abcdefE'
expect fail "rmcp's server service" "$v0" \
  '0000000100abea00 t __RNvNtNtCs1a2b3c_4rmcp7service6server5serve'
expect fail "rmcp's streamable HTTP server" "$v0" \
  '0000000100abeb00 t __RNvNtNtCs1a2b3c_4rmcp9transport22streamable_http_server7session'
expect fail "rmcp's server inside a generic type" "$cpal" \
  '0000000100abec00 t __ZN4core3ptr13drop_in_place$LT$rmcp..service..server..Peer$GT$17h0123456789abcdefE'
# rmcp's client half is in every release.
expect pass "rmcp's client" "$v0" \
  '0000000100abed00 t __RNvNtNtCs1a2b3c_4rmcp7service6client5serve'
# A module of the app whose name only starts like it is not it.
expect pass "rigging is not rig" "$cpal" \
  '0000000100abe600 t __ZN7hyperme7rigging3foo17h0123456789abcdefE'

# T-10 AC-1 (#789): scripts/release-macos.sh itself runs this check on the release binary after
# the build, and stops before the DMG, the updater signature and any upload. The real script runs
# on the stand-in machine of rig/rehearsal/fake-release.sh, its nm answering with these lists.
# shellcheck source=rig/rehearsal/fake-release.sh
# shellcheck disable=SC1091
. "$root/rig/rehearsal/fake-release.sh"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
release_with() { # name, symbol lines...: runs the release script, prints its exit status
  fake_release_root "$scratch/$1" "$root"
  shift_name=$1
  shift
  printf '%s\n' "$@" > "$scratch/$shift_name/nm.txt"
  status=0
  HYPERME_UPDATER_KEY="$scratch/$shift_name/rehearsal.key" fake_release "$scratch/$shift_name" --unsigned --skip-checks || status=$?
  echo "$status"
}
calls() { cat "$scratch/$1/calls.log"; }
step_case() { # want (stops|goes on), name, symbol lines...
  want=$1 name=$2
  shift 2
  dir=$(echo "$name" | tr -c 'a-z0-9' '-')
  status=$(release_with "$dir" "$@")
  checked=$(calls "$dir" | grep -c '^nm .*/HyperMe.app/Contents/MacOS/hyperme$' || true)
  later=$(calls "$dir" | grep -cE '^hdiutil create|^cargo tauri signer sign|^gh ' || true)
  # The check must come before the DMG and the signature, whatever the outcome.
  first_later=$(calls "$dir" | grep -nE '^hdiutil create|^cargo tauri signer sign' | head -1 | cut -d: -f1)
  nm_line=$(calls "$dir" | grep -n '^nm ' | head -1 | cut -d: -f1)
  if [ "$checked" != 1 ]; then
    echo "FAIL: AC-1 $name: the release script ran nm on the bundle's binary $checked times" >&2
    failures=$((failures + 1))
  elif [ "$want" = stops ] && { [ "$status" = 0 ] || [ "$later" != 0 ]; }; then
    echo "FAIL: AC-1 $name: the release went on (exit $status, $later later steps)" >&2
    failures=$((failures + 1))
  elif [ "$want" = "goes on" ] && { [ "$status" != 0 ] || [ -z "$first_later" ] || [ "$nm_line" -gt "$first_later" ]; }; then
    echo "FAIL: AC-1 $name: exit $status; the check at call $nm_line, the first later step at ${first_later:-none}" >&2
    failures=$((failures + 1))
  fi
}
step_case "goes on" "a clean release binary" "$cpal" "$v0"
step_case stops "a release binary with a replay function" "$cpal" \
  '0000000100abd000 t __ZN16hyperme_platform10microphone6replay13ReplayBackend7advance17h0123456789abcdefE'
step_case stops "a release binary with the rig" "$v0" '0000000100abe100 t __RNvNtCs1a2b3c_7hyperme3rig5begin'
step_case stops "a stripped release binary" "$other"

if [ "$failures" -ne 0 ]; then
  echo "$failures release-symbols checks failed" >&2
  exit 1
fi
echo "release-symbols: all checks passed"
