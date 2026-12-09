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
expect true "the quarantine list" .config/quarantine.txt
expect true "nextest's configuration" .config/nextest.toml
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
# file's folder, as rustc does. Not covered: a test that opens a document when it runs
# (std::fs, Node's readFileSync). None does today; one that starts to must list the document in
# scripts/ci-docs-only.sh.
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

# included_paths: reads Rust file names (ended by NUL, relative to the current folder) and prints
# `file<TAB>path` for every include_str! and include_bytes! whose path is a plain string, on the
# macro's line or on the next (rustfmt wraps a long path).
included_paths() {
  # shellcheck disable=SC2016  # the dollar signs are Perl's
  xargs -0 perl -0777 -ne 'while (/include_(?:str|bytes)!\(\s*"([^"]+)"/g) { print "$ARGV\t$1\n" }'
}

# unreadable_paths: the same input; prints `file: text` for every use whose path is not a plain
# string (concat!, env!, a raw string). Such a path would pass unseen, so it fails until this
# check learns to read it. `\s*+` keeps the white space it matched: a plain `\s*` gives it back,
# and the look-ahead then sees a wrapped path's line break instead of its quote (issue 709).
unreadable_paths() {
  # shellcheck disable=SC2016
  xargs -0 perl -0777 -ne \
    'while (/include_(?:str|bytes)!\(\s*+(?!")(.{0,60})/gs) { ($a = $1) =~ s/\s+/ /g; print "$ARGV: $a\n" }'
}

# include_problems: the same input; prints one line for each use that is unreadable or that
# compiles in a file scripts/ci-docs-only.sh reads as documentation. Nothing printed is a pass.
include_problems() {
  list=$(mktemp)
  cat > "$list"
  unreadable_paths < "$list" | sed 's/^/not a plain string: /'
  tab=$(printf '\t')
  included_paths < "$list" | while IFS="$tab" read -r source relative; do
    path=$(resolve "$(dirname "$source")" "$relative")
    if [ "$(printf '%s\n' "$path" | sh "$classify")" != true ]; then
      echo "documentation compiled in: $source compiles in $path"
    fi
  done
  rm -f "$list"
}

# The repository's own sources.
[ -n "$(cd "$root" && git ls-files -z '*.rs' | included_paths)" ] \
  || { echo "FAIL: found no include_str! in the tree; the check is broken" >&2; failures=$((failures + 1)); }
problems=$(cd "$root" && git ls-files -z '*.rs' | include_problems)
if [ -n "$problems" ]; then
  echo "FAIL: include_str! or include_bytes! that the documentation rule cannot allow:" >&2
  echo "$problems" >&2
  echo "      A path must be a plain string, and a document the build reads must be listed in" >&2
  echo "      scripts/ci-docs-only.sh." >&2
  failures=$((failures + 1))
fi
# A link in a code folder that points at a document would hide the document's change.
links=$(cd "$root" && git ls-files -s | awk '$1 == "120000"')
if [ -n "$links" ]; then
  echo "FAIL: tracked symbolic links, which the documentation rule cannot follow:" >&2
  echo "$links" >&2
  failures=$((failures + 1))
fi

# The guard itself, on sources written for it. `crates/x/src/case.rs` is the file each time.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM
mkdir -p "$work/crates/x/src"
# guard <name> <words expected in the problem, or nothing for a pass> <Rust source>
guard() {
  printf '%s\n' "$3" > "$work/crates/x/src/case.rs"
  got=$(cd "$work" && printf 'crates/x/src/case.rs\0' | include_problems)
  if [ -z "$2" ]; then
    [ -z "$got" ] || { echo "FAIL: $1: expected a pass, got: $got" >&2; failures=$((failures + 1)); }
  else
    printf '%s' "$got" | grep -q "$2" \
      || { echo "FAIL: $1: expected a problem with '$2', got: ${got:-a pass}" >&2; failures=$((failures + 1)); }
  fi
}
guard "a plain path to code" "" 'const A: &str = include_str!("../../y/src/page.svelte");'
guard "a plain path to code, after a space" "" 'const A: &str = include_str!( "../../y/src/page.svelte");'
# Issue 709: rustfmt puts a long path on its own line.
guard "a wrapped plain path to code (709, AC-1)" "" 'const A: &str = include_str!(
    "../../y/src/a_component_with_a_long_name.svelte"
);'
guard "a wrapped plain path, bytes, deeper indent (709, AC-1)" "" 'fn f() {
        let _ = include_bytes!(

            "../../y/fixtures/long_name.bin"
        );
}'
guard "a wrapped concat! (709, AC-2)" "not a plain string: crates/x/src/case.rs: concat!" 'const A: &str = include_str!(
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/PRD.md")
);'
guard "a wrapped raw string (709, AC-2)" "not a plain string" 'const A: &str = include_str!(
    r"../../../docs/PRD.md"
);'
guard "a wrapped constant (709, AC-2)" "not a plain string" 'const A: &str = include_str!(
    PATH
);'
guard "concat! on the same line" "not a plain string" 'const A: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/x.md"));'
guard "a wrapped plain path to a document (709, AC-3)" "documentation compiled in: crates/x/src/case.rs compiles in docs/PRD.md" 'const A: &str = include_str!(
    "../../../docs/PRD.md"
);'
guard "a plain path to a document" "documentation compiled in" 'const A: &str = include_str!("../../../specs/27-voice-commands/spec.md");'
guard "the document the rule lists as code" "" 'const A: &str = include_str!(
    "../../../docs/config-rollback.md"
);'
guard "two uses, the second one bad" "documentation compiled in" 'const A: &str = include_str!("../../y/a.toml");
const B: &str = include_str!(
    "../../../README.md"
);'

# The resolver itself.
[ "$(resolve crates/hyperme-core/tests ../../../docs/config-rollback.md)" = docs/config-rollback.md ] \
  || { echo "FAIL: resolve does not climb folders" >&2; failures=$((failures + 1)); }
[ "$(resolve app/src-tauri/src ./x/../y.md)" = app/src-tauri/src/y.md ] \
  || { echo "FAIL: resolve does not handle . and .." >&2; failures=$((failures + 1)); }

# Issue 732, AC-1: a documentation-only pull request skips the Rust jobs, where the quarantine
# list is checked, so the plan checks it for such a pull request: an expired entry turns the
# plan red, and the CI gate with it. The plan job's steps, from its line to the next job's:
plan=$(awk '/^  plan:/ { on = 1; next } on && /^  [a-z][a-z-]*:/ { exit } on' "$root/.github/workflows/ci.yml")
step=$(printf '%s\n' "$plan" | awk '/^      - / { show = /Quarantine list/ } show')
want_step="      - name: Quarantine list (documentation only)
        if: steps.code.outputs.code == 'false'
        run: sh scripts/ci-quarantine.sh check"
[ "$(printf '%s\n' "$step" | grep -v '^ *#' | sed '/^ *$/d')" = "$want_step" ] \
  || { echo "FAIL: 732: the plan's quarantine step is not exactly '$want_step': $step" >&2; failures=$((failures + 1)); }
# It must come after the step that answers `code`, and nothing may let a failure pass.
printf '%s\n' "$plan" | awk '/- id: code/ { code = NR } /name: Quarantine list/ { q = NR } END { exit !(code && q > code) }' \
  || { echo "FAIL: 732: the quarantine step does not come after the code step" >&2; failures=$((failures + 1)); }
if printf '%s\n' "$plan" | grep -q 'continue-on-error'; then
  echo "FAIL: 732: the plan lets a failed step pass (continue-on-error)" >&2
  failures=$((failures + 1))
fi
# The fixture: a documentation-only change, with an expired entry in the list, gives a check that fails.
work=$(mktemp -d)
printf '%s\n' "all hyperme-core a::b @someone #1 2026-12-01" > "$work/list"
if [ "$(printf '%s\n' docs/PRD.md README.md | sh "$classify")" != false ] \
  || out=$(QUARANTINE_FILE="$work/list" QUARANTINE_TODAY=2026-12-09 sh "$root/scripts/ci-quarantine.sh" check 2>&1) \
  || ! printf '%s' "$out" | grep -q 'expired on 2026-12-01'; then
  echo "FAIL: 732: a documentation-only change with an expired entry passes" >&2
  failures=$((failures + 1))
fi
rm -rf "$work"

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-docs-only: all passed"
