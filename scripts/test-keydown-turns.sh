#!/bin/sh
# Tests the report of scripts/keydown-turns.sh (spec 671 AC-7, issue 702) on made-up marks. The
# costly mistake is a verdict of "passed" for a slower build, or for a run that measured nothing.
#
#   sh scripts/test-keydown-turns.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
tab=$(printf '\t')

# marks <file> <ms from press to first sample>...: one tap per value, 1.6 s apart, with the other
# marks of a tap in between and the first sample written after it, as the app writes them.
marks() {
  f=$1
  shift
  t=1000000000
  for ms in "$@"; do
    {
      printf 'press%s%d\n' "$tab" "$t"
      printf 'mic start%s%d\n' "$tab" $((t + 500000))
      printf 'first sample%s%d\n' "$tab" $((t + ms * 1000000))
    } >> "$f"
    t=$((t + 1600000000))
  done
}

# expect <passed|failed|not measured> <name> <folder> [taps per run]
expect() {
  want=$1 name=$2 dir=$3
  got=$(sh "$root/scripts/keydown-turns.sh" ${4:+--taps "$4"} --report "$dir" 2>&1 || true)
  case "$got" in
    *"AC-7 (within 5 ms): $want"* | *"AC-7: $want"*) ;;
    *) echo "FAIL: $name: expected $want, got: $got" >&2; failures=$((failures + 1)) ;;
  esac
}

same="$work/same"; mkdir "$same"
for r in 1 2 3; do
  marks "$same/before-$r.marks" 58 60 62
  marks "$same/after-$r.marks" 59 61 63
  echo 4.20 > "$same/before-$r.load"; echo 4.10 > "$same/after-$r.load"
done
expect passed "1 ms slower" "$same"
out=$(sh "$root/scripts/keydown-turns.sh" --report "$same")
case "$out" in *"Before: 60.0 ms. After: 61.0 ms."*) ;; *) echo "FAIL: medians: $out" >&2; failures=$((failures + 1)) ;; esac
case "$out" in *"| 1 | 60.0 ms, 3 | 61.0 ms, 3 | 4.20 / 4.10 |"*) ;; *) echo "FAIL: round row: $out" >&2; failures=$((failures + 1)) ;; esac

slower="$work/slower"; mkdir "$slower"
for r in 1 2 3; do
  marks "$slower/before-$r.marks" 58 60 62
  marks "$slower/after-$r.marks" 64 66 68
done
expect failed "6 ms slower" "$slower"

faster="$work/faster"; mkdir "$faster"
marks "$faster/before-1.marks" 66
marks "$faster/after-1.marks" 58
expect failed "8 ms faster is a change too" "$faster"

none="$work/none"; mkdir "$none"
printf 'press%s1000\n' "$tab" > "$none/before-1.marks"
marks "$none/after-1.marks" 60
expect "not measured" "no first sample on one side" "$none"

expect passed "every run has the taps asked for" "$same" 3
short="$work/short"; mkdir "$short"
marks "$short/before-1.marks" 58 60 62
marks "$short/after-1.marks" 59 61
expect "not measured" "a run with fewer taps than asked for" "$short" 3

# Refused before anything runs: exit status 2, the usage error, not a failed run. The apps are a
# stand-in in a temporary folder, a test copy by its path: a copy of `true`, a real program that
# does nothing.
fake=$(mktemp -d)/hyperme
trap 'rm -rf "$work" "$(dirname "$fake")"' EXIT
cp "$(command -v true 2>/dev/null | grep / || echo /usr/bin/true)" "$fake"
chmod +x "$fake"
for bad in "--rounds 0" "--taps x" "--rounds -1"; do
  status=0
  # shellcheck disable=SC2086
  sh "$root/scripts/keydown-turns.sh" $bad "$fake" "$fake" >/dev/null 2>&1 || status=$?
  if [ "$status" -ne 2 ]; then
    echo "FAIL: '$bad' gave exit status $status, not 2" >&2; failures=$((failures + 1))
  fi
done
# A flag with no value, and apps that are not test copies by the app's own rule: an installed
# path, the per-user folder's caches (`C`, not `T`) and App Translocation. The paths are made up,
# so a missing check fails on "no app" and launches nothing.
installed=/Applications/NotHere.app/Contents/MacOS/hyperme
caches=/var/folders/zz/notreal/C/NotHere.app/Contents/MacOS/hyperme
moved=/private/var/folders/zz/notreal/T/AppTranslocation/x/NotHere.app/Contents/MacOS/hyperme
for args in "--rounds" "--rounds 1 --taps 1 $installed $fake" "--rounds 1 --taps 1 $fake $installed" \
  "--rounds 1 --taps 1 $caches $fake" "--rounds 1 --taps 1 $moved $fake"; do
  status=0
  # shellcheck disable=SC2086
  sh "$root/scripts/keydown-turns.sh" $args >/dev/null 2>&1 || status=$?
  if [ "$status" -ne 2 ]; then
    echo "FAIL: '$args' gave exit status $status, not 2" >&2; failures=$((failures + 1))
  fi
done

# The refusal names the path that was given, not an empty one (the verifier of PR 773).
said=$(sh "$root/scripts/keydown-turns.sh" --rounds 1 --taps 1 "$installed" "$fake" 2>&1 >/dev/null || true)
case "$said" in
  "$installed does not resolve"*) ;;
  *) echo "FAIL: the refusal said '$said', not the path '$installed'" >&2; failures=$((failures + 1)) ;;
esac

# The path is resolved (symlinks and `..`) before it is judged, so a way round to the installed
# binary is refused (PR 773's verification). `--admit` resolves and judges and launches nothing,
# so its cases may point at a real binary outside the test places (`/bin/sh`).
tdir=$(dirname "$fake")
ln -s /bin/sh "$tdir/shell"
admitted() {
  out=$(sh "$root/scripts/keydown-turns.sh" --admit "$1" 2>/dev/null) || out="(failed)"
  if [ "$out" != "$2" ]; then
    echo "FAIL: --admit $1 gave '$out', not '$2'" >&2; failures=$((failures + 1))
  fi
}
admitted "$tdir/shell" refused
admitted "$tdir/../../../../../../../../bin/sh" refused
admitted /private/tmp/../../bin/sh refused
admitted /tmp/../bin/sh refused
admitted target/../../../../../../../../bin/sh refused
admitted "$tdir/not-there" refused
admitted "$tdir" refused
admitted -q refused
# A name that ends in a newline: command substitution drops it, so without a check the path
# judged would be a different file, here a symlink to /bin/sh (PR 773's sixth review).
nl='
'
ln -s /bin/sh "$tdir/twin"
printf '#!/bin/sh\n' >"$tdir/twin$nl"
chmod +x "$tdir/twin$nl"
admitted "$tdir/twin$nl" refused
# The same with the newline in a symlink's target rather than in the argument (seventh review).
ln -s "twin$nl" "$tdir/link"
admitted "$tdir/link" refused
# Only a program file: a script in a test place could exec the installed binary by its own
# path, which would then judge itself installed (eighth review). And no `=`, which `env` would
# take as a setting rather than the program.
printf '#!/bin/sh\nexec /bin/echo nothing\n' >"$tdir/wrapper"
chmod +x "$tdir/wrapper"
admitted "$tdir/wrapper" refused
# A script behind a program's first bytes: exec gives ENOEXEC and env runs it with /bin/sh
# (ninth review), so the whole header must be a program's, not four bytes.
printf '\177ELF\nexec /bin/echo nothing\n' >"$tdir/elf"
printf '\317\372\355\376\nexec /bin/echo nothing\n' >"$tdir/macho"
chmod +x "$tdir/elf" "$tdir/macho"
admitted "$tdir/elf" refused
admitted "$tdir/macho" refused
mkdir "$tdir/a=b"
cp "$fake" "$tdir/a=b/hyperme"
admitted "$tdir/a=b/hyperme" refused
admitted "$fake" "$(cd -P "$tdir" && pwd)/hyperme"
# The same ways round through a whole run. Their targets do not exist, so even with the check
# gone the run stops at "no app" (exit 1) before any launch, and the test fails.
ln -s /Applications/NotHere.app/Contents/MacOS/hyperme "$tdir/installed"
for app in "$tdir/installed" "/private/tmp/../../Applications/NotHere.app/Contents/MacOS/hyperme" \
  "$tdir/../../../../../../../../Applications/NotHere.app/Contents/MacOS/hyperme" \
  "target/../../../../../../../../Applications/NotHere.app/Contents/MacOS/hyperme"; do
  status=0
  sh "$root/scripts/keydown-turns.sh" --rounds 1 --taps 1 "$app" "$fake" >/dev/null 2>&1 || status=$?
  if [ "$status" -ne 2 ]; then
    echo "FAIL: '$app' gave exit status $status, not 2" >&2; failures=$((failures + 1))
  fi
done

# The path rule alone (`--judge`, no resolving, nothing launched), as the app's
# `install::is_test_copy` judges it; app/src-tauri/src/test_copy_rule_tests.rs runs the same table
# through both.
while read -r path verdict; do
  case "$path" in "" | "#"*) continue ;; esac
  got=$(sh "$root/scripts/keydown-turns.sh" --judge "$path")
  if [ "$got" != "$verdict" ]; then
    echo "FAIL: --judge $path gave '$got', not '$verdict'" >&2; failures=$((failures + 1))
  fi
done <"$root/scripts/test-copy-paths.txt"
rm -rf "$tdir"

if [ "$failures" -ne 0 ]; then
  echo "$failures keydown-turns checks failed" >&2
  exit 1
fi
echo "keydown-turns: all checks passed"
