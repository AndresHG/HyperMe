#!/bin/sh
# Nothing in the repository reaches HyperMe's own Keychain entries through macOS's `security` tool
# (issue 1277). Its prompt puts "Always Allow" beside "Allow", and that click lets every program of
# the user read the whole entry from then on. A program asks for the one key it needs without
# showing it, or reads the entry through the app's own `KeychainStore`, as provider_check does.
#
#   scripts/check-key-entry.sh [ROOT]
#
# ROOT is a git checkout (default: the folder above this script). It reads the tracked files:
#
#   1. A `security` password command with the name of one of HyperMe's entries on its line or the
#      six after it fails, a line broken with a backslash included. The one exception is the hosted
#      idle comparison, which writes invented keys on GitHub's own runner.
#   2. A name can hide behind a variable, so every line with such a command is counted in
#      .config/security-tool.txt: a file that is not there, or whose count differs, fails. So does
#      a listed file that gives a "service" variable the name of one of the entries.
#
# In a listed file it cannot see a name under any other variable, or one put together from pieces.
#
# Exits 1 with one line per problem. scripts/test-check-key-entry.sh tests it.
set -eu

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
list="$root/.config/security-tool.txt"
# `Keychain::new(` is the examples' own wrapper of the tool (examples/support/keychain.rs).
commands='(find|add|delete|set)-(generic|internet)-password|dump-keychain|security export|security -i|Keychain::new\('
# The services HyperMe, HyperMe Dev and ai.hyperme.connector, and the account all of them use. The
# test copy's connector entry has that account too, and is not one of them.
service='(HyperMe( Dev)?|ai[.]hyperme[.]connector)([^.A-Za-z0-9_-]|$)'
entries="HyperMe.? keys|[\"']$service|-[sl][[:space:]=]*$service"
names="[Ss](ervice|ERVICE)[^=]*= *[\"']?$service"
# Its hosted-runner guard is beside the command, and the keys it writes are invented.
hosted=.github/workflows/idle-compare.yml
fail=0

problem() {
  echo "check-key-entry: $1" >&2
  fail=1
}

git -C "$root" rev-parse --git-dir >/dev/null
[ -f "$list" ] || { problem ".config/security-tool.txt is missing"; exit 1; }

found=$(git -C "$root" grep -lIE "$commands" -- . \
  ':!scripts/check-key-entry.sh' ':!scripts/test-check-key-entry.sh' ':!.config/security-tool.txt') || [ $? -eq 1 ]

while IFS= read -r file; do
  [ -n "$file" ] || continue
  if [ "$file" != "$hosted" ]; then
    hits=$(COMMANDS="$commands" ENTRIES="$entries" awk '
      { gsub(/ai[.]hyperme[.]connector[.]dev -a "HyperMe keys"/, ""); line[NR] = $0 }
      END {
        for (i = 1; i <= NR; i++) if (line[i] ~ ENVIRON["COMMANDS"])
          for (j = i; j <= i + 6 && j in line; j++) {
            text = (j > i && line[j - 1] ~ /\\$/ ? substr(text, 1, length(text) - 1) " " : "") line[j]
            if (text ~ ENVIRON["ENTRIES"]) { print i; break }
          }
      }' "$root/$file")
    for n in $hits; do
      problem "$file:$n reaches one of HyperMe's Keychain entries through the security tool: ask for the key without showing it, or use KeychainStore"
    done
    hits=$(NAMES="$names" awk '$0 ~ ENVIRON["NAMES"] { print NR }' "$root/$file")
    for n in $hits; do
      problem "$file:$n names one of HyperMe's Keychain entries in a file that uses the security tool"
    done
  fi
  count=$(grep -cE "$commands" "$root/$file")
  listed=$(awk -v f="$file" '$1 == f { print $2 }' "$list")
  [ "$count" = "$listed" ] ||
    problem "$file has $count lines with a password command of the security tool, and .config/security-tool.txt says ${listed:-none}. If none of them can reach an entry of HyperMe's, correct the list"
done <<EOF
$found
EOF

while read -r file _; do
  case "$file" in '' | '#'*) continue ;; esac
  printf '%s\n' "$found" | grep -qxF "$file" ||
    problem ".config/security-tool.txt lists $file, which has no such command: remove the line"
done <"$list"

[ "$fail" -eq 0 ] && echo "check-key-entry: ok"
exit "$fail"
