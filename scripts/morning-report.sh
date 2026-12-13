#!/bin/sh
# The coordinator's morning report (test-system plan, item T-12 AC-3; R-3; issue 977 AC-1).
#
# First, for every nightly job in scripts/nightly-jobs.txt, the newest finished run on master, its
# age and its word (green; late when older than 36 hours; red when older than 60 hours, or not a
# success with no open tracking issue; reported when not a success and its tracking issue is
# open), then every open tracking issue. Hosted nights only: nothing on the owner's Mac (#936,
# #973). It is the version gate's R-3 with --detail, so that rule lives in one place
# (scripts/version-gate.sh).
#
# Then master's head: every workflow run on it started by push or schedule (CI, End to end, Look,
# Rig build, Gates, Security and the rest), red and cancelled ones named, and the tracking issue
# "Master checks are red" if open (scripts/master-checks.sh report).
#
#   sh scripts/morning-report.sh [--root <dir>]
#
# Exit codes: 0 nothing red (late and running are not red); 1 something red; 2 a wrong call.
set -u

here=$(cd "$(dirname "$0")" && pwd -P)
echo "Morning report, $(date -u +%Y-%m-%dT%H:%MZ)"
nightly=0
sh "$here/version-gate.sh" --detail "$@" nightly || nightly=$?
[ "$nightly" -ne 2 ] || exit 2
echo
master=0
sh "$here/master-checks.sh" report || master=$?
if [ "$nightly" -ne 0 ] || [ "$master" -ne 0 ]; then exit 1; fi
