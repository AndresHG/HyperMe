"""Whether a hosted Mac itself lost the call's sound under a recording (issue 1630), and whether a long
recording has all of it.

    python3 -I rig/live/lost.py both THEM.wav STARTED_MS HEARD.wav HEARD_AT CLOCK
    python3 -I rig/live/lost.py whole THEM.wav

On GitHub's Macs macOS may stop giving a program's sound to every recording already open, for good, after a
short break of all sound (run 52463513654): from then on both HyperMe's file and the one of the program that
listens beside it hold exact zeros. `both` says whether it was that: THEM.wav goes to exact zeros and stays
there to its end, and HEARD.wav does the same at the same instant. STARTED_MS is when the meeting began, by
the wall clock; HEARD_AT when HEARD.wav did, by the clock of `streams.py now`; CLOCK the first minus the
second. Prints one JSON object: `both`, `them` and `heard` (the second of each file at which it was lost) and
`why` when it was not that. HyperMe losing it alone is `both: false`.

`whole` is run by hand on the 20-minute recording with a tone, the proof that the call's side is kept to the
end when no hosted Mac could give it: prints `whole` and the stretches of exact zeros of 100 ms or more. Only
numbers leave the files. Exit status 1 when one cannot be read.
"""
import array
import json
import sys
import wave

# Two recordings of one moment: 0.15 s apart in that run, of which 0.17 s was the break itself.
SAME_S = 0.5
# Less than this at the end is how any call ends: the verdicts allow it already.
LOST_S = 3
# The shortest stretch of zeros that counts as silence, and what a start and an end may take.
SILENT_S = 0.1
START_S = 3
END_S = 2


def zeros(path):
    """The file's length in seconds and its stretches of exact zeros of SILENT_S or more."""
    with wave.open(path, "rb") as f:
        if (f.getsampwidth(), f.getnchannels()) != (2, 1):
            raise ValueError("not 16-bit mono")
        rate = f.getframerate()
        samples = array.array("h", f.readframes(f.getnframes()))
    if not samples:
        raise ValueError("no sound at all")
    found, since = [], None
    for i, s in enumerate(samples):
        if s == 0:
            if since is None:
                since = i
        elif since is not None:
            found.append((since / rate, i / rate))
            since = None
    if since is not None:
        found.append((since / rate, len(samples) / rate))
    return len(samples) / rate, [(a, b) for a, b in found if b - a >= SILENT_S]


def both(them, started_ms, heard, heard_at, clock):
    end, silent = zeros(them)
    if not silent or silent[-1][1] != end or silent[-1][0] == 0 or end - silent[-1][0] < LOST_S:
        return {"both": False, "why": "the call's file does not go silent for good"}
    lost = silent[-1][0]
    # Where the same moments are in the other file.
    shift = started_ms / 1000 - clock - heard_at
    for a, b in zeros(heard)[1]:
        if a > 0 and abs(a - (lost + shift)) <= SAME_S and b >= end + shift - SAME_S:
            return {"both": True, "them": round(lost, 3), "heard": round(a, 3)}
    return {"both": False, "them": round(lost, 3), "why": "the other recording did not lose it then, for good"}


def whole(path):
    end, silent = zeros(path)
    inside = [(round(a, 2), round(b, 2)) for a, b in silent
              if not (a == 0 and b <= START_S) and not (b == end and end - a <= END_S)]
    return {"whole": not inside, "seconds": round(end, 1), "silent": inside}


if __name__ == "__main__":
    try:
        if sys.argv[1] == "whole":
            print(json.dumps(whole(sys.argv[2])))
        elif sys.argv[1] == "both":
            print(json.dumps(both(sys.argv[2], float(sys.argv[3]), sys.argv[4], float(sys.argv[5]), float(sys.argv[6]))))
        else:
            raise ValueError(f"no such question: {sys.argv[1]}")
    except (OSError, EOFError, ValueError, wave.Error, IndexError) as why:
        print(f"lost: {why}", file=sys.stderr)
        sys.exit(1)
