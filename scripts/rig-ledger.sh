#!/bin/sh
# The ledger of the test rig (spec 671, slice 3; design.md section 10). For one spec it prints,
# per acceptance criterion, what a machine proved on one commit: passed, failed, not run, pins a
# known fault, needs a person or needs his Mac, with the test's full name and the run. It also
# writes the owner's hands-on steps from the tests that are their machine half, and only from
# tests that passed on the build he will use.
#
#   sh scripts/rig-ledger.sh specs/<n>-<slug>                     # the ledger for HEAD
#   sh scripts/rig-ledger.sh --commit <sha> specs/<n>-<slug>      # for another commit
#   sh scripts/rig-ledger.sh --steps specs/<n>-<slug> --build <sha>   # the owner's list
#   sh scripts/rig-ledger.sh --check-tags                         # every new spec's AC-n is tagged
#   sh scripts/rig-ledger.sh --record-shell scripts/test-x.sh     # run a shell test, keep its report
#   sh scripts/rig-ledger.sh --from-ci <sha> specs/<n>-<slug>     # the ledger from CI's reports
#   sh scripts/rig-ledger.sh --ci-folder <runner>                 # in CI: a runner's report folder
#
# Options: --reports <dir> (default target/rig-reports), --root <dir> (default this repository),
# --no-github (do not ask GitHub about `job:` tags; they are then "not run"), --runner <name>
# (for --record-shell, default local).
#
# Reports sit in <reports>/<runner>/, one folder per machine that ran tests, each with a file
# `commit` holding the commit they ran on and optionally a file `run` naming the run. In CI the
# commit file has two lines on a pull request: the merge commit every job tests, then the pull
# request's head it was made from (issue 764); a folder counts for either. A report is read only
# when its commit is the one asked for. Kinds, by file name (design.md 10.2):
#   *.cargo.txt        output of `cargo test`
#   *.junit.xml        nextest's JUnit file
#   *.swift.txt        output of `swift test`
#   *.playwright.json  Playwright's JSON report; the suite's short name is the part before the
#                      first dot, and only its own `config.metadata.commit` counts. Unless its
#                      `config.metadata.snapshots` says `compared`, a test that compares images
#                      (read from its file at that commit) is not run, never passed
#   *.tap              a shell test or the live job: `# <name>` first, then `ok <case>`,
#                      `not ok <case>` or `ok <case> # SKIP` (or `# TODO`: not run), and
#                      `# exit <code>` last
#
# A run cut in parts leaves one folder per part, each with a <name>.tap whose first line is
# `# <name>` and whose second is `# part <k> of <n>` (issue 1496). Without that line the folder's
# name says the part, `<name>-<k>of<n>` (e2e-1of2), with or without the artifact's `rig-reports-`
# before it. A part that is not there, for the commit asked for, makes the whole run a failed one,
# and so does a report whose line and folder name different parts. With neither, a run is whole.
#
# --from-ci <sha> downloads the `rig-reports-<runner>` artifacts of the newest finished CI run of
# that commit (a pull request's head, or a commit of master) into target/rig-reports-ci/<sha>/,
# then judges them as above, for that commit.
#
# Exit codes: 0 when every line is passed, pins, needs a person or needs his Mac (for --steps:
# when no step is left out); 1 otherwise; 2 for a wrong call.
#
# RIG_LEDGER_GH names a stand-in for `gh`, and RIG_LEDGER_QUARANTINE another quarantine list,
# for the tests in scripts/test-rig-ledger.sh.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)

# --ci-folder <runner> [--reports <dir>]: in a CI job, before any report is written, the runner's
# folder with its `commit` file (the commit the job tests, GITHUB_SHA; then RIG_HEAD, the pull
# request's head, when it differs) and its `run` file. Plain shell: the page job's container has
# no python3.
if [ "${1:-}" = --ci-folder ]; then
  runner=${2:?--ci-folder needs a runner name}
  reports=$root/target/rig-reports
  [ "${3:-}" = --reports ] && reports=${4:?--reports needs a folder}
  case "$runner" in
    *[!A-Za-z0-9._-]* | .* | '') echo "rig-ledger: runner '$runner' is not a plain name" >&2; exit 2 ;;
  esac
  sha=${GITHUB_SHA:-}
  head=${RIG_HEAD:-$sha}
  for c in "$sha" "$head"; do
    if ! printf '%s' "$c" | grep -Eq '^[0-9a-f]{40}$'; then
      echo "rig-ledger: --ci-folder needs GITHUB_SHA and RIG_HEAD as full commits, got '$c'" >&2
      exit 2
    fi
  done
  mkdir -p "$reports/$runner"
  if [ "$head" = "$sha" ]; then echo "$sha"; else printf '%s\n%s\n' "$sha" "$head"; fi > "$reports/$runner/commit"
  echo "run ${GITHUB_RUN_ID:-?} attempt ${GITHUB_RUN_ATTEMPT:-?}" > "$reports/$runner/run"
  echo "rig-ledger: $reports/$runner for $(tr '\n' ' ' < "$reports/$runner/commit")"
  exit 0
fi
exec python3 - "$root" "$@" <<'PY'
import glob, json, os, re, shlex, shutil, subprocess, sys
import xml.etree.ElementTree as ET

REPO = sys.argv[1]
ARGS = sys.argv[2:]
CODES_PERSON = {"P1", "P2", "P3", "P4", "P5", "P6", "P7"}  # spec 671 section 6, a closed list
KINDS = ("check", "job", "record", "needs a person", "needs his Mac")
TAG_RE = re.compile(r"\[(check|job|record|needs a person|needs his Mac):\s*([^\]]*)\]")
ANY_TAG_RE = re.compile(r"\[([A-Za-z][A-Za-z ]*):\s")
# A criterion is a bullet that starts with its id: `- **AC-1**`, `- **AC-1.**`, `- AC-1.` and
# `- AC-1 *(fake)*:` are all in use, and lettered ids such as `AC-3a`.
AC_RE = re.compile(r"^\s*[-*]\s+\**(AC-\d+[a-z]?)\b(?!\.\d)")
LOOKS_LIKE_AC_RE = re.compile(r"^\s*[-*]\s+\**AC-")
NOT_CHECKED = "specs/tags-not-checked.txt"


def die(msg):
    print(f"rig-ledger: {msg}", file=sys.stderr)
    sys.exit(2)


# ---------------------------------------------------------------- the spec and its tags

def criteria(path):
    """[(AC id, text of the whole bullet on one line)] in the spec's order."""
    out, cur = [], None
    with open(path, encoding="utf-8") as f:
        for line in f:
            m = AC_RE.match(line)
            if m:
                cur = [m.group(1), line.strip()]
                out.append(cur)
            elif cur is not None:
                s = line.strip()
                if not s or s.startswith("#") or re.match(r"^[-*]\s", s) or s.startswith("|"):
                    cur = None
                else:
                    cur[1] += " " + s
    return [(a, t) for a, t in out]


def tags(text):
    """[(kind, value)] for every tag of one criterion."""
    return [(k, re.sub(r"\s+", " ", v).strip()) for k, v in TAG_RE.findall(text)]


def tag_problems(text):
    """What is wrong with a criterion's tags, for --check-tags; empty when it is well tagged."""
    found = tags(text)
    problems = []
    if not found:
        problems.append("has no tag")
    for kind in ANY_TAG_RE.findall(text):
        if kind not in KINDS:
            problems.append(f"has a tag of no known kind '[{kind}: ...]'")
    for kind, value in found:
        first = value.split(",")[0].strip()
        if kind == "check" and not check_names(value)[0]:
            problems.append("has a check tag that names no test")
        if kind == "needs a person" and first.split(" ")[0] not in CODES_PERSON:
            problems.append(f"needs a person with '{first}', not a code P1 to P7")
        if kind == "needs his Mac" and first.split(" ")[0] != "M":
            problems.append(f"needs his Mac with '{first}', not M")
        if kind == "record" and not under_results(first):
            problems.append(f"records '{first}', which is not under docs/results/")
        if kind == "job" and not value:
            problems.append("has a job tag that names no step")
    return problems


def under_results(path):
    return os.path.normpath(path).startswith("docs/results" + os.sep) and ".." not in path.split("/")


def check_names(value):
    """(names, pinned issue or None) from the value of a check tag."""
    names, pins = [], None
    for part in value.split(","):
        part = part.strip()
        m = re.fullmatch(r"pins\s+#(\d+)", part)
        if m:
            pins = m.group(1)
        elif part:
            names.append(part)
    return names, pins


# ---------------------------------------------------------------- reports

def short(sha):
    """Seven characters of a commit, and any mark after it: `<sha>-dirty` stays `1111111-dirty`."""
    head, dash, tail = sha.strip().partition("-")
    return head[:7] + dash + tail


def same_commit(a, b):
    """True when two commit names are the same commit. A name that is not plain hexadecimal, such
    as `<sha>-dirty` from a checkout with changes not committed, is never the same as any."""
    a, b = a.strip().lower(), b.strip().lower()
    if not re.fullmatch(r"[0-9a-f]+", a) or not re.fullmatch(r"[0-9a-f]+", b):
        return False
    n = min(len(a), len(b))
    return n >= 7 and a[:n] == b[:n]


def folder_commits(folder):
    """The commits a report folder names, the tested one first (a merge commit, then its head)."""
    path = os.path.join(folder, "commit")
    if not os.path.isfile(path):
        return []
    return [l.split()[0] for l in open(path, encoding="utf-8") if l.split()]


def binary_prefix(binary):
    """The start of a full test name from nextest's binary id: `hyperme-core::hints` becomes
    `hyperme_core::hints`, and a binary target's `hyperme-quality::bin/x` becomes
    `hyperme_quality::x`, the name cargo test prints for it."""
    parts = binary.split("::", 1)
    rest = parts[1].split("/")[-1] if len(parts) > 1 else ""
    return parts[0].replace("-", "_") + ("::" + rest if rest else "")


def drop_tests(path):
    return "::".join(p for p in path.split("::") if p != "tests")


class Results:
    """Every result of every report read: full test name -> [(runner, status, where)].
    Status is passed, failed, skipped or flaky. Steps and texts are kept for page tests."""

    def __init__(self):
        self.tests = {}
        self.steps = {}
        self.step_errors = set()
        self.tap_script = {}  # full name of a TAP case -> the script (or `live`) that printed it
        self.merges = set()  # merge commits whose folders were read for the commit asked for
        self.notes = []

    def add(self, name, runner, status, where, steps=None, texts=None):
        self.tests.setdefault(name, []).append((runner, status, where))
        if status == "passed" and steps is not None and name not in self.steps:
            self.steps[name] = (steps, texts or [])


def read_cargo(path, runner, where, res):
    # `Running unittests src/lib.rs (target/debug/deps/hyperme_core-0123)` names the crate;
    # `Running tests/hints.rs (target/debug/deps/hints-0123)` names a test file, whose crate the
    # output does not say: the path is then given from the crate's folder when it holds one.
    section, pending = None, []

    def close(finished):
        for name, status in pending:
            res.add(name, runner, status if finished else "failed",
                    where if finished else f"{where}, the test program did not finish")
        pending.clear()

    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        m = re.match(r"\s*Running (unittests )?(\S+) \(((?:.*[/\\])?)([A-Za-z0-9_]+)-[0-9a-f]+(?:\.exe)?\)", line)
        if m:
            close(False)
            unit, src, folder, stem = m.group(1), m.group(2), m.group(3), m.group(4)
            if unit:
                section = stem
            else:
                # Newer cargo builds each test program under target/<profile>/build/<crate>/.
                cm = re.search(r"/build/([^/]+)/[0-9a-f]+/out/$", folder) or re.search(r"crates/([^/]+)/tests/", src)
                section = (cm.group(1).replace("-", "_") + "::" + stem) if cm else stem
            continue
        if re.match(r"\s*Doc-tests ", line):
            close(False)
            section = None
            continue
        m = re.match(r"test (\S+) \.\.\. (ok|FAILED|ignored)", line)
        if m and section:
            status = {"ok": "passed", "FAILED": "failed", "ignored": "skipped"}[m.group(2)]
            pending.append((section + "::" + drop_tests(m.group(1)), status))
            continue
        if line.startswith("test result:") and section is not None:
            close(True)
    close(False)


def read_junit(path, runner, where, res):
    try:
        tree = ET.parse(path)
    except ET.ParseError as e:
        res.notes.append(f"{path}: not read, it is not whole XML ({e})")
        return
    for suite in tree.iter("testsuite"):
        prefix = binary_prefix(suite.get("name", ""))
        for case in suite.iter("testcase"):
            tags_ = {child.tag for child in case}
            if tags_ & {"failure", "error"}:
                status = "failed"
            elif "skipped" in tags_:
                status = "skipped"
            elif tags_ & {"flakyFailure", "flakyError", "rerunFailure", "rerunError"}:
                status = "flaky"
            else:
                status = "passed"
            res.add(prefix + "::" + drop_tests(case.get("name", "")), runner, status, where)


def read_swift(path, runner, where, res):
    """A case counts only when the test bundle it ran in finished: `Test Suite '<x>.xctest' passed`
    or `failed` after it. A bundle that crashed never prints that line, so its cases are failed,
    whatever the other bundles did. Output with no bundle lines at all needs `All tests` or
    `Selected tests` to finish."""
    pending, open_suites, done = [], [], set()
    for line in open(path, encoding="utf-8", errors="replace"):
        m = re.search(r"Test Suite '([^']+)' (started|passed|failed)", line)
        if m:
            name, what = m.group(1), m.group(2)
            if what == "started":
                open_suites.append(name)
            else:
                done.add(name)
                if name in open_suites:
                    del open_suites[len(open_suites) - 1 - open_suites[::-1].index(name)]
            continue
        m = re.search(r"Test Case '(?:-\[)?(?:[\w]+\.)?(\w+)[ ./](\w+)\]?' (passed|failed|skipped)", line)
        if m:
            bundle = next((s for s in reversed(open_suites) if s.endswith(".xctest")), None)
            pending.append((m.group(1) + "::" + m.group(2), m.group(3), bundle))
    for name, status, bundle in pending:
        finished = bundle in done if bundle else bool(done & {"All tests", "Selected tests"})
        why = f"the test bundle {bundle} did not finish" if bundle else "the run did not finish"
        res.add(name, runner, status if finished else "failed", where if finished else f"{where}, {why}")


IMAGE_RE = re.compile(r"\b(toHaveScreenshot|toMatchSnapshot|toMatchAriaSnapshot)\b")
# A definition at any depth names a helper; only one at the start of a line ends a test's lines,
# because a test's own `const` sits indented inside it.
DEF_RE = re.compile(r"^(\s*)(?:export\s+)?(?:async\s+function\s+|function\s+|(?:const|let|var)\s+)(\w+)\b")
IMPORT_RE = re.compile(r"import\s+([^;]*?)\s+from\s+['\"](\.{1,2}/[^'\"]+)['\"]")


def git_show(root, commit, path):
    """The text of a file at a commit, or None."""
    if not re.fullmatch(r"[0-9a-f]{7,40}", commit or ""):
        return None
    proc = subprocess.run(["git", "-C", root, "show", f"{commit}:{path}"], capture_output=True, text=True)
    return proc.stdout if proc.returncode == 0 else None


def image_specs(data, commit, root):
    """{(file, line)} of the page tests that compare images, read from their files at the
    report's own commit; None when a file cannot be read there. Over-reads on purpose: a test
    counts when its lines (from its own start to the next test's) use a snapshot matcher, or call
    a function of the file, or one imported from a local module, that does."""
    cfg = data.get("config") or {}
    parts = [p for p in str(cfg.get("rootDir") or "").split("/") if p]
    starts = {}

    def walk(suite):
        for spec in suite.get("specs", []):
            f = spec.get("file") or suite.get("file") or ""
            starts.setdefault(f, set()).add(int(spec.get("line") or 0))
        for child in suite.get("suites", []):
            walk(child)

    for top in data.get("suites", []):
        walk(top)
    out = set()
    for f, lines_ in starts.items():
        src, where = None, None
        for k in range(len(parts), -1, -1):  # the longest tail of rootDir under which git has it
            cand = "/".join(parts[len(parts) - k:] + [f])
            src = git_show(root, commit, cand)
            if src is not None:
                where = cand
                break
        if src is None or 0 in lines_:
            return None
        lines = src.splitlines()
        helpers = set()
        for names, mod in IMPORT_RE.findall(src):
            text = git_show(root, commit, os.path.normpath(os.path.join(os.path.dirname(where), mod)))
            if text is None or IMAGE_RE.search(text):
                helpers |= set(re.findall(r"\w+", names)) - {"as", "default"}
        found = [(i, m) for i, l in enumerate(lines) if (m := DEF_RE.match(l))]
        defs = [(i, m.group(2)) for i, m in found]
        bounds = sorted({i for i, m in found if not m.group(1)} | {n - 1 for n in lines_})

        def segment(i):
            nxt = [b for b in bounds if b > i]
            return "\n".join(lines[i:nxt[0] if nxt else len(lines)])

        def body(i, indent):
            """A definition's lines: up to the next line as little indented that is not a closer."""
            j = i + 1
            while j < len(lines):
                l = lines[j]
                if l.strip() and len(l) - len(l.lstrip()) <= len(indent) and l.strip()[0] not in "})]":
                    break
                j += 1
            return "\n".join(lines[i:j])

        bodies = {i: body(i, m.group(1)) for i, m in found}
        changed = True
        while changed:  # a function that calls one that compares, and so on
            changed = False
            for i, name in defs:
                seg = bodies[i]
                if name not in helpers and (IMAGE_RE.search(seg) or any(re.search(rf"\b{re.escape(h)}\s*\(", seg) for h in helpers)):
                    helpers.add(name)
                    changed = True
        for n in lines_:
            seg = segment(n - 1)
            if IMAGE_RE.search(seg) or any(re.search(rf"\b{re.escape(h)}\s*\(", seg) for h in helpers):
                out.add((f, n))
    return out


def read_playwright(path, runner, where, res, commits, want, root):
    try:
        data = json.load(open(path, encoding="utf-8"))
    except (ValueError, OSError) as e:
        res.notes.append(f"{path}: not read, it is not whole JSON ({e})")
        return
    # Only the report's own commit counts: a report with none (written by a run that could not
    # ask git, or before the config recorded it) is never taken for the folder's commit. A CI
    # report names the merge commit it ran on; it is read for the pull request's head only when
    # its folder says that merge commit was made from that head.
    meta = (data.get("config") or {}).get("metadata") or {}
    commit = str(meta.get("commit") or "")
    via = ""
    if not same_commit(commit, want):
        if (commits and same_commit(commit, commits[0])
                and any(same_commit(c, want) for c in commits[1:])):
            via = f", the merge commit of {short(want)}"
        else:
            res.notes.append(f"{path}: not read, it ran on {short(commit) or 'no known commit'}, not {short(want)}")
            return
    update = str((data.get("config") or {}).get("updateSnapshots") or "")
    if update in ("all", "changed"):
        res.notes.append(f"{path}: not read, it ran with --update-snapshots ({update}): its image checks compared nothing")
        return
    # `--ignore-snapshots` (the Linux page job) passes every image comparison without making it.
    snapshots = str(meta.get("snapshots") or "")
    images = set()
    if snapshots != "compared":
        images = image_specs(data, commit, root)
        mode = "ignored" if snapshots == "ignored" else "not known to have been compared"
        if images is None:
            res.notes.append(f"{path}: its snapshots were {mode}, and its test files cannot be read at "
                             f"{short(commit)}: no test of it counts as passed")
        image_note = f"its image comparison did not run (snapshots {mode})"
    suite_name = os.path.basename(path).split(".")[0]
    where = f"{where}, {short(commit)}{via}"

    def failed_step(steps):
        return any(st.get("error") or failed_step(st.get("steps", [])) for st in steps)

    seen = {}

    def walk(suite, titles):
        for spec in suite.get("specs", []):
            name = "::".join([suite_name] + titles + [spec["title"]])
            for t in spec.get("tests", []):
                key = (name, t.get("projectName"))
                seen[key] = seen.get(key, 0) + 1
                if seen[key] == 2:  # two tests share a name: which one a tag means is unknown
                    res.add(name, runner, "failed", f"{where}, two tests in {os.path.basename(path)} share this name")
                st, expected = t.get("status"), t.get("expectedStatus", "passed")
                if st == "skipped":
                    status = "skipped"
                elif st == "flaky":
                    status = "flaky"
                elif st == "expected" and expected == "passed":
                    status = "passed"
                else:
                    status = "failed"  # unexpected, or a test marked to fail: never a pass
                if status == "passed" and snapshots != "compared" and (
                        images is None or (spec.get("file") or suite.get("file") or "", int(spec.get("line") or 0)) in images):
                    status = "skipped"
                    t_where = f"{where}, {t.get('projectName') or 'default'}, {image_note}"
                else:
                    t_where = f"{where}, {t.get('projectName') or 'default'}"
                results = t.get("results") or [{}]
                last = results[-1]
                notes = last.get("annotations") or t.get("annotations") or []
                # The owner's actions come only from `step` annotations: step() in
                # app/ui-tests/see.mjs records one after its body ran. A skipped test.step looks
                # like one that ran in the report's own step list, so that list is not used.
                steps = [a.get("description", "") for a in notes if a.get("type") == "step"]
                if failed_step(last.get("steps", [])):
                    steps = None  # a step that failed inside the test is never handed to the owner
                    res.step_errors.add(name)
                texts = [a.get("description", "") for a in notes if a.get("type") == "see"]
                res.add(name, runner, status, t_where, steps, texts)
        for child in suite.get("suites", []):
            walk(child, titles + [child.get("title", "")])

    for top in data.get("suites", []):
        walk(top, [])


def read_tap(path, runner, where, res):
    lines = open(path, encoding="utf-8", errors="replace").read().splitlines()
    if not lines or not lines[0].startswith("# "):
        res.notes.append(f"{path}: not read, its first line does not name the script")
        return
    prefix = lines[0][2:].strip()
    if "::" in prefix or not prefix:  # a script's path or `live`, never a name with `::` in it
        res.notes.append(f"{path}: not read, its first line names '{prefix}', which holds '::' or nothing")
        return
    # Exactly one `# exit <code>`, as the last line that is not blank: anything else (none, two,
    # or cases after it, as when two runs are written into one file) proves nothing.
    body = [l for l in lines[1:] if l.strip()]
    exits = [l for l in body if re.fullmatch(r"#\s*exit\s+-?\d+", l.strip())]
    code = None
    if len(exits) == 1 and body and body[-1] is exits[0]:
        code = exits[0].split()[-1]
    if code != "0":
        why = (f"the script ended with exit {code}" if code is not None
               else "its exit line is missing, repeated or not last")
        # One entry for the whole script, so a tag on the script fails even with no case printed.
        res.add(prefix + "::(script)", runner, "failed", f"{where}, {why}")
    seen = set()
    for line in body:
        # TAP's `# SKIP` and `# TODO` (any case, a space before `#` or not) mean the case did
        # not prove anything: not run.
        m = re.match(r"(not ok|ok)\b\s*(.*?)(\s*#\s*(skip|todo)\w*\b.*)?$", line.strip(), re.I)
        if not m:
            continue
        case = m.group(2).strip()
        ok = m.group(1).lower() == "ok"
        status = "skipped" if m.group(3) else ("passed" if ok else "failed")
        if status == "passed" and (not case or case.startswith("#")):
            status = "skipped"  # `ok`, `ok # SKIP`: a case with no name proves nothing
        case = case or "(no name)"
        if "::" in case:  # `::` separates a name's parts: in a case it could pose as another test
            res.add(prefix + "::(script)", runner, "failed", f"{where}, a case name holds '::'")
            continue
        if case in seen:  # a name printed twice: which line a tag means is unknown
            res.add(prefix + "::" + case, runner, "failed", f"{where}, the case is printed twice in this report")
            continue
        seen.add(case)
        res.tap_script[prefix + "::" + case] = prefix
        if code != "0" and status == "passed":
            res.add(prefix + "::" + case, runner, "failed", f"{where}, the script did not end with exit 0")
        else:
            res.add(prefix + "::" + case, runner, status, where)


def part_line(path):
    """(name, k, n) of a .tap whose first lines are `# <name>` and `# part <k> of <n>`, or None."""
    with open(path, encoding="utf-8", errors="replace") as f:
        m = re.match(r"# (.+)\n# part (\d+) of (\d+)\n", f.read())
    return (m.group(1).strip(), int(m.group(2)), int(m.group(3))) if m else None


def gather(reports, want, root):
    res = Results()
    if not os.path.isdir(reports):
        res.notes.append(f"no reports at {reports}")
        return res
    parts = {}  # (name, how many) -> the parts read, of a run cut in parts (issue 1496)
    for runner in sorted(os.listdir(reports)):
        folder = os.path.join(reports, runner)
        if not os.path.isdir(folder):
            continue
        commits = folder_commits(folder)
        run_file = os.path.join(folder, "run")
        run = open(run_file).read().strip() if os.path.isfile(run_file) else ""
        hit = next((i for i, c in enumerate(commits) if same_commit(c, want)), None)
        tested = commits[0] if commits else ""
        where = f"{runner}{', ' + run if run else ''}, {short(tested) or 'no commit'}"
        if hit:  # the folder ran on a merge commit made from the commit asked for
            where += f", the merge commit of {short(commits[hit])}"
            res.merges.add(tested)
        named = re.fullmatch(r"(?:rig-reports-)?(.+)-(\d+)of(\d+)", runner)
        if hit is not None:
            said = [p for p in (part_line(os.path.join(folder, f)) for f in sorted(os.listdir(folder)) if f.endswith(".tap")) if p]
            for name, k, n in said:
                parts.setdefault((name, n), set()).add(k)
                if named and named.groups() != (name, str(k), str(n)):
                    res.add(name + "::(script)", runner, "failed",
                            f"{where}, the report says part {k} of {n}, its folder {runner}")
            if named and not said:
                there = parts.setdefault((named.group(1), int(named.group(3))), set())
                if os.path.isfile(os.path.join(folder, named.group(1) + ".tap")):
                    there.add(int(named.group(2)))
        for name in sorted(os.listdir(folder)):
            path = os.path.join(folder, name)
            if name in ("commit", "run") or not os.path.isfile(path):
                continue
            if name.endswith(".playwright.json"):
                read_playwright(path, runner, f"{runner}{', ' + run if run else ''}", res, commits, want, root)
                continue
            if hit is None:
                res.notes.append(f"{runner}/{name}: not read, it ran on {short(tested) or 'no known commit'}, not {short(want)}")
                continue
            if name.endswith(".cargo.txt"):
                read_cargo(path, runner, where, res)
            elif name.endswith(".junit.xml"):
                read_junit(path, runner, where, res)
            elif name.endswith(".swift.txt"):
                read_swift(path, runner, where, res)
            elif name.endswith(".tap"):
                read_tap(path, runner, where, res)
            else:
                res.notes.append(f"{runner}/{name}: not read, no known kind of report")
    for (run_name, count), there in parts.items():
        for k in sorted(set(range(1, count + 1)) - there):
            res.add(run_name + "::(script)", run_name, "failed", f"{run_name}, part {k} of {count} left no report")
    return res


def quarantine():
    """[(platform, full test name, issue)] from .config/quarantine.txt (scripts/ci-quarantine.sh)."""
    path = os.environ.get("RIG_LEDGER_QUARANTINE") or os.path.join(REPO, ".config/quarantine.txt")
    out = []
    if not os.path.isfile(path):
        return out
    for line in open(path, encoding="utf-8"):
        f = line.split()
        if not f or f[0].startswith("#") or len(f) < 5:
            continue
        platform, binary, test, issue = f[0], f[1], f[2], f[4]
        out.append((platform, binary_prefix(binary) + "::" + drop_tests(test), issue))
    return out


def verdict(name, res, quar):
    """(status, evidence) of one test across runners: passed only if it passed on every runner
    where it ran and was not quarantined there."""
    kept, why = [], []
    for runner, status, where in res.tests.get(name, []):
        q = [i for p, qn, i in quar
             if (qn == name or qn.endswith("::" + name)) and (p == "all" or p == runner or runner not in ("linux", "macos"))]
        if q:
            why.append(f"quarantined on {runner} ({q[0]})")
            continue
        kept.append((runner, status, where))
    bad = [k for k in kept if k[1] in ("failed", "flaky")]
    if bad:
        return "failed", "; ".join(f"{s} on {w}" for _, s, w in bad)
    ran = [k for k in kept if k[1] == "passed"]
    if ran:
        return "passed", "; ".join(w for _, _, w in ran)
    skipped = [f"skipped on {w}" for _, s, w in kept if s == "skipped"]
    return "not run", "; ".join(why + skipped) or "no report holds it"


def matches(name, res):
    if name.endswith(".sh"):  # a shell test script: its own cases only, named from its path
        return [t for t in res.tests if t.startswith(name + "::")], True
    if name.endswith("::*"):
        stem = name[:-3]
        return [t for t in res.tests if ("::" + t).find("::" + stem + "::") >= 0], True
    return [t for t in res.tests if t == name or t.endswith("::" + name)], False


def check_line(name, res, quar):
    found, wild = matches(name, res)
    if not found:
        return "not run", f"{name}: no test of that name ran"
    if len(found) > 1 and not wild:
        return "failed", f"{name} matches {len(found)} tests: " + ", ".join(sorted(found))
    worst, ev = "passed", []
    for t in sorted(found):
        st, e = verdict(t, res, quar)
        if st == "passed" and t in res.tap_script:
            # A TAP report (a shell script, the live job) that failed on a runner, even before
            # printing this case, did not pass it there: its `(script)` entry counts against each
            # of its cases.
            script = res.tap_script[t] + "::(script)"
            if script != t and any(r[1] == "failed" for r in res.tests.get(script, [])):
                st, e = "failed", verdict(script, res, quar)[1]
        if st != "passed":
            ev.append(f"{t}: {st} ({e})")
            worst = "failed" if st == "failed" or worst == "failed" else "not run"
    if worst == "passed":
        if wild:
            return "passed", f"{name}: {len(found)} tests, " + verdict(sorted(found)[0], res, quar)[1]
        return "passed", f"{found[0]}  {verdict(found[0], res, quar)[1]}"
    return worst, "; ".join(ev)


def job_line(step, commit, gh_cache):
    if gh_cache.get("off"):
        return "not run", f"job '{step}': GitHub was not asked (--no-github)"
    if "steps" not in gh_cache:
        gh = shlex.split(os.environ.get("RIG_LEDGER_GH") or "gh")
        try:
            runs = json.loads(subprocess.run(gh + ["run", "list", "--commit", commit, "--json", "databaseId", "--limit", "50"],
                                             capture_output=True, text=True, check=True).stdout or "[]")
            steps = []
            for r in runs:
                view = json.loads(subprocess.run(gh + ["run", "view", str(r["databaseId"]), "--json", "jobs"],
                                                 capture_output=True, text=True, check=True).stdout or "{}")
                for job in view.get("jobs", []):
                    for s in job.get("steps", []):
                        steps.append((s.get("name"), s.get("conclusion"), r["databaseId"], job.get("name")))
            gh_cache["steps"] = steps
        except (OSError, subprocess.CalledProcessError, ValueError) as e:
            gh_cache["steps"] = None
            gh_cache["error"] = str(e).splitlines()[0] if str(e) else type(e).__name__
    if gh_cache["steps"] is None:
        return "not run", f"job '{step}': could not ask GitHub ({gh_cache['error']})"
    seen = [s for s in gh_cache["steps"] if s[0] == step and s[1] not in ("skipped", None, "")]
    if not seen:
        return "not run", f"job '{step}': no run of {short(commit)} has that step"
    bad = [s for s in seen if s[1] != "success"]
    if bad:
        return "failed", f"job '{step}': {bad[0][1]} in run {bad[0][2]} ({bad[0][3]})"
    return "passed", f"job '{step}': run {seen[0][2]} ({seen[0][3]}), {short(commit)}"


def record_line(value, root):
    path = value.split(",")[0].strip()
    pattern = re.sub(r"<[^>]*>", "*", path)
    if not under_results(path):
        return "failed", f"record '{path}' is not under docs/results/"
    hits = sorted(glob.glob(os.path.join(root, pattern)))
    if hits:
        return "passed", "record " + os.path.relpath(hits[0], root)
    return "not run", f"record '{path}': no such file"


def ledger(spec_dir, reports, commit, root, github, notes=()):
    spec = os.path.join(spec_dir, "spec.md")
    if not os.path.isfile(spec):
        die(f"no spec.md in {spec_dir}")
    res = gather(reports, commit, root)
    res.notes[:0] = list(notes)
    quar = quarantine()
    gh_cache = {"off": not github}
    rows, bad = [], 0
    found_criteria = criteria(spec)
    if not found_criteria:
        res.notes.append("no acceptance criterion found: nothing here is proved")
        bad += 1
    for ac, text in found_criteria:
        found = tags(text)
        if not found:
            rows.append((ac, "not run", "no tag"))
            bad += 1
            continue
        machine, person, mac, pins = [], None, None, None
        for kind, value in found:
            first = value.split(",")[0].strip()
            if kind == "check":
                names, p = check_names(value)
                pins = pins or p
                machine += [check_line(n, res, quar) for n in names] or [("failed", "a check tag that names no test")]
            elif kind == "job":
                machine.append(job_line(value, commit, gh_cache))
            elif kind == "record":
                machine.append(record_line(value, root))
            elif kind == "needs a person":
                code = first.split(" ")[0]
                if code in CODES_PERSON:
                    person = code
                else:
                    machine.append(("failed", f"needs a person with '{first}', not a code P1 to P7"))
            elif kind == "needs his Mac":
                if first.split(" ")[0] == "M":
                    mac = "M"
                else:
                    machine.append(("failed", f"needs his Mac with '{first}', not M"))
        states = [s for s, _ in machine]
        evidence = "; ".join(e for _, e in machine)
        if "failed" in states:
            status = "failed"
            evidence = "; ".join(e for s, e in machine if s == "failed")
        elif "not run" in states:
            status = "not run"
            evidence = "; ".join(e for s, e in machine if s == "not run")
        elif mac:
            status = "needs his Mac"
            evidence = "M" + (f"; {evidence}" if evidence else "")
        elif person:
            status = "needs a person"
            evidence = person + (f"; {evidence}" if evidence else "")
        elif pins:
            status = f"pins #{pins}"
        else:
            status = "passed"
        if status in ("failed", "not run"):
            bad += 1
        rows.append((ac, status, evidence))
    print(f"Ledger of {os.path.relpath(spec_dir, root) if spec_dir.startswith(root) else spec_dir} on {short(commit)} ({commit})")
    for ac, status, ev in rows:
        print(f"{ac:<6} {status:<15} {ev}")
    counts = {}
    for _, s, _ in rows:
        key = "pins" if s.startswith("pins") else s
        counts[key] = counts.get(key, 0) + 1
    print("Total: " + ", ".join(f"{n} {k}" for k, n in counts.items()))
    for n in res.notes:
        print(f"note: {n}")
    return 1 if bad else 0


# ---------------------------------------------------------------- the owner's steps

def blocks(path):
    out, cur = [], None
    for line in open(path, encoding="utf-8"):
        m = re.match(r"^###\s+(.*?)\s*$", line)
        if m:
            cur = {"ac": m.group(1)}
            if not re.fullmatch(r"AC-\d+[a-z]?", m.group(1)):
                cur["bad"] = True  # printed under "not ready", never dropped
            out.append(cur)
            continue
        if line.startswith("#"):
            cur = None
            continue
        m = re.match(r"^(reason|machine|differs|minutes):\s*(.*?)\s*$", line)
        if m and cur is not None:
            cur[m.group(1)] = m.group(2)
    return out


def interpreter(script):
    """The shell a script asks for on its first line: bash for `#!/bin/bash` or `env bash`."""
    try:
        first = open(script, encoding="utf-8", errors="replace").readline()
    except OSError:
        return "sh"
    return "bash" if re.match(r"#!.*\bbash\b", first) else "sh"


def script_steps(ac, script, res, quar, build, root):
    """([steps], [texts]) that a P1 or P2 script prints with `--steps`, or why it is not ready.
    The script must have passed on the build, and its steps are read from the checkout only when
    that is the build, with nothing uncommitted: the words are those of the script that ran."""
    status, ev = check_line(script, res, quar)
    if status != "passed":
        return f"{ac}: its script '{script}' {status} on {short(build)} ({ev})"
    head = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if subprocess.run(["git", "-C", root, "status", "--porcelain"], capture_output=True, text=True).stdout.strip():
        head += "-dirty"
    if not same_commit(head, build):
        return (f"{ac}: the steps of '{script}' are read from the checkout, which is at "
                f"{short(head) or 'no commit'}, not {short(build)}: check out {short(build)}")
    # A record read through a merge commit ran the script as it is there: the checkout's words
    # count only when the script is the same in it.
    for m in sorted(res.merges):
        if subprocess.run(["git", "-C", root, "cat-file", "-e", m + "^{commit}"], capture_output=True).returncode:
            return (f"{ac}: '{script}' ran in the merge commit {short(m)}, which this checkout does not have: "
                    f"its steps cannot be read from the code that ran")
        if subprocess.run(["git", "-C", root, "diff", "--quiet", head, m, "--", script], capture_output=True).returncode:
            return f"{ac}: '{script}' at {short(build)} differs from the one that ran in the merge commit {short(m)}"
    path = os.path.join(root, script)
    proc = subprocess.run([interpreter(path), path, "--steps"], capture_output=True, text=True, cwd=root)
    if proc.returncode != 0:
        return f"{ac}: '{script} --steps' ended with exit {proc.returncode}"
    acts, texts = [], []
    for line in proc.stdout.splitlines():
        if not line.strip():
            continue
        m = re.fullmatch(r"(step|see):\s*(\S.*?)\s*", line)
        if not m:
            return f"{ac}: '{script} --steps' printed a line that is neither 'step: ...' nor 'see: ...': {line.strip()[:60]}"
        (acts if m.group(1) == "step" else texts).append(m.group(2))
    if not acts:
        return f"{ac}: '{script} --steps' printed no step"
    if not texts:
        return f"{ac}: '{script} --steps' printed no text to see"
    return acts, texts


def steps(spec_dir, reports, build, root, notes=()):
    path = os.path.join(spec_dir, "live-check.md")
    if not os.path.isfile(path):
        die(f"no live-check.md in {spec_dir}")
    res = gather(reports, build, root)
    other = None  # the same reports, read for any commit, to say where a missing test did run
    quar = quarantine()
    ready, not_ready = [], []
    found_blocks = blocks(path)
    if not found_blocks:
        # Prose steps the ledger cannot read are never taken for "nothing to do" (issue 764).
        not_ready.append(f"{os.path.relpath(path, root) if path.startswith(root) else path} holds no "
                         "'### AC-n' block: its steps, if any, cannot be read")
    for b in found_blocks:
        ac, reason, machine = b["ac"], b.get("reason", ""), b.get("machine", "")
        if b.get("bad"):
            not_ready.append(f"'### {ac}': a block's heading must be one criterion's id, such as AC-3 or AC-3a")
            continue
        if reason.split(" ")[0] not in CODES_PERSON | {"M"}:
            not_ready.append(f"{ac}: reason '{reason}' is not a code of spec 671 section 6")
            continue
        if not machine:
            not_ready.append(f"{ac}: names no test as its machine half")
            continue
        if machine.endswith(".sh"):
            # P1 and P2: the machine half is a shell script (design 10.3). It passed on the build
            # (every case, with the ledger's own crashed-script rule), and prints its own steps.
            got = script_steps(ac, machine, res, quar, build, root)
            if isinstance(got, str):
                not_ready.append(got)
                continue
            acts, texts = got
            try:
                minutes = max(1, int(b.get("minutes") or 1))
            except ValueError:
                minutes = 1
            ready.append((ac, reason, machine, acts, texts, b.get("differs", ""), minutes))
            continue
        found, _ = matches(machine, res)
        if len(found) > 1:
            not_ready.append(f"{ac}: '{machine}' matches {len(found)} tests on {short(build)}")
            continue
        if not found:
            if other is None:
                other = {}
                for runner in sorted(os.listdir(reports)) if os.path.isdir(reports) else []:
                    for p in glob.glob(os.path.join(reports, runner, "*.playwright.json")):
                        try:
                            c = str(json.load(open(p))["config"]["metadata"]["commit"])
                        except (ValueError, KeyError, TypeError, OSError):
                            continue
                        other.setdefault(c, []).append(p)
                    for c in folder_commits(os.path.join(reports, runner)) or [""]:
                        other.setdefault(c, []).append(runner)
            elsewhere = sorted({short(c) for c in other if c and not same_commit(c, build)})
            if "" in other:
                elsewhere.append("reports of no known commit")
            more = f" (reports exist for {', '.join(elsewhere)})" if elsewhere else ""
            not_ready.append(f"{ac}: its test '{machine}' did not run on {short(build)}{more}")
            continue
        status, ev = verdict(found[0], res, quar)
        if status != "passed":
            not_ready.append(f"{ac}: its test '{found[0]}' {status} on {short(build)} ({ev})")
            continue
        if found[0] in res.step_errors:
            not_ready.append(f"{ac}: its test '{found[0]}' passed but one of its steps recorded an error")
            continue
        acts, texts = res.steps.get(found[0], ([], []))
        if not acts:
            not_ready.append(f"{ac}: its test '{found[0]}' passed but records no step (step() in see.mjs)")
            continue
        if not texts:
            not_ready.append(f"{ac}: its test '{found[0]}' passed but records no text it saw (see)")
            continue
        try:
            minutes = max(1, int(b.get("minutes") or 1))
        except ValueError:
            minutes = 1
        ready.append((ac, reason, found[0], acts, texts, b.get("differs", ""), minutes))
    for n_ in notes:
        print(f"note: {n_}")
    total = sum(r[6] for r in ready)
    n = len(ready)
    print(f"Build {build}: {n} step{'s' if n != 1 else ''}, about {total} minute{'s' if total != 1 else ''}")
    for i, (ac, reason, test, acts, texts, differs, minutes) in enumerate(ready, 1):
        print()
        print(f"{i}. {ac} ({reason}), about {minutes} minute{'s' if minutes != 1 else ''}")
        for a in acts:
            print(f"   - {a}")
        print("   You should see: " + ", ".join(f'"{t}"' for t in texts))
        if differs:
            print(f"   How the real thing differs (the one line a person wrote): {differs}")
        print(f"   Machine half: {test}, passed on {short(build)}")
    print()
    print(f"Not ready, for the coordinator: {len(not_ready)}")
    for line in not_ready:
        print(f"- {line}")
    return 1 if not_ready else 0


# ---------------------------------------------------------------- the tag check (AC-21)

def check_tags(root):
    listed_path = os.path.join(root, NOT_CHECKED)
    if not os.path.isfile(listed_path):
        die(f"no {NOT_CHECKED}")
    listed = [l.strip() for l in open(listed_path, encoding="utf-8") if l.strip() and not l.startswith("#")]
    problems = []
    for name in listed:
        if not os.path.isfile(os.path.join(root, "specs", name, "spec.md")):
            problems.append(f"{NOT_CHECKED}: '{name}' is no spec folder with a spec.md")
    checked = 0
    for spec in sorted(glob.glob(os.path.join(root, "specs", "*", "spec.md"))):
        folder = os.path.basename(os.path.dirname(spec))
        if folder in listed:
            continue
        checked += 1
        found = criteria(spec)
        if not found and re.search(r"\bAC-\d+", open(spec, encoding="utf-8").read()):
            problems.append(f"specs/{folder}/spec.md: names AC-n but holds no criterion as a bullet '- **AC-n** ...'")
        for number, line in enumerate(open(spec, encoding="utf-8"), 1):
            if LOOKS_LIKE_AC_RE.match(line) and not AC_RE.match(line):
                problems.append(f"specs/{folder}/spec.md:{number}: a bullet that starts like a criterion but is not read as one")
        for ac, text in found:
            for p in tag_problems(text):
                problems.append(f"specs/{folder}/spec.md: {ac} {p}")
    for p in problems:
        print(p)
    print(f"{checked} spec(s) checked, {len(listed)} older one(s) not checked, {len(problems)} problem(s)")
    return 1 if problems else 0


# ---------------------------------------------------------------- recording a shell test

def record_shell(script, reports, runner, root):
    os.makedirs(os.path.join(reports, runner), exist_ok=True)
    commit = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if subprocess.run(["git", "-C", root, "status", "--porcelain"], capture_output=True, text=True).stdout.strip():
        commit += "-dirty"  # never read as the commit: what ran is not what was committed
    folder = os.path.join(reports, runner)
    commit_file = os.path.join(folder, "commit")
    others = [n for n in os.listdir(folder) if n not in ("commit", "run") and not n.endswith(".playwright.json")]
    if others and not os.path.isfile(commit_file):
        die(f"{folder} holds reports of no known commit; use a fresh reports folder")
    named = folder_commits(folder)
    if named and not same_commit(named[0], commit):
        # The first line is the commit the folder's reports ran on (in CI, written by --ci-folder).
        die(f"{commit_file} names another commit; use a fresh reports folder for {short(commit)}")
    if not named:
        with open(commit_file, "w") as f:
            f.write(commit + "\n")
    proc = subprocess.run([interpreter(script), script], capture_output=True, text=True)
    sys.stdout.write(proc.stdout)
    sys.stderr.write(proc.stderr)
    name = os.path.relpath(os.path.abspath(script), root)
    out = os.path.join(folder, name.replace("/", "__") + ".tap")
    with open(out, "w") as f:
        f.write(f"# {name}\n{proc.stdout}")
        if not proc.stdout.endswith("\n") and proc.stdout:
            f.write("\n")
        f.write(f"# exit {proc.returncode}\n")
    return proc.returncode


# ---------------------------------------------------------------- CI's reports (issue 764)

def from_ci(commit, root):
    """Downloads the report artifacts of the newest finished CI run of a commit; returns (folder,
    notes). Exits 1 when GitHub cannot be asked or has no finished run."""
    full = subprocess.run(["git", "-C", root, "rev-parse", "--verify", "--quiet", commit + "^{commit}"],
                          capture_output=True, text=True).stdout.strip()
    if not full:
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            die(f"--from-ci needs a commit this checkout knows, or its full 40 characters: '{commit}'")
        full = commit
    gh = shlex.split(os.environ.get("RIG_LEDGER_GH") or "gh")

    def ask(args):
        try:
            return subprocess.run(gh + args, capture_output=True, text=True, check=True).stdout
        except (OSError, subprocess.CalledProcessError) as e:
            err = (getattr(e, "stderr", "") or str(e)).strip().splitlines()
            print(f"rig-ledger: could not ask GitHub ({' '.join(args[:2])}): {err[0] if err else type(e).__name__}", file=sys.stderr)
            sys.exit(1)

    # The repository is named in every call, and only its own CI runs count: a fork's pull
    # request can run CI on the same commit, and another workflow can share its name.
    repo = ask(["repo", "view", "--json", "nameWithOwner", "-q", ".nameWithOwner"]).strip()
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo):
        print(f"rig-ledger: GitHub named no repository for this checkout ('{repo}')", file=sys.stderr)
        sys.exit(1)
    try:
        listed = json.loads(ask(["api", f"repos/{repo}/actions/workflows/ci.yml/runs?head_sha={full}&per_page=100"]) or "{}")
        runs = [r for r in listed.get("workflow_runs", [])
                if r.get("path") == ".github/workflows/ci.yml"
                and str((r.get("head_repository") or {}).get("full_name") or "").lower() == repo.lower()]
    except (ValueError, AttributeError):
        print("rig-ledger: GitHub's list of runs is not what was expected", file=sys.stderr)
        sys.exit(1)
    done = sorted((r for r in runs if r.get("status") == "completed"), key=lambda r: str(r.get("created_at")))
    if not done:
        print(f"rig-ledger: no finished CI run of {short(full)} ({len(runs)} not finished)", file=sys.stderr)
        sys.exit(1)
    run = done[-1]
    rid = str(run["id"])
    notes = [f"CI run {rid} ({run.get('event')}, attempt {run.get('run_attempt')}, {run.get('conclusion')}) "
             f"of {short(full)}, the newest finished of {len(runs)}"]
    if any(str(r.get("created_at")) > str(run.get("created_at")) for r in runs if r.get("status") != "completed"):
        notes.append("a newer CI run of this commit has not finished; its reports are not read")
    dest = os.path.join(root, "target", "rig-reports-ci", full)
    shutil.rmtree(dest, ignore_errors=True)
    os.makedirs(dest)
    listed = ask(["api", "--paginate", f"repos/{repo}/actions/runs/{rid}/artifacts",
                  "--jq", ".artifacts[] | {name, expired}"])
    got = []
    for line in listed.splitlines():
        try:
            a = json.loads(line)
        except ValueError:
            continue
        name = str(a.get("name") or "")
        if not name.startswith("rig-reports-"):
            continue
        runner = name[len("rig-reports-"):]
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", runner):
            notes.append(f"artifact '{name}' not read: its runner is not a plain name")
            continue
        if a.get("expired"):
            notes.append(f"artifact '{name}' has expired (kept 14 days): its tests are not run")
            continue
        ask(["run", "download", rid, "--repo", repo, "--name", name, "--dir", os.path.join(dest, runner)])
        got.append(runner)
    notes.append(f"reports of {len(got)} runner(s): {', '.join(got) or 'none'}")
    # A pull request's jobs ran on its merge commit, which a clone rarely has: page tests and
    # script steps are read at it, so it is fetched (GitHub serves it by its hash).
    merges = {c for r in got for c in folder_commits(os.path.join(dest, r))[:1]
              if re.fullmatch(r"[0-9a-f]{40}", c) and c != full}
    for m in sorted(merges):
        if subprocess.run(["git", "-C", root, "cat-file", "-e", m + "^{commit}"], capture_output=True).returncode == 0:
            continue
        if subprocess.run(["git", "-C", root, "fetch", "--quiet", "--no-tags", "origin", m],
                          capture_output=True).returncode:
            notes.append(f"the merge commit {short(m)} could not be fetched: page tests and script steps "
                         f"that ran on it are not read")
    return dest, notes


# ---------------------------------------------------------------- the call

def main():
    opts = {"reports": None, "root": REPO, "commit": None, "build": None, "runner": "local", "github": True,
            "from-ci": None}
    mode, target = "ledger", None
    it = iter(ARGS)
    for a in it:
        if a in ("--reports", "--root", "--commit", "--build", "--runner", "--from-ci"):
            try:
                opts[a[2:]] = next(it)
            except StopIteration:
                die(f"{a} needs a value")
        elif a == "--no-github":
            opts["github"] = False
        elif a in ("--steps", "--record-shell"):
            mode = a[2:]
            try:
                target = next(it)
            except StopIteration:
                die(f"{a} needs a path")
        elif a == "--check-tags":
            mode = "check-tags"
        elif a.startswith("-"):
            die(f"unknown option {a}")
        else:
            target = a
    root = os.path.abspath(opts["root"])
    reports = os.path.abspath(opts["reports"] or os.path.join(root, "target", "rig-reports"))
    if mode == "check-tags":
        return check_tags(root)
    if mode == "record-shell":
        return record_shell(target, reports, opts["runner"], root)
    if not target:
        die("name a spec folder, such as specs/671-test-rig")
    spec_dir = os.path.abspath(target)
    notes = []
    if opts["from-ci"]:
        if opts["reports"] or opts["commit"]:
            die("--from-ci reads CI's reports for its own commit: no --reports or --commit with it")
        if mode == "steps" and opts["build"] and not same_commit(opts["build"], opts["from-ci"]):
            die("--from-ci and --build name different commits")
        reports, notes = from_ci(opts["from-ci"], root)
        opts["commit"] = opts["build"] = os.path.basename(reports)
    if mode == "steps":
        if not opts["build"]:
            die("--steps needs --build <commit>: the commit of the build the owner will use")
        return steps(spec_dir, reports, opts["build"], root, notes)
    commit = opts["commit"] or subprocess.run(["git", "-C", root, "rev-parse", "HEAD"],
                                              capture_output=True, text=True).stdout.strip()
    if not commit:
        die("no commit: pass --commit <sha>")
    return ledger(spec_dir, reports, commit, root, opts["github"], notes)


sys.exit(main())
PY
