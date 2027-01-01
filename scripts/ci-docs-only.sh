#!/bin/sh
# Decides whether a change needs the Rust and page jobs of .github/workflows/ci.yml. Reads the
# changed paths on standard input, one per line (`git diff --name-only --no-renames`), and
# prints `true` when any of them can change what is built or tested, `false` when every one is
# documentation.
#
# It fails safe: a path counts as documentation only when a rule below names it. An empty list,
# an unknown folder and a path git had to quote all print `true`.
#
#   git diff --name-only --no-renames HEAD^1 HEAD | sh scripts/ci-docs-only.sh
set -eu

code=false
seen=false
while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue
  seen=true
  case "$path" in
    # Documents the build reads. scripts/test-ci-docs-only.sh fails when a Rust file compiles in
    # a document that is not listed here. CHANGELOG.md is read by upgrade_fixtures.rs when it
    # runs: a dated version needs its fixture (issue 994).
    # The hands-on steps of 0.3.1 are read by scripts/test-hands-on.sh (issue 1422).
    docs/config-rollback.md | docs/results/2026-12-10-budgets-30-days.md | \
      docs/results/0-3-1-hands-on-steps.md | CHANGELOG.md) code=true ;;
    # The agent's requests, read by crates/hyperme-core/tests/agent_door.rs (spec 922, AC-9).
    specs/922-hyper-agent/requests.json) code=true ;;
    # Rust is code wherever it sits: `include!` and `#[path]` can reach it in any folder
    # (issue 711).
    *.rs) code=true ;;
    # Documentation folders: nothing in them is built, linted or run by a check.
    docs/* | specs/* | .claude/*) ;;
    # Every other folder is code, its Markdown included.
    */*) code=true ;;
    # Markdown at the root (README.md, CLAUDE.md, CHANGELOG.md and the like).
    *.md) ;;
    *) code=true ;;
  esac
done
[ "$seen" = true ] || code=true
echo "$code"
