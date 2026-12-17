#!/bin/sh
# Tests scripts/ci-app.sh (issue 1058, AC-3). The costly mistake is `false` for a change that can
# break the app's start: the App start job is then skipped and a pull request that crashes the
# app at start merges green.
#
#   sh scripts/test-ci-app.sh
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
list=$(mktemp)
trap 'rm -f "$list" "$list.new" "$list.all"' EXIT
failures=0

# expect <true|false> <name> <changed paths, one per line>
expect() {
  want=$1 name=$2
  got=$(printf '%s' "$3" | sh "$root/scripts/ci-app.sh")
  if [ "$got" = "$want" ]; then
    echo "ok AC-3 $name"
  else
    echo "not ok AC-3 $name: expected $want, got $got"
    failures=$((failures + 1))
  fi
}

# Not the app's: the App start is skipped.
expect false "documentation only" "docs/PRD.md
specs/1058-x/spec.md
README.md"
expect false "another workflow" ".github/workflows/live.yml"
expect false "a script the App start does not run" "scripts/rig-live.sh"
expect false "a script's test" "scripts/test-clean-builds.sh"
expect false "a live check's file" "rig/live-checks.txt"
expect false "the page tests" "app/ui-tests/tests/home.spec.ts"
expect false "the test runner's settings" ".config/nextest.toml"
expect false "several of these" "scripts/rig-live.sh
.github/workflows/e2e.yml
docs/RUNNER.md"

# The app's: the App start runs.
expect true "the app" "app/src-tauri/src/main.rs"
expect true "the pages" "app/web/src/App.svelte"
expect true "a crate" "crates/hyperme-core/Cargo.toml"
expect true "the lockfile" "Cargo.lock"
expect true "the workspace manifest" "Cargo.toml"
expect true "Cargo's settings" ".cargo/config.toml"
expect true "Rust outside a crate (include!)" "scripts/gen.rs"
expect true "Rust in the page tests" "app/ui-tests/helper.rs"
expect true "a document the build reads" "docs/config-rollback.md"
expect true "ci.yml, which calls it" ".github/workflows/ci.yml"
expect true "app-start.yml" ".github/workflows/app-start.yml"
expect true "the plan's and the gate's scripts" "scripts/ci-gate.sh"
expect true "the bundle script" "scripts/bundle-macos.sh"
expect true "the probe" "rig/probe/start-lib.sh"
expect true "the bundle script in another letter case" "Scripts/Bundle-macOS.sh"
expect true "documentation beside the app" "docs/PRD.md
crates/hyperme-core/src/lib.rs"
expect true "an unknown folder" "assets/logo.png"
expect true "an unknown root file" "rust-toolchain.toml"
expect true "a path git quoted" "\"scripts/caf\\303\\251.sh\""
expect true "an empty list" ""

# Every script and rig file the App start reaches is the app's, so a change to one of them always
# runs it: from app-start.yml, every scripts/ or rig/ file named on a line that is not a comment,
# then every file those name, until no new one appears. A helper added later is found too.
printf '%s\n' .github/workflows/app-start.yml > "$list"
seen=""
while :; do
  added=false
  while IFS= read -r f; do
    case " $seen " in *" $f "*) continue ;; esac
    seen="$seen $f"
    [ -f "$root/$f" ] || continue
    grep -vE '^[[:space:]]*(#|//)' "$root/$f" | grep -oE '(scripts|rig)/[A-Za-z0-9_./-]+\.(sh|swift)' \
      | while IFS= read -r p; do [ -f "$root/$p" ] && printf '%s\n' "$p"; done >> "$list.new" || true
  done < "$list"
  if [ -f "$list.new" ]; then
    sort -u "$list" "$list.new" > "$list.all"
    rm -f "$list.new"
    if ! cmp -s "$list.all" "$(printf '%s' "$list")"; then added=true; fi
    mv "$list.all" "$list"
  fi
  [ "$added" = true ] || break
done
reached=0
while IFS= read -r p; do
  case "$p" in .github/*) continue ;; esac
  reached=$((reached + 1))
  expect true "$p, reached from app-start.yml" "$p"
done < "$list"
# The walk itself works: it reaches the bundle script, a file that script sources and a file a
# sourced file names.
for p in scripts/bundle-macos.sh scripts/signing.sh scripts/responsible-pid.swift; do
  grep -qxF -- "$p" "$list" || { echo "not ok AC-3 the walk from app-start.yml reaches $p"; failures=$((failures + 1)); }
done

if [ "$failures" -gt 0 ]; then
  echo "# $failures case(s) failed"
  exit 1
fi
echo "# all cases passed"
