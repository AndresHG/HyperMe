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
# `.d` file); today none reads a document.
set -eu

target=${1:?the target folder}
since=${2:?a file the build is newer than}
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd -P)
target=$(cd "$target" && pwd -P)

reads=$(mktemp)
trap 'rm -f "$reads" "$reads.bad" "$reads.all" "$reads.real"' EXIT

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

# Each file twice: as written (absolute, `.` and `..` folded, links not followed) and as its real
# path (links followed). A file is documentation if either is: a link under docs/ to a code file
# could otherwise be repointed by a documentation-only change (the verifier of PR 802). A relative
# path is from here. rustc lists only files that existed and writes this workspace's own
# relative to it, so a relative path that names nothing means the check runs in the wrong
# folder: it fails, rather than passing on files it cannot see. An absolute one that names
# nothing (a generated file since removed) is skipped.
# shellcheck disable=SC2016  # the dollar signs are Perl's
if ! perl -MCwd=realpath,getcwd -ne '
  chomp; next if $_ eq "";
  my $p = realpath($_);
  if (defined $p && -f $p) {
    my @out;
    for (split m{/}, (m{^/} ? $_ : getcwd() . "/$_")) {
      next if $_ eq "" || $_ eq ".";
      if ($_ eq "..") { pop @out } else { push @out, $_ }
    }
    print "/" . join("/", @out) . "\n$p\n";
  }
  elsif (!m{^/}) { print STDERR "ci-build-reads: $_ names nothing from here; run this where cargo ran\n"; $bad = 1 }
  END { exit $bad }' "$reads" > "$reads.all"; then
  exit 1
fi
sort -u "$reads.all" > "$reads.real"
while IFS= read -r path; do
  case "$path" in
    "$target"/*) continue ;;
    "$root"/*) relative=${path#"$root"/} ;;
    *) continue ;;
  esac
  if [ "$(printf '%s\n' "$relative" | sh "$here/ci-docs-only.sh")" != true ]; then
    echo "ci-build-reads: the build read $relative, which scripts/ci-docs-only.sh treats as documentation" >&2
    echo bad
  fi
done < "$reads.real" > "$reads.bad"
bad=0
[ ! -s "$reads.bad" ] || bad=1
seen=$(grep -c "^$root/" "$reads.real" || true)
echo "ci-build-reads: $seen files of the repository read by the build, $rules dependencies listed"
if [ "$seen" -eq 0 ]; then
  echo "ci-build-reads: the build read no file of the repository; the check saw nothing" >&2
  exit 1
fi
exit "$bad"
