# shellcheck shell=bash
# Gives an app bundle the permissions its caller names and no other (Microphone, ListenEvent, ...: macOS's
# names without kTCCService), as a hosted runner's image grants its own tools: rows in both TCC databases.
# Sourced by rig/probe/run-permissions.sh, rig/probe/run-children.sh and scripts/update-test.sh, each behind
# rig/probe/guard.sh; never on a person's Mac. rig/probe/test-guard.sh holds each one's list.
grant() { # bundle-identifier service...
  rig_hosted_check "$(id -un)" || { echo "grant runs only on a GitHub-hosted macOS runner" >&2; return 1; }
  [ $# -gt 1 ] || { echo "grant: no permission was named for $1" >&2; return 1; }
  local now id="$1"
  shift
  now=$(date +%s)
  for db in "/Library/Application Support/com.apple.TCC/TCC.db" "$HOME/Library/Application Support/com.apple.TCC/TCC.db"; do
    for service in "$@"; do
      sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier, flags, last_modified) values ('kTCCService$service', '$id', 0, 2, 4, 1, 'UNUSED', 0, $now);" 2>&1
    done
  done
}
