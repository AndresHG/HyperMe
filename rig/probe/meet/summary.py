"""Spec 1293, slice 0: the answers of run-meet.sh, computed from what each program logged and from
the recordings, never from what a program says it did.  usage: summary.py OUT"""
import array, json, math, pathlib, sys, wave

out = pathlib.Path(sys.argv[1])


def lines(name):
    p = out / f"{name}.jsonl"
    return [json.loads(l) for l in p.read_text().splitlines() if l.startswith("{")] if p.exists() else []


def of(name, ev):
    return [l for l in lines(name) if l["ev"] == ev]


def tone(path, hz):
    """How loud one frequency is in the last 5 s of a recording, in dB below full scale."""
    if not path.exists():
        return None
    with wave.open(str(path)) as w:
        rate, ch, n = w.getframerate(), w.getnchannels(), w.getnframes()
        take = min(n, rate * 5)
        w.setpos(n - take)
        s = array.array("h", w.readframes(take))[::ch]
    if not s:
        return None
    a = sum(v * math.cos(2 * math.pi * hz * i / rate) for i, v in enumerate(s))
    b = sum(v * math.sin(2 * math.pi * hz * i / rate) for i, v in enumerate(s))
    return round(20 * math.log10(max(2 * math.hypot(a, b) / len(s) / 32768, 1e-8)))


print("# Meetings probe\n\n```\n" + (out / "runner.txt").read_text().strip() + "\n```\n")
print("## Apple's recognizer\n")
for when in ("assets-before", "assets-after"):
    for l in lines(when):
        if l["ev"] in ("recognizer", "model", "error"):
            print(f"- {when}: `{json.dumps({k: v for k, v in l.items() if k not in ('ev', 't', 'supported')})}`")

print("\n## System sound, with the microphone open in the same program\n")
print("| State | Tap | Error | System file: 440 Hz / 880 Hz | Microphone file: 440 / 880 | Seconds of microphone | Seconds of system sound |\n| --- | --- | --- | --- | --- | --- | --- |")
for b in ("allowed", "refused", "unanswered"):
    tap = [l["status"] for l in of(b, "tap_created")] or ["never returned"]
    waited = [round(c["t"] - a["t"], 1) for a, c in zip(of(b, "tap_asking"), of(b, "tap_created"))]
    errors = [f"{l['at']} {l.get('status', l.get('msg', ''))}" for l in of(b, "error")] or ["none"]
    rate = {f["ev"].split("_")[0]: f["rate"] for f in lines(b) if f["ev"].endswith("_format")}
    got = {l["side"]: l["frames"] for l in of(b, "side")}
    secs = lambda s, r: round(got[s] / rate[r], 1) if s in got and r in rate else "none"
    f = lambda s: " / ".join(str(tone(out / b / f"{s}.wav", hz)) for hz in (440, 880))
    print(f"| {b} | {tap[0]} after {waited} s | {', '.join(errors)} | {f('system')} | {f('mic')} | {secs('mic', 'mic')} | {secs('system', 'tap')} |")

print("\n## The microphone while macOS's question about system sound is open\n")
for name, who in (("beside-tap-question", "another program, already allowed"), ("dictating", "the program that asked")):
    t = {l["ev"]: l["t"] for l in lines(name)}
    asked, on = t.get("mic_asked", t.get("begin")), t.get("mic_started")
    print(f"- {who}: " + (f"open {on - asked:.2f} s after it was asked for" if on and asked else "never opened") + f"; frames {[l['frames'] for l in of(name, 'side') if l['side'] == 'mic']}")

print("\n## The witness: a program with no permission\n")
w = lines("witness")
print(f"- Permission it had: microphone `{(w or [{}])[0].get('mic_permission')}`. Errors: {[l for l in w if l['ev'] == 'error']}")
start = w[0]["t"] if w else 0
print("\n| Second | Told by | Program | Uses the microphone | Plays sound |\n| --- | --- | --- | --- | --- |")
for l in w:
    if l["ev"] == "device_notice":
        print(f"| {l['t'] - start:.2f} | device's notice | {l['name']} | {'in use' if l['running'] else 'free'} | |")
    if l["ev"] in ("notice", "poll", "gone") or (l["ev"] == "seen" and "hyperme" in l.get("app", "")):
        print(f"| {l['t'] - start:.2f} | {l['ev']} {l.get('about', '')} | {l.get('app') or l.get('pid')} | {l.get('mic', '')} | {l.get('plays', '')} |")
print("\nThe call stand-in's own times: " + ", ".join(f"{l['ev']} {l['t'] - start:.2f}" for l in lines("call") if l["ev"] not in ("level",)))
