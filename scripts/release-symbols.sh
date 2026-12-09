#!/bin/sh
# Spec 671 AC-6, the binary half (issue 702): the app binary built with the release's features
# holds no symbol from the replay microphone (`hyperme_platform::microphone::replay` and
# `::clips`, compiled only for tests and the `replay` feature). It first finds a symbol it knows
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
found=$(grep -Ec "$rig" "$symbols" || true)
if [ "$found" -ne 0 ]; then
  echo "The release binary holds $found symbols of the replay microphone, for example:" >&2
  grep -E "$rig" "$symbols" | head -3 >&2
  exit 1
fi
echo "No replay symbol in the binary; $(grep -Ec "$known" "$symbols") symbols of the microphone found."
