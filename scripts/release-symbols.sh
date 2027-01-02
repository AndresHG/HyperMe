#!/bin/sh
# Spec 671 AC-6, the binary half (issue 702): the app binary built with the release's features
# holds no symbol from the replay microphone (`hyperme_platform::microphone::replay` and
# `::clips`, compiled only for tests and the `replay` feature), nor from the rig build (the app's
# `rig` module and the keychain in memory, `KeychainStore::in_memory`, `is_in_memory` and `keychain_calls`,
# compiled only with the `rig` feature; slice 6), nor the end-to-end driver's plugins (slice 7). It first finds a symbol it knows
# is there (`hyperme_platform::microphone`), so a stripped binary, or a listing that failed,
# cannot pass. The tree half is `release_build::no_rig_in_a_release` (app/src-tauri/tests).
#
#   sh scripts/release-symbols.sh <binary>   # lists the binary's symbols with nm
#   sh scripts/release-symbols.sh -          # reads a symbol list from stdin (for the tests)
#
# Rust writes a path into a symbol in one of three ways: legacy (`16hyperme_platform10microphone`,
# each part after its length), legacy inside a generic type (`hyperme_platform..microphone`), and
# v0 (lengths again, with back-references); the app is built with v0. The patterns match all three.
set -eu

if [ $# -ne 1 ]; then
  echo "usage: sh scripts/release-symbols.sh <binary> | -" >&2
  exit 2
fi

symbols=$(mktemp)
trap 'rm -f "$symbols"' EXIT
if [ "$1" = "-" ]; then
  cat > "$symbols"
else
  # Every symbol, defined or not; nm fails on a file that is not a binary.
  nm -a "$1" > "$symbols"
fi

known='16hyperme_platform10microphone|hyperme_platform\.\.microphone'
if ! grep -Eq "$known" "$symbols"; then
  echo "No symbol of hyperme_platform::microphone found: stripped, or not the app binary." >&2
  exit 1
fi

# In v0 a module may follow a back-reference (`B<n>_`) instead of its parent's name, so the
# module names after one count too, and the replay types by their own names.
rig='(10microphone|B[0-9A-Za-z]*_)(6replay|5clips)|13ReplayBackend|12ReplayStream|12ReplayDevice'
rig="$rig"'|hyperme_platform\.\.microphone\.\.(replay|clips)\.\.'
# The rig build (slice 6): the app crate is `hyperme` (its binary), so its module is `7hyperme3rig`,
# or `3rig` after a back-reference in v0, or `hyperme..rig..` inside a generic type.
rig="$rig"'|(7hyperme|B[0-9A-Za-z]*_)3rig[0-9]|hyperme\.\.rig\.\.|13KeychainStore(9in_memory|12is_in_memory)|14keychain_calls'
# What the rig's clock and failing task store need outside that module (spec 1291, slice 1a), in
# `hyperme_platform`: by their own names, each after its length.
rig="$rig"'|(13rig_post_wake|14rig_fail_calls|10RIG_BROKEN)'
# The end-to-end driver (slice 7): the crates tauri_plugin_wdio and tauri_plugin_wdio_webdriver,
# `17tauri_plugin_wdio` or `29tauri_plugin_wdio_webdriver` mangled, or by name in a generic type.
rig="$rig"'|tauri_plugin_wdio'
# The stand-in Google connector (spec 975, AC-17): the crate hyperme_standin, and rmcp's server
# half it uses (`handler::server`, `service::server`, `transport::streamable_http_server`). A
# release has rmcp as a client only.
rig="$rig"'|hyperme_standin|4rmcp(7handler|7service)6server|4rmcp9transport22streamable_http_server'
rig="$rig"'|rmcp\.\.(handler|service)\.\.server\.\.|rmcp\.\.transport\.\.streamable_http_server'
# The scenario key with which a rig build opens macOS's own microphone and system sound (#1630), and
# what holds those streams: the key by its name in the binary's own bytes too, whatever its symbols.
rig="$rig"'|real_streams|10OnlyHosted'
# The route that holds the meeting's loop (#1630): what does it, and what it says when it refuses.
rig="$rig"'|8LoopHold'
# What holds a Forget (spec 12), by its own names.
rig="$rig"'|11hold_forget|11HOLD_FORGET'
if [ "$1" != "-" ]; then
  named=0
  grep -aq 'real_streams' "$1" || named=$?
  if [ "$named" -ne 1 ]; then
    echo "The release binary holds the rig's key real_streams, which opens the real microphone, or cannot be read." >&2
    exit 1
  fi
  named=0
  grep -aEq 'loop/holds|loop is held once in a run' "$1" || named=$?
  if [ "$named" -ne 1 ]; then
    echo "The release binary holds the rig's route loop/holds, which stops a meeting's loop, or cannot be read." >&2
    exit 1
  fi
  named=0
  grep -aq 'hold-forget' "$1" || named=$?
  if [ "$named" -ne 1 ]; then
    echo "The release binary holds the rig's route hold-forget, which stops a Forget, or cannot be read." >&2
    exit 1
  fi
  # #1435: the rig's marks of the dictation pill, which are Swift's: no symbol, only their names.
  named=0
  grep -aEq 'pill turned back|pill window gone' "$1" || named=$?
  if [ "$named" -ne 1 ]; then
    echo "The release binary holds the rig's marks of the dictation pill, or cannot be read." >&2
    exit 1
  fi
fi
found=$(grep -Ec "$rig" "$symbols" || true)
if [ "$found" -ne 0 ]; then
  echo "The release binary holds $found symbols of the replay microphone or the rig, for example:" >&2
  grep -E "$rig" "$symbols" | head -3 >&2
  exit 1
fi
echo "No replay or rig symbol in the binary; $(grep -Ec "$known" "$symbols") symbols of the microphone found."
