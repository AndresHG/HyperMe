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
expect fail "the end-to-end driver" "$v0" \
  '0000000100abe700 t __RNvNtCs1a2b3c_29tauri_plugin_wdio_webdriver6server5start'
# A module of the app whose name only starts like it is not it.
expect pass "rigging is not rig" "$cpal" \
  '0000000100abe600 t __ZN7hyperme7rigging3foo17h0123456789abcdefE'

if [ "$failures" -ne 0 ]; then
  echo "$failures release-symbols checks failed" >&2
  exit 1
fi
echo "release-symbols: all checks passed"
