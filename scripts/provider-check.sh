#!/bin/sh
# The provider check (T-3 PR 3 of docs/plans/2026-12-10-test-system.md): one short real call
# through each speech and cleanup provider, on change and before a release, in the owner's
# terminal, on his yes. Never on a schedule and never in CI.
#
#   scripts/provider-check.sh --plan [--only groq,speechmatics]
#   scripts/provider-check.sh --run --yes-cost <cents> [--only …]
#
# --plan prints the providers, the calls and the estimated cost in US cents; no network, no key.
# --run makes a short clip with `say`, then runs the check: keys from the dev copy's keychain
# (`HyperMe Dev`, read-only), the results in docs/results/<date>-provider-check.md and, for a
# release candidate, one line in docs/results/candidates/<commit>.md. The logic and its tests
# are in crates/hyperme-providers/examples/provider_check.rs; this only builds the clip and
# passes the commit and the repository's folder.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
example() {
  CARGO_INCREMENTAL=0 cargo run -q --manifest-path "$root/Cargo.toml" -p hyperme-providers --example provider_check -- "$@"
}

[ $# -ge 1 ] || { echo "usage: provider-check.sh --plan [--only a,b] | --run --yes-cost <cents> [--only a,b]" >&2; exit 2; }
mode=$1
shift
case "$mode" in
  --plan) example plan "$@" ;;
  --run)
    # The record names a commit, so the code that runs must be that commit's: no change,
    # tracked or not, under crates/ or in the workspace's Cargo files.
    if [ -n "$(git -C "$root" status --porcelain -- crates Cargo.toml Cargo.lock)" ]; then
      echo "refused: uncommitted changes under crates/; commit them first" >&2
      exit 3
    fi
    command -v say >/dev/null 2>&1 || { echo "refused: --run needs macOS's say for the clip" >&2; exit 3; }
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    # Invented words, 16-bit mono PCM at 24 kHz (the speech clients' rate).
    say -o "$dir/clip.wav" --data-format=LEI16@24000 \
      "This is the HyperMe provider check. One, two, three."
    example run --clip "$dir/clip.wav" --commit "$(git -C "$root" rev-parse HEAD)" \
      --root "$root" "$@"
    ;;
  *) echo "unknown option $mode" >&2; exit 2 ;;
esac
