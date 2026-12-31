"""Which tones a recording holds, second by second (issue 1630): spec 1293's live checks play one tone
in the call app and another into the microphone, and each must be in its own file only.

    python3 -I rig/live/tones.py FILE.wav HZ [HZ ...]

Prints one JSON object: the length; for each tone one digit for each whole second, 1 when it is there; and
the same for sound that is none of them (`other`). Only that leaves the file. Exit status 1 when the file
cannot be read or has no whole second, so nothing reads as "no tone".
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
    if seconds == 0:
        raise ValueError("not one second of sound")
    found = {str(hz): "" for hz in tones}
    other = ""
    for i in range(seconds):
        one = samples[i * rate:(i + 1) * rate]
        rest = sum(s * s for s in one) / rate / 32768**2
        for hz in tones:
            db = level(one, rate, hz)
            found[str(hz)] += "1" if db >= FLOOR_DB else "0"
            rest -= 10 ** (db / 10) / 2
        # As loud as a tone at the floor would be.
        other += "1" if rest >= 10 ** (FLOOR_DB / 10) / 2 else "0"
    return {"seconds": round(len(samples) / rate, 1), "with": found, "other": other}


if __name__ == "__main__":
    try:
        print(json.dumps(main(sys.argv[1], [int(hz) for hz in sys.argv[2:]])))
    except (OSError, EOFError, ValueError, wave.Error, IndexError) as why:
        print(f"tones: {why}", file=sys.stderr)
        sys.exit(1)
