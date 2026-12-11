# shellcheck shell=bash
# shellcheck disable=SC2154 # root, pass and fail are the includer's
# T-10: the decisions of `scripts/release-rehearsal.sh run`, apart from the script so that
# scripts/test-release-rehearsal.sh holds each of them green and red on any machine. The script
# itself refuses every machine but a hosted runner before it sources this.
#
# Each judge reads what the run saw, calls the includer's `pass <check> <detail>` or
# `fail <check> <detail>`, and returns 1 on a fail. The release files are the ones
# scripts/release-macos.sh writes to dist/v<version>/ (docs/RELEASING.md, "What a release
# contains").

# The five files a release uploads, each there and not empty (AC-5: no release, no green).
judge_assets() { # dist, version, arch
  _missing=""
  for _f in "HyperMe_$2_$3.dmg" "HyperMe_$2_$3.app.tar.gz" "HyperMe_$2_$3.app.tar.gz.sig" latest.json SHA256SUMS; do
    [ -s "$1/$_f" ] || _missing="$_missing $_f"
  done
  if [ -n "$_missing" ]; then
    fail assets-found "missing or empty in $1:$_missing"
    return 1
  fi
  pass assets-found "the DMG, the archive, its signature, latest.json and SHA256SUMS of v$2"
}

# SHA256SUMS names the DMG and the archive, and both match it.
judge_sums() { # dist
  if ! grep -q '\.dmg$' "$1/SHA256SUMS" 2>/dev/null || ! grep -q '\.app\.tar\.gz$' "$1/SHA256SUMS"; then
    fail sums-match "SHA256SUMS does not name both the DMG and the archive"
    return 1
  fi
  if ! (cd "$1" && shasum -a 256 -c SHA256SUMS >/dev/null 2>&1); then
    fail sums-match "a file does not match SHA256SUMS"
    return 1
  fi
  pass sums-match "the DMG and the archive match SHA256SUMS"
}

# latest.json is exactly what the updater of every installed copy reads: this version, notes, a
# date it can parse, one platform, the archive's URL in this version's release of this
# repository, and the .sig file's own text as the signature.
judge_manifest() { # dist, version, arch, owner/name
  _why=$(python3 - "$1" "$2" "$3" "$4" <<'PY' 2>&1
import datetime, json, sys
dist, version, arch, repo = sys.argv[1:]
archive = f"HyperMe_{version}_{arch}.app.tar.gz"
try:
    m = json.load(open(f"{dist}/latest.json"))
except Exception as e:
    sys.exit(f"latest.json is not JSON: {e}")
if sorted(m) != ["notes", "platforms", "pub_date", "version"]:
    sys.exit(f"latest.json's keys are {sorted(m)}")
if m["version"] != version:
    sys.exit(f"it announces {m['version']}, not {version}")
if not str(m["notes"]).strip():
    sys.exit("its notes are empty")
try:
    datetime.datetime.strptime(m["pub_date"], "%Y-%m-%dT%H:%M:%SZ")
except Exception:
    sys.exit(f"its date {m['pub_date']!r} is not RFC 3339 in UTC")
if list(m["platforms"]) != [f"darwin-{arch}"]:
    sys.exit(f"its platforms are {list(m['platforms'])}, not darwin-{arch} alone")
entry = m["platforms"][f"darwin-{arch}"]
url = f"https://github.com/{repo}/releases/download/v{version}/{archive}"
if entry.get("url") != url:
    sys.exit(f"its URL is {entry.get('url')}, not {url}")
if entry.get("signature") != open(f"{dist}/{archive}.sig").read().strip():
    sys.exit("its signature is not the text of the archive's .sig file")
PY
  ) || { fail manifest-right "$_why"; return 1; }
  pass manifest-right "v$2, darwin-$3, the URL of release v$2 of $4, the .sig file's signature"
}

# The version is above every published one: a published tag would make the real upload fail, and
# the updater would never offer a version that is not newer.
judge_version_new() { # version, published versions (one per line, no leading v)
  _why=$(python3 - "$1" "$2" <<'PY' 2>&1
import sys
version, published = sys.argv[1], [v.strip() for v in sys.argv[2].splitlines() if v.strip()]
def key(v):
    core, _, pre = v.partition("-")
    return tuple(int(x) for x in core.split(".")) + ((0, pre) if pre else (1, ""))
if not published:
    sys.exit("no published version was read: nothing to compare with")
newest = max(published, key=key)
if key(version) <= key(newest):
    sys.exit(f"v{version} is not above the newest published v{newest}")
print(newest)
PY
  ) || { fail version-new "$_why"; return 1; }
  pass version-new "v$1 is above the newest published v$_why"
}

# The minisign key id (8 bytes after the 2-byte algorithm) of a base64 key or signature, as Tauri
# writes them: base64 of minisign's own text, whose second line is base64 again.
minisign_key_id() { # base64 text
  python3 - "$1" <<'PY' 2>/dev/null
import base64, sys
text = base64.b64decode(sys.argv[1].strip(), validate=True).decode()
print(base64.b64decode(text.splitlines()[1].strip(), validate=True)[2:10].hex())
PY
}

# The real updater's public key, from tauri.conf.json as the app reads it.
release_pubkey() { # tauri.conf.json
  python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["plugins"]["updater"]["pubkey"])' "$1"
}

# The archive was signed by the rehearsal's own key, and not by the real one.
judge_keys() { # .sig file, the real public key (base64), the rehearsal's .pub file
  _sig=$(minisign_key_id "$(cat "$1" 2>/dev/null)") || _sig=""
  _real=$(minisign_key_id "$2") || _real=""
  _mine=$(minisign_key_id "$(cat "$3" 2>/dev/null)") || _mine=""
  if [ -z "$_sig" ] || [ -z "$_real" ] || [ -z "$_mine" ]; then
    fail rehearsal-key "a key id could not be read (signature '$_sig', real '$_real', rehearsal '$_mine')"
    return 1
  elif [ "$_sig" = "$_real" ]; then
    fail rehearsal-key "the archive is signed with the real updater key ($_real)"
    return 1
  elif [ "$_sig" != "$_mine" ]; then
    fail rehearsal-key "the archive is signed with key $_sig, not the rehearsal's $_mine"
    return 1
  fi
  pass rehearsal-key "signed with the rehearsal's key $_mine, not the real $_real"
}

# AC-1 on the asset itself: release-symbols.sh on the archive's binary. Needs `root`.
judge_binary() { # the binary
  if _out=$(sh "$root/scripts/release-symbols.sh" "$1" 2>&1); then
    pass binary-clean "$_out"
  else
    fail binary-clean "$(echo "$_out" | head -2 | tr '\n' ' ')"
    return 1
  fi
}

# Signed, and by the local identity every published version shares (docs/RELEASING.md).
judge_signed() { # codesign --verify's exit, codesign -dvv's text
  if [ "$1" != 0 ]; then
    fail signed-local "codesign --verify --deep --strict failed"
    return 1
  elif ! printf '%s\n' "$2" | grep -qx 'Authority=HyperMe Local Signing'; then
    fail signed-local "not signed by \"HyperMe Local Signing\": $(printf '%s' "$2" | grep -E '^(Authority|Signature)=' | tr '\n' ' ')"
    return 1
  fi
  pass signed-local "verified; Authority=HyperMe Local Signing"
}

# The DMG holds the very app the archive holds.
judge_same() { # the archive app's tree hash, the DMG app's
  if [ -z "$1" ] || [ "$1" != "$2" ]; then
    fail dmg-matches-archive "the DMG's app (${2:-none}) is not the archive's (${1:-none})"
    return 1
  fi
  pass dmg-matches-archive "the same files, tree hash $1"
}

# Tauri's own updater, with this app's settings, installed the release's archive with the
# release's own signature (the driver's exit 0 with --expect installed, and its line).
judge_swap() { # driver exit, its last line, version
  if [ "$1" = 0 ] && [ "$2" = "installed $3" ]; then
    pass updater-accepts "Tauri's updater installed v$3 from the release's own archive and signature"
  else
    fail updater-accepts "the updater did not install v$3: $2"
    return 1
  fi
}

# The app copied from the DMG into an Applications folder is this version, its signature intact.
judge_installed() { # the copy's version, the version, codesign --verify's exit on the copy
  if [ "$3" = 0 ] && [ -n "$2" ] && [ "$1" = "$2" ]; then
    pass installed "v$2 from the DMG, signature intact"
  else
    fail installed "the copy says v$1, codesign exit $3"
    return 1
  fi
}

# The tree hash of a folder: every file's path and content, in order.
tree_hash() { # folder
  [ -d "$1" ] || return 0
  (cd "$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)
}

# The rehearsal's last word, called by its exit trap: the verdict over every named check, and the
# candidate record's `rehearsal` line when a record is named. Returns 1 when red, and the line then
# says failed (T-10 AC-4). Needs rig_verdict (rig/probe/verdict.sh) and record_line
# (rig/update/lib.sh).
rehearsal_close() { # checks, results, exit status, record file or "", run link
  _verdict=0
  rig_verdict "$1" "$2" "$3" "${REHEARSAL_TAP:-}" scripts/release-rehearsal.sh || _verdict=1
  if [ -n "$4" ]; then
    record_line "$_verdict" "$4" "$5" rehearsal
  fi
  return "$_verdict"
}
