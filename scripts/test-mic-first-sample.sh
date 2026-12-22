#!/bin/sh
# Tests scripts/mic-first-sample.sh (#1224 AC-6) on made-up marks and traces, launching nothing.
# The costly mistakes: "passed" for clocks that disagree or a run that measured too few taps, and
# a run started on anything but a test copy or with taps closer than 90 s.
#
#   sh scripts/test-mic-first-sample.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
script="$root/scripts/mic-first-sample.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
tab=$(printf '\t')
fail() { echo "FAIL: $1" >&2; failures=$((failures + 1)); }

# run <dir> <ms from press to first sample> <first frame us> <age us or ->, per tap, as triples.
run() {
  dir=$1
  shift
  mkdir -p "$dir"
  : > "$dir/run.marks"
  : > "$dir/traces.tsv"
  t=1000000000
  while [ $# -ge 3 ]; do
    {
      printf 'press%s%d\n' "$tab" "$t"
      printf 'mic start%s%d\n' "$tab" $((t + 500000))
      printf 'first sample%s%d\n' "$tab" $((t + $1 * 1000000))
    } >> "$dir/run.marks"
    printf '%s%s%s\n' "$2" "$tab" "$3" >> "$dir/traces.tsv"
    t=$((t + 90000000000))
    shift 3
  done
  echo 3.10 > "$dir/load"
}

# A run whose trace agrees with the marks: first sample 45, 50, 55 ms; first frame 21 ms later.
run "$work/agree" 45 66000 21000 50 71000 21000 55 76000 21000
out=$(sh "$script" --taps 3 --report "$work/agree") || fail "agreeing clocks exit non-zero: $out"
case "$out" in *"Within 2 ms: passed"*) ;; *) fail "agreeing clocks: $out" ;; esac
case "$out" in *"| First sample, perf marks (\`first sample\` less \`press\`) | 3 | 50.0 / 55.0 |"*) ;; *) fail "marks row: $out" ;; esac
case "$out" in *"| First sample, trace (\`first_sample_ms\`) | 3 | 50.0 / 55.0 |"*) ;; *) fail "trace row: $out" ;; esac
case "$out" in *"| First frame, trace (\`first_audio_ms\`) | 3 | 71.0 / 76.0 |"*) ;; *) fail "frame row: $out" ;; esac
case "$out" in *"| Framing and loop (first frame less first sample, trace) | 3 | 21.0 / 21.0 |"*) ;; *) fail "framing row: $out" ;; esac
case "$out" in *"Load before the run (one-minute average): 3.10."*) ;; *) fail "load: $out" ;; esac

# Clocks 5 ms apart: failed.
run "$work/apart" 45 66000 16000 50 71000 16000 55 76000 16000
if out=$(sh "$script" --taps 3 --report "$work/apart"); then fail "clocks 5 ms apart passed: $out"; fi
case "$out" in *"Within 2 ms: failed"*) ;; *) fail "clocks apart: $out" ;; esac

# A tap whose microphone could not tell: not measured.
run "$work/unknown" 45 66000 21000 50 71000 - 55 76000 21000
if out=$(sh "$script" --taps 3 --report "$work/unknown"); then fail "an unknown age passed: $out"; fi
case "$out" in *"Verdict: not measured"*) ;; *) fail "unknown age: $out" ;; esac

# Fewer taps than asked: not measured.
if out=$(sh "$script" --taps 20 --report "$work/agree"); then fail "3 of 20 taps passed: $out"; fi
case "$out" in *"Verdict: not measured (20 taps asked; 3 in the marks, 3 traces, 3 with a first sample)."*) ;; *) fail "short run: $out" ;; esac

# Refusals, before anything starts.
if out=$(sh "$script" --gap 30 "$work/none" 2>&1); then fail "a 30 s gap was accepted"; fi
case "$out" in *"--gap must be 90 s or more."*) ;; *) fail "gap refusal: $out" ;; esac
for app in "$HOME/Applications/HyperMe.app/Contents/MacOS/hyperme" /Applications/HyperMe.app/Contents/MacOS/hyperme "$root/scripts/mic-first-sample.sh"; do
  if out=$(sh "$script" "$app" 2>&1); then fail "launched $app"; fi
  case "$out" in *"does not resolve to a test copy"*) ;; *) fail "refusal of $app: $out" ;; esac
done

if [ "$failures" -gt 0 ]; then
  echo "$failures failure(s)." >&2
  exit 1
fi
echo "mic-first-sample: all checks passed."
