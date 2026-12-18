#!/bin/sh
# On the self-hosted Mac runner, where target/ is kept between jobs (issue 1065, docs/RUNNER.md):
# deletes the build of this repository's own crates and keeps their dependencies', as
# Swatinem/rust-cache does on GitHub's Macs. So every job compiles and checks its own code, and
# scripts/ci-build-reads.sh sees that compile. Run from the repository's root, with the
# workspaces to clean (folders that hold a Cargo.lock).
#
#   sh scripts/runner-clean-own-crates.sh . spikes/flowbench
set -eu

[ "$#" -gt 0 ] || { echo "usage: runner-clean-own-crates.sh <workspace>..." >&2; exit 2; }
jq=${JQ:-jq}
cargo=${CARGO:-cargo}
for ws in "$@"; do
  # A workspace never built here has nothing to clean.
  [ -d "$ws/target" ] || { echo "$ws: no target/ yet"; continue; }
  names=$(cd "$ws" && "$cargo" metadata --no-deps --format-version 1 --locked | "$jq" -r '.packages[].name')
  [ -n "$names" ] || { echo "$ws: cargo metadata named no package" >&2; exit 1; }
  set --
  for name in $names; do set -- "$@" -p "$name"; done
  # --locked: without it cargo rewrites a Cargo.lock that no longer matches, and the job's later
  # --locked steps would pass here though they fail on GitHub's Macs.
  (cd "$ws" && "$cargo" clean --locked "$@")
  echo "$ws: cleaned $(printf '%s\n' "$names" | wc -l | tr -d ' ') crates, kept their dependencies"
done
