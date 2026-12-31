#!/bin/bash
# Offline tests of rig/live/raw-gaps.py on made-up files (issue 1630). That it reads what the app writes, bit for bit, is
# tested beside the writer (crates/hyperme-platform/src/meeting_capture/raw.rs). No sound, no app.
#   bash scripts/test-raw-gaps.sh
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
total=0
pass() { echo "ok $1"; }
fail() { echo "not ok $1"; total=$((total + 1)); }
# made_up <file> <value in the gaps> <ms of each gap>: a tone of 10 s that is torn from 4 to 5 s.
made_up() {
  python3 -I - "$@" << 'PY'
import array, math, struct, sys
path, value, gap = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]) / 1000
rate, n, size = 48000, 480000, 512
sound = array.array("f", (value if 4 <= i / rate < 5 and (i / rate - 4) % (size / rate) < gap else .01 * math.sin(2 * math.pi * 400 * i / rate + 1) for i in range(n)))
with open(path, "wb") as f:
    count = 0
    for i in range(0, n, size):
        some = sound[i:i + size]
        f.write(struct.pack("<4sIQQII", b"HRAW", rate, 3, round((100 + (i + len(some)) / rate) * 1e9), 1, len(some)) + some.tobytes())
        count += 1
    f.write(struct.pack("<4sIQQII", b"HEND", rate, 3, count, 0, 0))
PY
}
# reads <name> <exit> <file> <what it says, one regular expression after another in that order>
reads() {
  local name=$1 want=$2 file=$3 got status
  shift 3
  got=$(python3 -I "$root/rig/live/raw-gaps.py" "$file" 2>&1)
  status=$?
  if [ "$status" = "$want" ] && python3 -I -c 'import re, sys; sys.exit(not re.search(".*?".join(sys.argv[2:]), sys.argv[1], re.S))' "$got" "$@"; then pass "$name"; else fail "$name (exit $status: ${got:0:900})"; fi
}
made_up "$scratch/3.raw" 0 2
reads "gaps of exact zeros" 0 "$scratch/3.raw" 'stream 3: 0\.000-10\.000 s' 'stretch 4\.000-[45]\.\d+ s \(\S+ s, log 104000-' 'exact 0\.0' 'gaps: +94 of 1\.98 to 2\.02 ms' 'sound: +93 of 8' 'largest 0, (\d+) of \1 samples are 0\.0'
made_up "$scratch/3.raw" -3e-6 2
reads "gaps of tiny values are no zeros, and are told" 0 "$scratch/3.raw" 'exact 0\.0\n +gaps: +none' '2\^-16\n +gaps: +94 of 1\.98' 'largest 3\.0\d*e-06, 0 of' 'gap at 4\.0000 s' '-3\.0\d*e-06 -3\.0'
made_up "$scratch/3.raw" 2e-4 2
reads "what 16 bits do not write as 0 is found too" 0 "$scratch/3.raw" '2\^-16\n +gaps: +none' '2\^-10\n +gaps: +94 of' 'largest 0\.000199999995,'
gzip "$scratch/3.raw"
reads "and compressed" 0 "$scratch/3.raw.gz" '2\^-10\n +gaps: +94 of'
gunzip "$scratch/3.raw.gz"
made_up "$scratch/whole.raw" 0 0
got=$(python3 -I "$root/rig/live/raw-gaps.py" "$scratch/whole.raw")
if grep -q '^stream 3' <<< "$got" && ! grep -q '^stretch' <<< "$got"; then pass "a whole tone has none"; else fail "a whole tone has none ($got)"; fi
got=$(python3 -I "$root/rig/live/raw-gaps.py" "$scratch/whole.raw" --at 2-3)
if grep -q '^stretch 2\.000-3\.000' <<< "$got"; then pass "a stretch that is asked for is told all the same"; else fail "a stretch that is asked for is told all the same ($got)"; fi
head -c 1000000 "$scratch/3.raw" > "$scratch/cut.raw"
reads "a file with no end is not whole, and what it has is told" 1 "$scratch/cut.raw" 'NOT WHOLE: ' 'stretch 4\.000'
echo "# $total failed"
[ "$total" = 0 ]
