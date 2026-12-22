#!/bin/sh
# Checks the files that hold how HyperMe is built (issue 670):
#
#   - every theme file in docs/themes/ has the six fixed sections, in order and none empty,
#     and is listed in docs/themes/README.md; the seven themes exist; relative links in the
#     theme files and in docs/DECISION_QUEUE.md lead to files
#   - docs/HOW_WE_DECIDE.md and docs/COORDINATOR.md exist, CLAUDE.md names both, and their
#     relative links and CLAUDE.md's lead to files; CLAUDE.md stays a map, under its word limit
#   - every gate in .claude/agents/ parses as a Claude Code subagent file: frontmatter opened
#     on line 1 and closed, a `name` equal to the file name, a `description`, only fields
#     Claude Code knows (it ignores an unknown one without a word), and the four parts of its
#     body; the four gates exist
#   - no gate can write: `tools` is there, on one line, and names only Read, Grep, Glob and
#     Bash, and there is no `permissionMode`, `memory`, `hooks`, `mcpServers` or `skills`.
#     What a gate does through Bash is held by its instructions only.
#
#   scripts/check-structure.sh [ROOT]
#
# ROOT is the repository root (default: the folder above this script). Exits 1 with one line
# per problem. scripts/test-check-structure.sh tests it.
set -eu

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
themes="$root/docs/themes"
agents="$root/.claude/agents"
fail=0

problem() {
  echo "check-structure: $1" >&2
  fail=1
}

# --- themes -------------------------------------------------------------------------------

for name in dictation-speech commands-router hyper-panel-look mail-calendar-connectors \
  tasks-home platform-build-tests deep-runs-agents; do
  [ -f "$themes/$name.md" ] || problem "docs/themes/$name.md is missing"
done
[ -f "$themes/README.md" ] || problem "docs/themes/README.md is missing"

for file in "$themes"/*.md; do
  [ -f "$file" ] || continue
  base=$(basename "$file")
  [ "$base" = "README.md" ] && continue

  head -n 1 "$file" | grep -q '^# ' || problem "docs/themes/$base: line 1 is not a '# ' title"

  found=$(grep '^## ' "$file" | tr '\n' '|')
  want="## What it is|## Decisions|## Rules|## Open questions|## Budgets|## Links|"
  [ "$found" = "$want" ] ||
    problem "docs/themes/$base: sections are '$found', want '$want'"

  empty=$(awk '
    /^## / { if (title != "" && lines == 0) print title; title = $0; lines = 0; next }
    title != "" && NF > 0 { lines++ }
    END { if (title != "" && lines == 0) print title }' "$file" | tr '\n' ' ')
  [ -z "$empty" ] || problem "docs/themes/$base: empty section: $empty"

  if [ -f "$themes/README.md" ]; then
    grep -q "($base)" "$themes/README.md" || problem "docs/themes/README.md does not list $base"
  fi
done

# --- how we work ----------------------------------------------------------------------------

# Every session loads CLAUDE.md whole, so each line added there weakens the others. Past the limit,
# move detail to a theme file, docs/README.md or a script; do not raise the number.
claude_words=4500

if [ -f "$root/CLAUDE.md" ]; then
  words=$(wc -w <"$root/CLAUDE.md" | tr -d ' ')
  [ "$words" -le "$claude_words" ] ||
    problem "CLAUDE.md has $words words, over $claude_words: move decisions of one area to its theme file"
else
  problem "CLAUDE.md is missing"
fi
for name in HOW_WE_DECIDE COORDINATOR; do
  [ -f "$root/docs/$name.md" ] || problem "docs/$name.md is missing"
  grep -qs "docs/$name.md" "$root/CLAUDE.md" || problem "CLAUDE.md does not name docs/$name.md"
done

# Relative links in the theme files, their README, the decision queue and the files above lead to
# a file or folder that exists.
for file in "$themes"/*.md "$root/docs/DECISION_QUEUE.md" "$root/docs/HOW_WE_DECIDE.md" \
  "$root/docs/COORDINATOR.md" "$root/CLAUDE.md"; do
  [ -f "$file" ] || continue
  shown=${file#"$root"/}
  grep -o '](\([^)]*\))' "$file" | sed 's/^](//; s/)$//' | while IFS= read -r link; do
    case "$link" in
      http://* | https://* | '#'* | mailto:*) continue ;;
    esac
    target=${link%%#*}
    [ -e "$(dirname "$file")/$target" ] || echo "$shown: link '$link' leads nowhere"
  done
done >"${TMPDIR:-/tmp}/check-structure.$$"
while IFS= read -r line; do
  problem "$line"
done <"${TMPDIR:-/tmp}/check-structure.$$"
rm -f "${TMPDIR:-/tmp}/check-structure.$$"

# --- gates --------------------------------------------------------------------------------

known="name description tools disallowedTools model permissionMode maxTurns autoCompactWindow skills mcpServers hooks memory background omitClaudeMd effort isolation color initialPrompt experimental"

for name in architect critic design verifier; do
  [ -f "$agents/$name.md" ] || problem ".claude/agents/$name.md is missing"
done

for file in "$agents"/*.md; do
  [ -f "$file" ] || continue
  base=$(basename "$file")
  where=".claude/agents/$base"

  [ "$(head -n 1 "$file")" = "---" ] || {
    problem "$where: line 1 is not '---', so Claude Code skips the file"
    continue
  }
  close=$(awk 'NR > 1 && $0 == "---" { print NR; exit }' "$file")
  [ -n "$close" ] || {
    problem "$where: the frontmatter is never closed with '---'"
    continue
  }

  front=$(sed -n "2,$((close - 1))p" "$file")

  # Top-level keys only: a line that starts in column 1. Indented lines belong to the key above.
  echo "$front" | grep -v '^[[:space:]]' | grep -v '^$' | while IFS= read -r line; do
    case "$line" in
      [A-Za-z]*:*) ;;
      *) echo "$where: frontmatter line '$line' is not 'key: value'"; continue ;;
    esac
    key=${line%%:*}
    case " $known " in
      *" $key "*) ;;
      *) echo "$where: '$key' is not a field Claude Code reads" ;;
    esac
  done >"${TMPDIR:-/tmp}/check-structure.$$"
  while IFS= read -r line; do
    problem "$line"
  done <"${TMPDIR:-/tmp}/check-structure.$$"
  rm -f "${TMPDIR:-/tmp}/check-structure.$$"

  agent=$(echo "$front" | sed -n 's/^name:[[:space:]]*//p')
  [ "$agent" = "${base%.md}" ] || problem "$where: name is '$agent', want '${base%.md}'"
  case "$agent" in
    *:* | -*) problem "$where: a name cannot contain ':' or start with '-'" ;;
  esac

  description=$(echo "$front" | sed -n 's/^description:[[:space:]]*//p')
  [ -n "$description" ] || problem "$where: description is missing or empty"
  # An unquoted YAML value does not parse with ': ' in it, and ends at ' #'.
  case "$description" in
    '"'* | "'"*) ;;
    *": "*) problem "$where: description contains ': ' and is not quoted, so the YAML does not parse" ;;
    *" #"*) problem "$where: description contains ' #' and is not quoted, so YAML cuts it there" ;;
  esac

  # A gate reads and runs checks; it never gets a tool that writes, nor a permission mode.
  tools=$(echo "$front" | sed -n 's/^tools:[[:space:]]*//p')
  [ -n "$tools" ] || problem "$where: no 'tools: A, B' on one line, so the gate may inherit every tool"
  for tool in $(echo "$tools" | tr ',' ' '); do
    case "$tool" in
      Read | Grep | Glob | Bash) ;;
      *) problem "$where: tool '$tool' is not one a gate may have (Read, Grep, Glob, Bash)" ;;
    esac
  done
  # Nor anything that gives it more than its file: a permission mode, a memory across runs
  # (a gate is a fresh pass), hooks, connectors or skills.
  for field in permissionMode memory hooks mcpServers skills; do
    if echo "$front" | grep -q "^$field:"; then
      problem "$where: a gate sets no $field"
    fi
  done

  for part in "## When you run" "## What you are given" "## What you answer" "## What you must not do"; do
    sed -n "$((close + 1)),\$p" "$file" | grep -qx "$part" || problem "$where: the body has no '$part'"
  done
done

[ "$fail" = 0 ] && echo "check-structure: themes, gates and how-we-work files are in order"
exit "$fail"
