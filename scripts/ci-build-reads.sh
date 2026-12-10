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
# job compiled (one platform, its features). What a build script reads is not in a `.d` file
# and not checked here; today's two read only `app/web`.
set -eu

target=${1:?the target folder}
since=${2:?a file the build is newer than}
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd -P)
target=$(cd "$target" && pwd -P)

reads=$(mktemp)
trap 'rm -f "$reads" "$reads.bad" "$reads.real"' EXIT

# Every dependency of every rule, one a line: drop the rule's target, undo `\ ` escapes.
# shellcheck disable=SC2016  # the dollar signs are Perl's
find "$target" -name '*.d' -newer "$since" -type f -exec perl -0777 -ne '
  s/\\\n/ /g;
  for my $rule (split /\n/) {
    next unless $rule =~ s/^(?:\\.|[^:\\])*:\s*//;
    for (split /(?<!\\)\s+/, $rule) { next if $_ eq ""; s/\\(.)/$1/g; print "$_\n" }
  }' {} + > "$reads"
rules=$(wc -l < "$reads")

if [ "$rules" -eq 0 ]; then
  echo "ci-build-reads: no .d file in $target newer than $since; the check saw no build" >&2
  exit 1
fi

# Each file that exists, as its real path: a relative one is from here, and `..` and links resolved.
# shellcheck disable=SC2016  # the dollar signs are Perl's
perl -MCwd=realpath -ne 'chomp; next if $_ eq ""; my $p = realpath($_); print "$p\n" if defined $p && -f $p' \
  "$reads" | sort -u > "$reads.real"
sort -u "$reads.real" | while IFS= read -r path; do
  case "$path" in
    "$target"/*) continue ;;
    "$root"/*) relative=${path#"$root"/} ;;
    *) continue ;;
  esac
  if [ "$(printf '%s\n' "$relative" | sh "$here/ci-docs-only.sh")" != true ]; then
    echo "ci-build-reads: the build read $relative, which scripts/ci-docs-only.sh treats as documentation" >&2
    echo bad
  fi
done > "$reads.bad"
bad=0
[ ! -s "$reads.bad" ] || bad=1
seen=$(grep -c "^$root/" "$reads.real" || true)
echo "ci-build-reads: $seen files of the repository read by the build, $rules dependencies listed"
exit "$bad"
