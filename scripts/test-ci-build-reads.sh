#!/bin/sh
# Tests for scripts/ci-build-reads.sh (issue 711): the backstop that fails when the Rust build
# read a file the documentation rule treats as documentation. Each case writes `.d` files, as
# rustc does, into a made-up target folder and runs the check from the repository's root.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd -P)
failures=0
# case_end <name> <failures before>: the case's TAP line, so a CI record shows which cases ran.
case_end() { if [ "$failures" = "$2" ]; then echo "ok $1"; else echo "not ok $1"; fi; }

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
  # One TAP line per case, so a CI record shows which cases ran (on the Mac, the 816 ones).
  if [ "$got" != "$want" ]; then
    echo "FAIL: $name: exit $got, expected $want: $out" >&2
    failures=$((failures + 1))
    echo "not ok $name"
  elif [ -n "$words" ] && ! printf '%s' "$out" | grep -qF -- "$words"; then
    echo "FAIL: $name: expected '$words' in: $out" >&2
    failures=$((failures + 1))
    echo "not ok $name"
  else
    echo "ok $name"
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
  "$t: /etc/hosts $HOME/.cargo/registry/src/x/lib.rs crates/hyperme-core/src/lib.rs"
check "a build that read no file of the repository fails (711, review 5)" 1 "the check saw nothing" \
  "$t: /etc/hosts"
check "an env-dep line is not a path (711, review 5)" 0 "" \
  "$t: crates/hyperme-core/src/lib.rs
# env-dep:CARGO_PKG_NAME=hyperme-core"
check "a relative path to nothing fails: the wrong folder (711, review 5)" 1 "docs/no such file.md names nothing from here" \
  "$t: docs/no\\ such\\ file.md crates/hyperme-core/src/lib.rs"
# Issue 816 (plan T-2, AC-8): on a Mac's case-insensitive disk a path written in another letter
# case names the same file. It is judged by the case git keeps, so `DOCS/PRD.md` is docs/PRD.md
# and fails; on Linux the same path names nothing, which fails as the wrong folder.
if [ "$(uname -s)" = Darwin ]; then
  check "a document in another letter case fails on the Mac (816)" 1 \
    "the build read docs/PRD.md, which scripts/ci-docs-only.sh treats as documentation" \
    "$t: crates/hyperme-core/src/lib.rs DOCS/PRD.md"
  check "an absolute path to a document in another letter case fails on the Mac (816)" 1 \
    "the build read README.md" \
    "$t: $root/readme.MD"
  check "a document under the repository's folder in another letter case fails on the Mac (816)" 1 \
    "the build read docs/PRD.md" \
    "$t: $(printf '%s' "$root" | tr '[:lower:]' '[:upper:]')/docs/PRD.md"
  check "code in another letter case is still code on the Mac (816)" 0 "" \
    "$t: CRATES/hyperme-core/src/lib.rs"
else
  check "a document in another letter case names nothing on Linux (816)" 1 "DOCS/PRD.md names nothing from here" \
    "$t: crates/hyperme-core/src/lib.rs DOCS/PRD.md"
fi
check "an absolute path to nothing is skipped (711, review 5)" 0 "" \
  "$t: $root/target/gone.rs crates/hyperme-core/src/lib.rs"
# Run from another folder than cargo's, the relative paths name nothing: it fails.
rm -rf "$work/target" && mkdir -p "$work/target/debug/deps"
printf '%s\n' "$t: crates/hyperme-core/src/lib.rs docs/PRD.md" > "$work/target/debug/deps/x.d"
before=$failures
if out=$(cd "$root/crates" && sh "$here/ci-build-reads.sh" "$work/target" "$work/start" 2>&1); then
  echo "FAIL: run from the wrong folder, it passes: $out" >&2
  failures=$((failures + 1))
fi
case_end "run from the wrong folder, it fails (711)" "$before"
# A .d file restored from another run's cache is older than the job: not this build.
rm -rf "$work/target" && mkdir -p "$work/target/debug/deps"
printf '%s\n' "$t: docs/PRD.md" > "$work/target/debug/deps/old.d"
printf '%s\n' "$t: crates/hyperme-core/src/lib.rs" > "$work/target/debug/deps/new.d"
touch -t 202501010000 "$work/target/debug/deps/old.d"
before=$failures
out=$(cd "$root" && sh "$here/ci-build-reads.sh" "$work/target" "$work/start" 2>&1) \
  || { echo "FAIL: an old .d file from a cache was read: $out" >&2; failures=$((failures + 1)); }
case_end "an old .d file from a cache is not read (711)" "$before"
# No .d file at all: the check saw no build, which fails rather than passing on nothing.
rm -rf "$work/target" && mkdir -p "$work/target"
before=$failures
if out=$(cd "$root" && sh "$here/ci-build-reads.sh" "$work/target" "$work/start" 2>&1); then
  echo "FAIL: no .d file passes: $out" >&2
  failures=$((failures + 1))
fi
case_end "no .d file at all fails (711)" "$before"

# Links (the verifier and the reviewer of PR 802): a link at a documentation path can be
# repointed by a documentation-only change, so any link git keeps at such a path fails, read or
# not, and a file is documentation if it is as written or where it leads. Each case runs in a
# small made-up repository of its own, with its links made by <setup>.
fake="$work/repo"
# linked <name> <expected exit> <words expected, or nothing> <dependencies> <setup>
linked() {
  rm -rf "$fake"
  mkdir -p "$fake/scripts" "$fake/docs" "$fake/crates/x/src" "$fake/target/debug/deps"
  cp "$here/ci-build-reads.sh" "$here/ci-docs-only.sh" "$fake/scripts/"
  : > "$fake/crates/x/src/lib.rs"
  echo code > "$fake/crates/x/src/data.txt"
  echo doc > "$fake/docs/real.md"
  (cd "$fake" && git init -q && eval "$5" && { git add -A 2> /dev/null || :; })
  printf '%s\n' "$fake/target/debug/deps/x.d: $4" > "$fake/target/debug/deps/x.d"
  got=0
  before=$failures
  out=$(cd "$fake" && sh scripts/ci-build-reads.sh target "$work/start" 2>&1) || got=$?
  if [ "$got" != "$2" ]; then
    echo "FAIL: $1: exit $got, expected $2: $out" >&2
    failures=$((failures + 1))
  elif [ -n "$3" ] && ! printf '%s' "$out" | grep -qF -- "$3"; then
    echo "FAIL: $1: expected '$3' in: $out" >&2
    failures=$((failures + 1))
  fi
  case_end "$1" "$before"
}
linked "a link under docs/ to a code file, read by the build, fails (711, verifier)" 1 \
  "docs/link.md" "crates/x/src/lib.rs docs/link.md" \
  "ln -s ../crates/x/src/data.txt docs/link.md"
linked "the same link reached through .. fails (711, verifier)" 1 \
  "docs/link.md" "crates/x/src/../../../docs/link.md crates/x/src/lib.rs" \
  "ln -s ../crates/x/src/data.txt docs/link.md"
linked "a link under docs/ midway in a chain of file links fails (711, review 7)" 1 \
  "a link at docs/hop.txt" "crates/x/src/lib.rs crates/x/src/inc.txt" \
  "ln -s ../crates/x/src/data.txt docs/hop.txt && ln -s ../../../docs/hop.txt crates/x/src/inc.txt"
linked "a linked folder under docs/ midway fails (711, review 7)" 1 \
  "a link at docs/d" "crates/x/src/lib.rs crates/l/data.txt" \
  "ln -s ../crates/x/src docs/d && ln -s ../docs/d crates/l"
linked "a link under docs/ the build did not read still fails (711, review 7)" 1 \
  "a link at docs/link.md" "crates/x/src/lib.rs" \
  "ln -s ../crates/x/src/data.txt docs/link.md"
linked "a link in code to a document fails (711, verifier)" 1 \
  "the build read docs/real.md" "crates/x/src/lib.rs crates/x/src/doc_link.txt" \
  "ln -s ../../../docs/real.md crates/x/src/doc_link.txt"
linked "a link in code to code passes (711, verifier)" 0 \
  "2 files of the repository" "crates/x/src/lib.rs crates/x/src/code_link.txt" \
  "ln -s data.txt crates/x/src/code_link.txt"
linked "a folder that is not a git repository fails: its links cannot be listed (711, review 7)" 1 \
  "cannot list" "crates/x/src/lib.rs" "rm -rf .git"

# The wiring: both Rust jobs mark the start before the cache is restored, and run the check as
# their last step, so every compile of the job is seen; the Mac job checks spikes/flowbench too.
ci="$root/.github/workflows/ci.yml"
for job in rust-linux rust-macos; do
  before=$failures
  steps=$(awk -v job="  $job:" '$0 == job { on = 1; next } on && /^  [a-z#][a-z-]*/ && !/^  #/ { exit } on' "$ci")
  # shellcheck disable=SC2016  # the dollar signs are the workflow's
  mark=$(printf '%s\n' "$steps" | grep -n 'touch "$RUNNER_TEMP/build-start"' | cut -d: -f1 | head -1)
  cache=$(printf '%s\n' "$steps" | grep -n 'Swatinem/rust-cache' | cut -d: -f1 | head -1)
  if [ -z "$mark" ] || [ -z "$cache" ] || [ "$mark" -ge "$cache" ]; then
    echo "FAIL: $job does not mark the build's start before the cache is restored" >&2
    failures=$((failures + 1))
  fi
  last=$(printf '%s\n' "$steps" | awk '/^      - / { block = "" } { block = block $0 "\n" } END { printf "%s", block }')
  case "$last" in
    "      - name: Files the build read (issue 711)"*) ;;
    *) echo "FAIL: $job's last step is not the build-reads check: $last" >&2; failures=$((failures + 1)) ;;
  esac
  # shellcheck disable=SC2016  # the dollar signs are the workflow's
  want='sh "$GITHUB_WORKSPACE/scripts/ci-build-reads.sh" target "$RUNNER_TEMP/build-start"'
  printf '%s' "$last" | grep -qF "$want" \
    || { echo "FAIL: $job's check does not run '$want'" >&2; failures=$((failures + 1)); }
  case "$last" in
    *continue-on-error* | *"|| true"* | *"if:"*)
      echo "FAIL: $job lets the build-reads check fail quietly: $last" >&2
      failures=$((failures + 1)) ;;
  esac
  case_end "$job runs the build-reads check last, from the build's start (711)" "$before"
done
before=$failures
macos=$(awk '$0 == "  rust-macos:" { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$ci")
# shellcheck disable=SC2016  # the dollar signs are the workflow's
printf '%s\n' "$macos" | grep -qF 'cd spikes/flowbench && sh "$GITHUB_WORKSPACE/scripts/ci-build-reads.sh" target "$RUNNER_TEMP/build-start"' \
  || { echo "FAIL: rust-macos does not check what spikes/flowbench's build read" >&2; failures=$((failures + 1)); }
case_end "rust-macos checks what spikes/flowbench's build read (711)" "$before"

if [ "$failures" -gt 0 ]; then
  echo "ci-build-reads: $failures failed" >&2
  exit 1
fi
echo "ci-build-reads: all passed"
