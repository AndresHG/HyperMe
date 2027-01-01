#!/bin/sh
# Holds the CI wiring together (issue 977 AC-4). Fails, with one line per gap, when:
#   - a workflow that runs on push to master is missing from master-report.yml's list (its red
#     runs would reach no tracking issue), or that list names a workflow that does not exist;
#   - a workflow that runs on a schedule (GitHub runs it on master) is followed by neither
#     master-report.yml nor scripts/nightly-jobs.txt;
#   - either kind, or one a pull request starts, has a macOS job and is missing from rerun-cancelled.yml's list or from
#     RERUN_WORKFLOWS in scripts/ci-runs-lib.sh (a lost Mac runner would leave it cancelled: the
#     nightly App start, 14 December 2026);
#   - a draft would start a Mac job, or marking it ready would not (issue 1240): a workflow with a
#     Mac job on pull requests must list opened, synchronize, reopened and ready_for_review, and
#     each Mac job must be skipped for a draft, by its own `if` or by needing a job that is.
#     converted_to_draft is refused: the run it starts would cancel the one under way.
#     Only `pull_request` is read for this: a Mac job started by a push to a topic branch or by
#     another event is not flagged;
#   - e2e.yml does not run one job for each half scripts/rig-e2e-lib.sh lists (issue 1496): the
#     tests of a half with no job would be missing, and nothing would be red;
#   - a scripts/test-*.sh is run by no workflow (its script would be tested by nobody);
#   - a workflow, or an action of this repository, installs another Rust than $rust below, `stable`
#     included, or a rust-toolchain file would choose one (issue 1336: on 24 December 2026 a new
#     stable's Clippy turned every branch red at once).
#
#   sh scripts/ci-wiring.sh [--root <dir>]
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
if [ "${1:-}" = --root ]; then root=$2; fi
wf="$root/.github/workflows"
# The one Rust version of CI. Raised by hand, here and in every workflow, in a pull request of its
# own, whose checks then run on the new version (CONTRIBUTING.md, "Pull requests").
rust=1.101.0
gaps=0
gap() {
  echo "ci-wiring: $1"
  gaps=$((gaps + 1))
}

# listed <workflow file>: the names in its `workflows: [...]` line, one per line.
listed() { sed -n 's/^ *workflows: *\[\(.*\)\] *$/\1/p' "$wf/$1" | tr ',' '\n' | sed 's/^ *//; s/ *$//'; }
# on_master_push <file>: true when its `on:` runs it on a push to master. Read in every shape
# GitHub takes (`on: push`, `on: [push, ...]`, a `push:` block with `branches` inline or as a
# list, quoted or not) and failing closed: a push with no branch filter, with `branches-ignore`,
# or with a branch pattern of `*` or `**`, counts as master's; only `branches` without master,
# or tags alone, does not (review of PR 981).
on_master_push() {
  awk '
    function unq(v) { gsub(/["'"'"' \t]/, "", v); return v }
    function take(list,   n, i, a) {
      n = split(list, a, ",")
      for (i = 1; i <= n; i++) { v = unq(a[i]); if (v != "") { has_list = 1; if (v == "master" || v == "*" || v == "**") hit = 1 } }
    }
    /^[ \t]*#/ { next }
    /^on:[ \t]*[^ \t#]/ {
      if ($0 ~ /^on:[ \t]*\[?[^]]*push/) { push = 1; nofilter = 1 }
      on = 0; next
    }
    /^on:/ { on = 1; next }
    on && /^[^ ]/ { on = 0 }
    on && /^  [a-z_-]+:/ {
      inpush = ($0 ~ /^  push:/); key = ""
      if (inpush) { push = 1; seen = 1 }
      next
    }
    on && inpush && /^    [a-z_-]+:/ {
      key = $0; sub(/^ +/, "", key); sub(/:.*/, "", key)
      if (key == "branches") { bkey = 1; rest = $0; sub(/^[^:]*:/, "", rest); gsub(/[][]/, "", rest); take(rest) }
      else if (key == "branches-ignore") ignore = 1
      else if (key == "tags") tags = 1
      next
    }
    on && inpush && key == "branches" && /^ +- / { v = $0; sub(/^ +- /, "", v); take(v); next }
    END {
      if (!push) exit 1
      if (nofilter || ignore || hit) exit 0
      if (!bkey && !tags) exit 0
      exit 1
    }' "$1"
}

# on_schedule <file>: true when its `on:` has a schedule, inline or as a key.
on_schedule() {
  awk '
    /^[ \t]*#/ { next }
    /^on:[ \t]*[^ \t#]/ { if ($0 ~ /schedule/) found = 1; on = 0; next }
    /^on:/ { on = 1; next }
    on && /^[^ ]/ { on = 0 }
    on && /^  schedule:/ { found = 1 }
    END { exit !found }' "$1"
}

# draft_gaps: what issue 1240 finds wrong in the workflows, one line each. The files are read by
# Ruby's YAML parser (on GitHub's Linux image and on a Mac), not by patterns: two reviews found
# ordinary layouts that patterns let through. Only workflows that run when a pull request is
# opened, pushed to or marked ready are read, so one started by a label is left alone. A job is
# skipped for a draft only when one of its condition's `&&` parts, outside any parenthesis and with
# no `||` beside it, is the draft condition (in ci.yml, also the plan's Mac answer, which is false
# for a draft), or when it needs such a job and its condition names no status function. It fails
# closed: a job not plainly on Linux or Windows is a Mac job, a workflow that calls another is
# taken as one with a Mac job, and a file, a trigger or a type it cannot read is a gap.
draft_gaps() {
  # shellcheck disable=SC2016 # Ruby's own text
  parsed=$(ruby -ryaml -rjson -e '
    all = ARGV.map do |f|
      text = File.read(f, encoding: "UTF-8")
      doc = begin
        YAML.respond_to?(:unsafe_load) ? YAML.unsafe_load(text) : YAML.load(text)
      rescue Psych::Exception
        nil
      end
      # YAML 1.1 reads the key `on` as true; GitHub reads it as text.
      doc["on"] = doc.delete(true) if doc.is_a?(Hash) && doc.key?(true)
      [File.basename(f), doc]
    end
    puts JSON.generate(all.to_h)' "$wf"/*.yml) || return 1
  # shellcheck disable=SC2016 # jq's own text
  printf '%s' "$parsed" | jq -r '
    def list: if type == "array" then . elif . == null then [] else [.] end;
    def plain: ((.["runs-on"]? | strings) // "") | test("^(ubuntu|windows)-[a-z0-9.-]+$");
    # The condition as one expression, its texts blanked; "" when it is not one expression.
    def expression($file):
      (. // "" | tostring | gsub("^\\s+|\\s+$"; "")) as $c
      | (if ($c | test("\\$\\{\\{")) then ($c | capture("^\\$\\{\\{(?<e>((?!\\}\\}).)*)\\}\\}$"; "m") // {e: ""} | .e) else $c end)
      | if $file == "ci.yml" then gsub("needs\\.plan\\.outputs\\.mac == '"'true'"'"; "PLAN_MAC") else . end
      | gsub("'"'([^']|'')*'"'"; "TEXT");
    def skips($file):
      expression($file)
      | until(test("\\([^()]*\\)") | not; gsub("\\([^()]*\\)"; "<>"))
      | (contains("||") | not)
        and any(split("&&")[] | gsub("^\\s+|\\s+$"; ""); . == "github.event.pull_request.draft != true" or . == "PLAN_MAC");
    def status: (. // "" | tostring) | test("(success|failure|always|cancelled)\\s*\\("; "i");
    . as $all
    | ([to_entries[] | select((.value | type) == "object" and (.value.jobs | type) == "object"
          and (.value.jobs | length) > 0 and all(.value.jobs[]; plain)) | "./.github/workflows/" + .key]) as $linux
    | to_entries[] | .key as $file | .value as $doc
    | "\($file): cannot read its pull request trigger or its jobs (issue 1240)" as $unread
    | if ($doc | type) != "object" or ($doc.jobs | type) != "object" or ($doc.jobs | length) == 0
          or any($doc.jobs[]; type != "object") then $unread
      else
        ($doc.on | if type == "object" then . else ([list[] | {key: tostring, value: null}] | from_entries) end) as $on
        | if ($on | length) == 0 or ($on | has("pull_request_target")) then $unread
          elif ($on | has("pull_request") | not) then empty
          elif ($on.pull_request | type | . != "object" and . != "null") then $unread
          else
            ($on.pull_request.types | if . == null then ["opened", "synchronize", "reopened"] else list end) as $types
            | ["opened", "synchronize", "reopened", "ready_for_review"] as $want
            | if any($types[]; type != "string" or (test("^[a-z_]+$") | not)) or ($types | length) == 0 then $unread
              else
                (if ($types | index("converted_to_draft"))
                  then "\($file) runs on '"'converted_to_draft'"': that run would cancel the one under way (issue 1240)" else empty end),
                (if any($types[]; . as $t | $want | index($t) != null) then
                  ([$doc.jobs | to_entries[]
                    | select((.value | plain) or (.value.uses as $u | ($u | type) == "string" and ($linux | index($u)) != null) | not)
                    | .key]) as $macs
                  | if ($macs | length) == 0 then empty else
                      ($want[] | select(. as $t | $types | index($t) == null)
                        | "\($file) starts a Mac for a pull request but does not run on '"'\\(.)'"' (issue 1240)"),
                      (([$doc.jobs | to_entries[] | select(.value.if | skips($file)) | .key]) as $own
                        # A job is skipped with a job it needs, unless its condition names a status function.
                        | {off: $own, was: null}
                        | until(.off == .was;
                            .off as $off | {was: $off, off: ([$doc.jobs | to_entries[]
                              | select((.key as $k | $off | index($k) != null)
                                or ((.value.if | status | not) and any(.value.needs | list[]; . as $n | $off | index($n) != null))) | .key])})
                        | .off as $off
                        | $macs[] | select(. as $j | $off | index($j) == null)
                        | "\($file): a draft would start the Mac job '"'\\(.)'"' (issue 1240)")
                    end
                  else empty end)
              end
          end
      end'
}

# rust_gaps: every step that installs or chooses another Rust than $rust, one line each, read by
# Ruby's YAML parser as draft_gaps does. A file it cannot read stops it.
rust_gaps() {
  # shellcheck disable=SC2016 # Ruby's own text
  ruby -ryaml -e '
    root, want = ARGV
    want = "dtolnay/rust-toolchain@#{want}"
    walk = lambda do |file, node|
      case node
      when Array then node.each { |n| walk.call(file, n) }
      when Hash
        uses = node["uses"].to_s
        if uses =~ /toolchain|setup-rust|rustup/i
          if uses != want
            puts "#{file} installs Rust with \x27#{uses}\x27, not #{want}"
          elsif node["with"].is_a?(Hash) && node["with"].key?("toolchain")
            puts "#{file} gives dtolnay/rust-toolchain a toolchain of its own"
          end
        end
        node["run"].to_s.each_line do |l|
          l = l.strip
          next if l.start_with?("#")
          if l =~ /\brustup\s+(toolchain|install|default|update|override|run|\+)|\b(cargo|rustc|rustdoc)\s+\+|RUSTUP_TOOLCHAIN|rustup\.rs/
            puts "#{file} chooses a Rust of its own: #{l}"
          end
        end
        puts "#{file} chooses a Rust of its own: RUSTUP_TOOLCHAIN" if node.key?("RUSTUP_TOOLCHAIN")
        node.each_value { |n| walk.call(file, n) }
      end
    end
    Dir.glob(["#{root}/.github/workflows/*.yml", "#{root}/.github/actions/**/action.{yml,yaml}"]).sort.each do |f|
      text = File.read(f, encoding: "UTF-8")
      walk.call(f.sub(%r{.*/\.github/(workflows|actions)/}, ""), YAML.respond_to?(:unsafe_load) ? YAML.unsafe_load(text) : YAML.load(text))
    end
    # Anywhere, since cargo reads the nearest one; not in build output, packages or other worktrees.
    require "find"
    Find.find(root) do |f|
      Find.prune if File.directory?(f) && %w[.git .claude target node_modules].include?(File.basename(f))
      next unless %w[rust-toolchain rust-toolchain.toml].include?(File.basename(f))
      puts "#{f.sub("#{root}/", "")} would choose the Rust version instead of the workflows"
    end' "$root" "$rust"
}

# shellcheck source=scripts/ci-runs-lib.sh
. "$root/scripts/ci-runs-lib.sh"
report=$(listed master-report.yml 2> /dev/null || true)
rerun=$(listed rerun-cancelled.yml 2> /dev/null || true)
# Ruby or jq missing or failing stops the check, never passes it.
found=$(draft_gaps) || { echo "ci-wiring: the workflows could not be read (ruby and jq are needed)"; exit 1; }
if [ -n "$found" ]; then
  while IFS= read -r line; do gap "$line"; done << EOF
$found
EOF
fi
found=$(rust_gaps) || { echo "ci-wiring: the workflows could not be read for their Rust version (ruby is needed)"; exit 1; }
if [ -n "$found" ]; then
  while IFS= read -r line; do gap "$line"; done << EOF
$found
EOF
  echo "ci-wiring: CI stays on Rust $rust (issue 1336). To raise it, raise it in a pull request of its own: rust= in scripts/ci-wiring.sh and every workflow, nothing else (CONTRIBUTING.md)."
fi
names=""
for f in "$wf"/*.yml; do
  name=$(sed -n 's/^name: *//p' "$f" | head -1)
  file=$(basename "$f")
  names="$names$name
"
  if on_master_push "$f"; then
    printf '%s\n' "$report" | grep -qxF -- "$name" \
      || gap "$file ('$name') runs on push to master but master-report.yml does not follow it"
  elif on_schedule "$f"; then
    printf '%s\n' "$report" | grep -qxF -- "$name" || grep -q "^$file " "$root/scripts/nightly-jobs.txt" 2> /dev/null \
      || gap "$file ('$name') runs on a schedule on master but neither master-report.yml nor scripts/nightly-jobs.txt follows it"
  elif ! grep -v '^[[:space:]]*#' "$f" | grep -q ready_for_review; then
    # A Mac workflow that a pull request starts names ready_for_review (draft_gaps holds it to it). One
    # started by a label is not re-run: the label is put back by hand.
    continue
  fi
  # Any macOS label on a line that is not a comment: runs-on, a list or a matrix.
  if grep -v '^[[:space:]]*#' "$f" | grep -qE 'macos-(latest|[0-9]+)'; then
    printf '%s\n' "$rerun" | grep -qxF -- "$name" \
      || gap "$file ('$name') has a macOS job but rerun-cancelled.yml does not follow it"
    case " $RERUN_WORKFLOWS " in
      *" $file "*) ;;
      *) gap "$file has a macOS job but RERUN_WORKFLOWS in scripts/ci-runs-lib.sh does not name it" ;;
    esac
  fi
done
for f in "$wf"/*.yaml; do
  [ ! -e "$f" ] || gap "$(basename "$f"): name it .yml; no check here reads a .yaml workflow"
done
printf '%s\n' "$report" | while IFS= read -r n; do
  [ -z "$n" ] || printf '%s' "$names" | grep -qxF -- "$n" || echo "ci-wiring: master-report.yml follows '$n', which no workflow is named"
done | grep . && gaps=$((gaps + 1))

# shellcheck disable=SC2016 # bash's and Ruby's own text
halves=$(bash -c '. "$1" && echo "$halves"' halves "$root/scripts/rig-e2e-lib.sh" 2> /dev/null || true)
run=$(ruby -ryaml -e 't = File.read(ARGV[0])
  d = YAML.respond_to?(:unsafe_load) ? YAML.unsafe_load(t) : YAML.load(t)
  puts d["jobs"]["e2e"]["strategy"]["matrix"]["half"].join(" ")' "$wf/e2e.yml" 2> /dev/null || true)
if [ -z "$halves" ] || [ "$run" != "$halves" ]; then
  gap "e2e.yml runs the halves '$run', not '$halves' (halves in scripts/rig-e2e-lib.sh)"
fi

for t in "$root"/scripts/test-*.sh; do
  b=$(basename "$t")
  # Named on a line that is not a comment (a comment runs nothing).
  cat "$wf"/*.yml | grep -v '^[[:space:]]*#' | grep -qF -- "scripts/$b" || gap "scripts/$b is run by no workflow"
done

if [ "$gaps" -gt 0 ]; then exit 1; fi
echo "ci-wiring: every master and nightly workflow is followed, a draft starts no Mac job, every Rust is $rust, and every test script is run"
