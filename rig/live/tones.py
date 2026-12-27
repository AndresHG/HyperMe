"""Which tones a recording holds, second by second (issue 1630): spec 1293's live checks play one tone
in the call app and another into the microphone, and each must be in its own file only.

    python3 -I rig/live/tones.py FILE.wav HZ [HZ ...]

Prints one JSON object: the length, and for each tone how many whole seconds have it. Only numbers leave
the file. Exit status 1 when the file cannot be read, so nothing reads as "no tone".
"""
import array
import json
import math
import sys
import wave

# A tone counts from -50 dB of full scale: the stand-in plays at -17 dB, a silent device gives nothing.
FLOOR_DB = -50


def level(samples, rate, hz):
    """The tone's own level in dB of full scale (Goertzel)."""
    k = 2 * math.cos(2 * math.pi * hz / rate)
    a = b = 0.0
    for s in samples:
        a, b = s + k * a - b, a
    power = max(a * a + b * b - k * a * b, 0.0)
    amplitude = 2 * math.sqrt(power) / len(samples) / 32768
    return 20 * math.log10(max(amplitude, 1e-8))


def main(path, tones):
    with wave.open(path, "rb") as f:
        if (f.getsampwidth(), f.getnchannels()) != (2, 1):
            raise ValueError("not 16-bit mono")
        rate = f.getframerate()
        samples = array.array("h", f.readframes(f.getnframes()))
    seconds = len(samples) // rate
    found = {str(hz): 0 for hz in tones}
    for i in range(seconds):
        one = samples[i * rate:(i + 1) * rate]
        for hz in tones:
            found[str(hz)] += level(one, rate, hz) >= FLOOR_DB
    return {"seconds": round(len(samples) / rate, 1), "whole_seconds": seconds, "with": found}


if __name__ == "__main__":
    try:
        print(json.dumps(main(sys.argv[1], [int(hz) for hz in sys.argv[2:]])))
    except (OSError, EOFError, ValueError, wave.Error, IndexError) as why:
        print(f"tones: {why}", file=sys.stderr)
        sys.exit(1)
