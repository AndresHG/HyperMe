#!/bin/sh
# Tests scripts/ci-docs-only.sh, which lets a documentation-only pull request skip the Rust and
# page jobs (issue 672). The costly mistake is a code change read as documentation, which
# would merge untested, so most cases here are code that must print `true`.
#
#   sh scripts/test-ci-docs-only.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
classify="$root/scripts/ci-docs-only.sh"
failures=0

# expect <true|false> <name> <path>...
expect() {
  want=$1 name=$2
  shift 2
  got=$(printf '%s\n' "$@" | sh "$classify")
  if [ "$got" != "$want" ]; then
    echo "FAIL: $name: expected $want, got $got" >&2
    failures=$((failures + 1))
  fi
}

# AC-1: documentation only.
expect false "a document" docs/PRD.md
expect false "a nested document" docs/research/2026-12-08-how-we-build.md
expect false "a mock-up" docs/ux/hyper.html
expect false "a spec" specs/391-dot-quick-sheet/spec.md
expect false "agent instructions" .claude/agents/reviewer.md
expect false "root Markdown" README.md
expect false "several documents" docs/PRD.md specs/README.md CLAUDE.md CHANGELOG.md

# AC-2: anything else is code.
expect true "Rust" crates/hyperme-core/src/lib.rs
expect true "a document beside code" docs/PRD.md crates/hyperme-core/src/lib.rs
expect true "code beside a document" app/web/src/home/Home.svelte docs/PRD.md
expect true "a workflow" .github/workflows/ci.yml
expect true "the pull request template" .github/pull_request_template.md
expect true "a crate's README" crates/hyperme-quality/README.md
expect true "the manifest" Cargo.toml
expect true "the lockfile" Cargo.lock
expect true "the licence policy" deny.toml
expect true "a licence" LICENSE-MIT
expect true "a script" scripts/bundle-macos.sh
expect true "Cargo's config" .cargo/config.toml
expect true "a spike" spikes/flowbench/src/main.rs
expect true "a root file that is not Markdown" notes.txt
expect true "a folder whose name starts like docs" docs-tools/run.sh
expect true "a folder named docs inside code" app/docs/page.md
expect true "a Markdown-like name" README.md.sh
expect true "a path git quoted" '"docs/caf\303\251.md"'
expect true "a document a test compiles in" docs/config-rollback.md

# AC-2: nothing to read is not proof of documentation.
got=$(: | sh "$classify")
[ "$got" = true ] || { echo "FAIL: an empty list: expected true, got $got" >&2; failures=$((failures + 1)); }
got=$(printf '\n\n' | sh "$classify")
[ "$got" = true ] || { echo "FAIL: blank lines only: expected true, got $got" >&2; failures=$((failures + 1)); }
# A last line without a newline is still read.
got=$(printf 'docs/PRD.md\nCargo.toml' | sh "$classify")
[ "$got" = true ] || { echo "FAIL: no final newline: expected true, got $got" >&2; failures=$((failures + 1)); }

# AC-3: every file a Rust source compiles in (include_str!, include_bytes!) must count as code,
# or a change to it would skip the test that reads it. The path is resolved from the source
# file's folder, as rustc does.
resolve() {
  # resolve <folder> <relative path>: prints the path from the repository root.
  out=$1
  rest=$2
  while [ -n "$rest" ]; do
    part=${rest%%/*}
    case "$rest" in */*) rest=${rest#*/} ;; *) rest= ;; esac
    case "$part" in
      "" | .) ;;
      ..) case "$out" in */*) out=${out%/*} ;; *) out= ;; esac ;;
      *) out=${out:+$out/}$part ;;
    esac
  done
  printf '%s\n' "$out"
}

# shellcheck disable=SC2016  # the dollar signs are Perl's
included=$(cd "$root" && git ls-files -z '*.rs' | xargs -0 perl -0777 -ne \
  'while (/include_(?:str|bytes)!\(\s*"([^"]+)"/g) { print "$ARGV\t$1\n" }')
[ -n "$included" ] || { echo "FAIL: found no include_str! in the tree; the check is broken" >&2; failures=$((failures + 1)); }
tab=$(printf '\t')
while IFS="$tab" read -r source relative; do
  [ -n "$source" ] || continue
  path=$(resolve "$(dirname "$source")" "$relative")
  if [ "$(printf '%s\n' "$path" | sh "$classify")" != true ]; then
    echo "FAIL: $source compiles in $path, which scripts/ci-docs-only.sh reads as documentation." >&2
    echo "      Add it to the documents the build reads in that script." >&2
    failures=$((failures + 1))
  fi
done <<LIST
$included
LIST

# The resolver itself.
[ "$(resolve crates/hyperme-core/tests ../../../docs/config-rollback.md)" = docs/config-rollback.md ] \
  || { echo "FAIL: resolve does not climb folders" >&2; failures=$((failures + 1)); }
[ "$(resolve app/src-tauri/src ./x/../y.md)" = app/src-tauri/src/y.md ] \
  || { echo "FAIL: resolve does not handle . and .." >&2; failures=$((failures + 1)); }

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-docs-only: all passed"
