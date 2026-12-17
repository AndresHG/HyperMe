#!/bin/sh
# Picks where the `rust-macos` and `swift-macos` jobs of .github/workflows/ci.yml run (issue 1058):
# on the owner's Mac (the self-hosted runner labelled `hyperme-mac`, docs/RUNNER.md) when it is
# online and the run is one of this repository's own, otherwise on a hosted Mac. Prints two lines
# for $GITHUB_OUTPUT, `rust=<runs-on>` and `swift=<runs-on>`, each `["self-hosted","hyperme-mac"]`
# or `"macos-26"` (JSON), and why on stderr. It never fails: anything it cannot read or does not
# expect gives the hosted Mac to both.
#
# Only those two jobs may use the answer. Every other Mac job opens windows, installs into
# /Applications or writes TCC or the keychain, and the rig refuses a runner that is not hosted
# (rig/probe/guard.sh).
#
# Reads:
#   EVENT      github.event_name. Only push, workflow_dispatch and pull_request may go to the Mac.
#   REPO       github.repository (owner/name).
#   HEAD_REPO  for a pull request, github.event.pull_request.head.repo.full_name: a fork's pull
#              request never runs on the owner's Mac.
#   TOKEN      a fine-grained token for this repository with "Administration: read", the only
#              permission that lists its runners (secret MAC_RUNNER_TOKEN). Empty for a fork's
#              pull request and when the secret is not set.
#   JOBS       which of the two may use the owner's Mac, from the repository variable
#              MAC_RUNNER_JOBS: words `rust` and `swift` (default both; `none` for neither). The
#              owner sends a job back to hosted by changing the variable, with no pull request.
#   CURL       the curl command (tests give a stand-in).
#
#   EVENT=push REPO=owner/name TOKEN=... sh scripts/ci-mac-runner.sh
set -u

hosted='"macos-26"'
mine='["self-hosted","hyperme-mac"]'
label=hyperme-mac

hosted() {
  echo "Mac runner: hosted ($1)" >&2
  echo "rust=$hosted"
  echo "swift=$hosted"
  exit 0
}

repo=${REPO:-}
case "${EVENT:-}" in
  push | workflow_dispatch) ;;
  pull_request)
    [ -n "$repo" ] && [ "${HEAD_REPO:-}" = "$repo" ] || hosted "a pull request from '${HEAD_REPO:-}', not from $repo"
    ;;
  *) hosted "event '${EVENT:-}'" ;;
esac
case "$repo" in
  */*) ;;
  *) hosted "no repository ('$repo')" ;;
esac
[ -n "${TOKEN:-}" ] || hosted "no MAC_RUNNER_TOKEN"

# The token goes to curl on its standard input, never on a command line.
list=$(printf 'header = "Authorization: Bearer %s"\n' "$TOKEN" \
  | "${CURL:-curl}" --config - --silent --show-error --fail --max-time 15 \
    -H "Accept: application/vnd.github+json" -H "X-GitHub-Api-Version: 2022-11-28" \
    "https://api.github.com/repos/$repo/actions/runners?per_page=100" 2> /dev/null) \
  || hosted "GitHub did not list the runners (token expired or without Administration: read?)"

online=$(printf '%s' "$list" | jq -r --arg l "$label" \
  '[.runners[]? | select(.status == "online" and any(.labels[]?; .name == $l))] | length' 2> /dev/null) \
  || hosted "the runner list could not be read"
case "$online" in
  "" | *[!0-9]*) hosted "the runner list could not be read" ;;
  0) hosted "no online runner labelled $label" ;;
esac
echo "Mac runner: $online online runner(s) labelled $label" >&2
jobs=${JOBS:-rust swift}
for job in rust swift; do
  case " $jobs " in
    *" $job "*)
      echo "Mac runner: $job on the owner's Mac" >&2
      echo "$job=$mine"
      ;;
    *)
      echo "Mac runner: $job hosted (MAC_RUNNER_JOBS is '$jobs')" >&2
      echo "$job=$hosted"
      ;;
  esac
done
