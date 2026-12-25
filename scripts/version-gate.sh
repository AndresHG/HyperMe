#!/bin/sh
# The version gate (test-system plan, item T-12, section 1's R-1 to R-6). It answers, for a
# release candidate's commit, the six questions a machine answers about "robust", one line each,
# and exits 1 when any is red and not excepted by the owner. It parses no test report: every
# test's verdict comes from scripts/rig-ledger.sh for that commit, and every nightly from GitHub.
#
#   sh scripts/version-gate.sh --version <v> --steps <steps file> [--commit <sha>]
#                              [--reports <dir> | --from-ci] [--no-github] [--since <ref>]
#                              [--root <dir>] [--detail] [--release-head <ref>]
#                              [steps|ledger|nightly|providers|release|reports]...
#
# With no question named, all six are answered, R-1 to R-6 in order. Each line is
# `R-<n> <green|late|red> <question>: <why>`; only R-3 can be "late" (a nightly older than 36
# hours), which is not red. --detail prints what each answer read before its line (the morning
# report, scripts/morning-report.sh, is `--detail nightly`).
#
# Exceptions (#973). The owner may accept one cause of a red answer for one candidate: a line of
# its record `exception R-<n>:<cause> <YYYY-MM-DD> "<his words or the button text>"` (anything
# after the closing quote is a note). A red answer names its causes (`to except: R-5:idle-compare`):
# a step id or `not-automated` (R-1), an owner row's check (R-2), a nightly workflow (R-3),
# `provider-check` (R-4), a release kind (R-5). Only when every cause of a red answer is excepted
# does it print `R-<n> red, excepted <question>: <why>; excepted <cause> by the owner on <date>:
# "<words>"`
# and not fail the gate: an exception never lifts a red it did not name. A red with no cause to
# name (a refused steps file, no candidate record, GitHub unreachable) is never excepted, nor is
# R-6: a check that ran nothing is never read as passed. A malformed exception line is no
# exception, and R-6 is red for it.
#
# --release-head <ref> (#973, the release script's call): the commit to be released must contain
# the candidate (--commit) and may differ from it only in what does not ship: documentation by
# scripts/ci-docs-only.sh, or a path scripts/release-may-differ.txt lists (the test system); never
# app/, crates/, Cargo files, build settings or the scripts that build, sign or publish (SHIPS
# below). Anything else is a new candidate, rehearsed again. One more line, `Release <green|red> released: <why>`; red exits
# 1 and no exception lifts it.
#
# What each question reads (records from the working tree of --root, code from the commit):
#   R-1 steps      the version's steps file through `hands-on.sh plan` (which refuses a step with
#                  no tag or a person code outside P1 to P7), the hands-on table named by the
#                  candidate record's `hands-on` line, and the ledger for `[run]` steps. A
#                  `[person: Pn]` step stands with its code; `[run]`, `[mac]` and `[m]` steps
#                  need "passed" on this commit. A `[not automated: #n]` step (a machine could run
#                  it, the tools cannot yet) is counted apart and named, and R-1 is red while one
#                  remains (#973). Passes are counted by tag: a `[mac]` pass is "unattended" only
#                  when the table says so (its record took `--unattended`), else "with the owner
#                  present", since full-screen control needs him at his Mac to approve it.
#   R-2 ledger     docs/results/sittings-ledger.md, "Found by the owner": the last column of every
#                  row is one or more test names in code spans and nothing else; each name of a
#                  row of --version is in the tree at the commit and passed in the ledger.
#   R-3 nightly    scripts/nightly-jobs.txt (`<workflow file> <tracking issue title>`): the newest
#                  finished scheduled run on master of each, by `gh` (a hand-started green run
#                  never hides a red night); older than
#                  36 hours is late, older than 60 hours red, and a newest run that is not a
#                  success is red unless its tracking issue is open. Hosted nights only: nothing
#                  on the owner's Mac is read (#936, #973). A night GitHub gave no hosted runner
#                  (every job that did not pass is `unrun` by scripts/ci-runs-lib.sh's job_kinds)
#                  is named and the night before is judged, its age counting (#1017).
#   R-4 providers  every file under crates/hyperme-providers/src/ at the commit is classified by
#                  scripts/provider-files.txt; every `provider` file changed since --since (by
#                  default the newest v* tag before the commit) has a passed provider check
#                  (docs/results/*-provider-check.md, `Commit:` and `Result:`) on a commit at or
#                  after its last change and at or before the candidate.
#   R-5 release    the candidate record docs/results/candidates/<commit>.md holds `update-test`,
#                  `idle-compare` and `rehearsal`, each passed (the last line of a kind counts).
#                  A passed `rehearsal` or `update-test` line must name a run that
#                  `scripts/candidate-record.sh check` finds to be a hand-started
#                  release-rehearsal.yml run of this very commit that concluded success (#920).
#                  A passed `idle-compare` line whose evidence is a link must name a run that
#                  `candidate-record.sh check-idle` finds to be a hand-started idle-check.yml run
#                  that concluded success, measured this commit against the previous release (the
#                  newest v* tag before it) and reads GREEN (#958). A run gh cannot read is red,
#                  never green.
#   R-6 reports    nothing the gate read counted a check that ran nothing as passed: the ledger
#                  did not refuse, every `[run]` step the hands-on table calls passed is passed by
#                  the ledger now, the table is of this commit, and every record line is
#                  `<kind> <passed|failed|not run> <evidence>` with a known kind (or a well-formed
#                  exception), and a passed line's evidence is of its kind (#920, #973): a file
#                  inside --root that is not a candidate record, and
#                    hands-on       a hands-on table, docs/results/<date>-hands-on-<version>.md
#                    provider-check a provider check, docs/results/*-provider-check.md, of this
#                                   commit (its `Commit:` line)
#                    rehearsal,     a link only, to a run that passes R-5's run check
#                    update-test
#                    idle-compare   a link that passes R-5's idle check, or an idle comparison
#                                   report (scripts/idle-compare.sh) whose After is this commit
#                                   and whose verdict is GREEN
#
# Exit codes: 0 no question red; 1 one or more red; 2 a wrong call.
#
# Stand-ins for scripts/test-version-gate.sh and scripts/test-morning-report.sh:
# VERSION_GATE_LEDGER (rig-ledger), VERSION_GATE_GH (gh, also handed to candidate-record.sh as
# CANDIDATE_RECORD_GH), VERSION_GATE_NOW (an ISO time for "now").
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
exec python3 - "$root" "$@" <<'PY'
import datetime, fnmatch, glob, hashlib, json, os, re, shlex, shutil, subprocess, sys, tempfile

REPO = sys.argv[1]
ARGS = sys.argv[2:]
QUESTIONS = ["steps", "ledger", "nightly", "providers", "release", "reports"]
CODES_PERSON = {"P1", "P2", "P3", "P4", "P5", "P6", "P7"}  # spec 671 section 6, a closed list
KINDS = {"hands-on", "provider-check", "update-test", "idle-compare", "rehearsal"}
RELEASE_KINDS = ["update-test", "idle-compare", "rehearsal"]
RUN_KINDS = {"rehearsal", "update-test"}  # written by a release-rehearsal.yml run, its link the evidence
MUST_LINK = {"rehearsal", "update-test"}  # never anything but a run link (#920, #973)
EXCEPTION_RE = re.compile(r'^exception (R-[1-6]):([A-Za-z0-9_.:/-]+) (\d{4}-\d{2}-\d{2}) "([^"]+)"(\s.*)?$')
HANDS_ON_TABLE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}-hands-on-[0-9A-Za-z.]+\.md$")
LATE_H, RED_H = 36, 60  # R-3, one rule (plan finding C7)
EVENTS = {"schedule"}  # a hand-started green run must not hide a red night (review of PR 910)
VERSION_RE = re.compile(r"^\d+\.\d+\.\d+$")


def die(msg):
    print(f"version-gate: {msg}", file=sys.stderr)
    sys.exit(2)


def cmd_of(env, default):
    return shlex.split(os.environ.get(env) or "") or default


def git(root, *args):
    return subprocess.run(["git", "-C", root, *args], capture_output=True, text=True)


def is_ancestor(root, a, b):
    return git(root, "merge-base", "--is-ancestor", a, b).returncode == 0


def now():
    v = os.environ.get("VERSION_GATE_NOW")
    if v:
        return parse_time(v)
    return datetime.datetime.now(datetime.timezone.utc)


def parse_time(v):
    return datetime.datetime.fromisoformat(v.replace("Z", "+00:00"))


class Gate:
    def __init__(self, o):
        self.o = o
        self.root = o["root"]
        self.commit = o["commit"]
        self.detail = o["detail"]
        self._steps = None
        self.where = {}
        self._ledger = None
        self._record = None
        self.ledger_refused = None
        self._runs = {}

    def say(self, line):
        if self.detail:
            print(f"  {line}")

    # ------------------------------------------------------------ the candidate record

    def record(self):
        """([(line number, kind, word, evidence)], [malformed lines], path or None)."""
        if self._record is None:
            path = os.path.join(self.root, "docs", "results", "candidates", f"{self.commit}.md")
            lines, bad = [], []
            self.exceptions = {}
            if os.path.isfile(path):
                for n, raw in enumerate(open(path, encoding="utf-8"), 1):
                    s = raw.strip()
                    if not s or s.startswith("#"):
                        continue
                    if s.split(" ", 1)[0] == "exception":
                        why = self.exception_line(s)
                        if why:
                            bad.append(f"line {n} '{s[:60]}' is no exception: {why}")
                        continue
                    m = re.fullmatch(r"(\S+) (passed|failed|not run) (\S.*)", s)
                    if not m or m.group(1) not in KINDS:
                        bad.append(f"line {n} '{s[:60]}'")
                        continue
                    lines.append((n, m.group(1), m.group(2), m.group(3).strip()))
            self._record = (lines, bad, path if os.path.isfile(path) else None)
        return self._record

    def exception_line(self, s):
        """None when the line is a well-formed exception (kept in self.exceptions), else why not."""
        m = EXCEPTION_RE.match(s)
        if not m:
            return 'it is not `exception R-<n>:<cause> <YYYY-MM-DD> "<the owner\'s words>"`'
        q, cause, date, words = m.group(1), m.group(2), m.group(3), m.group(4).strip()
        try:
            datetime.date.fromisoformat(date)
        except ValueError:
            return f"{date} is not a date"
        if not words:
            return "it holds no words of the owner"
        if q == "R-6":
            return "R-6 is never excepted: a check that ran nothing is never read as passed"
        self.exceptions[(int(q[2:]), cause)] = (date, words)
        return None

    def previous_release(self):
        tag = git(self.root, "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", f"{self.commit}^").stdout.strip()
        return git(self.root, "rev-parse", "--verify", "--quiet", tag + "^{commit}").stdout.strip() if tag else ""

    def idle_check(self, evidence):
        """(True, why) when a link is a green hand-started idle check of this commit against the
        previous release (#958)."""
        target = evidence.split()[0]
        key = ("idle", target)
        if key not in self._runs:
            base = self.previous_release()
            if not base:
                self._runs[key] = (False, "no release tag before the commit to compare against")
                return self._runs[key]
            self._runs[key] = self.candidate_record("check-idle", self.commit, target, base)
        return self._runs[key]

    def candidate_record(self, *args):
        env = dict(os.environ)
        if os.environ.get("VERSION_GATE_GH"):
            env["CANDIDATE_RECORD_GH"] = os.environ["VERSION_GATE_GH"]
        cmd = ["sh", os.path.join(REPO, "scripts", "candidate-record.sh"), *args]
        p = subprocess.run(cmd, capture_output=True, text=True, cwd=self.root, env=env)
        out = (p.stdout.strip() + "\n" + p.stderr.strip()).strip().splitlines()
        why = out[-1] if out else f"exit {p.returncode}"
        return (p.returncode == 0, why.removeprefix("candidate-record: "))

    def evidence(self, kind, evidence):
        """(True, why) when a passed line's evidence is of its kind (R-6; #920, #973)."""
        target = evidence.split()[0]
        if target.startswith("https://"):
            if kind in RUN_KINDS:
                return self.run_check(kind, evidence)
            if kind == "idle-compare":
                return self.idle_check(evidence)
            return False, f"its evidence {target} is a link; {kind} evidence is a file"
        if kind in MUST_LINK:
            return False, f"its evidence {target} is not a run link"
        path = os.path.join(self.root, target)
        records = os.path.join(self.root, "docs", "results", "candidates")
        # Same file, not same spelling: a Mac disk ignores capitals and a hard link has its own name.
        if os.path.isfile(path) and any(os.path.samefile(path, r) for r in glob.glob(os.path.join(records, "*"))):
            return False, f"its evidence {target} is a candidate record, not a result"
        if not self.under_root(path) or not os.path.isfile(path):
            return False, f"its evidence {target} is missing"
        results = os.path.realpath(os.path.join(self.root, "docs", "results"))
        in_results = os.path.dirname(os.path.realpath(path)) == results
        name = os.path.basename(path)
        text = open(path, encoding="utf-8", errors="replace").read()
        if kind == "hands-on":
            if not (in_results and HANDS_ON_TABLE_RE.match(name)):
                return False, f"its evidence {target} is not a hands-on table (docs/results/<date>-hands-on-<version>.md)"
        elif kind == "provider-check":
            m = re.search(r"^Commit:\s*([0-9a-f]{7,40})\s*$", text, re.M)
            if not (in_results and name.endswith("-provider-check.md")):
                return False, f"its evidence {target} is not a provider check (docs/results/*-provider-check.md)"
            if not m or not self.same_commit(m.group(1)):
                return False, f"its evidence {target} is a provider check of {m.group(1) if m else 'no commit'}, not {self.commit[:7]}"
        elif kind == "idle-compare":
            after = re.search(r"^- After: ([0-9a-f]{7,40})(?:\s|$)", text, re.M)
            before = re.search(r"^- Before: ([0-9a-f]{7,40})(?:\s|$)", text, re.M)
            base = self.previous_release()
            if not text.lstrip().startswith("# Idle comparison"):
                return False, f"its evidence {target} is not an idle comparison report"
            if not after or not self.same_commit(after.group(1)):
                return False, f"its evidence {target} measured {after.group(1) if after else 'no commit'}, not {self.commit[:7]}"
            if not (before and base and len(before.group(1)) >= 7 and base.startswith(before.group(1))):
                return False, (f"its evidence {target} compared against {before.group(1) if before else 'no commit'}, "
                               f"not the previous release {base[:7] or '(no release tag)'}")
            if not re.search(r"^verdict: GREEN$", text, re.M):
                return False, f"its evidence {target} does not read GREEN"
        return True, "file evidence of its kind"

    def run_check(self, kind, evidence):
        """(True, why) when a passed line's run is a green rehearsal of this commit (#920)."""
        target = evidence.split()[0]
        if not target.startswith("https://"):
            if kind in MUST_LINK:
                return False, f"its evidence {target} is not a run link"
            return True, "file evidence, judged by R-6"
        if target not in self._runs:
            self._runs[target] = self.candidate_record("check", self.commit, target)
        return self._runs[target]

    def last_of(self, kind):
        found = [l for l in self.record()[0] if l[1] == kind]
        return found[-1] if found else None

    # ------------------------------------------------------------ the ledger, one call

    def names_to_judge(self):
        names = []
        for st in self.steps()[0]:
            if st["kind"] == "run":
                names.append(st["value"])
        for row in self.owner_rows()[0]:
            if row["version"] == self.o["version"]:
                names += row["names"]
        seen, out = set(), []
        for n in names:
            if n not in seen:
                seen.add(n)
                out.append(n)
        return out

    def ledger(self):
        """{test name: (status, evidence)} from scripts/rig-ledger.sh for the commit."""
        if self._ledger is not None:
            return self._ledger
        names = self.names_to_judge()
        self._ledger = {}
        if not names:
            return self._ledger
        tmp = tempfile.mkdtemp(prefix="version-gate-")
        try:
            with open(os.path.join(tmp, "spec.md"), "w", encoding="utf-8") as f:
                f.write("# The tests the version gate reads\n\n")
                for i, n in enumerate(names, 1):
                    tag = f"[job: {n[4:].strip()}]" if n.startswith("job ") else f"[check: {n}]"
                    f.write(f"- **AC-{i}** {tag}\n")
            cmd = cmd_of("VERSION_GATE_LEDGER", ["sh", os.path.join(REPO, "scripts", "rig-ledger.sh")])
            if self.o["from-ci"]:
                cmd += ["--from-ci", self.commit]
            else:
                cmd += ["--commit", self.commit]
                if self.o["reports"]:
                    cmd += ["--reports", self.o["reports"]]
            if self.o["no-github"]:
                cmd += ["--no-github"]
            # The ledger reads, and asks GitHub, about the repository the gate reads, not ours.
            p = subprocess.run(cmd + ["--root", self.root, tmp], capture_output=True, text=True, cwd=self.root)
            if p.returncode not in (0, 1):
                self.ledger_refused = (p.stderr.strip().splitlines() or [f"exit {p.returncode}"])[-1]
                for n in names:
                    self._ledger[n] = ("not run", "the ledger refused")
                return self._ledger
            for line in p.stdout.splitlines():
                m = re.match(r"^AC-(\d+)\s+(passed|failed|not run|needs a person|needs his Mac|pins #\d+)\s*(.*)$", line)
                if m and 1 <= int(m.group(1)) <= len(names):
                    status = m.group(2) if m.group(2) in ("passed", "failed") else "not run"
                    self._ledger[names[int(m.group(1)) - 1]] = (status, m.group(3).strip())
            for n in names:
                self._ledger.setdefault(n, ("not run", "the ledger printed no line for it"))
            return self._ledger
        finally:
            shutil.rmtree(tmp, ignore_errors=True)

    # ------------------------------------------------------------ R-1

    def steps(self):
        """([{id, kind, value}], refusal or None) from `hands-on.sh plan`."""
        if self._steps is not None:
            return self._steps
        path = self.o["steps"]
        if not path:
            self._steps = ([], "no steps file named (--steps)")
            return self._steps
        if not os.path.isfile(path):
            self._steps = ([], f"no steps file at {path}")
            return self._steps
        p = subprocess.run(["sh", os.path.join(REPO, "scripts", "hands-on.sh"), "plan", path],
                           capture_output=True, text=True)
        if p.returncode != 0:
            errs = [l.replace("hands-on: ", "") for l in p.stderr.strip().splitlines()]
            self._steps = ([], "the steps file is refused: " + "; ".join(errs[:3]))
            return self._steps
        out = []
        for line in p.stdout.splitlines():
            m = re.match(r"^(\S+)\s+(person|run|mac|m|not-automated)\s+(.*)$", line)
            if not m:
                continue
            sid, kind, rest = m.groups()
            if kind in ("person", "not-automated"):
                value = rest.split()[0]
            elif kind == "run":
                value = re.sub(r"\s*\(the ledger, same commit\)$", "", rest).strip()
            else:
                value = rest
            out.append({"id": sid, "kind": kind, "value": value})
        self._steps = (out, None)
        return self._steps

    def table(self):
        """(commit, steps SHA-256 prefix, {step: verdict}, problem or None) of the hands-on table."""
        line = self.last_of("hands-on")
        if line is None:
            return None, None, {}, "the candidate record has no hands-on line"
        path = os.path.join(self.root, line[3])
        if not self.under_root(path):
            return None, None, {}, f"the hands-on table {line[3]} is outside the repository"
        if not os.path.isfile(path):
            return None, None, {}, f"the hands-on table {line[3]} is missing"
        text = open(path, encoding="utf-8").read()
        self.where = {}
        m = re.search(r"built from `([0-9a-f]+)`", text)
        sha = re.search(r"SHA-256 `([0-9a-f]+)`", text)
        rows, twice = {}, []
        for l in text.splitlines():
            c = [x.strip() for x in l.strip().strip("|").split("|")]
            if len(c) == 6 and c[0] not in ("Step", "---") and not c[0].startswith("-"):
                if c[0] in rows:
                    twice.append(c[0])
                rows[c[0]] = c[2]
                self.where[c[0]] = c[3]
        if twice:
            return None, None, {}, f"the hands-on table lists {', '.join(twice)} twice"
        return (m.group(1) if m else None), (sha.group(1) if sha else None), rows, None

    def under_root(self, path):
        real, top = os.path.realpath(path), os.path.realpath(self.root)
        return real.startswith(top + os.sep)

    def same_commit(self, short):
        return bool(short) and len(short) >= 7 and self.commit.startswith(short.lower())

    def r1(self):
        steps, refused = self.steps()
        if refused:
            return "red", refused
        built, sha, rows, problem = self.table()
        digest = hashlib.sha256(open(self.o["steps"], "rb").read()).hexdigest()
        led = self.ledger()
        bad, counts, later = [], {}, []
        for st in steps:
            sid, kind = st["id"], st["kind"]
            if kind == "not-automated":
                later.append(f"{sid} {st['value']}")
                self.say(f"{sid:<6} not-automated {st['value']}: a machine could run it, the tools cannot yet")
                continue
            if kind == "person":
                if st["value"] not in CODES_PERSON:
                    v = f"a person code '{st['value']}', not P1 to P7"
                else:
                    v = None
                    counts["needs a person"] = counts.get("needs a person", 0) + 1
            elif kind == "run":
                status, ev = led.get(st["value"], ("not run", "not asked"))
                v = None if status == "passed" else f"{status} in the ledger"
            elif problem:
                v = problem
            elif not self.same_commit(built):
                v = f"the hands-on table is of {built or 'no commit'}"
            elif not sha or len(sha) < 12 or not digest.startswith(sha):
                v = "the hands-on table answers another steps file"
            else:
                got = rows.get(sid)
                v = None if got == "passed" else f"'{got}' in the hands-on table" if got else "not in the hands-on table"
            if v:
                bad.append((sid, kind, v))
            elif kind == "mac":
                # A [mac] pass is not a machine's alone unless its record says unattended (#973).
                alone = "unattended" in self.where.get(sid, "")
                key = "mac passed unattended" if alone else "mac passed with the owner present"
                counts[key] = counts.get(key, 0) + 1
            elif kind != "person":
                counts[f"{kind} passed"] = counts.get(f"{kind} passed", 0) + 1
            self.say(f"{sid:<6} {kind:<6} {v or ('needs a person ' + st['value'] if kind == 'person' else 'passed')}")
        if not steps:
            return "red", "the steps file has no step"
        if later:
            counts["not automated"] = len(later)
        tally = ", ".join(f"{n} {k}" for k, n in counts.items())
        notes = []
        if bad:
            shown = "; ".join(f"{s} [{k}] {v}" for s, k, v in bad[:6])
            more = f"; and {len(bad) - 6} more" if len(bad) > 6 else ""
            notes.append(f"{len(bad)} of {len(steps)} steps neither passed nor a person: {shown}{more}")
        if later:
            notes.append(f"{len(later)} not automated (a machine could run them, the tools cannot yet): {', '.join(later)}")
        if notes:
            causes = [s for s, _, _ in bad] + (["not-automated"] if later else [])
            return "red", "; ".join(notes) + f" ({len(steps)} steps: {tally})", causes
        return "green", f"{len(steps)} steps: {tally}"


    # ------------------------------------------------------------ R-2

    def owner_rows(self):
        """([{version, names, cell}], problems) of "Found by the owner"."""
        if hasattr(self, "_rows"):
            return self._rows
        path = os.path.join(self.root, "docs", "results", "sittings-ledger.md")
        rows, problems, inside, heading, header = [], [], False, False, False
        if not os.path.isfile(path):
            self._rows = ([], ["no sittings ledger"])
            return self._rows
        for n, line in enumerate(open(path, encoding="utf-8"), 1):
            if line.startswith("## "):
                inside = line.strip() == "## Found by the owner"
                heading = heading or inside
                continue
            if not inside or not line.startswith("|"):
                continue
            c = [x.strip() for x in line.strip().strip("|").split("|")]
            if c[0] == "Version":
                header = header or c[-1] == "The check added"
                continue
            if set(c[0]) <= set("- "):
                continue
            if not VERSION_RE.match(c[0]):
                problems.append(f"line {n}'s version '{c[0]}' is not a bare version such as 0.3.2")
            cell = c[-1]
            if not re.fullmatch(r"`[^`]+`(\s*,\s*`[^`]+`)*", cell):
                problems.append(f"line {n} ({c[0]}) is not test names in code spans")
                rows.append({"version": c[0], "names": [], "cell": cell})
                continue
            rows.append({"version": c[0], "names": re.findall(r"`([^`]+)`", cell), "cell": cell})
        if not heading or not header:
            problems.insert(0, "no '## Found by the owner' table whose last column is 'The check added'")
        self._rows = (rows, problems)
        return self._rows

    def in_tree(self, name):
        if ".sh::" in name:
            path, case = name.split("::", 1)
            shown = git(self.root, "show", f"{self.commit}:{path}")
            return shown.returncode == 0 and case in shown.stdout
        if name.startswith("e2e::"):
            # An end-to-end test (`e2e::<test>`, scripts/rig-e2e.sh): a function of rig-e2e-lib.sh.
            test = name.split("::", 1)[1]
            shown = git(self.root, "show", f"{self.commit}:scripts/rig-e2e-lib.sh")
            return shown.returncode == 0 and re.search(rf"^{re.escape(test)}\(\)", shown.stdout, re.M) is not None
        last = name.split("::")[-1]
        if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", last):
            return False
        return git(self.root, "grep", "-q", "-w", "-F", f"fn {last}", self.commit, "--", "*.rs").returncode == 0

    def r2(self):
        if not self.o["version"]:
            return "red", "no version named (--version)"
        rows, problems = self.owner_rows()
        bad = list(problems)
        causes = [None] * len(problems)
        mine = [r for r in rows if r["version"] == self.o["version"]]
        led = self.ledger()
        for r in mine:
            for n in r["names"]:
                if not self.in_tree(n):
                    bad.append(f"{n} is not in the tree at {self.commit[:7]}")
                    causes.append(n)
                    self.say(f"{n}: absent")
                    continue
                status, ev = led.get(n, ("not run", ""))
                self.say(f"{n}: {status}")
                if status != "passed":
                    bad.append(f"{n} {status} in the ledger")
                    causes.append(n)
        if bad:
            return "red", "; ".join(bad[:6]) + (f"; and {len(bad) - 6} more" if len(bad) > 6 else ""), causes
        return "green", f"{len(mine)} row(s) of {self.o['version']} found by the owner, each with a check that passed"

    # ------------------------------------------------------------ R-3

    def gh_json(self, args):
        cmd = cmd_of("VERSION_GATE_GH", ["gh"])
        # gh finds its repository from the folder it runs in: the one the gate reads, not ours.
        p = subprocess.run(cmd + args, capture_output=True, text=True, cwd=self.root)
        if p.returncode != 0:
            raise RuntimeError((p.stderr.strip().splitlines() or [f"exit {p.returncode}"])[-1])
        return json.loads(p.stdout or "[]")

    def no_runner(self, run):
        """True when the run failed only because GitHub gave its Mac jobs no runner: every job of
        its latest attempt is `ok` or `unrun` by scripts/ci-runs-lib.sh's job_kinds, and one is
        `unrun`. Jobs that cannot be read, or any other failure, are False: judged as before."""
        if run.get("conclusion") == "success" or not str(run.get("databaseId", "")).isdigit():
            return False
        cmd = cmd_of("VERSION_GATE_GH", ["gh"])
        p = subprocess.run(cmd + ["api", f"repos/{{owner}}/{{repo}}/actions/runs/{run['databaseId']}/jobs?per_page=100"],
                           capture_output=True, text=True, cwd=self.root)
        if p.returncode != 0:
            return False
        lib = os.path.join(REPO, "scripts", "ci-runs-lib.sh")
        k = subprocess.run(["sh", "-c", '. "$1" && job_kinds', "sh", lib], input=p.stdout,
                           capture_output=True, text=True)
        if k.returncode != 0:
            return False
        kinds = [line.split("\t", 1)[0] for line in k.stdout.splitlines() if line]
        return "unrun" in kinds and set(kinds) <= {"ok", "unrun"}

    def r3(self):
        path = os.path.join(self.root, "scripts", "nightly-jobs.txt")
        jobs = []
        if os.path.isfile(path):
            for line in open(path, encoding="utf-8"):
                s = line.strip()
                if s and not s.startswith("#"):
                    f = s.split(None, 1)
                    jobs.append((f[0], f[1].strip() if len(f) > 1 else ""))
        if not jobs:
            return "red", "no nightly job is listed in scripts/nightly-jobs.txt"
        t = now()
        red, late = [], []
        try:
            issues = self.gh_json(["issue", "list", "--state", "open", "--limit", "200", "--json", "number,title"])
        except (RuntimeError, ValueError) as e:
            return "red", f"could not ask GitHub for issues ({e})"
        open_titles = {i["title"]: i["number"] for i in issues}
        self.say("Nightly jobs (newest finished run on master):")
        for wf, title in jobs:
            try:
                runs = self.gh_json(["run", "list", "--workflow", wf, "--branch", "master", "--limit", "30",
                                     "--json", "databaseId,status,conclusion,createdAt,event,url"])
            except (RuntimeError, ValueError) as e:
                red.append(f"{wf}: could not ask GitHub ({e})")
                self.say(f"{wf}: could not ask GitHub")
                continue
            done = [r for r in runs if r.get("status") == "completed" and r.get("event") in EVENTS]
            done.sort(key=lambda r: r.get("createdAt", ""), reverse=True)
            issue = open_titles.get(title) if title else None
            if not done:
                red.append(f"{wf}: no finished nightly run")
                self.say(f"{wf}: no finished nightly run   red")
                continue
            # A night GitHub gave no hosted runner says nothing about the code (#1017): it is named,
            # and the nightly is judged by the newest night that ran, whose age still counts.
            while done and self.no_runner(done[0]):
                skipped = done.pop(0)
                self.say(f"{wf}: no hosted runner took {skipped.get('url', '')} (cancelled before a runner"
                         " took it; judged by the night before)")
            if not done:
                red.append(f"{wf}: no hosted runner took any recent nightly run")
                self.say(f"{wf}: no hosted runner took any recent nightly run   red")
                continue
            r = done[0]
            age = (t - parse_time(r["createdAt"])).total_seconds() / 3600
            word = "green"
            if age > RED_H:
                word = "red"
                red.append(f"{wf}: newest run {age:.0f} h old")
            elif age > LATE_H:
                word = "late"
                late.append(f"{wf}: newest run {age:.0f} h old")
            if r.get("conclusion") != "success":
                if issue:
                    word = word if word != "green" else "reported"
                else:
                    word = "red"
                    red.append(f"{wf}: newest run {r.get('conclusion')} with no open issue '{title}'")
            self.say(f"{wf}: {r.get('conclusion')}, {age:.0f} h ago, {word}, {r.get('url', '')}"
                     + (f", tracking issue #{issue}" if issue else ""))
        listed = [(n, ti) for ti, n in open_titles.items() if ti in {j[1] for j in jobs}]
        self.say("Open tracking issues: " + (", ".join(f"#{n} {ti}" for n, ti in sorted(listed)) or "none"))
        if red:
            return "red", "; ".join(red), [r.split(":", 1)[0] for r in red]
        if late:
            return "late", "; ".join(late)
        return "green", f"{len(jobs)} hosted nightly job(s) ran in the last {LATE_H} h, each green or reported"

    # ------------------------------------------------------------ R-4

    def r4(self):
        listed = git(self.root, "show", f"{self.commit}:scripts/provider-files.txt")
        if listed.returncode != 0:
            return "red", "no scripts/provider-files.txt at the commit"
        rules = []
        for line in listed.stdout.splitlines():
            f = line.split()
            if len(f) == 2 and f[0] in ("provider", "connector") and not line.startswith("#"):
                rules.append((f[0], f[1]))

        def kind(rel):
            hits = [k for k, p in rules if rel == p or (p.endswith("/") and rel.startswith(p))]
            return hits[0] if len(hits) == 1 else None

        src = "crates/hyperme-providers/src/"
        files = git(self.root, "ls-tree", "-r", "--name-only", self.commit, "--", src).stdout.split()
        bad = [f"{f[len(src):]} is not classified" for f in files if kind(f[len(src):]) is None]
        causes = [None] * len(bad)
        since = self.o["since"]
        if not since:
            since = git(self.root, "describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", f"{self.commit}^").stdout.strip()
        if not since:
            return "red", "no release tag before the commit (--since)"
        changed = git(self.root, "diff", "--name-only", since, self.commit, "--", src).stdout.split()
        checks = []
        for p in glob.glob(os.path.join(self.root, "docs", "results", "*-provider-check.md")):
            commit = None
            for line in open(p, encoding="utf-8"):
                m = re.match(r"^Commit:\s*([0-9a-f]{7,40})\s*$", line)
                if m:
                    commit = m.group(1)
                m = re.match(r"^Result:\s*(.+?)\s*$", line)
                if m and commit:
                    if m.group(1) == "passed":
                        checks.append(commit)
                    commit = None
        need = []
        for f in changed:
            k = kind(f[len(src):])
            if k == "connector":
                continue
            last = git(self.root, "log", "-1", "--format=%H", f"{since}..{self.commit}", "--", f).stdout.strip()
            ok = [c for c in checks if is_ancestor(self.root, last, c) and is_ancestor(self.root, c, self.commit)]
            self.say(f"{f[len(src):]}: changed at {last[:7]}, " + (f"checked at {ok[0][:7]}" if ok else "no check since"))
            if not ok:
                need.append(f[len(src):])
        if need:
            bad.append(f"no passed provider check since the last change of {', '.join(need)}")
            causes.append("provider-check")
        if bad:
            return "red", "; ".join(bad), causes
        n = sum(1 for f in changed if kind(f[len(src):]) != "connector")
        return "green", f"{n} provider file(s) changed since {since}, each checked at or after its change"

    # ------------------------------------------------------------ R-5

    def r5(self):
        lines, _, path = self.record()
        if path is None:
            return "red", f"no candidate record docs/results/candidates/{self.commit}.md"
        bad, causes = [], []
        for k in RELEASE_KINDS:
            l = self.last_of(k)
            self.say(f"{k}: {l[2] + ' ' + l[3] if l else 'missing'}")
            if l is None:
                bad.append(f"{k} missing")
                causes.append(k)
            elif l[2] != "passed":
                bad.append(f"{k} {l[2]}")
                causes.append(k)
            elif k in RUN_KINDS or l[3].startswith("https://"):
                # A link is checked here; a file (idle-compare only) is judged by kind at R-6.
                good, why = self.evidence(k, l[3])
                self.say(f"{k}: {why}")
                if not good:
                    bad.append(f"{k} reads passed, but {why}")
                    causes.append(k)
        if bad:
            return "red", "; ".join(bad), causes
        return "green", "the update test, the idle comparison and the rehearsal passed on this commit"

    # ------------------------------------------------------------ R-6

    def r6(self):
        bad = []
        lines, malformed, path = self.record()
        bad += [f"candidate record {m}" if " is no exception: " in m else
                f"candidate record {m} is not '<kind> <passed|failed|not run> <evidence>' of a known kind" for m in malformed]
        for n, k, word, ev in lines:
            if word != "passed":
                continue
            good, why = self.evidence(k, ev)
            if not good:
                bad.append(f"candidate record line {n} says {k} passed, but {why}")
        led = self.ledger()
        if self.ledger_refused:
            bad.append(f"the ledger refused: {self.ledger_refused}")
        if self.last_of("hands-on"):
            built, _, rows, problem = self.table()
            if problem is None:
                if not self.same_commit(built):
                    bad.append(f"the hands-on table is of {built or 'no commit'}, not {self.commit[:7]}")
                for st in self.steps()[0]:
                    if st["kind"] == "run" and rows.get(st["id"]) == "passed" and led.get(st["value"], ("",))[0] != "passed":
                        bad.append(f"{st['id']} reads passed in the hands-on table, but the ledger says {led.get(st['value'], ('not run',))[0]}")
        if bad:
            return "red", "; ".join(bad)
        return "green", "every passed result read came from the ledger or a record with its evidence, on this commit"


def main():
    o = {"version": None, "steps": None, "commit": None, "reports": None, "from-ci": False,
         "no-github": False, "since": None, "root": REPO, "detail": False, "release-head": None}
    wanted = []
    it = iter(ARGS)
    for a in it:
        if a in ("--version", "--steps", "--commit", "--reports", "--since", "--root", "--release-head"):
            try:
                o[a[2:]] = next(it)
            except StopIteration:
                die(f"{a} needs a value")
        elif a in ("--from-ci", "--no-github", "--detail"):
            o[a[2:]] = True
        elif a in QUESTIONS:
            wanted.append(a)
        else:
            die(f"unknown argument {a}")
    if o["from-ci"] and o["reports"]:
        die("--from-ci reads CI's reports: no --reports with it")
    if o["version"] is not None and not VERSION_RE.match(o["version"]):
        die(f"--version takes a bare version such as 0.3.2, not '{o['version']}'")
    o["root"] = os.path.abspath(o["root"])
    if o["steps"]:
        o["steps"] = os.path.abspath(o["steps"])
    if o["reports"]:
        o["reports"] = os.path.abspath(o["reports"])
    full = git(o["root"], "rev-parse", "--verify", "--quiet", (o["commit"] or "HEAD") + "^{commit}").stdout.strip()
    if not full:
        die(f"no commit '{o['commit'] or 'HEAD'}' in {o['root']}")
    o["commit"] = full
    g = Gate(o)
    asks = [q for q in QUESTIONS if q in wanted] or QUESTIONS
    print(f"Version gate of {o['version'] or '(no version)'} on {full[:7]} ({full})")
    red = False
    g.record()
    for q in asks:
        n = QUESTIONS.index(q) + 1
        word, why, *rest = getattr(g, f"r{n}")()
        causes = list(dict.fromkeys(rest[0])) if rest else []
        nameable = bool(causes) and None not in causes
        given = [g.exceptions.get((n, c)) for c in causes]
        if word == "red" and nameable and all(given):
            by = "; ".join(f"{c} by the owner on {d}: \"{w}\"" for c, (d, w) in zip(causes, given))
            print(f"R-{n} red, excepted {q}: {why}; excepted {by}")
            continue
        red = red or word == "red"
        if word == "red" and nameable:
            why += " (to except: " + ", ".join(f"R-{n}:{c}" for c in causes) + ")"
        print(f"R-{n} {word:<5} {q}: {why}")
    if o["release-head"]:
        word, why = released(o["root"], full, o["release-head"])
        red = red or word == "red"
        print(f"Release {word:<5} released: {why}")
    return 1 if red else 0


# What a release builds, signs, checks or publishes, and what this gate itself reads to judge it:
# never allowed to differ from the candidate, whatever scripts/release-may-differ.txt says (#973).
# The gate runs from the released tree, so a commit that could change the gate, its list or its
# inputs could judge itself: those are the rehearsed candidate's or the candidate is rehearsed
# again. Every file at the root but Markdown is here too (rust-toolchain.toml, deny.toml, ...).
SHIPS = ["app/*", "crates/*", ".cargo/*", ".config/*", "*.rs",
         "scripts/bundle-macos.sh", "scripts/release-macos.sh", "scripts/release-symbols.sh",
         "scripts/macos-minimum.sh",
         "scripts/signing.sh", "scripts/create-signing-identity.sh", "scripts/ci-quarantine.sh",
         "scripts/version-gate.sh", "scripts/release-may-differ.txt", "scripts/ci-docs-only.sh",
         "scripts/candidate-record.sh", "scripts/hands-on.sh", "scripts/rig-ledger.sh",
         "scripts/nightly-jobs.txt", "scripts/provider-files.txt",
         # Read by a test (crates/hyperme-platform/tests/upgrade_fixtures.rs: a dated version is a
         # released one); 0.3.1's records dated it and turned master's tests red (PR 989).
         "CHANGELOG.md"]


def ships(path):
    return ("/" not in path and not path.endswith(".md")) or any(fnmatch.fnmatchcase(path, s) for s in SHIPS)


def may_differ(root, candidate, paths):
    """The paths a released commit may change after the candidate: documentation by
    scripts/ci-docs-only.sh, or a glob of the candidate's scripts/release-may-differ.txt; never one
    of SHIPS."""
    if os.environ.get("VERSION_GATE_MAY_DIFFER"):
        text = open(os.environ["VERSION_GATE_MAY_DIFFER"], encoding="utf-8").read()
    else:
        # The candidate's list: the commit being released cannot widen it (it is in SHIPS too).
        text = git(root, "show", f"{candidate}:scripts/release-may-differ.txt").stdout
    globs = [l.strip() for l in text.splitlines() if l.strip() and not l.lstrip().startswith("#")]
    docs = os.path.join(REPO, "scripts", "ci-docs-only.sh")
    ok = []
    for p in paths:
        if ships(p):
            continue
        if any(fnmatch.fnmatchcase(p, g) for g in globs):
            ok.append(p)
            continue
        out = subprocess.run(["sh", docs], input=p + "\n", capture_output=True, text=True)
        if out.returncode == 0 and out.stdout.strip() == "false":
            ok.append(p)
    return ok


def released(root, candidate, ref):
    """The released commit may differ from the candidate only by what does not ship (#973)."""
    head = git(root, "rev-parse", "--verify", "--quiet", ref + "^{commit}").stdout.strip()
    if not head:
        return "red", f"no commit '{ref}'"
    if not is_ancestor(root, candidate, head):
        return "red", f"{head[:7]} does not contain the candidate {candidate[:7]}: rehearse the commit you release"
    names = git(root, "diff", "--name-only", "--no-renames", candidate, head).stdout.split("\n")
    names = [x for x in names if x]
    allowed = set(may_differ(root, candidate, names))
    other = [x for x in names if x not in allowed]
    if other:
        shown = ", ".join(other[:6]) + (f" and {len(other) - 6} more" if len(other) > 6 else "")
        return "red", (f"{head[:7]} differs from the candidate {candidate[:7]} in what may ship: {shown}; "
                       f"rehearse {head[:7]} as the candidate")
    return "green", (f"{head[:7]} differs from the candidate {candidate[:7]} only in documentation and the "
                     f"test system ({len(names)} file(s))")


sys.exit(main())
PY
