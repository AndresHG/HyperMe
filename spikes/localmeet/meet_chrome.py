"""Spec 1293, 0.10: a real call in Google Meet, made by a program in Chrome, with watch.py's witness beside it.
  meet_chrome.py OUT dry       a stand-in page, no window, a pretend microphone, no sound: only shows that this program works
  meet_chrome.py OUT signin    opens Chrome with the test's own profile; somebody signs the project's test account in, and quits Chrome
  meet_chrome.py OUT real      about 6 minutes: opens a window, and uses the Mac's microphone, muted and with its volume at zero
Never the owner's profile. The camera is refused. Nobody else is in the call, and no sound is kept. If a button is not there it stops:
it never tries to get past a page that asks who or what it is."""
import ctypes, http.server, json, os, pathlib, re, select, signal, subprocess, sys, tempfile, threading, time
from watch import Watch, end_on_signals

CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
PROFILE = pathlib.Path.home() / ".hyperme-private/meet-profile"
# The only words of a button's name that are ever written down: any other could be a person's or the call's.
WORDS = set("""turn on off microphone camera leave call join now rejoin switch here share screen present stop presenting sharing ask to sign in
got it dismiss close allow continue without and return home cancel more options problem the other tab a start new meeting try again next""".split())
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
        try: return self.ask("Runtime.evaluate", tab, expression=code, returnByValue=True, awaitPromise=True)["result"].get("value")
        except RuntimeError as why:
            if "context" in str(why): return None  # the page is changing to another: nothing to read yet
            raise

    def button(self, tab, name):
        """Where the button is, if it can be seen."""
        return self.js(tab, f"""(()=>{{for(const b of document.querySelectorAll('button,[role=button]')){{const r=b.getBoundingClientRect();
          if(r.width&&r.height&&!b.disabled&&[b.ariaLabel,b.innerText].some(t=>new RegExp({json.dumps(name)},'i').test((t||'').trim())))return [r.x+r.width/2,r.y+r.height/2]}}}})()""")

    def wait(self, tab, name, secs=30):
        end = time.monotonic() + secs
        while time.monotonic() < end:
            if where := self.button(tab, name): return where
            time.sleep(0.2)
        there = self.js(tab, "[...document.querySelectorAll('button,[role=button]')].map(b=>(b.ariaLabel||b.innerText||'').trim())") or []
        raise RuntimeError(f"no button {name}. There are: {sorted({' '.join(w if w in WORDS else '·' for w in re.split(r'[ ()\n]+', t.lower())[:6] if w) for t in there if t})}")

    def click(self, tab, name, secs=30):
        x, y = self.wait(tab, name, secs)
        for kind in ("mouseMoved", "mousePressed", "mouseReleased"):
            self.ask("Input.dispatchMouseEvent", tab, type=kind, x=x, y=y, button="none" if kind == "mouseMoved" else "left", clickCount=0 if kind == "mouseMoved" else 1)

    def close(self):
        try: self.ask("Browser.close"); self.run.wait(10)
        except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired): pass
        finally: self.run.kill(); self.run.wait()


def flags(profile):
    return [f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--lang=en-US", "--use-mock-keychain",
            "--disable-features=WebRtcAllowInputVolumeAdjustment"]  # or a call may turn the microphone up by itself


class Address(ctypes.Structure):
    _fields_ = [("what", ctypes.c_uint32), ("scope", ctypes.c_uint32), ("part", ctypes.c_uint32)]


class Microphone:
    """The Mac's chosen microphone, and its volume from 0 to 1. It stays the same one if another is chosen later."""
    lib = ctypes.CDLL("/System/Library/Frameworks/CoreAudio.framework/CoreAudio")
    code = staticmethod(lambda four: int.from_bytes(four.encode(), "big"))

    def __init__(self):
        self.id = self.chosen()

    @classmethod
    def read(cls, device, what, scope, kind):
        value, size = kind(), ctypes.c_uint32(4)
        at = Address(cls.code(what), cls.code(scope), 0)
        return None if cls.lib.AudioObjectGetPropertyData(device, ctypes.byref(at), 0, None, ctypes.byref(size), ctypes.byref(value)) else value.value

    @classmethod
    def chosen(cls): return cls.read(1, "dIn ", "glob", ctypes.c_uint32)

    def state(self):
        """Its volume and whether it is muted. Volume zero is only the lowest gain (-12 dB on the Mac's own), so it is muted too."""
        return self.read(self.id, "volm", "inpt", ctypes.c_float), self.read(self.id, "mute", "inpt", ctypes.c_uint32)

    def set(self, volume, muted):
        for what, value in (("volm", ctypes.c_float(volume)), ("mute", ctypes.c_uint32(muted))):
            at = Address(self.code(what), self.code("inpt"), 0)
            self.lib.AudioObjectSetPropertyData(self.id, ctypes.byref(at), 0, None, 4, ctypes.byref(value))
        time.sleep(0.5)  # macOS may apply it a little later

    def silent(self): return self.chosen() == self.id and self.state() == (0, 1)


class Guard(threading.Thread):
    """Twice a second: if the microphone is not silent or another one was chosen, Chrome is killed at once.
    It also notes which processes are the test's own."""
    def __init__(self, chrome, mic, watch):
        super().__init__(daemon=True)
        self.chrome, self.mic, self.watch, self.why, self.over = chrome, mic, watch, None, threading.Event()

    def run(self):
        try:
            while not self.over.wait(0.5):
                if self.mic and not self.mic.silent():
                    self.why = "the microphone was unmuted or turned up, or another one was chosen"
                    return
                try: children = subprocess.run(["pgrep", "-P", str(self.chrome.run.pid)], capture_output=True, text=True, timeout=0.5).stdout
                except (OSError, subprocess.SubprocessError): continue  # only the names in the table need it
                self.watch.mine.update(map(int, children.split()))
        except Exception as why: self.why = f"the guard failed: {why}"
        finally:
            if not self.over.is_set(): self.chrome.run.kill()  # no guard, no call


def call(chrome, watch, site, music, dry):
    pause = lambda secs: time.sleep(secs / 10 if dry else secs)
    def did(what): watch.mark(what); print(what, flush=True)
    chrome.ask("Browser.grantPermissions", origin=site, permissions=["audioCapture", "displayCapture"])  # and refuses all others, so the camera
    did("opens a new call"); tab = chrome.open(f"{site}/new?hl=en")
    end = time.monotonic() + 30
    while (camera := chrome.js(tab, f"location.origin=={json.dumps(site)}?navigator.permissions.query({{name:'camera'}}).then(p=>p.state):null")) is None:
        if time.monotonic() > end: raise RuntimeError("the call's page did not open: is the test account signed in?")
        time.sleep(0.2)
    if camera != "denied": raise RuntimeError("the camera is not refused")
    chrome.wait(tab, IN_CALL, 60); did("in the call, alone"); pause(20)
    link = chrome.js(tab, "location.origin+location.pathname")
    if not re.search(r"/[a-z]{3}-[a-z]{4}-[a-z]{3}$", link or ""): raise RuntimeError("the page's address is not a call's")
    did("hangs up"); chrome.click(tab, IN_CALL); pause(20)
    chrome.ask("Page.navigate", tab, url=link + "?hl=en"); chrome.wait(tab, JOIN); did("on the page before the call"); pause(15)
    did("joins"); chrome.click(tab, JOIN); chrome.wait(tab, IN_CALL); did("in the call"); pause(15)
    for secs in (5, 60):
        did(f"mutes, for {secs} s"); chrome.click(tab, OFF); chrome.wait(tab, ON); did("the page says muted"); pause(secs)
        did("unmutes"); chrome.click(tab, ON); chrome.wait(tab, OFF); did("the page says not muted"); pause(10)
    other = chrome.open(music); chrome.click(other, "^Play$"); did("a second tab plays, almost silent"); pause(10)
    chrome.ask("Page.bringToFront", tab)
    try:
        shared = "not tried"
        chrome.wait(tab, SHARE, 5); did("shares the other tab"); shared = "asked for, not known if it began or ended"; chrome.click(tab, SHARE, 5)
        chrome.wait(tab, UNSHARE, 15); chrome.ask("Page.bringToFront", tab); did("the page says it shares"); pause(15)
        did("stops sharing"); chrome.click(tab, UNSHARE); pause(5)
    except RuntimeError as why:
        did(f"sharing {shared}: {why}"); chrome.ask("Page.bringToFront", tab)
    did("hangs up, the second tab still plays"); chrome.click(tab, IN_CALL); did("joins again at once"); chrome.click(tab, AGAIN)
    end = time.monotonic() + 30
    while not chrome.button(tab, IN_CALL):  # Meet may show the page before the call again
        if chrome.button(tab, JOIN): chrome.click(tab, JOIN)
        if time.monotonic() > end: raise RuntimeError("could not join again")
        time.sleep(0.5)
    did("in the second call"); pause(20)
    did("hangs up"); chrome.click(tab, IN_CALL); pause(35)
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
    mic = None if dry else Microphone()
    before = mic and mic.state()
    if mic and None in before: sys.exit("This microphone cannot be muted and turned down. Choose the Mac's own.")
    if mic and (before[0] == 0 or before[1]): sys.exit("The microphone is already muted or at zero, maybe from a run that was cut off. Set it right first: System Settings, Sound, Input.")
    spare = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
    watch = chrome = guard = None
    bad = None
    try:
        if mic:
            mic.set(0, 1)
            if not mic.silent(): raise RuntimeError("the microphone could not be silenced")
        watch = Watch(out, f"meet-chrome-{mode}")
        more = ["--headless=new", "--use-fake-device-for-media-stream", "--mute-audio"] if dry else []
        chrome = Chrome(spare.name if dry else PROFILE, "--auto-select-tab-capture-source-by-title=hyperme music", *more)
        guard = Guard(chrome, mic, watch); guard.start()
        call(chrome, watch, here if dry else "https://meet.google.com", f"{here}/music", dry)
    except (RuntimeError, OSError, ValueError) as why: bad = str(why)
    except (KeyboardInterrupt, SystemExit): bad = "by hand"
    finally:
        for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT): signal.signal(s, signal.SIG_IGN)  # nothing cuts the tidying short
        try:
            if chrome: chrome.close()
        finally:
            try:
                if guard: guard.over.set(); guard.join(5); bad = guard.why or bad
                if mic:
                    mic.set(*before); after = mic.state()
                    if None in after or abs(after[0] - before[0]) > .01 or after[1] != before[1]:
                        bad = f"THE MICROPHONE IS NOT AS IT WAS: set it right in System Settings, Sound, Input. Before that: {bad}"
                    else: print("The microphone is as it was.")
            finally:
                if bad: print(f"\nSTOPPED: {bad}")
                if watch:
                    if bad: watch.mark(f"STOPPED: {bad}")
                    watch.finish()
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
