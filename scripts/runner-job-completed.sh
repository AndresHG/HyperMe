#!/bin/sh
# The self-hosted runner's clean-up after every job (issue 1058, docs/RUNNER.md;
# ACTIONS_RUNNER_HOOK_JOB_COMPLETED). The job's build folders (target/ and spikes/flowbench/target/)
# are kept for the next job (issue 1065): a cold build took most of the job's 45 minutes. When
# together they pass a cap (RUNNER_TARGET_CAP_GB, 30 GB of the volume's 60 by default) both are
# deleted, so the volume does not fill. Temporary files older than a day go too. It deletes only
# inside RUNNER_VOLUME (the runner's own APFS volume, set in the runner's .env); a path outside it
# is left alone and named. It never fails the job.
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

cap_gb=${RUNNER_TARGET_CAP_GB:-30}
case "$cap_gb" in
  '' | *[!0-9]*) cap_gb=30 ;;
esac
ws=${GITHUB_WORKSPACE:-}
# The build folders inside the volume, one a line (a volume's name may hold a space).
kept=""
kb=0
for t in "$ws/target" "$ws/spikes/flowbench/target"; do
  if [ -n "$ws" ] && inside "$t"; then
    kept="$kept$t
"
    size=$(du -sk "$t" 2> /dev/null | cut -f1)
    kb=$((kb + ${size:-0}))
  elif [ -n "$ws" ] && [ -e "$t" ]; then
    echo "Runner clean-up: $t is outside $volume; left alone." >&2
  fi
done
if [ -n "$kept" ] && [ "$kb" -gt $((cap_gb * 1024 * 1024)) ]; then
  printf '%s' "$kept" | while IFS= read -r t; do
    rm -rf "$t" && echo "Runner clean-up: deleted $t (the build folders passed $cap_gb GB)"
  done
elif [ -n "$kept" ]; then
  echo "Runner clean-up: kept the build folders ($((kb / 1024)) MB, cap $cap_gb GB)"
fi
if inside "$volume/tmp"; then
  find "$volume/tmp" -mindepth 1 -maxdepth 1 -mtime +0 -exec rm -rf {} + 2> /dev/null || true
fi
exit 0
