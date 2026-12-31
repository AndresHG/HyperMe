#!/bin/sh
# Tests scripts/check-key-entry.sh (issue 1277) on throwaway checkouts: it reads files only, and
# neither it nor this test runs the security tool. The commands under test keep their variables:
# nothing here expands them. Only flowbench's four key recipes are run, at the end, with invented
# keys, none of the caller's environment, and stand-ins for flowbench and the security tool.
# shellcheck disable=SC2016
set -eu

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/root"
failed=0

# fresh: a checkout with one listed, harmless use.
fresh() {
  rm -rf "$root"
  mkdir -p "$root/.config" "$root/.github/workflows"
  git init -q "$root"
  echo 'security find-generic-password -s hyperme-updater-key -a hyperme -w' >"$root/release.sh"
  printf '# a comment\n\nrelease.sh  1  the updater'"'"'s key\n' >"$root/.config/security-tool.txt"
}

# expect <pass|fail> <name> [text the output must hold]
expect() {
  git -C "$root" add -A
  if out=$(sh "$here/check-key-entry.sh" "$root" 2>&1); then got=pass; else got=fail; fi
  if [ "$got" = "$1" ] && printf '%s' "$out" | grep -qF -- "${3:-}"; then
    echo "ok - $2"
  else
    echo "not ok - $2: wanted $1 with '${3:-}', got $got"
    echo "$out"
    failed=1
  fi
}

# add <text>: a new file with a command the list does count, so only the direct rule can object.
add() {
  printf '%s\n' "$1" >"$root/new.txt"
  echo "new.txt 1 listed" >>"$root/.config/security-tool.txt"
}

fresh
expect pass "a listed use of another entry"

for command in \
  'security find-generic-password -s HyperMe -a "HyperMe keys" -w' \
  'keys=$(security find-generic-password -w -s HyperMe)' \
  "security find-generic-password -s 'HyperMe Dev' -w" \
  'security find-generic-password -a "HyperMe keys" -w' \
  'security find-generic-password -s ai.hyperme.connector -a google-client -w' \
  'k=$(security find-generic-password -w -s ai.hyperme.connector)' \
  'Run `security find-generic-password -s ai.hyperme.connector`.' \
  'security find-generic-password -a HyperMe\ keys -w' \
  'security find-generic-password -l HyperMe -w' \
  'security add-generic-password -U -A -s HyperMe -a x -w y' \
  'security find-generic-password -s=HyperMe -w' \
  'security find-generic-password -s \
  HyperMe -w' \
  'security set-generic-password-partition-list -S apple-tool: -s HyperMe'; do
  fresh
  add "$command"
  expect fail "a listed file still may not run: $command" "new.txt:1 reaches"
done

fresh
add 'Command::new("security")
    .args([
        "find-generic-password",
        "-s",
        SERVICE,
        "-a",
        "HyperMe keys",
        "-w",
    ])'
expect fail "a command spread over lines, as in Rust" "new.txt:3 reaches"

fresh
add 'security delete-generic-password -s ai.hyperme.connector.dev -a "HyperMe keys"'
expect pass "the test copy's connector entry is another one"

fresh
printf 'S=HyperMe\n\n\n\n\nsecurity find-generic-password -s "$S" -w\n' >"$root/new.sh"
expect fail "a name behind a variable: a file that is not listed" "new.sh has 1 lines"

fresh
echo 'security find-generic-password -s "$S" -w' >>"$root/release.sh"
expect fail "one more use in a listed file" "release.sh has 2 lines"

fresh
echo 'let store = Keychain::new(SERVICE, "security");' >"$root/new.rs"
expect fail "the examples' wrapper of the tool" "new.rs has 1 lines"

for name in 'const SERVICE: &str = "ai.hyperme.connector";' "SERVICE='HyperMe Dev'" 'service=HyperMe'; do
  fresh
  add "$name$(printf '\n\n\n\n\n\n\n\n\n.')security find-generic-password -s SERVICE -w"
  expect fail "a listed file that gives a name to one of the entries: $name" "new.txt:1 names"
done

fresh
echo 'security dump-keychain -d' >"$root/new.sh"
expect fail "the whole keychain" "new.sh has 1 lines"

fresh
rm "$root/release.sh"
expect fail "a listed file with no such command left" "lists release.sh"

fresh
rm "$root/.config/security-tool.txt"
expect fail "no list" "security-tool.txt is missing"

fresh
echo 'security add-generic-password -s HyperMe -a "HyperMe keys" -w invented' >"$root/.github/workflows/idle-compare.yml"
echo '.github/workflows/idle-compare.yml 1 invented keys' >>"$root/.config/security-tool.txt"
expect pass "the invented keys of the hosted idle comparison"

# The recipes that ask for a key are whole commands: an unfinished one never asks, and the shell
# shows the key that is pasted into it.
awk -v out="$work/recipe" '
  /^```bash$/ { n++; inside = 1; next }
  /^```$/ { inside = 0 }
  inside { print > (out n ".sh") }' "$here/../spikes/flowbench/README.md"
mkdir -p "$work/target/release" "$work/stand-ins"
printf '#!/bin/sh\necho "got $GROQ_API_KEY $OPENAI_API_KEY ${ANTHROPIC_API_KEY-unset}"\n' >"$work/target/release/flowbench"
printf '#!/bin/sh\nexit 1\n' >"$work/stand-ins/security"
chmod +x "$work/target/release/flowbench" "$work/stand-ins/security"
asked=0
for recipe in "$work"/recipe*.sh; do
  grep -q 'read -rs' "$recipe" || continue
  asked=$((asked + 1))
  if bash -n "$recipe"; then echo "ok - flowbench recipe $asked is a whole command"; else failed=1; fi
  # Each invented key is pasted with a line break of its own and then Enter: an empty answer must
  # not move a key to the next name. What came back is never printed.
  # Two recipes ask for Groq's key alone, and one of them goes to another worktree first: here, nowhere.
  want="got invented-1 invented-2 unset"
  grep -q OPENAI_API_KEY "$recipe" || want="got invented-1  unset"
  sed 's#^cd [^ ]*voice-before/spikes/flowbench #cd . #' "$recipe" >"$recipe.here"
  got=$(cd "$work" && printf 'invented-1\n\ninvented-2\n\n-\n' |
    env -i PATH="$work/stand-ins:$PATH" bash "$recipe.here" 2>/dev/null | grep '^got') || got=
  if [ "$got" = "$want" ]; then
    echo "ok - flowbench recipe $asked keeps each key under its own name"
  else
    echo "not ok - flowbench recipe $asked: a key is missing or under another name"
    failed=1
  fi
done
[ "$asked" = 4 ] || { echo "not ok - $asked flowbench recipes ask for a key, not 4"; failed=1; }

exit "$failed"
