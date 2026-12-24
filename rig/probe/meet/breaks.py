"""Spec 1293, slice 0: what a broken recording left.  usage: breaks.py OUT"""
import json, pathlib, sys, wave

out = pathlib.Path(sys.argv[1])
read = lambda n: [json.loads(l) for l in (out / n).read_text().splitlines() if l.startswith("{")] if (out / n).exists() else []
print("## Broken recordings\n\n| How | File | Bytes | Seconds its header says | Seconds that were captured |\n| --- | --- | --- | --- | --- |")
for how in ("KILL", "TERM"):
    lines = read(f"break-{how}.jsonl")
    for side in ("mic", "system"):
        p, rate = out / f"break-{how}" / f"{side}.wav", next((l["rate"] for l in lines if l["ev"] == ("mic_format" if side == "mic" else "tap_format")), 1)
        got = max((l["frames"] for l in lines if l["ev"] == "level" and l["side"] == side), default=0) / rate
        try:
            with wave.open(str(p)) as w:
                said = f"{w.getnframes() / w.getframerate():.1f}"
        except Exception as e:
            said = f"not readable: {e}"
        print(f"| {how} | {side} | {p.stat().st_size if p.exists() else 'none'} | {said} | {got:.1f} |")
lines, marks = read("break-device.jsonl"), read("marks.jsonl")
rows = [(l["t"], l["side"], l["db"], l["frames"]) for l in lines if l["ev"] == "level"]
if rows:
    start = rows[0][0]
    print("\nLevel in dB, second by second; a frame count that stands still is a side that stopped.\n\n| Second | Side | dB | Frames |\n| --- | --- | --- | --- |")
    for t, a, b, c in sorted(rows + [(m["t"], f"**{m['what']}**", "", "") for m in marks]):
        print(f"| {t - start:.0f} | {a} | {b} | {c} |")
print("\nErrors:", [l for l in lines if l["ev"] == "error"])
