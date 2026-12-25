#!/bin/sh
# shellcheck disable=SC2016
# Issue 1477 AC-1: the built program needs nothing at launch that is newer than the macOS it says
# it runs on. A function linked as `external`, not `weak external`, must exist when the program
# starts, so one that arrived later stops the app on every macOS before it. rustc and the linker
# say nothing about that (two Core Audio functions came in through a crate).
#
#   sh scripts/macos-minimum.sh <binary>
#
# It reads the minimum (`minos`) and the names needed at launch from the binary, and asks clang,
# with the SDK's own headers, which of them are newer. Names no public header declares (some of
# libSystem's) and Swift's own (swiftc checks those) cannot be asked; the last line counts them.
# Before that it asks about a function known to be newer than macOS 13, so a clang or an SDK that
# answers nothing cannot pass.
#
# Exit codes: 0 nothing newer; 1 something is; 2 a wrong call; 3 not measured.
# Stand-ins for scripts/test-macos-minimum.sh: MACOS_MINIMUM_NM, _VTOOL and _CLANG.
set -eu

[ $# -eq 1 ] || { echo "usage: sh scripts/macos-minimum.sh <binary>" >&2; exit 2; }
nm=${MACOS_MINIMUM_NM:-nm} vtool=${MACOS_MINIMUM_VTOOL:-vtool} clang=${MACOS_MINIMUM_CLANG:-xcrun clang}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
not_measured() { echo "Not measured: $1" >&2; exit 3; }

# ask <macOS> <names file>: writes the names a header declares to $work/names and, of those, the ones
# newer than <macOS> to $work/newer. One name a line, so a message's line number says which. clang
# names only the first of some modules' names it was not given, so it is asked until none is unknown.
ask() {
  : > "$work/newer"
  cp "$2" "$work/names"
  pass=unknown
  while [ -n "$pass" ]; do
    {
      while IFS= read -r lib; do echo "@import $lib;"; done < "$work/imports"
      echo '#line 1 "names"'
      while IFS= read -r name; do
        case "$name" in
          _OBJC_CLASS_\$_*) echo "void needs_$pass(void) { (void)[${name#_OBJC_CLASS_\$_} class]; }" ;;
          *) echo "void needs_$pass(void) { (void)&${name#_}; }" ;;
        esac
      done < "$work/names" | awk '{ sub(/needs_[a-z]+/, "needs_" NR); print }'
    } > "$work/ask.m"
    # shellcheck disable=SC2086 # two words by default: xcrun clang
    $clang -fsyntax-only -fmodules -fmodules-cache-path="$work/modules" -ferror-limit=0 \
      -Wno-everything -Wunguarded-availability "-mmacosx-version-min=$1" "$work/ask.m" \
      > "$work/said" 2>&1 || true
    if [ "$pass" = unknown ]; then
      ! grep -v '^names:' "$work/said" | grep -E 'error:' >&2 || not_measured "clang could not read the SDK"
      sed -n 's/^names:\([0-9]*\):.*error:.*/\1/p' "$work/said" | sort -un > "$work/lines"
      awk 'FILENAME == ARGV[1] { gone[$1]; next } !(FNR in gone)' "$work/lines" "$work/names" > "$work/known"
      mv "$work/known" "$work/names"
      [ -s "$work/lines" ] || pass=newer
    else
      ! grep -q 'error:' "$work/said" || not_measured "clang failed on names it knew before"
      sed -n 's/^names:\([0-9]*\):.*warning:.*\[-Wunguarded-availability.*/\1/p' "$work/said" | sort -un > "$work/lines"
      awk 'FILENAME == ARGV[1] { new[$1]; next } (FNR in new)' "$work/lines" "$work/names" > "$work/newer"
      pass=""
    fi
  done
}

echo CoreAudio > "$work/imports"
echo _AudioHardwareCreateProcessTap > "$work/control"
ask 13.0 "$work/control"
[ -s "$work/newer" ] || not_measured "clang did not call AudioHardwareCreateProcessTap newer than macOS 13"

minimum=$($vtool -show-build "$1" | awk '$1 == "minos" { print $2; exit }')
[ -n "$minimum" ] || not_measured "no minimum macOS in $1"
$nm -mu "$1" > "$work/all"
# `(undefined) external _name (from Library)`; a weak one says `weak external`.
awk '/ external / && !/weak external/ { for (i = 1; i < NF; i++) if ($i == "external") { lib = $NF; sub(/\)$/, "", lib); print $(i + 1), lib } }' \
  "$work/all" | sort -u > "$work/needed"
[ -s "$work/needed" ] || not_measured "no name needed at launch in $1"
grep -v '^_\$s' "$work/needed" | sed 's/ .*//' | grep -E '^_(OBJC_CLASS_\$_)?[A-Za-z_][A-Za-z0-9_]*$' | sort -u > "$work/wanted" || true
# The frameworks by name; the system's own headers come from Darwin and ObjectiveC.
{ echo Darwin; echo ObjectiveC; sed 's/.* //' "$work/needed" | grep -vE '^lib' | sort -u; } > "$work/imports"

ask "$minimum" "$work/wanted"
asked=$(wc -l < "$work/names" | tr -d ' ')
[ "$asked" -gt 0 ] || not_measured "clang knows none of the names"
total=$(wc -l < "$work/needed" | tr -d ' ')
if [ -s "$work/newer" ]; then
  echo "The program says macOS $minimum, but needs these at launch, and they are newer:" >&2
  sed 's/^_/  /' "$work/newer" >&2
  exit 1
fi
echo "Nothing needed at launch is newer than macOS $minimum: $asked names asked, $((total - asked)) not (Swift's, or in no public header)."
