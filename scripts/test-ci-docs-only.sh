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
expect false "several documents" docs/PRD.md specs/README.md CLAUDE.md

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
# Issue 994, AC-5: upgrade_fixtures.rs reads the changelog when it runs; a version dated there
# with no fixture turned master red through a documentation-only pull request (PR 989).
expect true "the changelog a test reads (994, AC-5)" CHANGELOG.md
expect true "the changelog beside documents (994, AC-5)" docs/PRD.md CHANGELOG.md
# Issue 1422: on `master` nothing else would run the test that reads it.
expect true "the hands-on steps a test reads (1422, AC-2)" docs/results/0-3-1-hands-on-steps.md
expect false "another version's steps" docs/results/0-3-5-hands-on-steps.md
# Issue 711, AC-3: Rust is code wherever it sits, so `include!` and `#[path]` cannot reach a
# Rust file that the rule reads as documentation.
expect true "Rust under docs (711, AC-3)" docs/snippets/example.rs
expect true "Rust under specs (711, AC-3)" specs/27-voice-commands/router.rs
expect true "Rust under .claude (711, AC-3)" .claude/x.rs

# AC-2: nothing to read is not proof of documentation.
got=$(: | sh "$classify")
[ "$got" = true ] || { echo "FAIL: an empty list: expected true, got $got" >&2; failures=$((failures + 1)); }
got=$(printf '\n\n' | sh "$classify")
[ "$got" = true ] || { echo "FAIL: blank lines only: expected true, got $got" >&2; failures=$((failures + 1)); }
# A last line without a newline is still read.
got=$(printf 'docs/PRD.md\nCargo.toml' | sh "$classify")
[ "$got" = true ] || { echo "FAIL: no final newline: expected true, got $got" >&2; failures=$((failures + 1)); }

# AC-3: every file a Rust source compiles in (include_str!, include_bytes!, include!) must count
# as code, or a change to it would skip the test that reads it. The path is resolved from the
# source file's folder, as rustc does. Not covered: a test that opens a document when it runs
# (std::fs, Node's readFileSync). Two do: upgrade_fixtures.rs reads CHANGELOG.md (issue 994),
# and test-hands-on.sh the steps of 0.3.1 (issue 1422), which scripts/ci-docs-only.sh lists; another that starts to must be listed there too.
resolve() {
  # resolve <folder> <relative path>: prints the path from the repository root.
  out=$1
  rest=$2
  while [ -n "$rest" ]; do
    part=${rest%%/*}
    case "$rest" in */*) rest=${rest#*/} ;; *) rest= ;; esac
    case "$part" in
      "" | .) ;;
      # Above the root, `..` stays, so the caller can refuse the path (issue 711).
      ..) case "$out" in "" | .. | ../*) out=${out:+$out/}.. ;; */*) out=${out%/*} ;; *) out= ;; esac ;;
      *) out=${out:+$out/}$part ;;
    esac
  done
  printf '%s\n' "$out"
}

# rust_uses: reads Rust file names (ended by NUL, relative to the current folder) and prints one
# line for each place that can pull a file into the build:
#
#   file<TAB>plain<TAB>kind<TAB>path   the shape this check can read, its kind and its path
#   file<TAB>unreadable<TAB>text       anything else
#
# It fails safe (issue 711). The search runs on a blanked copy of each file, in which comments
# and whole string and character literals are spaces of the same length, so no comment, string
# or raw identifier (`r#include`, `r#path`) can hide a use. On that copy it finds every word
# `include`, `include_str` and `include_bytes`, whatever comes before or after it (a call, a
# `use`, a rename), and every attribute `#[...]` or `#![...]` with the word `path` anywhere inside
# its brackets, `cfg_attr` included. Each must be the narrow shape in the original text: the
# macro, `!`, a bracket, a plain string, the closing bracket (spaces allowed between them); or
# `#[path = "plain"]`. A plain string has no `\` and no line break, which could change where it
# points (issue 711, AC-2). Anything else is unreadable and fails, rather than this check
# learning every shape Rust allows. `kind` is `include`, `include_str`, `include_bytes` or
# `path`.
rust_uses() {
  # shellcheck disable=SC2016  # the dollar signs are Perl's
  xargs -0 perl -0777 -ne '
    my $plain = qr/"([^"\\\n]*)"/;
    (my $b = $_) =~ s{
        //[^\n]*
      | (?<block>/\*(?:[^/*]++|/(?!\*)|\*(?!/)|(?&block))*\*/)
      | (?<![\w\x80-\xff\x27])[bc]?r(\#*)".*?"\g{-1}\w*
      | "(?:[^"\\]++|\\.)*"\w*
      | \x27(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]{1,6}\}|.)|[^\x27\\\n\x80-\xff]|[\xc0-\xf7][\x80-\xbf]+)\x27\w*
    }{ (my $s = $&) =~ s/[^\n]/ /g; $s }gsex;
    # A quote or comment left open means the copy lost step with Rust: the whole file is unreadable.
    # Front matter, and a shebang line (a `#` that starts no attribute), are skipped by rustc, so
    # their text could open a string here.
    # A byte outside ASCII in code may be Unicode white space, which rustc skips; a `#` that
    # does not start an attribute may become one inside a macro.
    if ($b =~ m{"|/\*|[^\x00-\x7f]} || /\A\s*-/
        || $b =~ /(?<!\br)#(?!\s*!?\s*\[)/) {
      print "$ARGV\tunreadable\ta string or comment this check cannot follow\n";
      next;
    }
    while ($b =~ /\binclude(?:_str|_bytes)?\b|#\s*!?\s*\[/g) {
      my ($at, $end) = ($-[0], $+[0]);
      my $kind = "include";
      if (substr($b, $at, 1) eq "#") {
        my ($depth, $i) = (1, $end);
        while ($depth && $i < length $b) {
          my $c = substr($b, $i++, 1);
          $depth += $c eq "[" ? 1 : $c eq "]" ? -1 : 0;
        }
        # A macro can put `path` outside the brackets: `#[$a = "..."]` with `$a` given `path`.
        next unless substr($b, $end, $i - $end) =~ /\b(?:path|debugger_visualizer)\b|\$/;
        $kind = "path";
      }
      pos = $at;
      if ($kind eq "include" && /\G(include(?:_str|_bytes)?)\s*!\s*[(\[{]\s*$plain\s*[)\]}]/) {
        print "$ARGV\tplain\t$1\t$2\n";
      } elsif ($kind eq "path" && /\G#\s*\[\s*path\s*=\s*$plain\s*\]/) {
        print "$ARGV\tplain\tpath\t$1\n";
      } else {
        (my $show = substr($_, $at, 60)) =~ s/\s+/ /g;
        print "$ARGV\tunreadable\t$show\n";
      }
    }' || echo "-	unreadable	the search itself failed"
}

# include_problems: the same input; prints one line for each use that is unreadable or that
# compiles in a file scripts/ci-docs-only.sh reads as documentation. Nothing printed is a pass.
# A `#[path]` or `include!` must name a `.rs` file, which the rule reads as code wherever it is
# and which this check reads in turn: a `#[path]` folder changes inside an inline `mod {}` block,
# which a text search cannot follow. An `include_str!` or `include_bytes!` path must be a file in
# the repository, found from the source file's folder: rustc resolves a path in a macro from
# where the macro is called, so a path read from the wrong folder almost always names nothing.
# It misses only a `macro_rules!` whose literal path names a file from where the macro is
# defined while the same path, from where it is called, names a document: a known limit.
# A path above the repository, or an absolute one, is refused.
include_problems() {
  tab=$(printf '\t')
  rust_uses | while IFS="$tab" read -r source how kind relative; do
    if [ "$how" != plain ]; then
      echo "not a plain string: $source: $kind${relative:+ $relative}"
      continue
    fi
    case "$kind $relative" in
      "path "*.rs) continue ;;
      "include "*.rs) ;;
      path* | "include "*)
        echo "not a plain string: $source: $kind names $relative, not a .rs file"
        continue ;;
    esac
    case "$relative" in
      /*) echo "not a plain string: $source: $kind names an absolute path, $relative"; continue ;;
    esac
    path=$(resolve "$(dirname "$source")" "$relative")
    case "$path" in
      .. | ../*) echo "not a plain string: $source: $kind climbs above the repository: $relative"; continue ;;
    esac
    if [ ! -f "$path" ]; then
      echo "not in the repository: $source: $kind names $relative, which is not a file at $path"
      continue
    fi
    if [ "$(printf '%s\n' "$path" | sh "$classify")" != true ]; then
      echo "documentation compiled in: $source compiles in $path"
    fi
  done
}

# The repository's own sources.
[ -n "$(cd "$root" && git ls-files -z '*.rs' | rust_uses | grep "$(printf '\tplain\tinclude_str\t')")" ] \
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
# The files the cases point at exist, as an include's target must (issue 711).
for f in crates/y/src/page.svelte crates/y/src/a_component_with_a_long_name.svelte \
  crates/y/fixtures/long_name.bin crates/y/a.toml crates/y/src/generated.rs docs/PRD.md \
  docs/config-rollback.md docs/generated.txt docs/snippets/example.rs README.md \
  specs/27-voice-commands/spec.md specs/x/table.txt; do
  mkdir -p "$work/$(dirname "$f")"
  : > "$work/$f"
done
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
guard "a wrapped concat! (709, AC-2)" "not a plain string: crates/x/src/case.rs: include_str!( concat!" 'const A: &str = include_str!(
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

# Issue 711, AC-1: the other shapes of the same macro, resolved like the plain one.
guard "braces, at a document (711, AC-1)" "documentation compiled in: crates/x/src/case.rs compiles in docs/PRD.md" 'const A: &str = include_str!{"../../../docs/PRD.md"};'
guard "square brackets, at a document (711, AC-1)" "documentation compiled in" 'const A: &str = include_str!["../../../docs/PRD.md"];'
guard "a space before the bracket, at a document (711, AC-1)" "documentation compiled in" 'const A: &str = include_str! ("../../../docs/PRD.md");'
guard "a space before the bang, at a document (711, AC-1)" "documentation compiled in" 'const A: &[u8] = include_bytes !("../../../docs/PRD.md");'
guard "std:: before the name, at a document (711, AC-1)" "documentation compiled in" 'const A: &str = std::include_str!("../../../docs/PRD.md");'
guard "core:: and a wrapped path, at a document (711, AC-1)" "documentation compiled in" 'const A: &[u8] = ::core::include_bytes! {
    "../../../specs/27-voice-commands/spec.md"
};'
guard "braces, at code (711, AC-1)" "" 'const A: &str = include_str!{"../../y/src/page.svelte"};'
guard "square brackets, at code (711, AC-1)" "" 'const A: &str = include_str!["../../y/src/page.svelte"];'
guard "spaces around the bang, at code (711, AC-1)" "" 'const A: &str = include_str ! ("../../y/src/page.svelte");'
# Fails safe: a shape the guard cannot read fails, whatever it points at.
guard "a renamed use (711, AC-1)" "not a plain string: crates/x/src/case.rs: include_str as" 'use std::include_str as inc;
const A: &str = inc!("../../../docs/PRD.md");'
# shellcheck disable=SC2016  # Rust source, not shell
guard "a macro that wraps it (711, AC-1)" "not a plain string" 'macro_rules! doc { ($p:literal) => { include_str!($p) }; }
const A: &str = doc!("../../../docs/PRD.md");'
guard "a comment inside the brackets (711, AC-1)" "not a plain string" 'const A: &str = include_str!(/* the page */ "../../y/src/page.svelte");'
guard "a bracket left open (711, AC-1)" "not a plain string" 'const A: &str = include_str!("../../y/src/page.svelte" ;'
# Issue 711, AC-2: an escape or a line break in the path could hide where it points.
guard "an escaped dot (711, AC-2)" "not a plain string" 'const A: &str = include_str!("../../\x2e./docs/PRD.md");'
guard "a line continuation (711, AC-2)" "not a plain string: crates/x/src/case.rs: include_str!(" 'const A: &str = include_str!("../../../\
    docs/PRD.md");'
guard "a line break inside the string (711, AC-2)" "not a plain string: crates/x/src/case.rs: include_str!(" 'const A: &str = include_str!("../../../docs/
PRD.md");'
guard "an escaped quote (711, AC-2)" "not a plain string" 'const A: &str = include_str!("../../y/a\"b.txt");'
# Issue 711, AC-3: include! is resolved like include_str!; #[path] must name Rust.
guard "include! at a document (711, AC-3)" "not a plain string: crates/x/src/case.rs: include names ../../../docs/generated.txt, not a .rs file" 'include!("../../../docs/generated.txt");'
guard "include! at Rust under docs (711, AC-3)" "" 'include!("../../../docs/snippets/example.rs");'
guard "include! at code (711, AC-3)" "" 'include!("../../y/src/generated.rs");'
guard "include! of generated code, unreadable (711, AC-3)" "not a plain string" 'include!(concat!(env!("OUT_DIR"), "/x.rs"));'
guard "include! with a space, not Rust (711, AC-3)" "not a .rs file" 'include! ("../../../specs/x/table.txt");'
guard "#[path] at Rust under docs (711, AC-3)" "" '#[path = "../../../docs/snippets/example.rs"]
mod example;'
guard "#[path] at Rust in the crate (711, AC-3)" "" '#[path = "unix/mod.rs"] mod imp;'
guard "#[path] at a file that is not Rust (711, AC-3)" "not a plain string" '#[path = "../../../docs/module.txt"]
mod example;'
guard "#[path] in cfg_attr (711, AC-3)" "not a plain string" '#[cfg_attr(unix, path = "../../../docs/snippets/example.rs")]
mod example;'
guard "#[path] with an escape (711, AC-3)" "not a plain string" '#[path = "..\x2f../docs/m.rs"] mod m;'
# Review of 711: a bare `include`, renamed or with a comment before `!`.
guard "a renamed bare include (711, review)" "not a plain string" 'use std::include as inc;
inc!("../../../docs/generated.txt");'
guard "a bare include named by its path (711, review)" "not a plain string" 'use std::include;'
guard "a bare include in braces (711, review)" "not a plain string" 'use core::{include as inc};'
guard "a block comment before the bang (711, review)" "not a plain string" 'include /* x */ !("../../../docs/snippets/example.rs");'
guard "a line comment before the bang (711, review)" "not a plain string" 'include // x
!("../../../docs/snippets/example.rs");'
guard "cfg_attr with a bracket in a string (711, review)" "not a plain string" '#[cfg_attr(feature = "a]", path = "../../../docs/m.rs")] mod m;'
# Review of 711: a path read from the wrong folder, above the root or absolute.
guard "a path to nothing (711, review)" "not in the repository: crates/x/src/case.rs: include_str names ../docs/PRD.md" 'const A: &str = include_str!("../docs/PRD.md");'
guard "a path above the repository (711, review)" "climbs above the repository" 'const A: &str = include_str!("../../../../HyperMe/docs/PRD.md");'
guard "an absolute path (711, review)" "an absolute path" 'const A: &[u8] = include_bytes!("/etc/hosts");'
guard "include! of a missing Rust file (711, review)" "not in the repository" 'include!("../../y/src/missing.rs");'
# The second review: a comment, a string or a raw identifier must hide nothing.
guard "a bare include renamed by a plain use (711, review 2)" "not a plain string: crates/x/src/case.rs: include as inc" 'use include as inc;
inc!("../../../docs/generated.txt");'
guard "a block comment before a renamed include (711, review 2)" "not a plain string" 'use core::{/* x */ include as inc};'
guard "a line comment before a renamed include (711, review 2)" "not a plain string" 'use core::
// c
include as inc;'
guard "a raw identifier in a use (711, review 2)" "not a plain string" 'use core::r#include as inc;'
guard "a raw identifier in a path attribute (711, review 2)" "not a plain string: crates/x/src/case.rs: .*r#path = " '#[r#path = "../../../docs/m.txt"] mod m;'
guard "cfg_attr with a bracket in a comment (711, review 2)" "not a plain string" '#[cfg_attr(unix, /* ] */ path = "../../docs/m.txt")] mod m;'
guard "cfg_attr with a bracket character (711, review 2)" "not a plain string" "#[cfg_attr(feature = \"a\", doc = ']', path = \"../../docs/m.txt\")] mod m;"
guard "cfg_attr with brackets inside (711, review 2)" "not a plain string" '#[cfg_attr(unix, tool[1], path = "../../docs/m.txt")] mod m;'
guard "a comment between the hash and the bracket (711, review 2)" "not a plain string" '# /* x */ [path = "../../../docs/snippets/example.rs"] mod m;'
# The third review: a literal too long for the copy, and a path attribute a macro builds.
long=$(awk 'BEGIN { while (n++ < 70000) printf "a" }')
guard "a 70000-character string before a document (711, review 3)" "documentation compiled in" "pub const BIG: &str = \"$long\";
pub const A: &str = include_str!(\"../../../docs/PRD.md\");"
guard "a 70000-character comment before a document (711, review 3)" "documentation compiled in" "/* $long \" */
pub const A: &str = include_str!(\"../../../docs/PRD.md\"); // \""
guard "a string left open (711, review 3)" "a string or comment this check cannot follow" 'const A: &str = "open;'
# shellcheck disable=SC2016  # the dollar sign is Rust's
guard "a path attribute built from an ident (711, review 3)" "not a plain string" 'macro_rules! m { ($a:ident) => { #[$a = "../../../docs/x.txt"] mod z; } }
m!(path);'
# shellcheck disable=SC2016  # the dollar sign is Rust's
guard "a path attribute built from a meta (711, review 3)" "not a plain string" 'macro_rules! m { ($a:meta) => { #[$a] mod z; } }
m!(path = "../../../docs/x.txt");'
guard "a non-ASCII name before r# (edition 2018) (711, review 3)" "cannot follow" 'm!(ér#"x" {pub const A: &str = include_str!("../../../docs/PRD.md");} "y"#);'
# The fourth review: what rustc skips or joins that a text search reads otherwise.
# shellcheck disable=SC2016  # the dollar signs are Rust's
guard "a lifetime ending in r before a quote (711, review 4)" "documentation compiled in" 'macro_rules! m { ($($t:tt)*) => {}; }
m!('"'"'br"a\" ");
pub const A: &str = include_str!("../../../docs/PRD.md"); // "'
guard "a literal suffix r before a quote (711, review 4)" "documentation compiled in" 'm!("x"r"a\" ");
pub const A: &str = include_str!("../../../docs/PRD.md"); // "'
guard "a raw string's suffix r before a quote (711, review 4)" "documentation compiled in" 'm!(r"x"r"a\" ");
pub const A: &str = include_str!("../../../docs/PRD.md"); // "'
guard "Unicode white space before r (711, review 4)" "cannot follow" 'm!(‎r"\");
pub const A: &str = include_str!("../../../docs/PRD.md"); // "'
guard "a shebang line (711, review 4)" "cannot follow" '#! "
pub const A: &str = include_str!("../../../docs/PRD.md"); // "'
guard "front matter (711, review 4)" "cannot follow" '---
"
---
pub const A: &str = include_str!("../../../docs/PRD.md"); // "'
# shellcheck disable=SC2016  # the dollar signs are Rust's
guard "an attribute's brackets given to a macro (711, review 4)" "cannot follow" 'macro_rules! m { ($b:tt) => { # $b pub mod z; }; }
m!([path = "../../../docs/notes.md"]);'
# shellcheck disable=SC2016  # the dollar signs are Rust's
guard "an attribute's hash given to a macro (711, review 4)" "cannot follow" 'macro_rules! m { ($h:tt) => { $h [path = "../../../docs/notes.md"] pub mod z; }; }
m!(#);'
guard "debugger_visualizer reads a file (711, review 4)" "not a plain string" '#![debugger_visualizer(gdb_script_file = "../../../docs/gdb.md")]'
guard "a raw identifier still passes (711, review 4)" "" 'fn r#match() {}
const A: &str = include_str!("../../y/src/page.svelte");'
# Comments, strings and lifetimes that only mention the words pass.
guard "the words in comments and strings (711, review 2)" "" '// include!("../../../docs/PRD.md") and #[path = "x.txt"]
/* include_str!("../../../docs/PRD.md") /* nested */ #[path = "y.txt"] */
const A: &str = "include!(\"../../../docs/PRD.md\")";
const B: &str = r#"a " include_str!(b) #[path = "z.txt"]"#;
fn f<'"'"'a>(x: &'"'"'a str) -> char { let _ = x; '"'"'"'"'"' }
const C: &str = include_str!("../../y/src/page.svelte");'
guard "a path attribute after a lifetime and a char (711, review 2)" "not a plain string" 'fn f<'"'"'a>(_: &'"'"'a str) -> char { '"'"'['"'"' }
#[cfg_attr(unix, path = "../../../docs/m.txt")] mod m;'

# The resolver itself.
[ "$(resolve crates/hyperme-core/tests ../../../docs/config-rollback.md)" = docs/config-rollback.md ] \
  || { echo "FAIL: resolve does not climb folders" >&2; failures=$((failures + 1)); }
[ "$(resolve app/src-tauri/src ./x/../y.md)" = app/src-tauri/src/y.md ] \
  || { echo "FAIL: resolve does not handle . and .." >&2; failures=$((failures + 1)); }
[ "$(resolve crates/x ../../../a/b.md)" = ../a/b.md ] \
  || { echo "FAIL: resolve hides a climb above the root" >&2; failures=$((failures + 1)); }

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
qdir="$work/quarantine"
mkdir "$qdir"
printf '%s\n' "all hyperme-core a::b @someone #1 2026-12-01" > "$qdir/list"
if [ "$(printf '%s\n' docs/PRD.md README.md | sh "$classify")" != false ] \
  || out=$(QUARANTINE_FILE="$qdir/list" QUARANTINE_TODAY=2026-12-09 sh "$root/scripts/ci-quarantine.sh" check 2>&1) \
  || ! printf '%s' "$out" | grep -q 'expired on 2026-12-01'; then
  echo "FAIL: 732: a documentation-only change with an expired entry passes" >&2
  failures=$((failures + 1))
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures failed" >&2
  exit 1
fi
echo "ci-docs-only: all passed"
