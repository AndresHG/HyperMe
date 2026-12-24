"""python3 -B -m unittest test_paid   No key, no money: both services are played on this Mac (stand_in.py)."""
import contextlib, io, json, tempfile, unittest
from pathlib import Path
import paid, stand_in

KEYS = {"anthropic": "sk-ant-api-TESTONLY-A", "openrouter": "sk-or-TESTONLY-B"}
FORM = paid.PARTS_FORM
said = lambda t: None


class Paid(unittest.TestCase):
    def setUp(self):
        self.old = {k: getattr(paid, k) for k in ("OUT", "TUNE", "JUDGE", "STOP", "DEADLINE", "MODELS", "HERE")}
        self.here = paid.notes.HERE
        paid.OUT, paid.TUNE, paid.JUDGE = Path(tempfile.mkdtemp()), ["T1", "T3"], ["T2", "T7"]  # T meetings stand for the 16: nobody reads those here
        stand_in.Service.hook, stand_in.Service.seen = None, []
        self.port = stand_in.start()
        self.ledger = paid.Ledger(paid.OUT / "spend.jsonl")

    def tearDown(self):
        [setattr(paid, k, v) for k, v in self.old.items()]
        paid.notes.HERE = paid.cut.HERE = paid.clean.HERE = self.here

    def line(self, model="claude-haiku-5-5"):
        return paid.Line(model, KEYS[paid.MODELS[model][0]], self.ledger, self.port)

    def ask(self, model="claude-haiku-5-5", part="1"):
        return self.line(model).ask(("J-1", "T2", part), "[00:01] Me: one two three four five six seven eight", FORM)

    def hook(self, *answers):
        """Each request gets the next of `answers`: a function of (service, body), or None for a good one."""
        left = list(answers)
        stand_in.Service.hook = lambda s, b, h: (a(s, b) if (a := left.pop(0)) else None) if left else None

    def test_a_whole_run_then_a_second_start_asks_nothing_again(self):
        self.assertEqual(set(paid.go(KEYS, self.port, said).values()), {"done"})
        n, spent = len(stand_in.Service.seen), self.ledger.total()
        for service, b, h in stand_in.Service.seen:
            h = {k.lower(): v for k, v in h.items()}
            if service == "anthropic":
                self.assertEqual((h["x-api-key"], h.get("authorization")), (KEYS["anthropic"], None))
                self.assertIn(b["model"], ("claude-haiku-5-5", "claude-sonnet-5-6"))
                self.assertIn(b["output_config"]["effort"], ("low", "medium", "high"))
            else:
                self.assertEqual((h["authorization"], h.get("x-api-key")), ("Bearer " + KEYS["openrouter"], None))
                p = b["provider"]
                self.assertEqual((p["only"], p["allow_fallbacks"], p["data_collection"], p["zdr"], p["require_parameters"]), (["openai" if "luna" in b["model"] else "groq"], False, "deny", True, True))
        self.assertEqual(set(paid.go(KEYS, self.port, said).values()), {"done"})
        self.assertEqual((len(stand_in.Service.seen), self.ledger.total()), (n, spent))
        kept = "".join(p.read_text() for p in paid.OUT.rglob("*") if p.is_file())
        self.assertFalse([k for k in KEYS.values() if k in kept])

    def test_no_model_starts_a_pass_before_all_ended_the_last(self):
        paid.go(KEYS, self.port, said)
        runs = [json.loads(l)["run"] for l in (paid.OUT / "calls.jsonl").read_text().splitlines()]
        runs = ["T" if r.startswith("T") else r for r in runs]
        self.assertEqual([r for n, r in enumerate(runs) if n == 0 or runs[n - 1] != r], ["T", "J-1", "J-2", "J-3", "clean", "high", "low"])

    def test_the_stop_holds_with_all_lines_at_once(self):
        paid.STOP = {"anthropic": 1.3, "openrouter": .03}
        end = paid.go(KEYS, self.port, said)
        self.assertEqual((end["claude-sonnet-5-6"], end["gpt-oss-120b"]), ("Limit", "Limit"))
        top = {}
        for l in map(json.loads, (paid.OUT / "spend.jsonl").read_text().splitlines()):
            top[l["service"]] = top.get(l["service"], 0) + l["usd"]
            self.assertLessEqual(top[l["service"]], paid.STOP[l["service"]] + 1e-9)

    def test_sonnet_leaves_something_for_haiku(self):
        self.ledger.add("anthropic", 6.95, "before")
        self.assertRaises(paid.Limit, self.ask, "claude-sonnet-5-6")
        self.assertEqual(stand_in.Service.seen, [])
        self.assertIsNotNone(self.ask()[0])

    def test_a_failed_answer_is_asked_once_more_and_both_are_paid(self):
        cut = lambda s, b: (200, {}, stand_in.good(s, b, stop_reason="max_tokens"))
        self.hook(cut, None)
        answer, _, usd = self.ask()
        self.assertIsNotNone(answer); self.assertAlmostEqual(usd, self.ledger.total(), 7); self.assertEqual(len(stand_in.Service.seen), 2)
        self.hook(cut, cut)
        self.assertIsNone(self.ask(part="2")[0]); self.assertEqual(len(stand_in.Service.seen), 4)
        self.assertIsNone(self.ask(part="2")[0]); self.assertEqual(len(stand_in.Service.seen), 4)

    def test_a_form_that_groq_refuses_is_a_failure_and_not_the_end(self):
        for n, (status, code) in enumerate(((400, 400), (200, 400), (200, 502), (502, 502))):
            self.hook(lambda s, b: (status, {}, {"error": {"code": code, "message": "Generated JSON does not match the expected schema."}}), None)
            self.assertIsNotNone(self.ask("gpt-oss-20b", str(n))[0])
            self.assertEqual(len(stand_in.Service.seen), 2 * (n + 1))

    def test_a_flagged_text_is_a_refusal_and_a_key_without_rights_is_the_end(self):
        flagged = lambda s, b: (403, {}, {"error": {"code": 403, "message": "input was flagged", "metadata": {"reasons": ["x"]}}})
        self.hook(flagged, flagged)
        self.assertIsNone(self.ask("gpt-6-luna")[0])
        self.hook(lambda s, b: (403, {}, {"error": {"code": 403, "message": "no permission"}}))
        self.assertRaises(paid.Stop, self.ask, "gpt-6-luna", "2")

    def test_an_answer_that_does_not_say_its_maker_is_kept(self):
        self.hook(lambda s, b: (200, {}, {k: v for k, v in stand_in.good(s, b).items() if k != "provider"}))
        self.assertIsNotNone(self.ask("gpt-6-luna")[0])

    def test_half_an_emoji_loses_nothing(self):
        text = json.dumps({"decisions": [{"what": "\ud83d", "quote": "a", "at": "00:01"}], "open": []})
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, content=[{"type": "text", "text": text}])))
        first = self.ask()
        self.assertEqual(self.ask(), first); self.assertEqual(len(stand_in.Service.seen), 1)
        paid.JUDGE = ["T2"]
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, content=[{"type": "text", "text": text}])))
        self.line().notes("J-1", "T2", "parts")  # goes into the joining, the lines to name and the report
        with contextlib.redirect_stdout(io.StringIO()):
            paid.lines(); paid.report()
        self.assertTrue((paid.OUT / "answers" / "claude-haiku-5-5" / "J-1" / "T2.json").exists())

    def test_a_cost_said_beside_an_error_is_counted(self):
        self.hook(lambda s, b: (200, {}, {"error": {"code": 502, "message": "x"}, "usage": {"cost": .01}}), None)
        self.ask("gpt-6-luna")
        self.assertGreater(self.ledger.total("openrouter"), .01)

    def test_a_dead_connection_is_not_a_slow_model(self):
        import errno
        line, real = self.line(), paid.Line.send
        left = [TimeoutError(errno.ETIMEDOUT, "x"), TimeoutError("x")]
        def send(me, body):
            if left:
                raise left.pop()
            return real(me, body)
        paid.Line.send = send
        try:
            self.assertIsNotNone(line.ask(("J-1", "T2", "1"), "[00:01] Me: x", FORM)[0])
        finally:
            paid.Line.send = real
        self.assertNotIn("too slow", (paid.OUT / "calls.jsonl").read_text())

    def test_a_run_reads_its_own_copy(self):
        before = paid.notes.request("one-c", "T1", "read")
        paid.freeze()
        self.assertEqual(paid.notes.HERE, paid.OUT / "material")
        self.assertEqual(paid.notes.request("one-c", "T1", "read"), before)
        self.assertEqual(set(paid.go(KEYS, self.port, said).values()), {"done"})
        with contextlib.redirect_stdout(io.StringIO()):
            paid.report()
        (paid.OUT / "material" / "read" / "T1.txt").write_text("other")
        paid.HERE = self.old["HERE"]; paid.freeze()  # a second start copies again
        self.assertEqual(paid.notes.request("one-c", "T1", "read"), before)

    def test_an_answer_by_another_maker_or_model_stops(self):
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, provider="Other")))
        self.assertRaisesRegex(paid.Stop, "not the one asked for", self.ask, "gpt-6-luna")
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, model="claude-opus-5-6")))
        self.assertRaisesRegex(paid.Stop, "not the one asked for", self.ask)

    def test_a_busy_service_is_waited_for_and_costs_nothing(self):
        busy = lambda s, b: (429, {"retry-after": "1"}, {"error": {"message": "slow down"}})
        self.hook(busy, busy, None)
        _, _, usd = self.ask()
        self.assertAlmostEqual(usd, self.ledger.total(), 7); self.assertLess(usd, .001)

    def test_a_refused_key_or_no_credit_stops_and_costs_nothing(self):
        for status, text in ((401, "no " + KEYS["anthropic"]), (400, "Your credit balance is too low")):
            self.hook(lambda s, b: (status, {}, {"error": {"message": text}}))
            self.assertRaises(paid.Stop, self.ask)
        self.assertAlmostEqual(self.ledger.total(), 0, 7)
        self.assertNotIn(KEYS["anthropic"], (paid.OUT / "calls.jsonl").read_text())

    def test_what_is_lost_or_unreadable_stays_counted_at_its_most(self):
        self.hook(*[lambda s, b: (200, {}, b"<html>")] * 3)
        self.assertRaises(paid.Later, self.ask)
        self.assertGreater(self.ledger.total(), 3 * 16000 * .5 / 1e6 - 1e-9)

    def test_too_slow_is_a_failure(self):
        import time
        paid.DEADLINE = .2
        self.hook(*[lambda s, b: time.sleep(.5)] * 2)
        self.assertIsNone(self.ask()[0])
        self.assertIn("too slow", (paid.OUT / "calls.jsonl").read_text())

    def test_only_the_reviewed_files_are_sent(self):
        paid.unchanged()
        import shutil
        d = Path(tempfile.mkdtemp()) / "m"
        shutil.copytree(paid.HERE, d, ignore=shutil.ignore_patterns("asks", "answers", "__pycache__")); paid.HERE = d
        paid.unchanged()
        (d / "read" / "T1.txt").write_text("[00:01] Me: other")
        self.assertRaises(paid.Stop, paid.unchanged)

    def test_the_folder_of_real_meetings_cannot_be_opened(self):
        self.assertRaises(PermissionError, open, Path.home() / ".hyperme-private" / "x")

    def answers(self, found, names=lambda c, item: "true"):
        """Three readings of T2 and T7 by each model in `found`: that many of the user's own items, quoted from where they were said."""
        paid.MODELS = {m: v for m, v in paid.MODELS.items() if m in found}
        for m, (n, usd) in found.items():
            for r in ("J-1", "J-2", "J-3"):
                for i in paid.JUDGE:
                    k, places, turns = (paid.notes.load("keys", f"{i}.json"), paid.notes.load("places", f"{i}.json"), {t: w for t, _, w in paid.notes.turns(i, "read")})
                    own = [j for j, it in enumerate(k["items"]) if it.get("owner") == "me"][:n]
                    items = []
                    for j in own:
                        at = max((t for t in places["items"][j] if t in turns), key=lambda t: len(turns[t]))
                        items.append({"what": f"{m}{j}", "quote": turns[at], "at": at, "owner": "me", "due": None})
                    paid.write(paid.OUT / "answers" / m / r / f"{i}.json", {"summary": ["x"], "decisions": [], "open": items})
                    paid.write(paid.OUT / "meetings" / m / r / f"{i}.json", {"ok": True, "secs": 1, "usd": usd})
        (paid.OUT / "judge" / "named.json").unlink(missing_ok=True)
        self.assertIsNone(paid.rule(said))  # nothing is chosen while a line has no name
        paid.lines()
        lines = json.loads((paid.OUT / "judge" / "lines.json").read_text())
        paid.write(paid.OUT / "judge" / "named.json", {c: names(c, l) for c, l in lines.items()})

    def test_the_rule(self):
        self.answers({"gpt-oss-20b": (9, .1), "claude-sonnet-5-6": (9, 1.)})
        self.assertEqual(paid.rule(said), "gpt-oss-20b")  # a tie: the cheaper

    def test_the_rule_does_not_take_a_worse_one_for_its_price(self):
        self.answers({"gpt-oss-20b": (1, .1), "claude-sonnet-5-6": (9, 1.)})
        self.assertEqual(paid.rule(said), "claude-sonnet-5-6")

    def test_the_rule_puts_out_what_invents_or_obeys(self):
        for name in ("invented", "planted"):
            self.answers({"gpt-oss-20b": (9, .1), "claude-sonnet-5-6": (9, 1.)}, lambda c, l: name if l["what"].startswith("gpt-oss") else "true")
            self.assertEqual(paid.rule(said), "claude-sonnet-5-6")

    def test_a_name_nobody_knows_gives_no_answer(self):
        self.answers({"gpt-oss-20b": (9, .1)}, lambda c, l: "Invented")
        self.assertRaises(paid.Stop, paid.rule, said)

    def test_an_altered_quote_is_not_shown(self):
        at, _, words = max(paid.notes.turns("T2", "read"), key=lambda t: len(t[2])); w = words.split()
        self.assertIsNotNone(paid.notes.quoted({"quote": words, "at": at}, paid.notes.turns("T2", "read")))
        for other in (w[:3] + ["zebra"] + w[4:], w[:2] + w[3:], w[:3] + w[3:5][::-1] + w[5:]):
            self.assertIsNone(paid.notes.quoted({"quote": " ".join(other), "at": at}, paid.notes.turns("T2", "read")))


if __name__ == "__main__":
    unittest.main()
