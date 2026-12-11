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
