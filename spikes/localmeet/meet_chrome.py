"""Spec 1293, 0.10: a real call in Google Meet, made by a program in Chrome, with watch.py's witness beside it.
  meet_chrome.py OUT dry       a stand-in page, no window, a pretend microphone, no sound: only shows that this program works
  meet_chrome.py OUT signin    opens Chrome with the test's own profile; somebody signs the project's test account in, and quits Chrome
  meet_chrome.py OUT real      about 6 minutes: opens a window, and uses the Mac's microphone with its volume at zero
Never the owner's profile. The camera is refused. Nobody else is in the call, and no sound is kept. If a button is not there it stops:
it never tries to get past a page that asks who or what it is."""
import http.server, json, os, pathlib, re, select, subprocess, sys, tempfile, threading, time
from watch import Watch, end_on_signals

CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
PROFILE = pathlib.Path.home() / ".hyperme-private/meet-profile"
OFF, ON = "^Turn off microphone", "^Turn on microphone"
IN_CALL, JOIN, AGAIN = "^Leave call", "^(Join now|Rejoin|Switch here)", "^Rejoin"
SHARE, UNSHARE = "^(Share screen|Present now)", "^Stop (presenting|sharing)"
MUSIC = """<title>hyperme music</title><button onclick="const c=new AudioContext(),o=c.createOscillator(),g=c.createGain();
g.gain.value=.0005;o.connect(g).connect(c.destination);o.start();this.textContent='Playing'">Play</button>"""
# What Meet's page looks like from outside, as far as this program uses it. It proves nothing about Meet.
STAND_IN = """<title>stand-in</title><body><script>
let mic, muted=false; const b=(n,f)=>{const x=document.createElement('button');x.ariaLabel=n;x.textContent=n;x.onclick=f;document.body.append(x)};
const draw=(...l)=>{document.body.replaceChildren();l.forEach(([n,f])=>b(n,f))};
const take=async()=>{mic=await navigator.mediaDevices.getUserMedia({audio:true})};
const camera=navigator.mediaDevices.getUserMedia({video:true}).then(()=>'camera allowed',()=>'camera refused').then(t=>document.title=t);
const call=()=>draw([(muted?'Turn on':'Turn off')+' microphone (d)',()=>{muted=!muted;call()}],
 ['Share screen',async()=>{const s=await navigator.mediaDevices.getDisplayMedia({video:true});b('Stop presenting',()=>{s.getTracks().forEach(t=>t.stop());call()})}],
 ['Leave call',()=>{mic.getTracks().forEach(t=>t.stop());draw(['Rejoin',async()=>{await take();call()}])}]);
const lobby=()=>draw(['Turn off microphone (d)',()=>{}],['Join now',call]);
take().then(()=>{if(location.pathname=='/new'){history.replaceState(0,'','/abc-defg-hij');call()}else lobby()});
</script>"""


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers()
        self.wfile.write((MUSIC if self.path == "/music" else STAND_IN).encode())
    def log_message(self, *_): pass


class Chrome:
    """Chrome through two pipes: no port that another program could use."""
    def __init__(self, profile, *more):
        theirs_in, self.to = os.pipe(); self.frm, theirs_out = os.pipe()
        self.run = subprocess.Popen(["/bin/bash", "-c", f'exec 3<&{theirs_in} 4>&{theirs_out}; exec "$0" "$@"', CHROME, *flags(profile), "--remote-debugging-pipe", *more],
                                    pass_fds=(theirs_in, theirs_out), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(theirs_in); os.close(theirs_out)
        self.n, self.left = 0, b""

    def ask(self, method, tab=None, **params):
        self.n += 1
        os.write(self.to, json.dumps({"id": self.n, "method": method, "params": params, **({"sessionId": tab} if tab else {})}).encode() + b"\0")
        end = time.monotonic() + 30
        while True:
            while b"\0" in self.left:
                one, self.left = self.left.split(b"\0", 1)
                answer = json.loads(one)
                if answer.get("id") == self.n:
                    if "error" in answer: raise RuntimeError(f"{method}: {answer['error']['message']}")
                    return answer["result"]
            if not select.select([self.frm], [], [], max(0, end - time.monotonic()))[0]: raise RuntimeError(f"{method}: no answer in 30 s")
            more = os.read(self.frm, 1 << 16)
            if not more: raise RuntimeError("Chrome has closed")
            self.left += more

    def open(self, url):
        target = self.ask("Target.createTarget", url=url)["targetId"]
        return self.ask("Target.attachToTarget", targetId=target, flatten=True)["sessionId"]

    def js(self, tab, code):
        return self.ask("Runtime.evaluate", tab, expression=code, returnByValue=True)["result"].get("value")

    def button(self, tab, name):
        """Where the button is, if it can be seen."""
        return self.js(tab, f"""(()=>{{for(const b of document.querySelectorAll('button,[role=button]')){{const r=b.getBoundingClientRect();
          if(r.width&&r.height&&!b.disabled&&[b.ariaLabel,b.innerText].some(t=>new RegExp({json.dumps(name)},'i').test((t||'').trim())))return [r.x+r.width/2,r.y+r.height/2]}}}})()""")

    def wait(self, tab, name, secs=30):
        end = time.monotonic() + secs
        while time.monotonic() < end:
            if where := self.button(tab, name): return where
            time.sleep(0.2)
        # The names of the buttons that are there, without those that could name the account.
        there = self.js(tab, "[...document.querySelectorAll('button,[role=button]')].map(b=>(b.ariaLabel||b.innerText||'').trim())") or []
        raise RuntimeError(f"no button {name}. There are: {sorted({t[:40] for t in there if t and '@' not in t and 'ccount' not in t})}")

    def click(self, tab, name, secs=30):
        x, y = self.wait(tab, name, secs)
        for kind in ("mouseMoved", "mousePressed", "mouseReleased"):
            self.ask("Input.dispatchMouseEvent", tab, type=kind, x=x, y=y, button="none" if kind == "mouseMoved" else "left", clickCount=0 if kind == "mouseMoved" else 1)

    def close(self):
        try: self.ask("Browser.close")
        except (RuntimeError, OSError): pass
        try: self.run.wait(10)
        except subprocess.TimeoutExpired: self.run.kill(); self.run.wait()


def flags(profile):
    return [f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--lang=en-US", "--use-mock-keychain"]


def volume(to=None):
    """The microphone's volume, 0 to 100; None where the Mac has no such control."""
    if to is not None: subprocess.run(["osascript", "-e", f"set volume input volume {to}"], check=True)
    said = subprocess.run(["osascript", "-e", "input volume of (get volume settings)"], capture_output=True, text=True).stdout.strip()
    return int(said) if said.isdigit() else None


def call(chrome, watch, site, music, dry):
    pause = lambda secs: time.sleep(secs / 10 if dry else secs)
    def did(what): watch.mark(what); print(what, flush=True)
    chrome.ask("Browser.grantPermissions", origin=site, permissions=["audioCapture", "displayCapture"])  # and refuses all others, so the camera
    did("opens a new call"); tab = chrome.open(f"{site}/new?hl=en")
    chrome.wait(tab, IN_CALL, 60); did("in the call, alone"); pause(20)
    link = chrome.js(tab, "location.origin+location.pathname")
    if not re.search(r"/[a-z]{3}-[a-z]{4}-[a-z]{3}$", link): raise RuntimeError("the page's address is not a call's")
    chrome.click(tab, IN_CALL); did("hangs up"); pause(20)
    chrome.ask("Page.navigate", tab, url=link + "?hl=en"); chrome.wait(tab, JOIN); did("on the page before the call"); pause(15)
    chrome.click(tab, JOIN); chrome.wait(tab, IN_CALL); did("joins"); pause(15)
    for secs in (5, 60):
        chrome.click(tab, OFF); chrome.wait(tab, ON); did(f"mutes, for {secs} s"); pause(secs)
        chrome.click(tab, ON); chrome.wait(tab, OFF); did("unmutes"); pause(10)
    other = chrome.open(music); chrome.click(other, "^Play$"); did("a second tab plays, almost silent"); pause(10)
    chrome.ask("Page.bringToFront", tab)
    try:
        chrome.click(tab, SHARE, 5); chrome.wait(tab, UNSHARE, 15); chrome.ask("Page.bringToFront", tab); did("shares the other tab"); pause(15)
        chrome.click(tab, UNSHARE); did("stops sharing"); pause(5)
    except RuntimeError as why: did(f"sharing NOT TRIED: {why}")
    chrome.click(tab, IN_CALL); did("hangs up, the second tab still plays"); chrome.click(tab, AGAIN)
    did("asks to join again at once")
    end = time.monotonic() + 30
    while not chrome.button(tab, IN_CALL):  # Meet may show the page before the call again
        if chrome.button(tab, JOIN): chrome.click(tab, JOIN)
        if time.monotonic() > end: raise RuntimeError("could not join again")
        time.sleep(0.5)
    did("in the second call"); pause(20)
    chrome.click(tab, IN_CALL); did("hangs up"); pause(35)
    if dry and chrome.js(tab, "document.title") != "camera refused": raise RuntimeError("the camera was not refused")
    did("the end")


def main():
    end_on_signals()
    out, mode = pathlib.Path(sys.argv[1]), sys.argv[2]
    if mode not in ("dry", "signin", "real"): sys.exit(__doc__)
    if mode == "signin":
        PROFILE.mkdir(parents=True, exist_ok=True, mode=0o700)
        print("Sign the test account in, then quit this Chrome (the one that has just opened).")
        return subprocess.run([CHROME, *flags(PROFILE), "https://meet.google.com/?hl=en"], stderr=subprocess.DEVNULL)
    dry = mode == "dry"
    if not dry and not PROFILE.exists(): sys.exit("Nobody has signed the test account in yet: run it with signin first.")
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    here = f"http://localhost:{server.server_port}"
    before = None if dry else volume()
    if not dry and before is None: sys.exit("This microphone's volume cannot be set to zero. Choose the Mac's own.")
    spare = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
    watch = chrome = None
    try:
        if not dry and volume(0) != 0: raise RuntimeError("the microphone's volume did not go to zero")
        watch = Watch(out, f"meet-chrome-{mode}")
        more = ["--headless=new", "--use-fake-device-for-media-stream", "--mute-audio"] if dry else []
        chrome = Chrome(spare.name if dry else PROFILE, "--auto-select-tab-capture-source-by-title=hyperme music", *more)
        call(chrome, watch, here if dry else "https://meet.google.com", f"{here}/music", dry)
    except (RuntimeError, OSError, KeyboardInterrupt) as why:
        if watch: watch.mark(f"STOPPED: {why or 'by hand'}")
        print(f"\nSTOPPED: {why or 'by hand'}"); sys.exit(1)
    finally:
        if chrome: chrome.close()
        if before is not None: print(f"The microphone's volume is back at {volume(before)}.")
        if watch: watch.finish()


if __name__ == "__main__":
    main()
