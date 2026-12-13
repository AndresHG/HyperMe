#!/bin/sh
# The coordinator's morning report (test-system plan, item T-12 AC-3; R-3). For every nightly job
# in scripts/nightly-jobs.txt it prints the newest finished run on master, its age and its word
# (green; late when older than 36 hours; red when older than 60 hours, or not a success with no
# open tracking issue; reported when not a success and its tracking issue is open), then every
# open tracking issue. Hosted nights only: nothing on the owner's Mac (#936, #973). It is the version
# gate's R-3 with --detail, so the rule lives in one place (scripts/version-gate.sh).
#
#   sh scripts/morning-report.sh [--root <dir>]
#
# Exit codes: 0 nothing red (late is not red); 1 something red; 2 a wrong call.
set -eu

here=$(cd "$(dirname "$0")" && pwd -P)
echo "Morning report, $(date -u +%Y-%m-%dT%H:%MZ)"
exec sh "$here/version-gate.sh" --detail "$@" nightly
