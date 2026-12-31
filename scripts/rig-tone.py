#!/usr/bin/env python3
"""Whether a recording of a steady tone is whole (#1293, live::busy_mac_loses_no_dictation).

    python3 scripts/rig-tone.py make <file.wav> <minutes>
    python3 scripts/rig-tone.py read <file.wav>
    python3 scripts/rig-tone.py whose <file.wav> <heard.pcm> <rate> <ms> <kept.wav>

`make` writes the tone, one steady wave with no seam. `read` takes a mono PCM16 recording of it and
prints, tab separated: its length in ms, 1 when the tone is in it (0 when not), the silence it begins
with in ms, how many holes it has after that, and the ms of silence in them. A hole is silence, or a
place where the wave jumps: a piece left out makes it jump. The tone is chosen so that leaving out up to
eight of the app's 20 ms pieces, or ten of the sound system's 512 frames at 48 kHz, always shows; more than
that also shows in the length.

`whose` says who made the holes of a recording. <heard.pcm> is the same tone, heard by another program at
the same time; the recording begins <ms> into it. `test` when each has its own hole there that is alike, in place, silence and jump
(the tone itself had stopped); `app` when one has none near it; `unknown` when the one near it is not alike, or
when that program heard no tone there or not all of it. What it heard there is kept, and the holes go to stderr.
"""
import math
import struct
import sys
import wave

TONE_HZ = 409.1
RATE = 24000
LEVEL = 8000
HOP_MS = 5
WINDOW_HOPS = 2
JUMP_RADIANS = 0.2
FAINT = 0.1
# How far apart two recordings' clocks may be: a recording's start is known to some tens of ms.
SAME_MS = 100
# And how alike the same hole is in both, once the clocks are paired.
ALIKE_MS = 15
ALIKE_SILENCE_MS = 3
ALIKE_RADIANS = 0.3
# Silence in the samples themselves: this faint for this long. The tone crosses zero in far less.
QUIET = LEVEL * 0.02
QUIET_MS = 2


def make(path, minutes):
    # Ten seconds hold a whole number of waves, so the same ten can follow each other.
    ten = b"".join(
        struct.pack("<h", int(LEVEL * math.sin(2 * math.pi * TONE_HZ * i / RATE))) for i in range(RATE * 10)
    )
    with wave.open(path, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        for _ in range(int(minutes) * 6):
            out.writeframes(ten)


def samples(path):
    with wave.open(path, "rb") as sound:
        if sound.getnchannels() != 1 or sound.getsampwidth() != 2:
            raise ValueError("not mono PCM16")
        rate = sound.getframerate()
        data = sound.readframes(sound.getnframes())
    return struct.unpack(f"<{len(data) // 2}h", data), rate


def read(path):
    length, tone, first, holes, silent = look(*samples(path))
    return length, tone, first, len(holes), silent


def whose(path, heard, heard_rate, at_ms, kept):
    pcm, rate = samples(path)
    length, tone, _, holes, _ = look(pcm, rate)
    # The other program's sound from SAME_MS and a little before the recording to as much after it.
    before = SAME_MS + 50
    begin, end = ((at_ms + ms) * heard_rate // 1000 * 2 for ms in (-before, length + before))
    with open(heard, "rb") as sound:
        data = sound.read()
    part = data[max(begin, 0) : max(end, 0)]
    with wave.open(kept, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(heard_rate)
        out.writeframes(part)
    print(f"{path}: begins {at_ms} ms into the other program's sound; {kept} begins {before} ms before it", file=sys.stderr)
    if begin < 0 or end > len(data) or not tone:
        return "unknown"
    other = struct.unpack(f"<{len(part) // 2}h", part)
    _, tone, first, theirs, _ = look(other, heard_rate)
    if not tone or first:
        return "unknown"
    ours = [mark(pcm, rate, h, n) for h, n in zip(holes, holes[1:] + [None])]
    theirs = [mark(other, heard_rate, h, n) for h, n in zip(theirs, theirs[1:] + [None])]
    print(f"  (ms, silence in ms, jump) here {ours}, there {theirs}", file=sys.stderr)
    # The two clocks are apart by one amount for the whole recording: the one that pairs most of the holes.
    apart = [t[0] - o[0] for o in ours for t in theirs if abs(t[0] - o[0] - before) <= SAME_MS]
    left, unused, by = min(((*pair(ours, theirs, a), a) for a in apart), key=lambda p: len(p[0]), default=(ours, theirs, before))
    if not left:
        return "test"
    # A hole at about the same place that is not alike is nobody's; one with nothing near it is HyperMe's.
    near = all(any(abs(t[0] - o[0] - before) <= SAME_MS for t in unused) for o in left)
    # Several stops of the tone in a row may be one hole here and two there: no more silence here than there.
    several = len(theirs) > 1 or any(t[1] > 2 * ALIKE_MS for t in theirs) or len(ours) > 1
    row = [o for o in left if several and any(abs(t[0] - o[0] - by) <= t[1] + 2 * ALIKE_MS for t in theirs)]
    if len(row) == len(left) and sum(o[1] for o in ours) <= sum(t[1] for t in theirs) + ALIKE_SILENCE_MS:
        return "unknown"
    return "unknown" if near and len(left) <= len(unused) else "app"


def pair(ours, theirs, apart):
    """The holes of each that have none alike in the other, at `apart` ms. Each pairs with one at most."""
    unused, left = list(theirs), []
    for o in ours:
        same = next((t for t in unused if alike(o, t, apart)), None)
        if same:
            unused.remove(same)
        else:
            left.append(o)
    return left, unused


def alike(ours, theirs, apart):
    if abs(theirs[0] - ours[0] - apart) > ALIKE_MS or abs(theirs[1] - ours[1]) > ALIKE_SILENCE_MS:
        return False
    if ours[2] is None or theirs[2] is None:
        return False
    return abs(math.remainder(theirs[2] - ours[2], 2 * math.pi)) <= ALIKE_RADIANS


def mark(pcm, rate, hole, following=None):
    """A hole's place in ms, its silence in ms, and how far the wave jumps over it, from its own samples.

    Holes a few ms apart are one to `look`: the silence is the sum of theirs, so that one more shows.
    It is looked for up to where the `following` hole's begins, so that none is counted twice.
    """
    hop = rate * HOP_MS // 1000
    begin, end = max(0, (hole[0] - WINDOW_HOPS - 1) * hop), min(len(pcm), (hole[1] + WINDOW_HOPS) * hop)
    until = min(end, max(hole[1] + 1, following[0] - WINDOW_HOPS - 1) * hop) if following else end
    silent = run = 0
    at = None
    for i in range(begin, until + 1):
        if i < until and abs(pcm[i]) < QUIET:
            run += 1
            continue
        if run * 1000 >= QUIET_MS * rate:
            silent += run
            at = i - run if at is None else at
        run = 0
    if at is None:
        at = hole[0] * hop
    sides = []
    for first in (begin - 4 * hop, end):
        if first < 0 or first + 4 * hop > len(pcm):
            return round(at * 1000 / rate), round(silent * 1000 / rate), None
        turn = 2 * math.pi * TONE_HZ / rate
        a = sum(pcm[i] * math.cos(turn * i) for i in range(first, first + 4 * hop))
        b = sum(pcm[i] * math.sin(turn * i) for i in range(first, first + 4 * hop))
        sides.append(math.atan2(a, b))
    return round(at * 1000 / rate), round(silent * 1000 / rate), round(math.remainder(sides[1] - sides[0], 2 * math.pi), 2)


def look(pcm, rate):
    """The length in ms, 1 with the tone, the silent start in ms, the first and last bad window of each hole, the silence in them."""
    length = round(len(pcm) * 1000 / rate)
    hop = rate * HOP_MS // 1000
    turn = 2 * math.pi * TONE_HZ / rate
    # The tone's strength and phase in each window of 10 ms, one every 5 ms.
    parts = []
    for h in range(len(pcm) // hop):
        a = b = 0.0
        for i in range(h * hop, (h + 1) * hop):
            a += pcm[i] * math.cos(turn * i)
            b += pcm[i] * math.sin(turn * i)
        parts.append((a, b))
    windows = []
    for h in range(len(parts) - WINDOW_HOPS + 1):
        a = sum(p[0] for p in parts[h : h + WINDOW_HOPS])
        b = sum(p[1] for p in parts[h : h + WINDOW_HOPS])
        windows.append((2 * math.hypot(a, b) / (hop * WINDOW_HOPS), math.atan2(a, b)))
    usual = sorted(w[0] for w in windows)[len(windows) // 2] if windows else 0
    if usual < LEVEL * 0.02:
        return length, 0, 0, [], 0
    faint = [w[0] < usual * FAINT for w in windows]
    first = faint.index(False)
    # A place is bad when it is silent, or when the phase differs between the windows on its two sides.
    bad = [False] * len(windows)
    apart = WINDOW_HOPS + 1
    # After silence at the start the first windows hold only part of the tone, and their phase is wrong.
    steady = first + WINDOW_HOPS if first else 0
    for h in range(first, len(windows)):
        if faint[h]:
            bad[h] = True
        elif h - apart >= steady and not faint[h - apart]:
            moved = math.remainder(windows[h][1] - windows[h - apart][1], 2 * math.pi)
            if abs(moved) > JUMP_RADIANS:
                bad[h] = True
    # Silence too short to fill a window leaves it weak, not faint, and need not move the phase: the samples say it.
    run = 0
    begins = next(i for i in range(first * hop, len(pcm)) if abs(pcm[i]) >= QUIET)
    for i in range(begins, len(windows) * hop):
        run = run + 1 if abs(pcm[i]) < QUIET else 0
        if run * 1000 >= QUIET_MS * rate:
            bad[max(first, i // hop - 1)] = True
    holes = []
    for h in range(first, len(windows)):
        if bad[h] and holes and h - holes[-1][1] <= apart:
            holes[-1][1] = h
        elif bad[h]:
            holes.append([h, h])
    return length, 1, first * HOP_MS, holes, sum(faint[first:]) * HOP_MS


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "make":
        make(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 3 and sys.argv[1] == "read":
        print("\t".join(str(n) for n in read(sys.argv[2])))
    elif len(sys.argv) == 7 and sys.argv[1] == "whose":
        print(whose(sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]), sys.argv[6]))
    else:
        sys.exit(__doc__)
