#!/usr/bin/env python3
"""Whether a recording of a steady tone is whole (#1293, live::busy_mac_loses_no_dictation).

    python3 scripts/rig-tone.py make <file.wav> <minutes>
    python3 scripts/rig-tone.py read <file.wav>

`make` writes the tone, one steady wave with no seam. `read` takes a mono PCM16 recording of it and
prints, tab separated: its length in ms, 1 when the tone is in it (0 when not), the silence it begins
with in ms, how many holes it has after that, and the ms of silence in them. A hole is silence, or a
place where the wave jumps: a piece left out makes it jump. The tone is chosen so that leaving out up to
eight of the app's 20 ms pieces, or ten of the sound system's 512 frames at 48 kHz, always shows; more than
that also shows in the length.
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


def read(path):
    with wave.open(path, "rb") as sound:
        if sound.getnchannels() != 1 or sound.getsampwidth() != 2:
            raise ValueError("not mono PCM16")
        rate = sound.getframerate()
        data = sound.readframes(sound.getnframes())
    pcm = struct.unpack(f"<{len(data) // 2}h", data)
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
        return length, 0, 0, 0, 0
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
    holes = sum(1 for h in range(first, len(windows)) if bad[h] and not (h > first and any(bad[max(first, h - apart) : h])))
    return length, 1, first * HOP_MS, holes, sum(faint[first:]) * HOP_MS


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "make":
        make(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 3 and sys.argv[1] == "read":
        print("\t".join(str(n) for n in read(sys.argv[2])))
    else:
        sys.exit(__doc__)
