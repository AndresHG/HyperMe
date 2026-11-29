#!/usr/bin/env bash
# Tests scripts/clean-builds.sh on a throwaway repository with worktrees in
# every state the rules distinguish (docs/CLEANUP.md). Runs in CI and locally.
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/clean-builds.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
old=202001010000
fails=0

age() { find "$@" -exec touch -t "$old" {} +; }
check() { # description condition...
  local what="$1"
  shift
  if "$@"; then echo "ok   $what"; else echo "FAIL $what"; fails=$((fails + 1)); fi
}
build() { mkdir -p "$1/target/debug/incremental" && echo x >"$1/target/debug/app"; }

export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
git init -q --bare -b master "$tmp/origin.git"
git clone -q "$tmp/origin.git" "$tmp/main" 2>/dev/null
cd "$tmp/main"
printf 'target/\n' >.gitignore
git add .gitignore && git commit -qm init && git push -q origin master

git worktree add -q "$tmp/merged-clean" -b merged-clean
git worktree add -q "$tmp/merged-dirty" -b merged-dirty
git worktree add -q "$tmp/merged-busy" -b merged-busy
git worktree add -q "$tmp/merged-locked" -b merged-locked
git worktree lock "$tmp/merged-locked"
git worktree add -q "$tmp/open-fresh" -b open-fresh
git worktree add -q "$tmp/open-stale" -b open-stale
for b in open-fresh open-stale; do git -C "$tmp/$b" commit -q --allow-empty -m "$b"; done
echo wip >"$tmp/merged-dirty/notes.txt"

for wt in merged-clean merged-dirty merged-busy merged-locked open-fresh open-stale; do build "$tmp/$wt"; done
build "$tmp/main"
mkdir -p "$tmp/scratch/-Users-x-hyperme/s1/scratchpad/old/target" "$tmp/scratch/-Users-x-hyperme/s2/scratchpad/new/HyperMe.app"
mkdir -p "$tmp/scratch/-Users-x-other/s3/scratchpad/old/target"

# Everything is old except what a build is writing now.
age "$tmp/merged-clean" "$tmp/merged-dirty" "$tmp/merged-locked" "$tmp/open-stale" \
  "$tmp/main/target" "$tmp/scratch/-Users-x-hyperme/s1" "$tmp/scratch/-Users-x-other"
age "$tmp/main/.git/worktrees"
age "$tmp/merged-busy" -not -path '*/target*'
age "$tmp/open-fresh" -not -path '*/target*'

bash "$script" --repo "$tmp/main" --scratch "$tmp/scratch" >"$tmp/dry.txt"
check "dry run removes nothing" test -d "$tmp/merged-clean/target" -a -d "$tmp/open-stale/target"

bash "$script" --apply --repo "$tmp/main" --scratch "$tmp/scratch" >"$tmp/out.txt"
cat "$tmp/out.txt"

check "merged, clean, idle worktree is removed" test ! -e "$tmp/merged-clean"
check "merged worktree with uncommitted work is kept" test -f "$tmp/merged-dirty/notes.txt"
check "... but loses its target/" test ! -e "$tmp/merged-dirty/target"
check "locked worktree is kept" test -d "$tmp/merged-locked"
check "target/ written in the last two hours is kept" test -d "$tmp/merged-busy/target"
check "unmerged worktree with a recent build keeps target/" test -d "$tmp/open-fresh/target"
check "unmerged worktree idle for days loses target/" test ! -e "$tmp/open-stale/target"
check "unmerged worktree itself is kept" test -d "$tmp/open-stale/.git" -o -f "$tmp/open-stale/.git"
check "main checkout keeps target/" test -f "$tmp/main/target/debug/app"
check "main checkout drops incremental caches" test ! -e "$tmp/main/target/debug/incremental"
check "old test copy is removed" test ! -e "$tmp/scratch/-Users-x-hyperme/s1/scratchpad/old/target"
check "new test copy is kept" test -d "$tmp/scratch/-Users-x-hyperme/s2/scratchpad/new/HyperMe.app"
check "other projects' scratchpads are untouched" test -d "$tmp/scratch/-Users-x-other/s3/scratchpad/old/target"

age "$tmp/main/target"
HYPERME_MAIN_CAP_GB=0 bash "$script" --apply --repo "$tmp/main" --scratch "$tmp/scratch" >/dev/null
check "main checkout over the cap is cleaned whole" test ! -e "$tmp/main/target"
check "main checkout source is untouched" test -f "$tmp/main/.gitignore"

[ "$fails" = 0 ] || { echo "$fails failed" >&2; exit 1; }
