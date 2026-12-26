"""Spec 1293, slice 0: the browsers' own times beside what the witness saw.  usage: browsers.py OUT"""
import json, pathlib, sys

out = pathlib.Path(sys.argv[1])
read = lambda n: [json.loads(l) for l in (out / n).read_text().splitlines() if l.startswith("{")] if (out / n).exists() else []
pages, seen = read("pages.jsonl"), [l for l in read("browsers.jsonl") if l["ev"] in ("notice", "poll", "seen", "gone") and l.get("app") or l["ev"] == "device_notice"]
print("## Browsers in a call\n\nTimes in seconds from each page's loading.")
for who in ("chrome", "firefox", "safari"):
    mine = [p for p in pages if p["who"] == who]
    if not mine:
        print(f"\n### {who}: its page never loaded")
        continue
    start = mine[0]["t"]
    rows = [(p["t"], "the page", p["what"], p.get("more", "")) for p in mine]
    rows += [(s["t"], f"witness, {s['ev']} {s.get('about', '')}", s.get("app") or s["name"], f"{'in use' if s['running'] else 'free'}" if "running" in s else f"microphone {s.get('mic', '-')}, plays {s.get('plays', '-')}")
             for s in seen if start - 5 < s["t"] < start + 70]
    print(f"\n### {who}\n\n| Second | Who | What | |\n| --- | --- | --- | --- |")
    for t, a, b, c in sorted(rows):
        print(f"| {t - start:.2f} | {a} | {b} | {c} |")
