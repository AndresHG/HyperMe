"""Spec 1293, 0.10 and O-3 on the owner's Mac: which app uses the microphone or plays sound while a call is made, step by step.
Opens no stream, records nothing, needs no permission. Of any app not in KNOWN it notes "another app", never its name.
  usage: watch.py OUT NAME [STEP ...]     each step is shown; press Return when it is done. NAME: teams, meet-chrome...
With no steps, those of a call. Ends by itself after 30 minutes."""
import json, pathlib, signal, subprocess, sys, tempfile, time

KNOWN = ("com.google.Chrome", "com.apple.Safari", "com.apple.WebKit", "org.mozilla.firefox", "com.microsoft.teams", "com.tinyspeck.slackmacgap",
         "com.apple.FaceTime", "com.apple.avconferenced", "com.apple.facetime", "net.whatsapp.WhatsApp", "us.zoom", "com.microsoft.edgemac", "company.thebrowser")
CALL = ["Start the call and wait until the other side answers", "Talk for 10 seconds", "Mute yourself, wait 10 seconds, and unmute",
        "Hang up", "Call again at once", "Hang up"]
out, name, steps = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3:] or CALL
out.mkdir(parents=True, exist_ok=True)
here = pathlib.Path(__file__).resolve().parent
tool = out / "meet"
if not tool.exists():
    subprocess.run(["swiftc", "-O", "-swift-version", "5", "-suppress-warnings", "-target", "arm64-apple-macosx26.0",
                    str(here.parent.parent / "rig/probe/meet/Meet.swift"), "-o", str(tool)], check=True)
now = lambda: time.clock_gettime(time.CLOCK_UPTIME_RAW)
raw = tempfile.TemporaryFile("w+")  # with every app's name, so it is never kept
seen = subprocess.Popen([str(tool), "witness", "--secs", "1800"], stdout=raw)
for s in (signal.SIGTERM, signal.SIGHUP): signal.signal(s, lambda *_: sys.exit(1))
marks = [(now(), "begins")]
try:
    for step in steps:
        input(f"\n{step}. Then press Return. ")
        marks.append((now(), step))
    time.sleep(3)
except (KeyboardInterrupt, EOFError):
    print("\nStopped.")
finally:
    seen.terminate(); seen.wait(); raw.seek(0)
rows = [(t, f"**{m}**", "") for t, m in marks]
for l in map(json.loads, filter(None, raw.read().splitlines())):
    if l["ev"] in ("seen", "notice", "poll", "gone") and (l["ev"] != "seen" or l["mic"] or l["plays"]):
        app = next((k for k in KNOWN if l.get("app", "").startswith(k)), None)
        who = f"{l['app']} ({l['pid']})" if app else "another app"
        rows.append((l["t"], f"{l['ev']} {l.get('about', '')}".strip(), who + (f": microphone {'on' if l['mic'] else 'off'}, sound {'on' if l['plays'] else 'off'}" if "mic" in l else "")))
start = marks[0][0]
text = "\n".join(f"| {t - start:.1f} | {a} | {b} |" for t, a, b in sorted(rows))
(out / f"{name}.md").write_text(f"# {name}\n\n| Second | What | Who |\n| --- | --- | --- |\n{text}\n")
print(f"\n{text}\n\nWritten to {out / f'{name}.md'}")
