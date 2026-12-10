#!/bin/sh
# Decides whether a change needs the native bubble's Swift tests (the `swift-macos` job of
# .github/workflows/ci.yml, issue 708). Reads the changed paths on standard input, one per line
# (`git diff --name-only --no-renames`), and prints `true` when any of them can change what that
# job builds or tests, `false` otherwise.
#
# The package reads nothing outside its own folder; the job proves it by testing a copy of the
# folder outside the checkout, and scripts/test-ci-swift.sh checks the plain cases. So what can
# change the job is the package, the workflows, the plan's and the gate's scripts, and how git
# checks files out. It fails safe: an empty list and a path git had to quote print `true`.
#
#   git diff --name-only --no-renames HEAD^1 HEAD | sh scripts/ci-swift.sh
set -eu

swift=false
seen=false
while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue
  seen=true
  # A Mac checkout ignores case, so `Swift/` lands in the package's `swift/` folder.
  lower=$(printf '%s' "$path" | tr '[:upper:]' '[:lower:]')
  case "$lower" in
    # The Swift packages: their sources, tests, reference images and manifests.
    crates/hyperme-platform/swift/*) swift=true ;;
    # The workflows and anything they call; the scripts the plan and the gate run, and their tests.
    .github/* | scripts/ci-* | scripts/test-ci-*) swift=true ;;
    # How git checks files out: line endings, LFS and submodules change the reference images.
    .gitattributes | */.gitattributes | .gitmodules | .lfsconfig) swift=true ;;
    # A path git quoted (an unusual character) cannot be read here.
    \"*) swift=true ;;
  esac
done
[ "$seen" = true ] || swift=true
echo "$swift"
