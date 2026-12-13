#!/bin/sh
# The hands-on runner (test-system plan, item T-4; issue #857). A version's hands-on steps are
# run on the test copy "HyperMe Dev" by the session that holds the desktop tools; this script is
# everything around the clicking that a script can hold: it checks the steps file, starts and
# stops the dev app by its own pid, resets the dev app's state, reads the dev app's own stores
# (read-only, counts only), captures the dev app's own windows, keeps a record of each step, and
# builds the table the version gate reads. It never clicks: on 10 December 2026 input reached the
# dev app only from the coordinator's own session (a delegated agent's clicks were cancelled).
# The session follows `.claude/agents/hands-on.md`.
#
#   sh scripts/hands-on.sh plan <steps file>
#   sh scripts/hands-on.sh start --run <dir> --steps <file> --bundle <HyperMe Dev.app>
#                                [--keys] [--yes-cost <cents> | --skip-paid] [--resume] [--version <v>]
#   sh scripts/hands-on.sh next --run <dir>
#   sh scripts/hands-on.sh state --run <dir> <step> before|after
#   sh scripts/hands-on.sh wait-sync --run <dir> [--seconds <n>]
#   sh scripts/hands-on.sh shot --run <dir> <step>
#   sh scripts/hands-on.sh record --run <dir> <step> passed|failed|not-run [--reason <code>] [--evidence <file>]
#                                 [--unattended]
#   sh scripts/hands-on.sh interrupt --run <dir> <step>
#   sh scripts/hands-on.sh stop --run <dir>
#   sh scripts/hands-on.sh reset [--yes]
#   sh scripts/hands-on.sh report --run <dir> [--commit <sha>] [--out <file>] [--candidates <dir>]
#                                 [--reports <dir>] [--no-github]
#
# The steps file. Every row of a table whose header starts with `| # |` is a step: its first
# cell is its id (`M-1`) and it holds exactly one tag:
#   [run: <test name>]    a test, e2e or live check proves it; its verdict comes from
#                         scripts/rig-ledger.sh for the same commit (`[run: job <step>]` for a CI
#                         job step)
#   [mac: <id>]           run by the driving session on the dev app; its block (below) says how.
#                         Its record says `--unattended` only when the background tools drove it
#                         with nobody at the Mac; otherwise it took full-screen control, which the
#                         owner approves at his Mac, and the table says "the owner present" (#973)
#   [m: <script>]         a script run unattended on his Mac (spec 671's M); its record names
#                         the file it wrote
#   [person: P1..P7]      a person, with spec 671 section 6's code; never passed by a machine
#   [not automated: #<n>] a machine could run it (the test copy, a test account) but the tools
#                         cannot yet (a native dropdown, a timed switch, a sign-in a stand-in
#                         could replace); #<n> is the issue that automates it. Never a person's
#                         step, never passed; the version gate's R-1 is red while one remains
#                         (#973)
# Under a heading `## Runner blocks`, `price: <kind> <US cents>` lines, then one `### <id>` block
# per `[mac]` step with `key: value` lines: window, do, expect, apps (fixture apps the step may
# drive), needs (mail-synced, keys, installed-closed), paid (`<n> dictation` or `<n> model-call`), private (yes: a
# page that can show dictated or mail text from outside the fixtures; never captured), restore,
# and check (`<before|after> | <tasks|history|app> | SELECT COUNT(*) FROM … | = n, >= n or +n>`;
# `app | running` counts every dev copy that runs: the run's, a relaunched one, one from target/). Before-checks are preconditions (failing reads
# "not run"), after-checks are results (failing reads "failed").
#
# The run folder (`--run`, outside the repository) holds run.txt (app, bundle, commit, steps
# file and its SHA-256, the pids started), records.txt, state.txt, shots.txt and shots/: step
# ids, verdicts, reason codes, counts and paths, never words from the screen or a store.
#
# Exit codes: 0 done (report: every runner step passed); 1 a check is red or a wait ran out;
# 2 refused or a wrong call.
#
# Stand-ins for scripts/test-hands-on.sh: HANDS_ON_PS (prints "<pid> <command>" lines),
# HANDS_ON_OPEN, HANDS_ON_KILL (<pid>), HANDS_ON_WINDOWS (<pid>, prints window ids),
# HANDS_ON_SCREENCAPTURE, HANDS_ON_LEDGER, HANDS_ON_WAIT (seconds to wait for a start or stop).
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
exec python3 - "$root" "$@" <<'PY'
import hashlib, os, plistlib, re, shlex, shutil, signal, sqlite3, subprocess, sys, tempfile, time
import datetime
from urllib.parse import quote

REPO = sys.argv[1]
ARGS = sys.argv[2:]
DEV_ID = "org.hyperme.HyperMe.dev"
INSTALLED_ID = "org.hyperme.HyperMe"
CODES_PERSON = {"P1", "P2", "P3", "P4", "P5", "P6", "P7"}  # spec 671 section 6, a closed list
TAG_RE = re.compile(r"\[(run|mac|m|person|not automated):\s*([^\]]*)\]")
ISSUE_RE = re.compile(r"^#[1-9]\d*$")
ID_RE = re.compile(r"^[A-Z]+-\d+[a-z]?$")
BLOCK_KEYS = {"window", "do", "expect", "apps", "needs", "paid", "private", "restore", "check"}
NEEDS = {"mail-synced", "keys", "installed-closed"}
PAID_KINDS = {"dictation", "model-call"}
VERDICTS = {"passed", "failed", "not-run", "interrupted"}
# Why a step did not run. A closed list, so a record never carries words from the screen.
# cannot-drive: the desktop tools cannot work this control (on 10 December 2026 the native
# dropdowns of a connector's tools, in the background and with full-screen control; issue 870).
REASONS = {"interrupted", "your-hyperme-open", "not-synced", "precondition", "paid-not-approved",
           "not-reached", "app-quit", "cannot-drive"}
VERSION_RE = re.compile(r"^\d+(\.\d+){1,3}$")
OUT_RE = re.compile(r"^\d{4}-\d{2}-\d{2}-hands-on-(\d+(\.\d+){1,3}|unknown)\.md$")
# The dev app's stores a check may read, under its own data folder (never the installed app's).
STORES = {"tasks": "hyperme.sqlite3", "history": os.path.join("history", "history.sqlite3")}
QUERY_RE = re.compile(r"^SELECT COUNT\(\*\) FROM [A-Za-z_][A-Za-z0-9_]*( WHERE .+)?$")
BANNED = re.compile(r"\b(attach|pragma\w*|load_extension|readfile|writefile|sqlite_\w+|fts\w*|edit|zipfile)\b", re.I)
SQL_FUNCTIONS = {"count", "lower", "upper", "like", "glob", "length", "instr", "coalesce", "ifnull",
                 "substr", "trim", "abs", "min", "max"}
OP_RE = re.compile(r"^(?:(=|>=)\s*(\d+)|\+(\d+))$")
SYNC_JOB = "sync:google-gmail"  # crates/hyperme-core/src/sync.rs: sync:<connector>-<server>
# What `reset` deletes, under the dev app's data folder only: the stores of dictations, chats,
# commands, traces, to-dos, mail and calendar caches and jobs, the dictionary, samples, and the
# window places. Kept: config.toml (settings, connector setup), presets/, tools/, logs.
RESET_ENTRIES = ["history", "hyperme.sqlite3", "hyperme.sqlite3-wal", "hyperme.sqlite3-shm",
                 "dictionary.sqlite", "dictionary.sqlite-wal", "dictionary.sqlite-shm", "samples",
                 "home-window.json", "home-calendar.json", "bubble-place.json"]


def die(msg, code=2):
    print(f"hands-on: {msg}", file=sys.stderr)
    sys.exit(code)


def now_ms():
    return int(time.time() * 1000)


def inside(path, base):
    p, b = os.path.realpath(path), os.path.realpath(base)
    return p == b or p.startswith(b + os.sep)


def data_dir():
    return os.path.join(os.path.expanduser("~"), "Library", "Application Support", "HyperMe Dev")


def same_commit(a, b):
    """scripts/rig-ledger.sh's rule: plain hexadecimal, at least 7 characters, one a prefix of the
    other. `<sha>-dirty` or `unknown` is never the same as any commit."""
    a, b = a.strip().lower(), b.strip().lower()
    if not re.fullmatch(r"[0-9a-f]+", a) or not re.fullmatch(r"[0-9a-f]+", b):
        return False
    n = min(len(a), len(b))
    return n >= 7 and a[:n] == b[:n]


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


# ---------------------------------------------------------------- the steps file

def split_row(line):
    cells = re.split(r"(?<!\\)\|", line.strip())
    return [c.strip() for c in cells[1:-1]] if len(cells) >= 2 else []


def parse_check(value):
    parts = value.split(" | ")
    if len(parts) != 4:
        return None, "a check is `<before|after> | <store> | <query> | <op>`"
    phase, store, query, op = (p.strip() for p in parts)
    if phase not in ("before", "after"):
        return None, f"a check's phase is before or after, not '{phase}'"
    if store == "app":
        if query != "running":
            return None, "an app check counts `running` only"
    elif store not in STORES:
        return None, f"a check reads one of {', '.join(sorted(STORES))} or app, not '{store}'"
    elif not QUERY_RE.match(query) or ";" in query or BANNED.search(query):
        return None, "a check is one `SELECT COUNT(*) FROM <table> [WHERE …]`, with no pragma, attach or file function"
    m = OP_RE.match(op)
    if not m:
        return None, f"a check's expectation is `= n`, `>= n` or `+n`, not '{op}'"
    if m.group(3) is not None and phase != "after":
        return None, "`+n` compares an after count with the before count, so it is an after check"
    return {"phase": phase, "store": store, "query": query, "op": m.group(1) or "+",
            "n": int(m.group(2) or m.group(3))}, None


def parse_steps(path):
    """(steps in file order, blocks, prices, errors)."""
    if not os.path.isfile(path):
        die(f"no steps file at {path}")
    steps, blocks, prices, errors = [], {}, {}, []
    seen = {}
    in_table = in_blocks = False
    cur = None
    for n, line in enumerate(open(path, encoding="utf-8"), 1):
        s = line.rstrip("\n")
        if re.match(r"^##\s+Runner blocks\s*$", s):
            in_blocks, in_table, cur = True, False, None
            continue
        if in_blocks:
            m = re.match(r"^###\s+(\S+)\s*$", s)
            if m:
                bid = m.group(1)
                if bid in blocks:
                    errors.append(f"line {n}: a second block {bid}")
                cur = blocks[bid] = {"line": n, **{k: [] for k in BLOCK_KEYS}, "checks": []}
                continue
            if re.match(r"^#{1,2}\s", s):
                in_blocks, cur = False, None
                continue
            if not s.strip():
                continue
            m = re.match(r"^([a-z-]+):\s*(.*?)\s*$", s)
            if not m:
                errors.append(f"line {n}: a runner block holds `key: value` lines only")
                continue
            key, value = m.groups()
            if cur is None:
                pm = re.fullmatch(r"(\S+)\s+(\d+(?:\.\d+)?)", value)
                if key != "price" or not pm or pm.group(1) not in PAID_KINDS:
                    errors.append(f"line {n}: before the first block only `price: <dictation|model-call> <cents>`")
                else:
                    prices[pm.group(1)] = float(pm.group(2))
                continue
            if key not in BLOCK_KEYS:
                errors.append(f"line {n}: '{key}' is not a block key ({', '.join(sorted(BLOCK_KEYS))})")
                continue
            if key == "check":
                check, why = parse_check(value)
                if why:
                    errors.append(f"line {n}: {why}")
                else:
                    cur["checks"].append(check)
            elif key == "needs" and value not in NEEDS:
                errors.append(f"line {n}: needs is one of {', '.join(sorted(NEEDS))}, not '{value}'")
            elif key == "paid" and not re.fullmatch(r"\d+ (" + "|".join(PAID_KINDS) + ")", value):
                errors.append(f"line {n}: paid is `<n> dictation` or `<n> model-call`")
            elif key == "private" and value not in ("yes", "no"):
                errors.append(f"line {n}: private is yes or no")
            cur[key].append(value)
            continue
        if not s.startswith("|"):
            in_table = False
            continue
        cells = split_row(s)
        if not in_table:
            in_table = bool(cells) and cells[0] == "#"
            continue
        if re.fullmatch(r"[\s|:-]+", s):
            continue
        sid = cells[0] if cells else ""
        found = TAG_RE.findall(s)
        if not ID_RE.match(sid):
            errors.append(f"line {n}: a step with no id ('{sid}')")
            continue
        if sid in seen:
            errors.append(f"line {n}: step {sid} again (first on line {seen[sid]})")
            continue
        seen[sid] = n
        if not found:
            errors.append(f"line {n}: step {sid} has no tag")
            continue
        if len(found) > 1:
            errors.append(f"line {n}: step {sid} has {len(found)} tags; one only")
            continue
        kind, value = found[0][0], found[0][1].strip()
        if kind == "not automated":
            if not ISSUE_RE.match(value):
                errors.append(f"line {n}: step {sid} is not automated with '{value}': it names an issue number (#123) that automates it")
                continue
            kind = "not-automated"
        if kind == "person" and value not in CODES_PERSON:
            errors.append(f"line {n}: step {sid} needs a person with '{value}', not a code P1 to P7 (M is an [m] step)")
            continue
        if kind == "m":
            script = value.split(" ")[0] if value else ""
            if not script or not os.path.isfile(os.path.join(REPO, script)):
                errors.append(f"line {n}: step {sid} names no script of this repository ('{script}')")
                continue
        if kind == "run" and not value:
            errors.append(f"line {n}: step {sid} has a run tag that names no check")
            continue
        if kind == "mac" and value != sid:
            errors.append(f"line {n}: step {sid}'s mac tag names '{value}'; it names its own id")
            continue
        steps.append({"id": sid, "kind": kind, "value": value, "line": n})
    for st in steps:
        if st["kind"] != "mac":
            continue
        b = blocks.get(st["id"])
        if b is None:
            errors.append(f"step {st['id']} has no block under `## Runner blocks`")
            continue
        if not b["do"] or not b["expect"]:
            errors.append(f"block {st['id']} (line {b['line']}) needs a `do:` and an `expect:` line")
        if "yes" in b["private"] and not [c for c in b["checks"] if c["phase"] == "after"]:
            errors.append(f"block {st['id']} is private, so it needs an after check: it is never captured")
    macs = {st["id"] for st in steps if st["kind"] == "mac"}
    for bid, b in blocks.items():
        if bid not in macs:
            errors.append(f"block {bid} (line {b['line']}) belongs to no [mac] step")
    return steps, blocks, prices, errors


def load_steps(path):
    steps, blocks, prices, errors = parse_steps(path)
    if errors:
        for e in errors:
            print(f"hands-on: {e}", file=sys.stderr)
        die(f"{len(errors)} problem(s) in {path}")
    return steps, blocks, prices


def paid_of(block):
    out = {}
    for p in block["paid"]:
        n, kind = p.split(" ")
        out[kind] = out.get(kind, 0) + int(n)
    return out


def estimate(steps, blocks, prices):
    """({kind: count}, cost in US cents or None when a price is unknown)."""
    counts = {}
    for st in steps:
        if st["kind"] == "mac":
            for kind, n in paid_of(blocks[st["id"]]).items():
                counts[kind] = counts.get(kind, 0) + n
    if any(k not in prices for k in counts):
        return counts, None
    return counts, sum(prices[k] * n for k, n in counts.items())


def plan(path):
    steps, blocks, prices = load_steps(path)
    print(f"Steps of {path}: {len(steps)}")
    for st in steps:
        k, v = st["kind"], st["value"]
        if k == "person":
            where = f"person {v}   needs a person"
        elif k == "not-automated":
            where = f"not-automated {v}   a machine could run it; the tools cannot yet"
        elif k == "run":
            where = f"run         {v} (the ledger, same commit)"
        elif k == "m":
            where = f"m           {v}, unattended on his Mac"
        else:
            b = blocks[st["id"]]
            extra = [f"paid {p}" for p in b["paid"]] + [f"needs {x}" for x in b["needs"]]
            if "yes" in b["private"]:
                extra.append("private: never captured")
            where = "mac         the dev app, by the driving session" + (f"; {'; '.join(extra)}" if extra else "")
        print(f"{st['id']:<6} {where}")
    by = {}
    for st in steps:
        by.setdefault(st["kind"], []).append(st["id"])
    print("Total: " + ", ".join(f"{len(v)} {k}" for k, v in by.items()))
    counts, cost = estimate(steps, blocks, prices)
    if counts:
        parts = [f"{n} {k} at {prices[k]:g} US cents" if k in prices else f"{n} {k} at an unknown price"
                 for k, n in sorted(counts.items())]
        print("Paid: " + ", ".join(parts) + "; " + (f"estimate {cost:.2f} US cents" if cost is not None else "estimate unknown"))
    else:
        print("Paid: none")
    return 0


# ---------------------------------------------------------------- processes and the bundle

def bundle_info(bundle):
    plist = os.path.join(bundle, "Contents", "Info.plist")
    if not os.path.isfile(plist):
        return None
    with open(plist, "rb") as f:
        info = plistlib.load(f)
    exe = os.path.join(os.path.realpath(bundle), "Contents", "MacOS", info.get("CFBundleExecutable", "hyperme"))
    return {"id": info.get("CFBundleIdentifier", ""), "commit": info.get("HyperMeGitCommit", ""), "exe": exe}


def processes():
    cmd = shlex.split(os.environ.get("HANDS_ON_PS") or "ps -axww -o pid=,command=")
    out = subprocess.run(cmd, capture_output=True, text=True).stdout
    procs = []
    for line in out.splitlines():
        f = line.strip().split(None, 1)
        if len(f) == 2 and f[0].isdigit():
            procs.append((int(f[0]), f[1]))
    return procs


def runs_exe(command, exe):
    return command == exe or command.startswith(exe + " ")


_ids = {}


def process_id(command):
    """The bundle identifier of the app a process runs, from its executable's path."""
    i = command.lower().find(".app/contents/macos/")
    if i < 0:
        return None
    bundle = command[:i + 4]
    if bundle not in _ids:
        info = bundle_info(bundle)
        _ids[bundle] = info["id"] if info else None
    return _ids[bundle]


def pids_of(ident):
    return [p for p, c in processes() if process_id(c) == ident]


def loose_copy(command):
    """A HyperMe binary run outside a bundle (a copy from target/): it uses HyperMe Dev's data.
    Its executable is the first prefix of the command line that is a file named hyperme."""
    if ".app/contents/macos/" in command.lower():
        return False
    for i, ch in enumerate(command + " "):
        if ch == " " and os.path.basename(command[:i]) == "hyperme" and os.path.isfile(command[:i]):
            return True
    return False


def dev_pids():
    """Every process that uses HyperMe Dev's data: a dev bundle, or a copy run from target/."""
    return [p for p, c in processes() if process_id(c) == DEV_ID or loose_copy(c)]


def alive(pid, exe):
    return any(p == pid and runs_exe(c, exe) for p, c in processes())


def wait_seconds():
    return float(os.environ.get("HANDS_ON_WAIT") or 20)


# ---------------------------------------------------------------- the run folder

def run_file(run, name):
    return os.path.join(run, name)


def read_run(run):
    path = run_file(run, "run.txt")
    if not os.path.isfile(path):
        die(f"no run at {run}: start it with `hands-on.sh start --run {run} …`")
    info = {"pids": []}
    for line in open(path, encoding="utf-8"):
        m = re.match(r"^([a-z0-9-]+):\s*(.*?)\s*$", line)
        if not m:
            continue
        k, v = m.groups()
        if k == "pid":
            p, started = v.split()
            info["pids"].append((int(p), int(started)))
        else:
            info[k] = v
    return info


def append(run, name, fields):
    with open(run_file(run, name), "a", encoding="utf-8") as f:
        f.write("\t".join(str(x) for x in fields) + "\n")


def rows(run, name):
    path = run_file(run, name)
    if not os.path.isfile(path):
        return []
    return [line.rstrip("\n").split("\t") for line in open(path, encoding="utf-8") if line.strip()]


def current_pid(info):
    return info["pids"][-1] if info["pids"] else (None, 0)


def records(run):
    """{step: newest record}, and the steps in the order of their newest record."""
    out = {}
    for r in rows(run, "records.txt"):
        out[r[0]] = {"verdict": r[1], "reason": r[2], "evidence": r[3], "time": int(r[4]),
                     "unattended": len(r) > 5 and r[5] == "unattended"}
    return out


def interrupts(run):
    """The times (ms) of every interrupt of the run."""
    return [int(r[4]) for r in rows(run, "records.txt") if r[1] == "interrupted"]


def interrupted_now(run, info):
    """True when the copy running now was interrupted: no `start --resume` since."""
    _, started = current_pid(info)
    return any(t >= started for t in interrupts(run))


def since(run, rec):
    """Evidence of a step counts only when taken after the newest interrupt before its record: the
    interrupted step, and any step finished after a resume, must be shown again on the new copy."""
    return max([t for t in interrupts(run) if t < rec["time"]], default=0) if rec else 0


def newest_state(run, step, phase, after=0):
    found = None
    for r in rows(run, "state.txt"):
        if r[0] == step and r[1] == phase and int(r[4]) > after:
            found = {"result": r[2], "counts": r[3] if len(r) > 3 else ""}
    return found


def refuse_if_interrupted(run, info, what):
    if interrupted_now(run, info):
        die(f"the copy was interrupted: {what} waits for `start --resume`, so nothing from before the "
            "interruption reads as evidence", 1)


def step_of(steps, sid):
    for st in steps:
        if st["id"] == sid:
            return st
    die(f"no step {sid} in the steps file")


def open_run(run):
    info = read_run(run)
    steps, blocks, prices = load_steps(info["steps"])
    return info, steps, blocks, prices


# ---------------------------------------------------------------- start, stop, interrupt

def start(opts):
    run, steps_path, bundle = opts.get("run"), opts.get("steps"), opts.get("bundle")
    if not run or not steps_path or not bundle:
        die("start needs --run <dir>, --steps <file> and --bundle <HyperMe Dev.app>")
    if inside(run, REPO):
        die(f"the run folder {run} is inside the repository: evidence never enters it (use the coordinator's scratch folder)")
    steps, blocks, prices = load_steps(steps_path)
    info = bundle_info(bundle)
    if info is None:
        die(f"no app bundle at {bundle}")
    if info["id"] != DEV_ID:
        die(f"{bundle} is '{info['id']}', not the dev app {DEV_ID}: the runner never starts another copy")
    if not re.fullmatch(r"[0-9a-f]{7,40}", info["commit"]):
        die(f"{bundle} was built from '{info['commit']}', not a clean commit: build it from a clean checkout")
    keys = opts.get("keys", False)
    counts, cost = estimate(steps, blocks, prices)
    paid = "none"
    if counts:
        if opts.get("skip-paid"):
            paid = "skipped"
        elif opts.get("yes-cost") is None:
            die(f"{sum(counts.values())} paid calls ({', '.join(f'{n} {k}' for k, n in counts.items())}), "
                f"estimate {'unknown' if cost is None else f'{cost:.2f} US cents'}: pass --yes-cost <cents> with the owner's yes, or --skip-paid")
        elif cost is None:
            die("a paid step's price is unknown, so no yes can cover it: add its `price:` line, or --skip-paid")
        elif float(opts["yes-cost"]) < cost:
            die(f"--yes-cost {opts['yes-cost']} is under the estimate of {cost:.2f} US cents")
        else:
            paid = f"approved {float(opts['yes-cost']):g}"
    steps_real = os.path.realpath(steps_path)
    digest = sha256(steps_real)
    run_txt = run_file(run, "run.txt")
    if os.path.isfile(run_txt) and not opts.get("resume"):
        die(f"{run} already holds a run: pass --resume to go on with it, or choose another folder")
    if os.path.isfile(run_txt):
        old = read_run(run)
        if old.get("commit") != info["commit"] or old.get("bundle") != os.path.realpath(bundle):
            die(f"the run was started on {old.get('bundle')} at {old.get('commit')}, not {bundle} at {info['commit']}")
        if old.get("steps") != steps_real or old.get("steps-sha256") != digest:
            die("the steps file changed since the run started: a run is one steps file; start a new run")
        if old.get("keys") != ("yes" if keys else "no") or old.get("paid") != paid:
            die(f"the run was started with keys {old.get('keys')} and paid {old.get('paid')}: resume it the same way")
    elif opts.get("resume"):
        die(f"no run to resume at {run}")
    if keys and pids_of(INSTALLED_ID):
        die("your HyperMe is open, so the dev app is not started with the dictation keys (both would hear them); "
            "start without --keys: the steps that need the keys read 'not run'")
    others = dev_pids()
    if others:
        die(f"a HyperMe Dev already runs (pid {', '.join(map(str, others))}): stop it by its own pid first; the runner stops only what it started")
    if not os.path.isfile(run_txt):
        os.makedirs(os.path.join(run, "shots"), exist_ok=True)
        version = opts.get("version")
        if version and not VERSION_RE.match(version):
            die(f"--version is a version number such as 0.3.1, not '{version}': it names a file in docs/results/")
        if not version:
            m = re.match(r"^(\d+)-(\d+)-(\d+)-hands-on-steps\.md$", os.path.basename(steps_real))
            version = ".".join(m.groups()) if m else "unknown"
        with open(run_txt, "w", encoding="utf-8") as f:
            f.write(f"app: {info['id']}\nbundle: {os.path.realpath(bundle)}\nexe: {info['exe']}\n"
                    f"commit: {info['commit']}\nsteps: {steps_real}\nsteps-sha256: {digest}\n"
                    f"version: {version}\nkeys: {'yes' if keys else 'no'}\npaid: {paid}\n")
    before = {p for p, _ in processes()}
    started = now_ms()
    cmd = shlex.split(os.environ.get("HANDS_ON_OPEN") or "/usr/bin/open")
    env = ["--env", "HYPERME_REQUIRE_TEST_COPY=1"] + (["--env", "HYPERME_DEV_KEYS=1"] if keys else [])
    subprocess.run(cmd + ["-n"] + env + [os.path.realpath(bundle)], check=True)
    deadline = time.time() + wait_seconds()
    while time.time() < deadline:
        new = [p for p, c in processes() if p not in before and runs_exe(c, info["exe"])]
        if new:
            with open(run_txt, "a", encoding="utf-8") as f:
                f.write(f"pid: {new[0]} {started}\n")
            print(f"started {info['id']} at {info['commit']}, pid {new[0]}; run {run}")
            return 0
        time.sleep(0.5)
    die("the dev app did not show up in the process list; nothing recorded", 1)


def stop(run):
    info = read_run(run)
    pid, _ = current_pid(info)
    if pid is None:
        print("no pid recorded; nothing stopped")
        return 0
    procs = processes()
    if not any(p == pid for p, _ in procs):
        print(f"pid {pid} has already ended")
        return 0
    if not any(p == pid and runs_exe(c, info["exe"]) for p, c in procs):
        print(f"hands-on: pid {pid} is no longer the dev app this run started; nothing stopped", file=sys.stderr)
        return 1
    kill = os.environ.get("HANDS_ON_KILL")
    if kill:
        subprocess.run(shlex.split(kill) + [str(pid)], check=True)
    else:
        os.kill(pid, signal.SIGTERM)
    deadline = time.time() + wait_seconds()
    while time.time() < deadline and alive(pid, info["exe"]):
        time.sleep(0.5)
    print(f"stopped pid {pid}" if not alive(pid, info["exe"]) else f"pid {pid} was asked to stop and still runs")
    return 0


# ---------------------------------------------------------------- what the session reads and writes

def runner_steps(steps):
    return [st for st in steps if st["kind"] in ("mac", "m")]


def blocked(info, block):
    if "keys" in block["needs"] and info.get("keys") != "yes":
        return "keys-off"
    if block["paid"] and info.get("paid") == "skipped":
        return "paid-not-approved"
    return None


def next_step(run):
    info, steps, blocks, _ = open_run(run)
    recs = records(run)
    for st in runner_steps(steps):
        rec = recs.get(st["id"])
        if rec and rec["verdict"] in ("passed", "failed"):
            continue
        if st["kind"] == "mac":
            why = blocked(info, blocks[st["id"]])
            if why:
                print(f"{st['id']} skipped in this run: {why}")
                continue
        print(f"next: {st['id']} ({st['kind']})")
        if st["kind"] == "m":
            print(f"script: {st['value']}")
        else:
            b = blocks[st["id"]]
            for key in ("window", "apps", "needs", "paid", "private", "do", "expect", "restore"):
                for v in b[key]:
                    print(f"{key}: {v}")
            for c in b["checks"]:
                print(f"check: {c['phase']} | {c['store']} | {c['query']} | {c['op'] if c['op'] != '+' else ''}{c['n']}")
        return 0
    print("every runner step of this run has a verdict")
    return 0


def open_store(path):
    """The store at `path`, opened so that nothing is written and no file is made (PR 840's rule,
    crates/hyperme-platform/src/trace_store.rs): immutable when no -wal is left (the app is
    closed), the -shm read-only when the app runs, and a -wal without its -shm refused (opening
    would make one). None when the store does not exist."""
    if not os.path.isfile(path):
        return None
    wal = os.path.exists(path + "-wal")
    if wal and not os.path.exists(path + "-shm"):
        die(f"{os.path.basename(path)} has a -wal file without its -shm; reading it would make one: refused", 1)
    try:
        db = sqlite3.connect(f"file:{quote(path)}?mode=ro&{'readonly_shm=1' if wal else 'immutable=1'}", uri=True)
        db.execute("PRAGMA query_only = ON")
    except sqlite3.Error as e:
        die(f"{os.path.basename(path)} could not be opened read-only ({type(e).__name__}): {e}", 1)
    return db


def count(info, check):
    """The check's count, or None when its store does not exist."""
    if check["store"] == "app":
        # Every dev copy, not only the recorded pid: a copy that relaunches itself must count.
        return len(dev_pids())
    db = open_store(os.path.join(data_dir(), STORES[check["store"]]))
    if db is None:
        return None
    try:
        def gate(action, a, b, *_):
            if action in (sqlite3.SQLITE_SELECT, sqlite3.SQLITE_READ):
                return sqlite3.SQLITE_OK
            if action == sqlite3.SQLITE_FUNCTION and (b or "").lower() in SQL_FUNCTIONS:
                return sqlite3.SQLITE_OK
            return sqlite3.SQLITE_DENY
        db.set_authorizer(gate)
        row = db.execute(check["query"]).fetchall()
    except sqlite3.Error as e:
        die(f"a check could not run on the {check['store']} store ({type(e).__name__}): {e}", 1)
    finally:
        db.close()
    if len(row) != 1 or len(row[0]) != 1 or not isinstance(row[0][0], int):
        die("a check did not give one count", 1)
    return row[0][0]


def synced_since(info):
    pid, started = current_pid(info)
    db = open_store(os.path.join(data_dir(), STORES["tasks"])) if pid is not None else None
    if db is None:
        return False
    try:
        n = db.execute("SELECT COUNT(*) FROM job WHERE name = ? AND last_status = 'ok' AND last_run >= ?",
                       (SYNC_JOB, started)).fetchone()[0]
    except sqlite3.Error:
        n = 0
    finally:
        db.close()
    return n > 0


def holds(op, n, value, base=None):
    if op == "=":
        return value == n
    if op == ">=":
        return value >= n
    return base is not None and value - base == n


def state(run, sid, phase):
    info, steps, blocks, _ = open_run(run)
    st = step_of(steps, sid)
    if st["kind"] != "mac" or phase not in ("before", "after"):
        die("state is `state --run <dir> <mac step> before|after`")
    refuse_if_interrupted(run, info, "a state")
    b = blocks[sid]
    counts, result = [], "ok"
    if phase == "before":
        if "installed-closed" in b["needs"] and pids_of(INSTALLED_ID):
            result = "not-run:your-hyperme-open"
        elif "mail-synced" in b["needs"] and not synced_since(info):
            result = "not-run:not-synced"
        for i, c in enumerate(b["checks"]):
            if c["phase"] == "before" or c["op"] == "+":
                v = count(info, c)
                counts.append(f"{i}={'none' if v is None else v}")
                if c["phase"] == "before" and result == "ok" and (v is None or not holds(c["op"], c["n"], v)):
                    result = "not-run:precondition"
                if c["op"] == "+" and v is None and result == "ok":
                    result = "not-run:precondition"
    else:
        # A +n base taken before an interrupt says nothing about this attempt.
        base_row = newest_state(run, sid, "before", max(interrupts(run), default=0))
        base = dict(x.split("=") for x in base_row["counts"].split(",") if x) if base_row else {}
        for i, c in enumerate(b["checks"]):
            if c["phase"] != "after":
                continue
            v = count(info, c)
            counts.append(f"{i}={'none' if v is None else v}")
            if v is None:
                result = "not-run:precondition" if result == "ok" else result
                continue
            prior = base.get(str(i))
            if c["op"] == "+" and (prior is None or prior == "none"):
                result = "not-run:precondition" if result == "ok" else result
                continue
            if not holds(c["op"], c["n"], v, int(prior) if prior not in (None, "none") else None):
                result = "failed"
    append(run, "state.txt", [sid, phase, result, ",".join(counts), now_ms()])
    print(f"{sid} {phase}: {result} ({', '.join(counts) or 'no check'})")
    return 0


def wait_sync(run, seconds):
    info = read_run(run)
    deadline = time.time() + seconds
    while True:
        if synced_since(info):
            print("mail synced since the copy started")
            return 0
        if time.time() >= deadline:
            print(f"hands-on: no mail sync finished in {seconds:g} s since the copy started; "
                  "steps that need it read 'not run (not-synced)', not failed", file=sys.stderr)
            return 1
        time.sleep(min(30, max(0.1, deadline - time.time())))


WINDOWS_SWIFT = r'''
import CoreGraphics
import Foundation
let pid = Int(CommandLine.arguments[1]) ?? -1
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for info in list {
    guard let owner = info[kCGWindowOwnerPID as String] as? Int, owner == pid,
          let id = info[kCGWindowNumber as String] as? Int,
          let b = info[kCGWindowBounds as String] as? [String: CGFloat],
          (b["Width"] ?? 0) >= 10, (b["Height"] ?? 0) >= 10 else { continue }
    print(id)
}
'''


def shot(run, sid):
    info, steps, blocks, _ = open_run(run)
    st = step_of(steps, sid)
    if st["kind"] != "mac":
        die(f"{sid} is not a [mac] step")
    if "yes" in blocks[sid]["private"]:
        die(f"{sid} is private: a page that can show dictated or mail text is never captured; its checks are its evidence")
    refuse_if_interrupted(run, info, "a screenshot")
    pid, _ = current_pid(info)
    if pid is None or not alive(pid, info["exe"]):
        die("the dev app this run started is not running: start it again with `start --resume`", 1)
    lister = os.environ.get("HANDS_ON_WINDOWS")
    if lister:
        out = subprocess.run(shlex.split(lister) + [str(pid)], capture_output=True, text=True).stdout
    else:
        out = subprocess.run(["swift", "-", str(pid)], input=WINDOWS_SWIFT, capture_output=True, text=True).stdout
    ids = [w for w in out.split() if w.isdigit()]
    if not ids:
        die("no window of the dev app is on screen", 1)
    capture = shlex.split(os.environ.get("HANDS_ON_SCREENCAPTURE") or "/usr/sbin/screencapture")
    k = len([r for r in rows(run, "shots.txt") if r[0] == sid])
    for w in ids:
        k += 1
        rel = os.path.join("shots", f"{sid}-{k}.png")
        subprocess.run(capture + ["-x", "-l", w, os.path.join(run, rel)], check=True)
        if os.path.isfile(os.path.join(run, rel)):
            append(run, "shots.txt", [sid, rel, pid, now_ms()])
            print(os.path.join(os.path.realpath(run), rel))
    return 0


def fresh(path, info):
    """True when a file was written after the run's app was built (its executable's time)."""
    try:
        return os.path.getmtime(path) >= os.path.getmtime(info["exe"])
    except OSError:
        return False


def committed(path):
    """True when a file inside the repository is tracked by git and unchanged from HEAD."""
    if not inside(path, REPO):
        return False
    rel = os.path.relpath(os.path.realpath(path), os.path.realpath(REPO))
    git = ["git", "-C", REPO]
    tracked = subprocess.run(git + ["ls-files", "--error-unmatch", "--", rel], capture_output=True).returncode == 0
    return tracked and subprocess.run(git + ["diff", "--quiet", "HEAD", "--", rel], capture_output=True).returncode == 0


def record(run, sid, verdict, opts):
    info, steps, blocks, _ = open_run(run)
    st = step_of(steps, sid)
    if st["kind"] not in ("mac", "m"):
        die(f"{sid} is a [{st['kind']}] step: only [mac] and [m] steps are recorded here")
    if verdict not in VERDICTS:
        die(f"a verdict is one of {', '.join(sorted(VERDICTS))}")
    reason = opts.get("reason") or "-"
    if reason != "-" and reason not in REASONS:
        die(f"a reason is one of {', '.join(sorted(REASONS))}: a record holds codes, never words")
    if opts.get("unattended") and st["kind"] != "mac":
        die("--unattended is for a [mac] step: an [m] step is a script, always unattended")
    if verdict == "passed":
        refuse_if_interrupted(run, info, "a passed record")
    evidence = opts.get("evidence") or "-"
    if evidence != "-":
        if st["kind"] != "m":
            die("a [mac] step's evidence is its shots and checks, not a file named here")
        if not os.path.isfile(evidence):
            die(f"no evidence file at {evidence}")
        if inside(evidence, REPO) and not inside(evidence, os.path.join(REPO, "docs", "results")):
            die("evidence inside the repository is only a numbers file under docs/results/")
        if not fresh(evidence, info):
            die(f"{evidence} is older than the build under test: an [m] step counts only with a result written on this build")
        if committed(evidence):
            die(f"{evidence} is a file git has as committed: an [m] step counts only with a result written on this build "
                "(checkout and rebase give committed files a new time)")
        evidence = os.path.realpath(evidence)
    append(run, "records.txt", [sid, verdict, reason, evidence, now_ms(),
                                "unattended" if opts.get("unattended") else "present"])
    print(f"{sid} {verdict}" + (f" ({reason})" if reason != "-" else ""))
    return 0


def interrupt(run, sid):
    record(run, sid, "interrupted", {"reason": "interrupted"})
    return stop(run)


# ---------------------------------------------------------------- reset

def reset(yes):
    data = data_dir()
    if os.path.islink(data):
        die(f"{data} is a symbolic link; reset refuses it (it could reach another app's data)")
    if not os.path.isdir(data):
        print(f"nothing to reset: no {data}")
        return 0
    running = dev_pids()
    if running:
        die(f"a HyperMe Dev runs (pid {', '.join(map(str, running))}): stop it first (`hands-on.sh stop --run …`)")
    targets = [os.path.join(data, e) for e in RESET_ENTRIES if os.path.lexists(os.path.join(data, e))]
    links = [t for t in targets if os.path.islink(t)]
    if links:
        die("symbolic links among the entries to delete: " + ", ".join(links) + "; nothing deleted")
    if not yes:
        for t in targets:
            print(f"would delete {t}")
        print(f"{len(targets)} entries; run `reset --yes` to delete them (kept: config.toml, presets/, tools/, logs)")
        return 0
    for t in targets:
        if os.path.isdir(t):
            shutil.rmtree(t)
        else:
            os.remove(t)
        print(f"deleted {t}")
    print(f"reset {data}: {len(targets)} entries deleted")
    return 0


# ---------------------------------------------------------------- report

def ledger(run_steps, commit, opts):
    """{step id: (status, evidence)} from scripts/rig-ledger.sh for one commit."""
    if not run_steps:
        return {}
    tmp = tempfile.mkdtemp(prefix="hands-on-ledger-")
    try:
        with open(os.path.join(tmp, "spec.md"), "w", encoding="utf-8") as f:
            f.write("# The run steps of a hands-on pass\n\n")
            for i, st in enumerate(run_steps, 1):
                v = st["value"]
                tag = f"[job: {v[4:].strip()}]" if v.startswith("job ") else f"[check: {v}]"
                f.write(f"- **AC-{i}** step {st['id']} {tag}\n")
        cmd = shlex.split(os.environ.get("HANDS_ON_LEDGER") or "") or ["sh", os.path.join(REPO, "scripts", "rig-ledger.sh")]
        cmd += ["--commit", commit]
        if opts.get("reports"):
            cmd += ["--reports", os.path.abspath(opts["reports"])]
        if opts.get("no-github"):
            cmd += ["--no-github"]
        p = subprocess.run(cmd + [tmp], capture_output=True, text=True)
        if p.returncode not in (0, 1):
            die(f"the ledger refused: {p.stderr.strip()}")
        out = {}
        for line in p.stdout.splitlines():
            m = re.match(r"^AC-(\d+)\s+(passed|failed|not run|needs a person|needs his Mac|pins #\d+)\s*(.*)$", line)
            if m:
                st = run_steps[int(m.group(1)) - 1]
                status = m.group(2) if m.group(2) in ("passed", "failed") else "not run"
                out[st["id"]] = (status, m.group(3).strip() or m.group(2))
        return out
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def mac_verdict(run, info, st, block, rec, after_interrupt):
    """(verdict, evidence) of one [mac] step."""
    why = blocked(info, block)
    if why:
        return f"not run ({why})", "—"
    if rec is None:
        return (f"not run (interrupted at {after_interrupt})" if after_interrupt else "not run (no verdict)"), "—"
    if rec["verdict"] == "interrupted":
        return "not run (interrupted)", "—"
    if rec["verdict"] == "not-run":
        return f"not run ({rec['reason'] if rec['reason'] != '-' else 'no reason'})", "—"
    t0 = since(run, rec)
    if ({"mail-synced", "installed-closed"} & set(block["needs"])
            or [c for c in block["checks"] if c["phase"] == "before" or c["op"] == "+"]):
        bs = newest_state(run, st["id"], "before", t0)
        if bs is None:
            return "not run (no state before)", "—"
        if bs["result"] != "ok":
            return f"not run ({bs['result'].split(':', 1)[-1]})", "—"
    if rec["verdict"] == "failed":
        return "failed", "—"
    evidence = []
    if [c for c in block["checks"] if c["phase"] == "after"]:
        a = newest_state(run, st["id"], "after", t0)
        if a is None:
            return "not run (no state after)", "—"
        if a["result"] == "failed":
            return "failed", f"state checks: {a['counts']}"
        if a["result"] != "ok":
            return f"not run ({a['result'].split(':', 1)[-1]})", "—"
        evidence.append(f"state checks: {a['counts']}")
    if "yes" in block["private"]:
        return "passed", "; ".join(evidence + ["no screenshot (private page)"])
    pids = {p for p, _ in info["pids"]}
    # Named inside the run folder only: the folder's own path is typed by hand, so never in the table.
    shots = [r[1] for r in rows(run, "shots.txt")
             if r[0] == st["id"] and r[2].isdigit() and int(r[2]) in pids and int(r[3]) > t0
             and os.path.isfile(os.path.join(run, r[1]))]
    if not shots:
        return "not run (no screenshot)", "—"
    return "passed", "; ".join([f"run folder {s}" for s in shots] + evidence)


def shown_path(path):
    """A path as the table shows it: inside the repository, its path there; outside, only that a
    file exists, because a path typed by hand could carry words into the repository."""
    if inside(path, REPO):
        return os.path.relpath(os.path.realpath(path), os.path.realpath(REPO))
    return "a file outside the repository (in the run's records)"


def report(run, opts):
    info, steps, blocks, _ = open_run(run)
    if inside(run, REPO):
        die(f"the run folder {run} is inside the repository: evidence never enters it")
    if info.get("app") != DEV_ID:
        die(f"the run is of '{info.get('app')}', not the dev app {DEV_ID}: refused")
    commit = opts.get("commit") or subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"],
                                                  capture_output=True, text=True).stdout.strip()
    if not same_commit(info.get("commit", ""), commit):
        die(f"the run's dev app was built from {info.get('commit')}, not {commit}: refused")
    if sha256(info["steps"]) != info.get("steps-sha256"):
        die("the steps file changed since the run started: its records do not answer this file; refused")
    b = bundle_info(info["bundle"]) if os.path.isdir(info["bundle"]) else None
    if b is not None and (b["id"] != DEV_ID or b["commit"] != info["commit"]):
        die(f"the bundle at {info['bundle']} is now {b['id']} at {b['commit']}, not the run's {info['commit']}: refused")
    full = subprocess.run(["git", "-C", REPO, "rev-parse", "--verify", "--quiet", commit + "^{commit}"],
                          capture_output=True, text=True).stdout.strip() or commit
    date = datetime.date.today().isoformat()
    if not VERSION_RE.match(info.get("version", "")):
        info["version"] = "unknown"
    out = opts.get("out") or os.path.join(REPO, "docs", "results", f"{date}-hands-on-{info.get('version', 'unknown')}.md")
    if not OUT_RE.match(os.path.basename(out)):
        die(f"the table's name is <date>-hands-on-<version>.md, not '{os.path.basename(out)}'")
    results = os.path.realpath(os.path.join(REPO, "docs", "results"))
    if inside(out, REPO) and os.path.dirname(os.path.realpath(out)) != results:
        die("in the repository the table goes in docs/results/ itself, not in a folder under it")
    cands = opts.get("candidates") or os.path.join(REPO, "docs", "results", "candidates")
    recs = records(run)
    led = ledger([st for st in steps if st["kind"] == "run"], commit, opts)
    table, interrupted_at = [], None
    for st in steps:
        sid, kind = st["id"], st["kind"]
        rec = recs.get(sid)
        if kind == "person":
            v, where, ev = f"needs a person {st['value']}", "—", "—"
        elif kind == "not-automated":
            v, where, ev = f"not automated {st['value']}", "—", "—"
        elif kind == "run":
            v, ev = led.get(sid, ("not run", "the ledger has no line for it"))
            where = "the ledger"
        elif kind == "m":
            where = "his Mac, a script"
            if rec is None:
                v, ev = (f"not run (interrupted at {interrupted_at})" if interrupted_at else "not run (no verdict)"), "—"
            elif rec["verdict"] == "passed" and rec["evidence"] != "-" and os.path.isfile(rec["evidence"]):
                new = fresh(rec["evidence"], info) and os.path.getmtime(rec["evidence"]) * 1000 > since(run, rec)
                v, ev = ("passed", shown_path(rec["evidence"])) if new else ("not run (old evidence)", "—")
            elif rec["verdict"] == "failed":
                v, ev = "failed", shown_path(rec["evidence"]) if rec["evidence"] != "-" else "—"
            else:
                v, ev = f"not run ({rec['reason'] if rec['reason'] != '-' else 'no evidence'})", "—"
        else:
            where = "the dev app on his Mac"
            if rec:
                where += (", unattended (background control)" if rec["unattended"]
                          else ", the owner present (full-screen control)")
            v, ev = mac_verdict(run, info, st, blocks[sid], rec, interrupted_at)
        if rec and rec["verdict"] == "interrupted" and interrupted_at is None:
            interrupted_at = sid
        table.append((sid, kind, v, where, ev))
    runner = [t for t in table if t[1] not in ("person", "not-automated")]
    if any(t[2] == "failed" for t in runner):
        overall = "failed"
    elif all(t[2] == "passed" for t in runner):
        overall = "passed"
    else:
        overall = "not run"
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "w", encoding="utf-8") as f:
        f.write(f"# Hands-on pass of {info.get('version', 'unknown')}\n\n")
        f.write(f"Dev app `{DEV_ID}` built from `{info['commit']}`; steps file `{shown_path(info['steps'])}` "
                f"(SHA-256 `{info['steps-sha256'][:12]}`); keys {info.get('keys')}; paid {info.get('paid')}. "
                f"Written by `scripts/hands-on.sh report` on {date}. Evidence stays on the Mac, outside the repository.\n\n")
        f.write("| Step | Tag | Verdict | Where | Commit | Evidence |\n| --- | --- | --- | --- | --- | --- |\n")
        for sid, kind, v, where, ev in table:
            f.write(f"| {sid} | {kind} | {v} | {where} | {info['commit'][:7]} | {ev} |\n")
        counts = {}
        for t in table:
            key = t[2].split(" (")[0]
            counts[key] = counts.get(key, 0) + 1
        f.write("\nTotal: " + ", ".join(f"{n} {k}" for k, n in counts.items()) + f". The pass: {overall}.\n")
    os.makedirs(cands, exist_ok=True)
    cand = os.path.join(cands, f"{full}.md")
    kept = [l for l in open(cand, encoding="utf-8")] if os.path.isfile(cand) else []
    kept = [l for l in kept if not l.startswith("hands-on ")]
    shown = shown_path(out)
    with open(cand, "w", encoding="utf-8") as f:
        f.writelines(kept + [f"hands-on {overall} {shown}\n"])
    print(f"{out}: the pass is {overall}")
    return 0 if overall == "passed" else 1


# ---------------------------------------------------------------- the call

def main():
    if not ARGS:
        die("name a command: plan, start, next, state, wait-sync, shot, record, interrupt, stop, reset, report")
    cmd, rest = ARGS[0], ARGS[1:]
    opts, pos = {}, []
    valued = {"--run", "--steps", "--bundle", "--yes-cost", "--version", "--reason", "--evidence",
              "--commit", "--out", "--candidates", "--reports", "--seconds"}
    flags = {"--keys", "--skip-paid", "--resume", "--yes", "--no-github", "--unattended"}
    it = iter(rest)
    for a in it:
        if a in valued:
            try:
                opts[a[2:]] = next(it)
            except StopIteration:
                die(f"{a} needs a value")
        elif a in flags:
            opts[a[2:]] = True
        elif a.startswith("-"):
            die(f"unknown option {a}")
        else:
            pos.append(a)
    if opts.get("yes-cost") is not None and not re.fullmatch(r"\d+(\.\d+)?", opts["yes-cost"]):
        die("--yes-cost is a number of US cents")
    def want(n):
        if len(pos) != n:
            die(f"{cmd} takes {n} argument(s), not {len(pos)}: a record holds ids, verdicts and codes only")
        if cmd != "plan" and cmd != "reset" and not opts.get("run"):
            die(f"{cmd} needs --run <dir>")
    if cmd == "plan":
        want(1)
        return plan(pos[0])
    if cmd == "start":
        want(0)
        return start(opts)
    if cmd == "reset":
        want(0)
        return reset(opts.get("yes", False))
    if cmd == "next":
        want(0)
        return next_step(opts["run"])
    if cmd == "state":
        want(2)
        return state(opts["run"], pos[0], pos[1])
    if cmd == "wait-sync":
        want(0)
        return wait_sync(opts["run"], float(opts.get("seconds") or 2100))
    if cmd == "shot":
        want(1)
        return shot(opts["run"], pos[0])
    if cmd == "record":
        want(2)
        return record(opts["run"], pos[0], pos[1], opts)
    if cmd == "interrupt":
        want(1)
        return interrupt(opts["run"], pos[0])
    if cmd == "stop":
        want(0)
        return stop(opts["run"])
    if cmd == "report":
        want(0)
        return report(opts["run"], opts)
    die(f"unknown command {cmd}")


sys.exit(main())
PY
