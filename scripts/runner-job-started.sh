#!/bin/sh
# The self-hosted runner's own guard (issue 1058, docs/RUNNER.md): the runner on the owner's Mac
# runs this before every job (ACTIONS_RUNNER_HOOK_JOB_STARTED) and the job fails unless it exits 0.
# A workflow cannot change it: it is installed owned by root, outside anything the runner's user
# or a pull request can write, and it reads only what the runner itself sets (GITHUB_* variables,
# which a workflow cannot override, and the event GitHub sent). A fork's pull request can rewrite
# `runs-on` in its own copy of ci.yml; this is what still keeps its code off the Mac.
#
# It lets a job run only when all of these hold:
#   - the repository is AndresHG/HyperMe;
#   - the event is a push or a manual run, or a pull request whose head is in that repository;
#   - the job is `rust-macos` or `swift-macos` (ci.yml). Every other Mac job stays hosted.
# Anything it cannot read refuses the job.
#
#   GITHUB_REPOSITORY=... GITHUB_EVENT_NAME=... GITHUB_EVENT_PATH=... GITHUB_JOB=... sh runner-job-started.sh
set -u

repo=andreshg/hyperme
JQ=${JQ:-/usr/bin/jq}

refuse() {
  echo "REFUSED on the owner's Mac (scripts/runner-job-started.sh): $1" >&2
  exit 1
}
lower() { printf '%s' "$1" | tr '[:upper:]' '[:lower:]'; }

[ "$(lower "${GITHUB_REPOSITORY:-}")" = "$repo" ] || refuse "repository '${GITHUB_REPOSITORY:-}'"
case "${GITHUB_JOB:-}" in
  rust-macos | swift-macos) ;;
  *) refuse "job '${GITHUB_JOB:-}': only rust-macos and swift-macos run here" ;;
esac
case "${GITHUB_EVENT_NAME:-}" in
  push | workflow_dispatch) ;;
  pull_request)
    [ -r "${GITHUB_EVENT_PATH:-}" ] || refuse "no event file to read the pull request's head from"
    head=$("$JQ" -r '.pull_request.head.repo.full_name // ""' "$GITHUB_EVENT_PATH" 2> /dev/null) \
      || refuse "the event file could not be read"
    [ "$(lower "$head")" = "$repo" ] || refuse "a pull request from '$head'"
    ;;
  *) refuse "event '${GITHUB_EVENT_NAME:-}'" ;;
esac
echo "Runner guard: ${GITHUB_JOB} for ${GITHUB_EVENT_NAME} on ${GITHUB_REPOSITORY} may run here."
