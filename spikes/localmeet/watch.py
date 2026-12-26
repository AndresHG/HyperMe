"""Spec 1293, 0.10 and O-3 on the owner's Mac: which app uses the microphone or plays sound while a call is made, step by step.
Opens no stream, records nothing, needs no permission. Of any app not in KNOWN it notes "another app", never its name.
  usage: watch.py OUT NAME [STEP ...]     each step is shown; press Return when it is done. NAME: meet-chrome, meet-safari...
With no steps, those of a call in Google Meet. Ends by itself after 30 minutes."""
import json, pathlib, signal, subprocess, sys, tempfile, time

KNOWN = ("com.google.Chrome", "com.google.Chrome.helper", "com.brave.Browser", "com.brave.Browser.helper", "com.apple.Safari", "com.apple.WebKit.GPU", "org.mozilla.firefox")
CALL = ["Open the Meet link and stay for 5 seconds on the page before the call", "Join, and let the second device in", "Talk for 10 seconds",
        "Say nothing on either side for 10 seconds", "Mute yourself", "Wait 10 seconds and unmute",
        "Hang up and join again as fast as you can, before you come back here", "Hang up"]
now = lambda: time.clock_gettime(time.CLOCK_UPTIME_RAW)


class Watch:
    def __init__(self, out, name):
        out.mkdir(parents=True, exist_ok=True)
        self.file, tool = out / f"{name}.md", out / "meet"
        if not tool.exists():
            subprocess.run(["swiftc", "-O", "-swift-version", "5", "-suppress-warnings", "-target", "arm64-apple-macosx26.0",
                            str(pathlib.Path(__file__).resolve().parents[2] / "rig/probe/meet/Meet.swift"), "-o", str(tool)], check=True)
        self.raw = tempfile.TemporaryFile("w+")  # with every app's name, so it is never kept
        self.seen = subprocess.Popen([str(tool), "witness", "--secs", "1800"], stdout=self.raw)
        self.marks, self.mine = [(now(), "begins")], set()  # mine: processes the test started itself

    def mark(self, what):
        self.marks.append((now(), what))

    def finish(self):
        self.seen.terminate(); self.seen.wait(); self.raw.seek(0)
        rows = [(t, f"**{m}**", "") for t, m in self.marks]
        for l in map(json.loads, filter(None, self.raw.read().splitlines())):
            if l["ev"] in ("seen", "notice", "poll", "gone") and (l["ev"] != "seen" or l["mic"] or l["plays"]):
                app = l.get("app", "")
                who = f"{app} ({l['pid']}{', the test' if l['pid'] in self.mine else ''})" if app in KNOWN or l["pid"] in self.mine else \
                    "a web app installed from Chrome" if app.startswith("com.google.Chrome.app.") else "another app"
                state = f": microphone {'on' if l['mic'] else 'off'}, sound {'on' if l['plays'] else 'off'}" if "mic" in l else ""
                rows.append((l["t"], f"{l['ev']} {l.get('about', '')}".strip(), who + state))
        start = self.marks[0][0]
        text = "\n".join(f"| {t - start:.1f} | {a} | {b} |" for t, a, b in sorted(rows))
        self.file.write_text(f"# {self.file.stem}\n\n| Second | What | Who |\n| --- | --- | --- |\n{text}\n")
        print(f"\n{text}\n\nWritten to {self.file}")


def end_on_signals():
    for s in (signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT): signal.signal(s, lambda *_: sys.exit(1))


if __name__ == "__main__":
    end_on_signals()
    watch = Watch(pathlib.Path(sys.argv[1]), sys.argv[2])
    try:
        for step in sys.argv[3:] or CALL:
            input(f"\n{step}. Then press Return. ")
            watch.mark(step)
        time.sleep(3)
    except (KeyboardInterrupt, EOFError):
        print("\nStopped.")
    finally:
        watch.finish()
