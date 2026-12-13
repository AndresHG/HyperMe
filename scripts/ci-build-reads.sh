#!/bin/sh
# ci-build-reads.sh: fails when the Rust build read a file that scripts/ci-docs-only.sh treats
# as documentation (issue 711). A pull request that changes only such a file skips the Rust
# jobs, so a build that reads one could break on `master` with every check green.
#
#   sh scripts/ci-build-reads.sh <target folder> <newer-than file>
#
# Run it from the folder cargo ran in: rustc writes the paths of that workspace relative to it.
# rustc writes the files each compile read into its `.d` files (Makefile rules). This reads
# them, for the files written after <newer-than file> (this job's build, not a cache restored from another), keeps the
# paths inside the repository and outside the target folder, and asks the documentation rule
# about each. It is the backstop to the text check in scripts/test-ci-docs-only.sh: it sees what
# rustc really read, whatever the macro, attribute or Cargo setting, but only for the code this
# job compiled (one platform, its features), so it runs as each Rust job's last step. Not seen
# here: what a build script, a proc macro or a test reads while it runs (a build script that
# reads a document without `rerun-if-changed` is seen nowhere), and doc tests (rustdoc writes no
# `.d` file). One test reads a document when it runs: upgrade_fixtures.rs reads CHANGELOG.md,
# which scripts/ci-docs-only.sh lists as code (issue 994).
set -eu

target=${1:?the target folder}
since=${2:?a file the build is newer than}
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd -P)
target=$(cd "$target" && pwd -P)

reads=$(mktemp)
trap 'rm -f "$reads" "$reads.bad" "$reads.all" "$reads.real" "$reads.index" "$reads.rel" "$reads.tracked" "$reads.cased"' EXIT

# Every dependency of every rule, one a line: drop the rule's target, undo `\ ` escapes.
# shellcheck disable=SC2016  # the dollar signs are Perl's
find "$target" -name '*.d' -newer "$since" -type f -exec perl -0777 -ne '
  s/\\\n/ /g;
  for my $rule (split /\n/) {
    next if $rule =~ /^#/;
    next unless $rule =~ s/^(?:\\.|[^:\\])*:\s*//;
    for (split /(?<!\\)\s+/, $rule) { next if $_ eq ""; s/\\(.)/$1/g; print "$_\n" }
  }' {} + > "$reads"
rules=$(wc -l < "$reads")

if [ "$rules" -eq 0 ]; then
  echo "ci-build-reads: no .d file in $target newer than $since; the check saw no build" >&2
  exit 1
fi

# Each file as its real path: a relative one is from here, and `..` and links resolved. A link
# at a documentation path fails on its own (below), so where a path leads is all that is left
# to judge. rustc lists only files that existed and writes this workspace's own relative to it,
# so a relative path that names nothing means the check runs in the wrong folder: it fails,
# rather than passing on files it cannot see. An absolute one that names nothing (a generated
# file since removed) is skipped.
# shellcheck disable=SC2016  # the dollar signs are Perl's
if ! perl -MCwd=realpath -ne '
  chomp; next if $_ eq "";
  my $p = realpath($_);
  if (defined $p && -f $p) { print "$p\n" }
  elsif (!m{^/}) { print STDERR "ci-build-reads: $_ names nothing from here; run this where cargo ran\n"; $bad = 1 }
  END { exit $bad }' "$reads" > "$reads.all"; then
  exit 1
fi
sort -u "$reads.all" > "$reads.real"

# Links git keeps at a documentation path. A build can read through one (directly, in a chain
# of links, through a linked folder), where the real path does not name it, and a
# documentation-only change could repoint it. Git keeps no folders, so a link is the only way a
# documentation path can stand for something else: any one fails, read or not (the reviewer of
# PR 802). None exists today.
if ! git -C "$root" ls-files -s -z > "$reads.index"; then
  echo "ci-build-reads: cannot list the links in $root; the check fails rather than miss one" >&2
  exit 1
fi
# shellcheck disable=SC2016  # the dollar signs are Perl's
perl -0 -ne 'chomp; print "$1\n" if /^120000 \S+ \d+\t(.*)$/s' "$reads.index" |
  while IFS= read -r link; do
    if [ "$(printf '%s\n' "$link" | sh "$here/ci-docs-only.sh")" != true ]; then
      echo "ci-build-reads: a link at $link, which scripts/ci-docs-only.sh treats as documentation; documentation must be plain files" >&2
      echo bad
    fi
  done > "$reads.bad"

# Each repository path in the letter case git keeps (issue 816): on a Mac's case-insensitive disk
# rustc and realpath keep the case as written, so `DOCS/x.md` would pass for code although it is
# docs/x.md. A path git does not track keeps its own case. On the Mac the repository's own folder
# may be written in another case too, so its prefix is compared without case there.
fold=0
[ "$(uname -s)" != Darwin ] || fold=1
# under <file>: the paths under the repository's folder (`all`: also those under the target).
under() {
  awk -v root="$root/" -v target="$target/" -v fold="$fold" -v all="${2:-}" '
    function low(s) { return fold ? tolower(s) : s }
    index(low($0), low(target)) == 1 && all == "" { next }
    index(low($0), low(root)) == 1 { print substr($0, length(root) + 1) }' "$1"
}
under "$reads.real" > "$reads.rel"
# shellcheck disable=SC2016  # the dollar signs are Perl's
perl -0 -ne 'chomp; print "$1\n" if /^\d+ \S+ \d+\t(.*)$/s' "$reads.index" > "$reads.tracked"
awk 'NR == FNR { k = tolower($0); if (!(k in kept)) kept[k] = $0; next }
  { k = tolower($0); print ((k in kept) ? kept[k] : $0) }' "$reads.tracked" "$reads.rel" > "$reads.cased"
while IFS= read -r relative; do
  if [ "$(printf '%s\n' "$relative" | sh "$here/ci-docs-only.sh")" != true ]; then
    echo "ci-build-reads: the build read $relative, which scripts/ci-docs-only.sh treats as documentation" >&2
    echo bad
  fi
done < "$reads.cased" >> "$reads.bad"
bad=0
[ ! -s "$reads.bad" ] || bad=1
seen=$(under "$reads.real" all | wc -l | tr -d ' ')
echo "ci-build-reads: $seen files of the repository read by the build, $rules dependencies listed"
if [ "$seen" -eq 0 ]; then
  echo "ci-build-reads: the build read no file of the repository; the check saw nothing" >&2
  exit 1
fi
exit "$bad"
