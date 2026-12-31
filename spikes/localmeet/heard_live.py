"""Is speech heard live, 10 seconds at a time? Reads what hour.py left.   usage: heard_live.py HOUR-FOLDER
A stretch has a voice when 2 s or more of it are over a level, and none when no tenth of a second is. The files are clean voices with silence between turns."""
import array, json, sys, wave

out = sys.argv[1]
events = [json.loads(l) for l in open(f"{out}/words.jsonl")]
for s, name in enumerate(("me", "them")):
    finals = [e for e in events if e["ev"] == "res" and e["s"] == s and e["final"]]
    late = sorted(e["t"] - e["b"] for e in finals)
    words = [(r[1], len(r[0].split()), r[3]) for e in finals for r in e["runs"]]
    w, got = wave.open(f"{out}/{name}.wav"), dict(voice=0, voice_heard=0, none=0, none_heard=0)
    for k in range(359):
        w.setpos(k * 160000)
        a = array.array("h", w.readframes(160000))
        loud = sum(max(map(abs, a[i:i + 1600]), default=0) > 2000 for i in range(0, len(a), 1600))
        q = [(n, c) for at, n, c in words if k * 10 <= at < k * 10 + 10]
        heard = sum(n for n, _ in q) >= 3 and sum(c for _, c in q) / len(q) >= .6
        if loud >= 20 or loud == 0:
            kind = "voice" if loud else "none"
            got[kind] += 1
            got[kind + "_heard"] += heard
    print(json.dumps(dict(side=name, **got, finals=len(finals), late_middle=round(late[len(late) // 2], 1), late_most=round(late[-1], 1))))
