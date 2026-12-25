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
# with the SDK's own headers, which of them are newer. A name clang does not know is "not measured",
# and named, never passed over, unless it is one of the compilers' and runtimes' own, which no
# public header declares (`runtime` below; swiftc checks Swift's). Before that it asks about a function known to be newer
# than macOS 13, so a clang or an SDK that answers nothing cannot pass.
#
# Exit codes: 0 nothing newer; 1 something is; 2 a wrong call; 3 not measured.
# Stand-ins for scripts/test-macos-minimum.sh: MACOS_MINIMUM_NM, _VTOOL and _CLANG.
set -eu

[ $# -eq 1 ] || { echo "usage: sh scripts/macos-minimum.sh <binary>" >&2; exit 2; }
nm=${MACOS_MINIMUM_NM:-nm} vtool=${MACOS_MINIMUM_VTOOL:-vtool} clang=${MACOS_MINIMUM_CLANG:-xcrun clang}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
not_measured() { echo "Not measured: $1" >&2; exit 3; }

# ask <macOS> <names file>: writes the names a header declares to $work/names, the others to
# $work/unknown, and the ones newer than <macOS> to $work/newer. One name a line, so a message's line
# number says which. A module clang says a name is in is added, and it is asked again.
ask() {
  : > "$work/newer"; : > "$work/unknown"
  cp "$2" "$work/names"
  pass=unknown
  while [ -n "$pass" ]; do
    {
      while IFS= read -r lib; do echo "@import $lib;"; done < "$work/imports"
      echo '#include <sys/random.h>'
      echo '#line 1 "names"'
      while IFS= read -r name; do
        case "$name" in
          _OBJC_CLASS_\$_*) echo "void needs_$pass(void) { (void)[${name#_OBJC_CLASS_\$_} class]; }" ;;
          _OBJC_METACLASS_\$_*) echo "void needs_$pass(void) { (void)[${name#_OBJC_METACLASS_\$_} class]; }" ;;
          *) name=${name#_}; echo "void needs_$pass(void) { (void)&${name%%\$*}; }" ;;
        esac
      done < "$work/names" | awk '{ sub(/needs_[a-z]+/, "needs_" NR); print }'
    } > "$work/ask.m"
    failed=0
    asking=$(wc -l < "$work/names")
    # shellcheck disable=SC2086 # two words by default: xcrun clang
    $clang -fsyntax-only -fmodules -fmodules-cache-path="$work/modules" -ferror-limit=0 \
      -Wno-everything -Wunguarded-availability "-mmacosx-version-min=$1" "$work/ask.m" \
      > "$work/said" 2>&1 || failed=1
    if grep -v '^names:' "$work/said" | grep -E 'error:' >&2; then not_measured "clang could not read the SDK"; fi
    # It fails for an unknown name, and says so; for anything else its answer is worth nothing.
    [ "$failed" = 0 ] || grep -q '^names:.*error:' "$work/said" || not_measured "clang failed: $(tail -1 "$work/said")"
    if [ "$pass" = unknown ]; then
      sed -n "s/^names:.*error:.* must be imported from module '\([A-Za-z0-9_.]*\)'.*/\1/p" "$work/said" \
        | sort -u | grep -vxFf "$work/imports" > "$work/modules-named" || true
      if [ -s "$work/modules-named" ]; then cat "$work/modules-named" >> "$work/imports"; continue; fi
      sed -n 's/^names:\([0-9]*\):.*error:.*/\1/p' "$work/said" | sort -un > "$work/lines"
      awk 'FILENAME == ARGV[1] { gone[$1]; next } (FNR in gone)' "$work/lines" "$work/names" >> "$work/unknown"
      awk 'FILENAME == ARGV[1] { gone[$1]; next } !(FNR in gone)' "$work/lines" "$work/names" > "$work/known"
      mv "$work/known" "$work/names"
      if [ ! -s "$work/lines" ]; then pass=newer
      elif [ "$(wc -l < "$work/names")" -ge "$asking" ]; then not_measured "clang names lines it was not asked"; fi
    else
      [ "$failed" = 0 ] || not_measured "clang failed on names it knew before"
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
$nm -mu "$1" > "$work/all" || not_measured "nm could not read $1"
# `(undefined) external _name (from Library)`; a weak one says `weak external`.
awk '/ external / && !/weak external/ { for (i = 1; i < NF; i++) if ($i == "external") { lib = $NF; sub(/\)$/, "", lib); print $(i + 1), lib } }' \
  "$work/all" | sort -u > "$work/needed"
[ -s "$work/needed" ] || not_measured "no name needed at launch in $1"
# The compilers' and runtimes' own names.
runtime='^(_\$s|_swift_|__swift|_objc_|__objc_empty_cache$|___objc_personality_v0$|_OBJC_EHTYPE_id$|_OBJC_(META)?CLASS_\$__Tt|__Unwind_|__tlv_|___[a-z]*_chk$|___stack_chk_|___chkstk_darwin$)'
sed 's/ .*//' "$work/needed" | sort -u > "$work/wanted"
# The frameworks by name; the system's own headers come from Darwin and ObjectiveC.
{ echo Darwin; echo ObjectiveC; echo CommonCrypto; sed 's/.* //' "$work/needed" | grep -vE '^lib' | sort -u; } > "$work/imports"

ask "$minimum" "$work/wanted"
if [ -s "$work/newer" ]; then
  echo "The program says macOS $minimum, but needs these at launch, and they are newer:" >&2
  sed 's/^_/  /' "$work/newer" >&2
  exit 1
fi
asked=$(wc -l < "$work/names" | tr -d ' ')
[ "$asked" -gt 0 ] || not_measured "clang knows no name of $1"
grep -vE "$runtime" "$work/unknown" > "$work/strange" || true
if [ -s "$work/strange" ]; then
  echo "clang knows none of these; add their header or module:" >&2
  sed 's/^_/  /' "$work/strange" >&2
  not_measured "whether they are newer than macOS $minimum"
fi
total=$(wc -l < "$work/wanted" | tr -d ' ')
echo "Nothing needed at launch is newer than macOS $minimum: $asked names asked, $((total - asked)) of the runtimes not."
