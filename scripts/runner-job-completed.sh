#!/bin/sh
# The self-hosted runner's clean-up after every job (issue 1058, docs/RUNNER.md;
# ACTIONS_RUNNER_HOOK_JOB_COMPLETED). Deletes the job's build output (target/, several GB), which
# the next job's checkout would empty anyway, and temporary files older than a day, so the
# runner's volume does not fill between jobs. It deletes only inside RUNNER_VOLUME (the runner's
# own APFS volume, set in the runner's .env); a path outside it is left alone and named. It never
# fails the job.
#
#   RUNNER_VOLUME=/Volumes/GHRunner GITHUB_WORKSPACE=... sh runner-job-completed.sh
set -u

volume=${RUNNER_VOLUME:-}
case "$volume" in
  /Volumes/?*) ;;
  *)
    echo "Runner clean-up: RUNNER_VOLUME is '$volume', not a volume under /Volumes; nothing deleted." >&2
    exit 0
    ;;
esac

# inside <path>: true when the path is a folder under the volume, with no `..` on the way.
inside() {
  case "$1" in
    */../* | */..) return 1 ;;
    "$volume"/?*) [ -d "$1" ] ;;
    *) return 1 ;;
  esac
}

ws=${GITHUB_WORKSPACE:-}
for t in "$ws/target" "$ws/spikes/flowbench/target"; do
  if [ -n "$ws" ] && inside "$t"; then
    rm -rf "$t" && echo "Runner clean-up: deleted $t"
  elif [ -n "$ws" ] && [ -e "$t" ]; then
    echo "Runner clean-up: $t is outside $volume; left alone." >&2
  fi
done
if inside "$volume/tmp"; then
  find "$volume/tmp" -mindepth 1 -maxdepth 1 -mtime +0 -exec rm -rf {} + 2> /dev/null || true
fi
exit 0
