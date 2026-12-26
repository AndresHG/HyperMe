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
marks = read("marks.jsonl")
print("\nWhat each side did, one row when it changes: sound, silence (frames of zeros) or nothing (no frames).")
for name in ("break-device", "break-lock"):
    lines = read(f"{name}.jsonl")
    if not lines:
        continue
    start, rows, was = lines[0]["t"], [], {}
    for l in lines:
        if l["ev"] == "level":
            frames, state = was.get(l["side"], (0, None))
            now = "nothing" if l["frames"] == frames else "silence" if l["db"] <= -120 else "sound"
            if now != state:
                rows.append((l["t"], l["side"], f"{now}, {l['db']} dB"))
            was[l["side"]] = (l["frames"], now)
        elif l["ev"] in ("mic_stopped_by_macos", "mic_open_again", "error", "side", "end"):
            rows.append((l["t"], l["ev"], json.dumps({k: v for k, v in l.items() if k not in ("ev", "t")})))
    rows += [(m["t"], "**" + m["what"] + "**", "") for m in marks if start < m["t"] < lines[-1]["t"]]
    print(f"\n### {name}\n\n| Second | What | |\n| --- | --- | --- |")
    for t, a, b in sorted(rows):
        print(f"| {t - start:.1f} | {a} | {b} |")
