#!/bin/zsh
# Groq guard for paid replays (theme A, thread 2). Runs a command that calls one Groq model only
# when the account's daily quota for that model leaves a safe margin, so a bench never uses up
# the requests the owner's app needs.
#
# usage: groq_guard.sh <model> <batch> <command...>
#   <model>  the Groq model the command calls, e.g. openai/gpt-oss-120b
#   <batch>  how many requests the command makes at most
#
# - Refuses the app's own cleanup model (gpt-oss-20b) outright.
# - One 1-token request reads x-ratelimit-remaining-requests (requests per day, per model); the
#   command runs only if remaining >= batch + 1 + MARGIN (40). That probe is the only extra call.
# - The command itself must pace under 10 a minute (hyperme-quality --pace-ms 7000).
# - After the command, the quota is read again and printed.
# GROQ_API_KEY comes from the environment and is never printed or written.
set -euo pipefail
MARGIN=40
model=$1; batch=$2; shift 2
case $model in
  *gpt-oss-20b*) print -u2 "refused: $model is the app's own cleanup model"; exit 2 ;;
esac
remaining() {
  printf 'Authorization: Bearer %s\n' "$GROQ_API_KEY" |
    curl -sS -o /dev/null -D - -H @- -H 'Content-Type: application/json' \
      --data "{\"model\":\"$model\",\"max_completion_tokens\":1,\"messages\":[{\"role\":\"user\",\"content\":\"ok\"}]}" \
      https://api.groq.com/openai/v1/chat/completions |
    tr -d '\r' | awk -F': ' 'tolower($1)=="x-ratelimit-remaining-requests"{print $2}'
}
before=$(remaining)
if [[ -z $before ]]; then print -u2 "refused: no quota header for $model"; exit 3; fi
need=$((batch + 1 + MARGIN))
if (( before < need )); then
  print -u2 "refused: $model has $before requests left today; this batch needs $need"; exit 4
fi
print "guard: $model had $before left; running a batch of at most $batch"
"$@"
print "guard: $model has $(remaining) left after the batch"
