"""Whether a program had a stream open between two moments, by the outside witness (issue 1630).

    python3 -I rig/live/streams.py WITNESS.jsonl PID FROM TO

WITNESS.jsonl is what `meet witness` prints (rig/probe/meet/Meet.swift): which programs use the microphone
or a tap, by macOS's own notices and a reading every 100 ms, from outside HyperMe. FROM and TO are seconds
of its clock, the one that `python3 -I rig/live/streams.py now` gives. Prints one JSON object: `open`, the
seconds of that stretch in which PID had one, and `others`, the programs that had one meanwhile, so that a
witness that saw nothing at all is not taken for a quiet Mac. Exit status 1 when it did not watch from
before FROM.
"""
import json
import sys
import time


def spans(lines, end):
    """For each program, the stretches with a stream open."""
    since, done, names = {}, {}, {}
    for line in lines:
        what = json.loads(line)
        if what.get("ev") not in ("seen", "notice", "poll", "gone"):
            continue
        pid, t = what["pid"], what["t"]
        names[pid] = what.get("app", "")
        on = what["ev"] != "gone" and what["mic"]
        if on:
            since.setdefault(pid, t)
        elif pid in since:
            done.setdefault(pid, []).append((since.pop(pid), t))
    for pid, t in since.items():
        done.setdefault(pid, []).append((t, end))
    return done, names


def main(path, pid, start, end):
    with open(path, encoding="utf-8") as f:
        # The last line may be half written: the witness is still at work.
        lines = [line for line in f if line.endswith("\n")]
    if not lines or json.loads(lines[0])["t"] > start or end < start:
        raise ValueError("the witness did not watch then")
    done, names = spans(lines, end)
    inside = {p: sum(max(0.0, min(b, end) - max(a, start)) for a, b in all) for p, all in done.items()}
    others = sorted({names[p] for p, secs in inside.items() if p != pid and secs > 0})
    return {"open": round(inside.get(pid, 0.0), 2), "others": others}


if __name__ == "__main__":
    if sys.argv[1:] == ["now"]:
        print(round(time.clock_gettime(time.CLOCK_UPTIME_RAW), 3))
        sys.exit(0)
    try:
        print(json.dumps(main(sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]))))
    except (OSError, ValueError, KeyError, IndexError) as why:
        print(f"streams: {why}", file=sys.stderr)
        sys.exit(1)
