"""python3 -m unittest test_compare    No key, no network: a stand-in answers on this Mac."""
import json, os, re, subprocess, sys, tempfile, threading, time, unittest
from collections import Counter
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest import mock
import compare
pilot = compare.pilot
KEY, REAL = "sk-or-test-SECRET", compare.HERE


class Server:
    """Streams like OpenRouter. `script(model, n)` names a fault for the n-th request of a model."""

    def __init__(self, script=lambda m, n: None, cost=0.0001):
        self.seen, self.busy, self.overlap, self.n, me, lock = [], Counter(), False, Counter(), self, threading.Lock()

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a): pass

            def do_POST(self):
                b = json.loads(self.rfile.read(int(self.headers["content-length"]))); m = b["model"]
                with lock:
                    me.seen.append((self.path, dict(self.headers), b)); me.n[m] += 1; me.busy[m] += 1; me.overlap |= me.busy[m] > 1; step = script(m, me.n[m])
                try:
                    self.answer(b, m, step)
                finally:
                    with lock: me.busy[m] -= 1

            def answer(self, b, m, step):
                if step == "hold":  # OpenRouter's passing 402: too much on hold at once
                    raw = b'{"error": {"code": 402, "metadata": {"limit_source": "openrouter_in_flight_budget"}}}'
                    self.send_response(402); self.send_header("retry-after", "1"); self.send_header("content-length", str(len(raw))); self.end_headers(); self.wfile.write(raw); return
                if isinstance(step, int):
                    raw = json.dumps({"error": {"code": step, "message": "no " + KEY}}).encode()
                    self.send_response(step); self.send_header("content-length", str(len(raw))); self.end_headers(); self.wfile.write(raw); return
                self.send_response(200); self.send_header("content-type", "text/event-stream"); self.end_headers()
                user = b["messages"][1]["content"]; ids = re.findall(r'"id": "(\w+)"', user) if user.startswith("<facts>") else []
                i, l = (0, "") if user.startswith("<facts>") else next((i, l) for i, l in re.findall(r"^(\d+): (.*)$", user.split("<source")[1], re.M) if len(l.split()) > 6)
                a = {"names": [], "present": [], "facts": [{"text": "x", "kind": "other", "about": [], "critical": 1, "open": False, "sensitive": False, "line": int(i), "quote": " ".join(l.split()[:6]), "other_language": "", "replaces": []}]}
                if ids: a = {"ended": [{"id": ids[0], "by": ids[-1]}, {"id": ids[-1], "by": ids[0]}, {"id": "f99999", "by": ids[0]}]}  # only the first is possible
                text = {"garbage": "{ no", "form": '{"facts": []}'}.get(step, json.dumps(a))
                ev = lambda **k: self.wfile.write(b"data: " + json.dumps({"id": "gen-1", "provider": "Elsewhere" if step == "other" else compare.MODELS[m][1], **k}).encode() + b"\n\n")
                self.wfile.write(b": OPENROUTER PROCESSING\n\n")
                if step == "busy": ev(error={"code": 429, "message": "x"}, choices=[{"delta": {"content": ""}, "finish_reason": "error"}]); return
                ev(choices=[{"delta": {"content": "", "reasoning": "hm"}}]); time.sleep(.002)
                ev(choices=[{"delta": {"content": text[:5]}}])
                if step == "drop": self.wfile.flush(); return
                ev(choices=[{"delta": {"content": text[5:]}, "finish_reason": None}])
                if step == "error": ev(error={"code": 502, "message": "x"}, choices=[{"delta": {"content": ""}, "finish_reason": "error"}]); return
                usage = {"prompt_tokens": 1000, "completion_tokens": 500, "cost": cost, "completion_tokens_details": {"reasoning_tokens": 300}}
                if step == "nocost": del usage["cost"]
                ev(choices=[{"delta": {"content": ""}, "finish_reason": "length" if step == "length" else "stop"}], **({} if step == "nousage" else {"usage": usage}))
                self.wfile.write(b"data: [DONE]\n\n")
        self.s = ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=self.s.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.s.server_port}"


class Tests(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); self.out = Path(t.name)
        p = mock.patch.object(compare, "OUT", self.out); p.start(); self.addCleanup(p.stop)
        self.said = []

    def go(self, stages=None, **k):
        s = Server(**k); self.addCleanup(s.s.server_close); self.addCleanup(s.s.shutdown)
        with mock.patch.object(compare, "STAGES", stages or compare.STAGES):
            self.end = compare.run(KEY, s.url, self.said.append)
        return set(self.end.values()) == {"done"}, s

    def one(self, m="openai/gpt-6-luna", texts=("S01",), **k):
        return self.go([{m: [(1, list(texts))]}], **k)

    def rows(self): return [json.loads(l) for l in (self.out / "calls.jsonl").read_text().splitlines()]
    def spent(self): return compare.Ledger(self.out / "spend.jsonl").total()

    # ---- only the invented texts
    def test_the_private_folder_cannot_be_opened(self):
        home = tempfile.mkdtemp(); self.addCleanup(subprocess.run, ["rm", "-rf", home])  # this process may not open it either
        d = Path(home) / ".hyperme-private" / "kb-pilot"; (d / "sources").mkdir(parents=True); subprocess.run(["cp", str(compare.HERE / "texts" / "S01.txt"), str(d / "sources" / "m1.txt")], check=True); (Path(home) / "link").symlink_to(d)
        code = "import compare, os, sys\nfor f in (lambda: open(sys.argv[1] + '/sources/m1.txt'), lambda: os.listdir(sys.argv[1]), lambda: compare.pilot.load_sources(compare.Path(sys.argv[1])), lambda: open(sys.argv[2] + '/sources/m1.txt')):\n  try: got = f()\n  except PermissionError: got = []\n  print('OPENED' if got else 'no')"
        r = subprocess.run([sys.executable, "-c", code, str(d), home + "/link"], capture_output=True, text=True, cwd=compare.HERE)
        self.assertEqual(r.stdout.split(), ["no"] * 4, r.stderr)

    def test_a_changed_an_added_or_a_missing_text_sends_nothing(self):
        real = compare.HERE
        for change in (lambda d: (d / "S01.txt").write_text("Kind: mail"), lambda d: (d / "m1.txt").write_text("x"), lambda d: (d / "S01.txt").unlink()):
            with tempfile.TemporaryDirectory() as t:
                here = Path(t); (here / "texts").mkdir(); (here / "texts.sha256").write_bytes((real / "texts.sha256").read_bytes())
                for p in (real / "texts").iterdir(): (here / "texts" / p.name).write_bytes(p.read_bytes())
                change(here / "texts")
                with mock.patch.object(compare, "HERE", here), self.assertRaises(pilot.Stop):
                    self.one()

    # ---- OpenRouter is only for open models
    def test_a_closed_model_never_goes_through_openrouter(self):
        with mock.patch.object(compare.http.client, "HTTPSConnection", side_effect=AssertionError("connected")), mock.patch.object(compare.getpass, "getpass", side_effect=AssertionError("asked for the key")):
            for m in ("anthropic/claude-sonnet-5.6", "anthropic/claude-haiku-5.5", "openai/gpt-6-luna", "openai/gpt-6-sol", "google/gemini-3.8-flash", "a-new/model"):
                with mock.patch.object(compare, "STAGES", [{m: [(1, ["S01"])]}]), self.assertRaisesRegex(pilot.Stop, m):
                    compare.run(KEY)
                with self.assertRaisesRegex(pilot.Stop, m):
                    compare.Remote(KEY, None, m, 1, "S01").send(b"{}")
            for what in ("ready", "run"):
                self.assertEqual(compare.main([what]), 1)
        self.assertFalse((self.out / "spend.jsonl").exists())
        compare.only_open(["mistralai/mistral-5-flash", "qwen/qwen4-35b-a3b", "deepseek/deepseek-v4.1-flash-1214", "openai/gpt-oss-120b"])

    # ---- the request
    def test_one_provider_the_same_prompt_and_form_and_nothing_about_us(self):
        _, s = self.go()
        self.assertFalse(s.overlap, "one request at a time for each model")
        self.assertEqual({m for m in s.n}, set(compare.MODELS))
        for path, head, b in s.seen:
            tag, *_, effort, zdr = compare.MODELS[b["model"]]
            self.assertEqual((path, b["provider"], b["reasoning"]), ("/api/v1/chat/completions", {"order": [tag], "allow_fallbacks": False, "require_parameters": True, "max_price": {"prompt": round(compare.MODELS[b["model"]][2] * 1.02, 6), "completion": round(compare.MODELS[b["model"]][3] * 1.02, 6)}, **({"zdr": True} if zdr else {})}, {"effort": b["reasoning"]["effort"]}))
            if b["messages"][0]["content"] == compare.CHANGES_PROMPT: continue
            self.assertEqual((b["messages"][0]["content"], b["response_format"]["json_schema"]["schema"], b["response_format"]["json_schema"]["strict"]), (pilot.FACTS_PROMPT, json.loads(json.dumps(pilot.FACTS_SCHEMA)), True))
            self.assertEqual({k.lower() for k in head}, {"host", "accept-encoding", "content-length", "content-type", "authorization"})
        a_run = len(compare.plan()); long = sum(t in compare.LONG for t, _ in compare.plan())
        self.assertEqual(s.n, {**{m: 3 * a_run for m in compare.CHEAP + [compare.GEMINI]}, compare.SONNET: long, **{m: 3 * a_run + 2 * len(compare.LONG) + 2 * long * (m in compare.LEVELS) for m in compare.CHEAP}})
        self.assertEqual({(b["model"], b["reasoning"]["effort"]) for *_, b in s.seen}, {(m, v[4]) for m, v in compare.MODELS.items()} | {(m, e) for m in compare.LEVELS for e in ("high", "max")})

    def test_the_two_set_ups_for_whole_meetings(self):
        m = "openai/gpt-6-luna"; ok, s = self.go([{m: [(1, ["L1"]), ("changes", ["L1"]), ("whole", ["L1"])]}]); self.assertTrue(ok)
        book = lambda run: json.loads((self.out / "runs/openai_gpt-6-luna" / run / "L1/book.json").read_text())
        first, changed = [f["id"] for f in book("1")["facts"]], book("changes")
        self.assertEqual(([f["id"] for f in changed["facts"]], changed["ended"]), (first[1:], first[:1]), "only a later fact ends an earlier one")
        *parts, changes, whole = [b for *_, b in s.seen]
        lines = lambda b: re.findall(r"^\d+: ", b["messages"][1]["content"].split("<source")[1], re.M)
        self.assertGreater(len(parts), 1); self.assertEqual(lines(whole), [l for b in parts for l in lines(b)])
        self.assertNotIn("<source", changes["messages"][1]["content"]); self.assertEqual((parts[0]["max_tokens"] * 3), whole["max_tokens"])

    def test_another_provider_stops_that_model_only(self):
        ok, s = self.go([{"openai/gpt-6-luna": [(1, ["S01", "S02"])], "qwen/qwen4-35b-a3b": [(1, ["S01", "S02"])]}], script=lambda m, n: "other" if "luna" in m else None)
        self.assertFalse(ok); self.assertEqual(s.n, {"openai/gpt-6-luna": 1, "qwen/qwen4-35b-a3b": 2})

    # ---- the money
    def test_counts_what_the_answer_says_it_cost(self):
        self.one(cost=0.015); self.assertAlmostEqual(self.spent(), 0.015)

    def test_without_a_cost_it_counts_the_tokens_and_without_tokens_the_worst(self):
        self.one(script=lambda m, n: "nocost"); self.assertAlmostEqual(self.spent(), (1000 * .10 + 500 * .50) / 1e6)
        self.one(texts=("S02",), script=lambda m, n: "nousage"); self.assertGreater(self.spent(), compare.MAX_TOKENS * .5 / 1e6)

    def test_an_answer_said_to_be_free_is_counted_at_its_price(self):
        self.one(cost=0); self.assertAlmostEqual(self.spent(), (1000 * .10 + 500 * .50) / 1e6)

    def test_never_passes_the_limit_whatever_the_server_does(self):
        for fault in (None, "drop", "nousage", "garbage"):
            with self.subTest(fault), tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)), mock.patch.object(compare, "LIMIT_USD", 0.6):
                ok, s = self.go(script=lambda m, n: fault, cost=0.009)
                self.assertFalse(ok); self.assertIn("limit", self.end.values()); self.assertLessEqual(compare.Ledger(Path(t) / "spend.jsonl").total(), 0.6)

    def test_a_request_dearer_than_its_price_stops_that_model(self):
        ok, s = self.one(texts=("S01", "S02"), cost=0.5); self.assertEqual((ok, sum(s.n.values())), (False, 1)); self.assertAlmostEqual(self.spent(), 0.5)

    def test_a_refused_request_costs_nothing(self):
        for status, times in ((401, 1), (402, 1), (404, 1), (400, 1), (429, 8), (503, 8)):  # the last two: 4 tries, and 4 more at the end
            with self.subTest(status), tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)), mock.patch.object(compare, "MAX_WAITS", 4):
                ok, s = self.one(script=lambda m, n: status)
                self.assertEqual((ok, sum(s.n.values())), (False, times)); self.assertAlmostEqual(compare.Ledger(Path(t) / "spend.jsonl").total(), 0)

    # ---- going on, faults, times
    def test_goes_on_where_it_stopped_and_pays_nothing_twice(self):
        ok, s = self.one(texts=("S01", "S02", "S03"), script=lambda m, n: 401 if n == 2 else None); self.assertFalse(ok)
        ok, s = self.one(texts=("S01", "S02", "S03")); self.assertTrue(ok); self.assertEqual(sum(s.n.values()), 2)
        ok, s = self.one(texts=("S01", "S02", "S03")); self.assertEqual((ok, sum(s.n.values())), (True, 0))

    def test_an_unusable_answer_is_tried_once_more_counted_and_not_paid_again(self):
        for fault, how in (("garbage", "not JSON"), ("form", "wrong form"), ("length", "too long")):
            with self.subTest(fault), tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)):
                ok, s = self.one(script=lambda m, n: fault)
                self.assertEqual([json.loads(l)["how"] for l in (Path(t) / "calls.jsonl").read_text().splitlines()], [how] * 2)
                self.assertEqual(json.loads((Path(t) / "runs/openai_gpt-6-luna/1/S01/book.json").read_text())["lost_parts"], 1)
                ok, s = self.one(); self.assertEqual(sum(s.n.values()), 0)

    def test_a_busy_service_is_waited_for_and_never_kept_as_a_bad_answer(self):
        for fault in ("busy", "hold", "error", "drop", 429, 502, 503):
            with self.subTest(fault), tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)), mock.patch.object(compare, "MAX_WAITS", 4):
                ok, s = self.one(script=lambda m, n: fault if n < 3 else None)
                self.assertEqual((ok, sum(s.n.values())), (True, 3))
                self.assertEqual(json.loads((Path(t) / "runs/openai_gpt-6-luna/1/S01/book.json").read_text())["lost_parts"], 0)
            with self.subTest(fault, always=True), tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)), mock.patch.object(compare, "MAX_WAITS", 4):
                self.one(script=lambda m, n: fault)
                self.assertEqual(set(self.end.values()), {"later"}); self.assertEqual(list(Path(t).glob("runs/*/*/*/0*.json")), [])
                if fault in ("busy", "hold"): self.assertAlmostEqual(compare.Ledger(Path(t) / "spend.jsonl").total(), 0)
                ok, s = self.one(); self.assertTrue(ok)

    def test_a_model_that_was_busy_gets_all_its_stages_at_the_end(self):
        m = "openai/gpt-6-luna"
        with mock.patch.object(compare, "MAX_WAITS", 4):
            ok, s = self.go([{m: [(1, ["S01"])]}, {m: [(2, ["S01"])]}], script=lambda m, n: 503 if n <= 4 else None)
        self.assertTrue(ok); self.assertEqual(len(list(self.out.glob("runs/*/*/S01/book.json"))), 2)

    def test_the_second_pass_stops_at_a_stage_that_is_still_busy(self):
        m = "openai/gpt-6-luna"
        for stages, bad in (([{m: [(1, ["L1"])]}, {m: [("changes", ["L1"])]}], 99), ([{m: [(1, ["S01"])]}, {m: [(2, ["S01"])]}], 8)):
            with self.subTest(bad), tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)), mock.patch.object(compare, "MAX_WAITS", 4):
                self.go(stages, script=lambda m, n: 503 if n <= bad else None); self.assertEqual(self.end, {m: "later"})
                ok, _ = self.go(stages); self.assertTrue(ok)
        with tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)), mock.patch.object(compare, "MAX_WAITS", 4):  # busy in the last stage only
            ok, _ = self.go([{m: [(1, ["S01"])]}, {m: [(2, ["S01"])]}], script=lambda m, n: 503 if 2 <= n <= 5 else None); self.assertTrue(ok)

    def test_the_last_run_of_the_dear_one_is_whole_or_not_at_all(self):
        last = compare.STAGES[-1]; self.assertEqual(last, {compare.GEMINI: [(3, compare.LONG + compare.SHORT)]})
        for spent, n in ((4.3, 0), (4.1, len(compare.plan()))):
            with tempfile.TemporaryDirectory() as t, mock.patch.object(compare, "OUT", Path(t)):
                compare.Ledger(Path(t) / "spend.jsonl").add(spent, "before"); ok, s = self.go([last]); self.assertEqual(sum(s.n.values()), n)

    def test_a_third_run_that_was_begun_is_finished_though_little_is_left(self):
        last, n28 = compare.STAGES[-1], len(compare.plan())
        with mock.patch.object(compare, "MAX_WAITS", 4):
            compare.Ledger(self.out / "spend.jsonl").add(4.1, "before")
            ok, s = self.go([last], cost=0.02, script=lambda m, n: 503 if 20 < n <= 24 else None)  # busy half-way, with USD 0.5 left by then
        self.assertTrue(ok); self.assertEqual(len(list(self.out.glob("runs/*/3/*/book.json"))), 28); self.assertEqual(sum(s.n.values()), n28 + 4); self.assertLessEqual(self.spent(), 5)
        ok, s = self.go([last]); self.assertEqual((ok, sum(s.n.values())), (True, 0))

    def test_a_dear_model_gives_up_sooner_when_failures_may_cost(self):
        _, s = self.one("anthropic/claude-sonnet-5.6", texts=("L1",), script=lambda m, n: 502)
        self.assertLess(sum(s.n.values()), 20); self.assertLess(self.spent(), 0.3); self.assertEqual(set(self.end.values()), {"later"})

    def test_a_stray_file_in_the_output_folder_is_not_sent(self):
        d = self.out / "invented" / "S01" / "sources"; d.mkdir(parents=True); (d / "zz.txt").write_text("Kind: mail\nTitle: STRAY\n\nSTRAY text")
        _, s = self.one(); self.assertNotIn("STRAY", json.dumps([b for *_, b in s.seen]))

    def test_a_changed_price_or_provider_stops_it_before_the_key(self):
        def listed(factor=1.0, name=None, tag=None):
            return lambda m: {"data": {"endpoints": [{"tag": tag or compare.MODELS[m][0], "provider_name": name or compare.MODELS[m][1], "pricing": {"prompt": str(compare.MODELS[m][2] * factor / 1e6), "completion": str(compare.MODELS[m][3] / 1e6)}}]}}
        compare.prices(listed()); compare.prices(listed(.5))
        def none(m): raise OSError
        for bad in (listed(2), listed(name="Elsewhere"), listed(tag="x"), lambda m: {}, none):
            with self.assertRaises(pilot.Stop): compare.prices(bad)

    def test_times_are_kept_in_order(self):
        self.one(); r = self.rows()[0]
        self.assertTrue(0 < r["first_any"] < r["first"] <= r["total"]); self.assertEqual((r["thinking"], r["provider"]), (300, "OpenAI"))

    def test_the_key_is_written_nowhere(self):
        self.one(); self.one(texts=("S02",), script=lambda m, n: 400)
        for p in self.out.rglob("*"):
            if p.is_file(): self.assertNotIn(KEY, p.read_text(), p.name)
        self.assertNotIn(KEY, " ".join(self.said))

    def shell(self, *words, ready=0):
        """Runs run.sh with stand-ins for every program it calls. Nothing real is asked for a key."""
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); d = Path(t.name)
        for name, body in (("security", f"touch {d}/asked"), ("caffeinate", "true"), ("python3", f'echo "$@" >> {d}/args; [ "$2" = ready ] && exit {ready}; exit 0')):
            (d / name).write_text("#!/bin/bash\n" + body + "\n"); (d / name).chmod(0o755)
        subprocess.run(["/bin/bash", str(REAL / "run.sh"), *words], capture_output=True, cwd=t.name, env={"PATH": f"{d}:{os.environ['PATH']}", "HOME": t.name})
        self.assertFalse((d / "asked").exists(), "the keychain is never read")
        return (d / "args").read_text().splitlines() if (d / "args").exists() else []

    def test_run_sh_checks_first_and_never_reads_the_keychain(self):
        self.assertEqual(self.shell(), ["compare.py ready", "compare.py run"]); self.assertEqual(self.shell(ready=1), ["compare.py ready"])
        self.assertNotIn("find-generic-password", "".join((REAL / f).read_text() for f in ("run.sh", "compare.py", "second.py")))

    def test_the_key_is_asked_for_and_only_in_a_terminal(self):
        for tty, typed, sent in ((True, "sk-or-b\n", True), (True, "gsk-x", False), (False, "sk-or-b", False)):
            with self.subTest(tty=tty, typed=typed), mock.patch.object(sys, "stdin", mock.Mock(isatty=lambda: tty)), mock.patch.object(compare.getpass, "getpass", return_value=typed) as ask, mock.patch.object(compare, "report"), mock.patch.object(compare, "run", return_value={"m": "done"}) as run, mock.patch("builtins.print"), mock.patch.object(compare, "MODELS", {"mistralai/mistral-5-flash": ()}):
                self.assertEqual(compare.main(["run"]), 0 if sent else 1); self.assertEqual(ask.call_count, int(tty)); self.assertEqual([c.args for c in run.call_args_list], [("sk-or-b",)] if sent else [])

    def test_the_report_and_the_check_run(self):
        from contextlib import redirect_stdout; from io import StringIO
        self.go(); o = StringIO()
        with redirect_stdout(o): compare.report(); compare.check()
        self.assertEqual(o.getvalue().count("| {'1':"), 7); self.assertEqual(o.getvalue().count("| whole | 4 | 0 | 4 |"), 5)


if __name__ == "__main__":
    unittest.main()
