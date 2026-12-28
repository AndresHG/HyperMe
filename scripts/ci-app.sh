#!/bin/sh
# Decides whether a change needs the App start job of .github/workflows/ci.yml (issue 1058, AC-3):
# a hosted Mac that builds the dev app and starts it (app-start.yml). Reads the changed paths on
# standard input, one per line (`git diff --name-only --no-renames`), and prints `true` when any
# of them can change the built app or that check, `false` otherwise.
#
# It fails safe: a path counts as not the app's only when scripts/ci-docs-only.sh calls it
# documentation or a rule below names it. Rust is the app's wherever it sits (`include!`). The
# scripts and rig files the App start runs are the app's; scripts/test-ci-app.sh holds every one
# that app-start.yml and the scripts it runs name. An empty list and a path git had to quote
# print `true`.
#
#   git diff --name-only --no-renames HEAD^1 HEAD | sh scripts/ci-app.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd -P)
app=false
seen=false
while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue
  seen=true
  # Documentation is never the app's (ci-docs-only.sh names the documents the build reads).
  [ "$(printf '%s\n' "$path" | sh "$here/ci-docs-only.sh")" = false ] && continue
  # A Mac checkout ignores case: `Scripts/Bundle-macOS.sh` is the script the job runs.
  lower=$(printf '%s' "$path" | tr '[:upper:]' '[:lower:]')
  case "$lower" in
    *.rs) app=true ;;
    # The workflows that run it, and the plan's and the gate's scripts.
    .github/workflows/ci.yml | .github/workflows/app-start.yml | scripts/ci-*) app=true ;;
    # The scripts the App start runs, and the probe's files they source.
    scripts/bundle-macos.sh | scripts/signing.sh | scripts/create-signing-identity.sh) app=true ;;
    scripts/rig-ledger.sh | scripts/rig-app-start.sh | scripts/rig-capture.sh | scripts/macos-minimum.sh) app=true ;;
    scripts/rig-windows.swift | scripts/responsible-pid.swift | rig/probe/*) app=true ;;
    # Not the app's: other workflows, other scripts and rig files, the page tests (Playwright,
    # outside the build) and the test runner's settings.
    .github/* | scripts/* | rig/* | app/ui-tests/* | .config/*) ;;
    *) app=true ;;
  esac
done
[ "$seen" = true ] || app=true
echo "$app"
