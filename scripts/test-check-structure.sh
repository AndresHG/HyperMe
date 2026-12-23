#!/bin/sh
# Tests scripts/check-structure.sh (issue 670, AC-7) on throwaway copies of the theme and gate
# files: the files as committed pass, and each way of breaking one fails with its own line.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failed=0

# An empty file for each relative Markdown link of the given files: stand_in <their folder> <file>...
stand_in() {
  from=$1
  shift
  grep -oh ']([^)#]*\.md' "$@" | sed 's/^](//' | grep -v '^http' | sort -u |
    while IFS= read -r link; do
      [ -e "$from/$link" ] && continue
      mkdir -p "$(dirname "$from/$link")" && : >"$from/$link"
    done
}

# A fresh copy of what the check reads, with every file a theme links to standing in as empty.
fresh() {
  rm -rf "${work:?}/root"
  mkdir -p "$work/root/docs" "$work/root/.claude"
  cp -R "$repo/docs/themes" "$work/root/docs/themes"
  cp -R "$repo/.claude/agents" "$work/root/.claude/agents"
  cp "$repo/CLAUDE.md" "$work/root/CLAUDE.md"
  cp "$repo/docs/HOW_WE_DECIDE.md" "$repo/docs/COORDINATOR.md" "$work/root/docs/"
  stand_in "$work/root" "$work/root/CLAUDE.md"
  stand_in "$work/root/docs" "$work/root/docs/HOW_WE_DECIDE.md" "$work/root/docs/COORDINATOR.md"
  grep -oh '](\.\./[^)#]*' "$work"/root/docs/themes/*.md | sed 's/^](//' | sort -u |
    while IFS= read -r link; do
      target="$work/root/docs/themes/$link"
      [ -e "$target" ] && continue
      case "$link" in
        */) mkdir -p "$target" ;;
        *.*) mkdir -p "$(dirname "$target")" && : >"$target" ;;
        *) mkdir -p "$target" ;;
      esac
    done
}

# expect <pass|fail> <name> [text the output must hold]
expect() {
  if out=$(sh "$here/check-structure.sh" "$work/root" 2>&1); then got=pass; else got=fail; fi
  if [ "$got" != "$1" ]; then
    echo "FAIL $2: wanted $1, got $got"
    echo "$out"
    failed=1
  elif [ -n "${3:-}" ] && ! echo "$out" | grep -q "$3"; then
    echo "FAIL $2: output lacks '$3'"
    echo "$out"
    failed=1
  else
    echo "ok   $2"
  fi
}

fresh
expect pass "the committed files pass"

fresh
sed '/^## Budgets$/d' "$work/root/docs/themes/tasks-home.md" >"$work/t" && mv "$work/t" "$work/root/docs/themes/tasks-home.md"
expect fail "a theme without a fixed section" "tasks-home.md: sections are"

fresh
awk '/^## Rules$/ { print "## Open questions"; next } /^## Open questions$/ { print "## Rules"; next } { print }' \
  "$work/root/docs/themes/tasks-home.md" >"$work/t" && mv "$work/t" "$work/root/docs/themes/tasks-home.md"
expect fail "a theme with its sections out of order" "tasks-home.md: sections are"

fresh
rm "$work/root/docs/themes/deep-runs-agents.md"
expect fail "a missing theme" "deep-runs-agents.md is missing"

fresh
printf '# Extra\n\n## What it is\n\n## Decisions\n\n## Rules\n\n## Open questions\n\n## Budgets\n\n## Links\n' \
  >"$work/root/docs/themes/extra.md"
expect fail "a theme the README does not list" "does not list extra.md"

fresh
echo "See [a spec](../../specs/0-nothing/spec.md)." >>"$work/root/docs/themes/tasks-home.md"
expect fail "a link that leads nowhere" "leads nowhere"

fresh
awk '/^## Budgets$/ { print; print ""; skip = 1; next } /^## Links$/ { skip = 0 } !skip { print }' \
  "$work/root/docs/themes/tasks-home.md" >"$work/t" && mv "$work/t" "$work/root/docs/themes/tasks-home.md"
expect fail "a theme with an empty section" "empty section: ## Budgets"

fresh
mkdir -p "$work/root/docs"
echo "See [nothing](themes/nothing.md)." >"$work/root/docs/DECISION_QUEUE.md"
expect fail "a decision queue link that leads nowhere" "DECISION_QUEUE.md: link"

fresh
sed 's/^tools:/Tools:/' "$work/root/.claude/agents/critic.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/critic.md"
expect fail "a misspelt frontmatter field" "'Tools' is not a field"

fresh
sed '/^tools:/d' "$work/root/.claude/agents/critic.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/critic.md"
expect fail "a gate with no tool list" "no 'tools: A, B' on one line"

fresh
sed 's/^tools:.*/tools: Read, Bash, Write/' "$work/root/.claude/agents/verifier.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/verifier.md"
expect fail "a gate that may write" "tool 'Write' is not one a gate may have"

fresh
sed 's/^tools:.*/&\
permissionMode: bypassPermissions/' "$work/root/.claude/agents/design.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/design.md"
expect fail "a gate with a permission mode" "sets no permissionMode"

fresh
sed 's/^tools:.*/&\
memory: project/' "$work/root/.claude/agents/architect.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/architect.md"
expect fail "a gate with a memory across runs" "sets no memory"

fresh
sed 's/^description:.*/description: Review gate #1 of the path/' "$work/root/.claude/agents/critic.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/critic.md"
expect fail "a description YAML would cut short" "contains ' #'"

fresh
sed '/^description:/d' "$work/root/.claude/agents/verifier.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/verifier.md"
expect fail "a gate without a description" "description is missing"

fresh
sed 's/^name: design$/name: designer/' "$work/root/.claude/agents/design.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/design.md"
expect fail "a name that is not the file name" "name is 'designer'"

fresh
{ echo; cat "$work/root/.claude/agents/architect.md"; } >"$work/t" && mv "$work/t" "$work/root/.claude/agents/architect.md"
expect fail "frontmatter that does not start on line 1" "line 1 is not '---'"

fresh
sed '/^## What you must not do$/d' "$work/root/.claude/agents/critic.md" >"$work/t" && mv "$work/t" "$work/root/.claude/agents/critic.md"
expect fail "a gate that does not say what it must not do" "no '## What you must not do'"

fresh
rm "$work/root/.claude/agents/verifier.md"
expect fail "a missing gate" "verifier.md is missing"

fresh
rm "$work/root/docs/HOW_WE_DECIDE.md"
expect fail "a missing decision page" "docs/HOW_WE_DECIDE.md is missing"

fresh
sed 's/COORDINATOR/ELSEWHERE/g' "$work/root/CLAUDE.md" >"$work/t" && mv "$work/t" "$work/root/CLAUDE.md"
expect fail "a CLAUDE.md that does not name the coordinator page" "CLAUDE.md does not name docs/COORDINATOR.md"

fresh
awk 'BEGIN { for (i = 0; i < 4600; i++) printf "word "; print "" }' >>"$work/root/CLAUDE.md"
expect fail "a CLAUDE.md over its word limit" "words, over"

fresh
echo "See [nothing](nothing.md)." >>"$work/root/docs/COORDINATOR.md"
expect fail "a coordinator page link that leads nowhere" "COORDINATOR.md: link"

exit "$failed"
