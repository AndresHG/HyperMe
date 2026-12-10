#!/bin/sh
# Tests for scripts/ci-build-reads.sh (issue 711): the backstop that fails when the Rust build
# read a file the documentation rule treats as documentation. Each case writes `.d` files, as
# rustc does, into a made-up target folder and runs the check from the repository's root.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd -P)
failures=0

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
touch -t 202601010000 "$work/start"

# check <name> <expected exit> <words expected in the output, or nothing> <.d file text>...
check() {
  name=$1 want=$2 words=$3
  shift 3
  rm -rf "$work/target"
  mkdir -p "$work/target/debug/deps"
  n=0
  for rule; do
    n=$((n + 1))
    printf '%s\n' "$rule" > "$work/target/debug/deps/case$n.d"
  done
  got=0
  out=$(cd "$root" && sh "$here/ci-build-reads.sh" "$work/target" "$work/start" 2>&1) || got=$?
  if [ "$got" != "$want" ]; then
    echo "FAIL: $name: exit $got, expected $want: $out" >&2
    failures=$((failures + 1))
  elif [ -n "$words" ] && ! printf '%s' "$out" | grep -qF -- "$words"; then
    echo "FAIL: $name: expected '$words' in: $out" >&2
    failures=$((failures + 1))
  fi
}

t="$work/target/debug/deps/x.d"
check "code only passes (711, AC-4)" 0 "" \
  "$t: crates/hyperme-core/src/lib.rs Cargo.toml"
check "a document read by the build fails (711, AC-4)" 1 \
  "the build read docs/PRD.md, which scripts/ci-docs-only.sh treats as documentation" \
  "$t: crates/hyperme-core/src/lib.rs docs/PRD.md"
check "a document reached through .. fails (711, AC-4)" 1 "the build read docs/PRD.md" \
  "$t: crates/hyperme-core/src/../../../docs/PRD.md"
check "an absolute path to a document fails (711, AC-4)" 1 "the build read README.md" \
  "$t: $root/README.md"
check "a document on a continued line fails (711, AC-4)" 1 "the build read docs/PRD.md" \
  "$t: crates/hyperme-core/src/lib.rs \\
 docs/PRD.md"
check "a document in a second .d file fails (711, AC-4)" 1 "the build read docs/PRD.md" \
  "$t: crates/hyperme-core/src/lib.rs" "$t: docs/PRD.md"
check "the document the rule lists as code passes (711, AC-4)" 0 "" \
  "$t: docs/config-rollback.md"
check "files outside the repository are not asked about (711, AC-4)" 0 "" \
  "$t: /etc/hosts $HOME/.cargo/registry/src/x/lib.rs"
check "a path with an escaped space, to nothing, is skipped (711, AC-4)" 0 "" \
  "$t: docs/no\\ such\\ file.md crates/hyperme-core/src/lib.rs"
# A .d file restored from another run's cache is older than the job: not this build.
rm -rf "$work/target" && mkdir -p "$work/target/debug/deps"
printf '%s\n' "$t: docs/PRD.md" > "$work/target/debug/deps/old.d"
printf '%s\n' "$t: crates/hyperme-core/src/lib.rs" > "$work/target/debug/deps/new.d"
touch -t 202501010000 "$work/target/debug/deps/old.d"
out=$(cd "$root" && sh "$here/ci-build-reads.sh" "$work/target" "$work/start" 2>&1) \
  || { echo "FAIL: an old .d file from a cache was read: $out" >&2; failures=$((failures + 1)); }
# No .d file at all: the check saw no build, which fails rather than passing on nothing.
rm -rf "$work/target" && mkdir -p "$work/target"
if out=$(cd "$root" && sh "$here/ci-build-reads.sh" "$work/target" "$work/start" 2>&1); then
  echo "FAIL: no .d file passes: $out" >&2
  failures=$((failures + 1))
fi

# The wiring: both Rust jobs mark the start before the cache is restored, and run the check after
# their tests, with nothing that lets it fail quietly.
ci="$root/.github/workflows/ci.yml"
for job in rust-linux rust-macos; do
  steps=$(awk -v job="  $job:" '$0 == job { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$ci")
  # shellcheck disable=SC2016  # the dollar signs are the workflow's
  mark=$(printf '%s\n' "$steps" | grep -n 'touch "$RUNNER_TEMP/build-start"' | cut -d: -f1 | head -1)
  cache=$(printf '%s\n' "$steps" | grep -n 'Swatinem/rust-cache' | cut -d: -f1 | head -1)
  test=$(printf '%s\n' "$steps" | grep -n 'ci-quarantine.sh run' | cut -d: -f1 | head -1)
  # shellcheck disable=SC2016  # the dollar signs are the workflow's
  run=$(printf '%s\n' "$steps" | grep -n 'sh "$GITHUB_WORKSPACE/scripts/ci-build-reads.sh" target "$RUNNER_TEMP/build-start"$' | cut -d: -f1 | head -1)
  if [ -z "$mark" ] || [ -z "$cache" ] || [ "$mark" -ge "$cache" ]; then
    echo "FAIL: $job does not mark the build's start before the cache is restored" >&2
    failures=$((failures + 1))
  fi
  if [ -z "$run" ] || [ -z "$test" ] || [ "$run" -le "$test" ]; then
    echo "FAIL: $job does not run scripts/ci-build-reads.sh after its tests" >&2
    failures=$((failures + 1))
  fi
  block=$(printf '%s\n' "$steps" | awk '/- name: Files the build read/ { on = 1; print; next } on && /^      - / { exit } on')
  case "$block" in
    *continue-on-error* | *"|| true"* | *"if:"*)
      echo "FAIL: $job lets the build-reads check fail quietly: $block" >&2
      failures=$((failures + 1)) ;;
  esac
done

if [ "$failures" -gt 0 ]; then
  echo "ci-build-reads: $failures failed" >&2
  exit 1
fi
echo "ci-build-reads: all passed"
