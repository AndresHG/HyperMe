#!/bin/sh
# shellcheck disable=SC2016
# Tests scripts/macos-minimum.sh (issue 1477 AC-1) with a made-up binary and a stand-in clang. The
# costly mistake is a green check on a program that an older macOS refuses to start.
#
#   sh scripts/test-macos-minimum.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

printf '#!/bin/sh\ncat "%s/names-list"\n' "$work" > "$work/nm"
printf '#!/bin/sh\ncat "%s/build"\n' "$work" > "$work/vtool"
# Knows three names: the process tap (macOS 14.2), AudioObjectGetPropertyData and NSString.
cat > "$work/clang" <<'C'
#!/bin/sh
[ -z "${CLANG_SAYS:-}" ] || { echo "$CLANG_SAYS"; exit 1; }
for arg; do case "$arg" in -mmacosx-version-min=*) min=${arg#*=} ;; *.m) file=$arg ;; esac; done
awk -v min="$min" '
  /^#line/ { n = 0; on = 1; next }
  !on { next }
  { n++ }
  /AudioHardwareCreateProcessTap/ {
    split(min, m, "."); if (m[1] * 100 + m[2] < 1402) print "names:" n ":30: warning: only available on macOS 14.2 or newer [-Wunguarded-availability]"; next }
  /AudioObjectGetPropertyData|NSString/ { next }
  /_dyld_/ && dyld++ { next }  # of a module not imported, only the first is named
  { print "names:" n ":30: error: use of undeclared identifier"; bad = 1 }
  END { exit bad }' "$file"
C
chmod +x "$work/nm" "$work/vtool" "$work/clang"

# expect <exit code> <name> <words in the answer> <minimum> <nm lines...>
expect() {
  want=$1 name=$2 words=$3 minimum=$4
  shift 4
  printf ' platform MACOS\n    minos %s\n      sdk 27.0\n' "$minimum" > "$work/build"
  [ -n "$minimum" ] || : > "$work/build"
  printf '%s\n' "$@" > "$work/names-list"
  got=0
  MACOS_MINIMUM_NM="$work/nm" MACOS_MINIMUM_VTOOL="$work/vtool" MACOS_MINIMUM_CLANG="$work/clang" \
    sh "$root/scripts/macos-minimum.sh" app > "$work/said" 2>&1 || got=$?
  if [ "$got" = "$want" ] && grep -qF -- "$words" "$work/said"; then
    echo "ok AC-1 $name"
  else
    echo "not ok AC-1 $name: expected $want and '$words', got $got: $(cat "$work/said")"
    failures=$((failures + 1))
  fi
}

old='                 (undefined) external _AudioObjectGetPropertyData (from CoreAudio)'
class='                 (undefined) external _OBJC_CLASS_$_NSString (from Foundation)'
tap='                 (undefined) external _AudioHardwareCreateProcessTap (from CoreAudio)'
weak='                 (undefined) weak external _AudioHardwareCreateProcessTap (from CoreAudio)'
private='                 (undefined) external ___chkstk_darwin (from libSystem)'
dyld='                 (undefined) external __dyld_get_image_header (from libSystem)'
dyld2='                 (undefined) external __dyld_image_count (from libSystem)'
dyld3='                 (undefined) external __dyld_get_image_name (from libSystem)'
dyld4='                 (undefined) external __dyld_get_image_vmaddr_slide (from libSystem)'
swift='                 (undefined) external _$sSS5countSivg (from libswiftCore)'

expect 1 "a function newer than the minimum is red, and named" "  AudioHardwareCreateProcessTap" 13.0 "$old" "$private" "$tap"
expect 0 "the same function is fine at 14.2" "newer than macOS 14.2: 2 names asked, 0 not" 14.2 "$old" "$tap"
expect 0 "linked weakly it is not needed at launch" "1 names asked, 0 not" 13.0 "$old" "$weak"
expect 0 "names it cannot ask about are counted" "2 names asked, 2 not" 13.0 "$old" "$class" "$private" "$swift"
expect 0 "a second name of the same missing module is found on asking again" "2 names asked, 4 not" 13.0 "$old" "$class" "$dyld" "$dyld2" "$dyld3" "$dyld4"
expect 3 "no minimum in the binary is not measured" "no minimum macOS" "" "$old"
expect 3 "no names is not measured" "no name needed at launch" 13.0 "$weak"
expect 3 "only unknown names is not measured" "clang knows none" 13.0 "$private"
export CLANG_SAYS="fatal error: module CoreAudio not found"
expect 3 "a clang without the SDK is not measured" "could not read the SDK" 13.0 "$old"
export CLANG_SAYS="nothing to say"
expect 3 "a clang that never warns is not measured" "did not call" 13.0 "$tap"

[ "$failures" -eq 0 ] || { echo "$failures failed" >&2; exit 1; }
