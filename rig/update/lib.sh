# shellcheck shell=bash
# T-8: the parts of scripts/update-test.sh that start, install and change nothing on the machine
# (finding the release, the fixture's fill, the first checks of a run), apart from the script so
# that rig/update/test-update-test.sh runs them on any machine. The script itself refuses every
# machine but a hosted runner before it sources this.
#
# Needs: UPGRADE (the fixtures' folder) and REPO (owner/name) set by the includer.

die() { echo "update-test: $*" >&2; exit 1; }

# The archive of release v$1 in folder $2, checked against the release's SHA256SUMS; prints its
# path, or nothing when the release or its archive is not there.
download_release() {
  _v=$1 _dir=$2
  mkdir -p "$_dir"
  gh release download "v$_v" --repo "$REPO" --dir "$_dir" --clobber \
    --pattern "HyperMe_${_v}_aarch64.app.tar.gz" --pattern SHA256SUMS >/dev/null 2>&1 || return 0
  [ -f "$_dir/HyperMe_${_v}_aarch64.app.tar.gz" ] || return 0
  if [ -f "$_dir/SHA256SUMS" ]; then
    (cd "$_dir" && grep "HyperMe_${_v}_aarch64.app.tar.gz" SHA256SUMS | shasum -a 256 -c - >/dev/null) \
      || die "the archive of v$_v does not match its SHA256SUMS"
  fi
  echo "$_dir/HyperMe_${_v}_aarch64.app.tar.gz"
}

bundle_version() { defaults read "$1/Contents/Info" CFBundleShortVersionString; }

# Folds each SQLite write-ahead log into its database, so the folder is plain files.
settle_databases() {
  find "$1" -type f \( -name '*.sqlite' -o -name '*.sqlite3' \) | while IFS= read -r db; do
    sqlite3 "$db" 'PRAGMA wal_checkpoint(TRUNCATE);' >/dev/null
    for side in "$db-wal" "$db-shm"; do
      [ -f "$side" ] && [ ! -s "$side" ] && rm -f "$side"
    done
    true
  done
}

# Applies fill/<version>/: each *.sql to the database its first line names (`-- db: <path in the
# data folder>`), settings.txt (`<section>.<key> = <TOML value>`) to config.toml's existing
# lines, and append.toml (connector entries) to its end.
fill_folder() {
  _v=$1 _data=$2 _fill="$UPGRADE/fill/$1"
  [ -d "$_fill" ] || die "no fill for $_v at $_fill: a fixture with no invented rows proves nothing"
  _n=0
  for sql in "$_fill"/*.sql; do
    [ -f "$sql" ] || continue
    db=$(sed -n '1s/^-- db: //p' "$sql")
    [ -n "$db" ] || die "$sql does not name its database on its first line"
    [ -f "$_data/$db" ] || die "v$_v made no $db, but $sql fills it"
    sqlite3 -bail "$_data/$db" < "$sql" || die "$sql failed on $db"
    _n=$((_n + 1))
  done
  [ "$_n" -gt 0 ] || die "no SQL in $_fill"
  [ -f "$_fill/settings.txt" ] || die "no settings.txt in $_fill"
  python3 - "$_data/config.toml" "$_fill/settings.txt" <<'PY' || die "the settings of $_fill do not fit v$_v's config.toml"
import re, sys
path, wanted = sys.argv[1], sys.argv[2]
text = open(path, encoding="utf-8").read()
for raw in open(wanted, encoding="utf-8"):
    line = raw.strip()
    if not line or line.startswith("#"):
        continue
    name, value = (part.strip() for part in line.split("=", 1))
    section, key = name.rsplit(".", 1)
    # The section's own lines: from its header to the next header.
    head = re.search(r"(?m)^\[" + re.escape(section) + r"\][ \t]*$", text)
    if not head:
        sys.exit(f"config.toml has no [{section}]")
    end = re.search(r"(?m)^\[", text[head.end():])
    body_end = head.end() + (end.start() if end else len(text[head.end():]))
    body = text[head.end():body_end]
    line_re = re.compile(r"(?m)^#?[ \t]*" + re.escape(key) + r"[ \t]*=.*$")
    if not line_re.search(body):
        sys.exit(f"config.toml has no {key} in [{section}]")
    body = line_re.sub(f"{key} = {value}", body, count=1)
    text = text[:head.end()] + body + text[body_end:]
open(path, "w", encoding="utf-8").write(text)
PY
  # Connector entries, as Settings → Connectors appends them after a sign-in.
  if [ -f "$_fill/append.toml" ]; then
    { echo; cat "$_fill/append.toml"; } >> "$_data/config.toml"
  fi
}

# update_sources FROM PREVIOUS DIR PASS FAIL: the first two checks of a run (AC-5). Prints the
# previous release's archive (PREVIOUS when given, else release vFROM's, downloaded into DIR) and
# returns 0 when both it and FROM's fixture exist (the checks' own lines go to stderr); otherwise records the failed check through the
# FAIL function and returns 1, so a run with nothing to update from or no fixture is red.
update_sources() {
  _from=$1 _previous=$2 _dir=$3 _pass=$4 _fail=$5
  if [ -z "$_previous" ]; then
    _previous=$(download_release "$_from" "$_dir")
  fi
  if [ -z "$_previous" ] || [ ! -f "$_previous" ]; then
    "$_fail" previous-found "no published release v$_from with its archive" >&2
    return 1
  fi
  "$_pass" previous-found "$(basename "$_previous")" >&2
  if [ ! -f "$UPGRADE/data-$_from/config.toml" ]; then
    "$_fail" fixture-found "no fixture at crates/hyperme-platform/tests/fixtures/upgrade/data-$_from" >&2
    return 1
  fi
  "$_pass" fixture-found "data-$_from" >&2
  echo "$_previous"
}

# ------------------------------------------------------------------- the run's decisions
# Each check of `scripts/update-test.sh run` is decided here, from what the run saw, so that
# rig/update/test-update-test.sh holds every decision red and green on any machine. Each calls
# the includer's `pass <check> <detail>` or `fail <check> <detail>` and returns 1 on a fail.

# A wrong signature ($1: wrong-key, no-signature, other-version) is refused only when the driver
# confirmed the refusal was for the signature (its exit $2 is 0 with --expect refused) and the
# installed bundle's hash did not change ($3 before, $4 after). $5: the driver's last line.
judge_refused() {
  if [ "$2" = 0 ] && [ -n "$3" ] && [ "$3" = "$4" ]; then
    pass "refused-$1" "the updater refused it; the installed bundle is unchanged"
  else
    fail "refused-$1" "accepted, or the installed bundle changed ($5)"
    return 1
  fi
}

# The right signature is applied only when the driver says it installed (exit $1 is 0 with
# --expect installed) and the installed bundle now says the candidate's version ($2 is the
# bundle's, $3 the candidate's). $4: from; $5: the driver's last line.
judge_applied() {
  if [ "$1" = 0 ] && [ -n "$3" ] && [ "$2" = "$3" ]; then
    pass update-applied "v$4 to v$3 by Tauri's updater, signed with this run's key"
  else
    fail update-applied "$5 (the bundle says v$2)"
    return 1
  fi
}

# The candidate started as the user's copy: it ran and stayed up (run_installed's exit, $1) and
# the bundle that ran is the candidate's version ($2 the bundle's, $3 the candidate's).
judge_started() {
  if [ "$1" = 0 ] && [ -n "$3" ] && [ "$2" = "$3" ]; then
    pass candidate-started "v$3 ran $RUN_SECONDS s"
  else
    fail candidate-started "v$3 did not stay up, or the bundle that ran says v$2"
    return 1
  fi
}

# The data was kept when the checker (exit $1) said so; its last line ($2) is the detail.
judge_kept() {
  if [ "$1" = 0 ]; then
    pass data-kept "$2"
  else
    fail data-kept "$2"
    return 1
  fi
}

# AC-4 (issue 692): the candidate's launch line ($1, from its permissions.log). A runner grants no
# permission, so a line with none missing is as wrong as one with a missing permission not shown.
judge_permission() {
  case "$1" in
    *"missing=none"*) fail permission-named "the candidate saw no missing permission on a runner with none: $1" ;;
    *"shown=none"*) fail permission-named "a missing permission was not shown: $1" ;;
    "launch missing="*" shown="*) pass permission-named "$1"; return 0 ;;
    *) fail permission-named "no launch line in the candidate's permissions.log${1:+: $1}" ;;
  esac
  return 1
}

# The candidate record's line (docs/results/candidates/README.md): `passed` only when the verdict
# ($1, rig_verdict's exit) is 0, written to file $2 with the run's link $3. $4 is the kind:
# update-test unless named (T-10's rehearsal writes `rehearsal`).
record_line() {
  _word=failed
  [ "$1" = 0 ] && _word=passed
  mkdir -p "$(dirname "$2")"
  echo "${4:-update-test} $_word $3" >> "$2"
}
