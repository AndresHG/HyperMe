"""python3 -B -m unittest test_paid   No key, no money: the services are played on this Mac (stand_in.py)."""
import contextlib, io, json, tempfile, unittest
from pathlib import Path
import paid, stand_in

KEYS = {"anthropic": "sk-ant-api-TESTONLY-A", "openrouter": "sk-or-TESTONLY-B", "openai": "sk-TESTONLY-C"}
FORM = paid.PARTS_FORM
said = lambda t: None


class Paid(unittest.TestCase):
    def setUp(self):
        self.old = {k: getattr(paid, k) for k in ("OUT", "MEASURE", "JUDGE", "OLD", "STOP", "SPARE", "MARGIN", "LEFT_FOR_HAIKU", "DEADLINE", "MODELS", "HERE", "forecast")}
        self.here = paid.notes.HERE
        paid.OUT, paid.MEASURE, paid.JUDGE = Path(tempfile.mkdtemp()), ["T1"], ["T2", "T3", "T5", "T6", "T7"]  # five blocks of one; T meetings stand for the 40: nobody reads those here
        stand_in.Service.hook, stand_in.Service.seen = None, []
        self.port = stand_in.start()
        self.ledger = paid.Ledger(paid.OUT / "spend.jsonl")

    def tearDown(self):
        [setattr(paid, k, v) for k, v in self.old.items()]
        paid.notes.HERE = paid.cut.HERE = self.here

    def line(self, model="claude-haiku-5-5"):
        return paid.Line(model, KEYS[paid.MODELS[model][0]], self.ledger, self.port)

    def ask(self, model="claude-haiku-5-5", part="1"):
        return self.line(model).ask(("J", "T2", part), "[00:01] Me: one two three four five six seven eight", FORM)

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
                self.assertEqual(b["output_config"]["effort"], "medium")
            elif service == "openai":
                self.assertEqual((h["authorization"], h.get("x-api-key"), b["model"]), ("Bearer " + KEYS["openai"], None, "gpt-6-luna"))
                self.assertEqual((b["reasoning_effort"], b["store"], b["service_tier"], b["prompt_cache_options"]), ("medium", False, "default", {"mode": "explicit"}))
                self.assertNotIn("max_tokens", b)
            else:
                self.assertEqual((h["authorization"], h.get("x-api-key")), ("Bearer " + KEYS["openrouter"], None))
                self.assertTrue(b["model"].startswith("openai/gpt-oss-"))
                self.assertEqual(b["reasoning"], {"effort": "medium"})
                p = b["provider"]
                self.assertEqual((p["only"], p["allow_fallbacks"], p["data_collection"], p["zdr"], p["require_parameters"]), (["groq"], False, "deny", True, True))
        self.assertEqual(set(paid.go(KEYS, self.port, said).values()), {"done"})
        self.assertEqual((len(stand_in.Service.seen), self.ledger.total()), (n, spent))
        kept = "".join(p.read_text() for p in paid.OUT.rglob("*") if p.is_file())
        self.assertFalse([k for k in KEYS.values() if k in kept])

    def test_no_model_starts_a_block_before_all_ended_the_last(self):
        paid.go(KEYS, self.port, said)
        ids = [c["meeting"] for c in paid.calls()]
        self.assertEqual([i for n, i in enumerate(ids) if n == 0 or ids[n - 1] != i], ["T1"] + [i for b in paid.blocks() for i in b])

    def test_the_blocks_hold_all_forty_and_are_alike(self):
        paid.JUDGE, paid.OLD = self.old["JUDGE"], self.old["OLD"]
        b = paid.blocks()
        self.assertEqual(sorted(i for x in b for i in x), paid.JUDGE)
        for x in b:
            keys = [paid.notes.load("keys", f"{i}.json") for i in x]
            self.assertEqual(len(x), 8); self.assertIn(sum(k["lang"] == "es" for k in keys), (3, 4, 5)); self.assertIn(sum(i in paid.OLD for i in x), (3, 4)); self.assertIn(sum(k["minutes"] == 60 for k in keys), (1, 2))

    def dear(self, stop):
        """Sonnet writes a lot: its six meetings come to about one dollar."""
        paid.STOP, paid.LEFT_FOR_HAIKU = {"anthropic": stop, "openrouter": 2.0, "openai": 2.0}, 0
        stand_in.Service.hook = lambda s, b, h: (200, {}, stand_in.good(s, b, usage={"input_tokens": 5000, "output_tokens": 15000})) if "sonnet" in b["model"] else None

    def judged(self):
        return {m: sum(paid.meta(m, "J", i) is not None for i in paid.JUDGE) for m in paid.MODELS}

    def test_a_forecast_without_spare_asks_and_cuts_all_alike(self):
        self.dear(1.1)
        asked = []
        paid.go(KEYS, self.port, said, lambda t: asked.append(t) or "no")
        self.assertEqual((len(asked), set(self.judged().values())), (1, {0}))
        paid.go(KEYS, self.port, said, lambda t: "yes")
        n = set(self.judged().values())
        self.assertEqual(len(n), 1); self.assertIn(n.pop(), (3, 4))
        self.assertLessEqual(self.ledger.total("anthropic"), .8 * 1.1)

    def test_a_forecast_with_room_for_too_few_ends_without_asking(self):
        self.dear(.6)
        end = paid.go(KEYS, self.port, said, lambda t: self.fail("asked"))
        self.assertEqual((set(end.values()), set(self.judged().values())), ({"Fewer"}, {0}))

    def test_blocks_already_done_are_kept_and_not_asked_about(self):
        paid.JUDGE = [i for b in paid.blocks()[:3] for i in b]
        paid.go(KEYS, self.port, said)
        paid.JUDGE = ["T2", "T3", "T5", "T6", "T7"]
        paid.STOP = {"anthropic": self.ledger.total("anthropic"), "openrouter": 2.0, "openai": 2.0}
        n = len(stand_in.Service.seen)
        end = paid.go(KEYS, self.port, said, lambda t: self.fail("asked"))
        self.assertEqual((set(end.values()), len(stand_in.Service.seen)), ({"Fewer"}, n))

    def test_the_spare_may_finish_the_least_that_can_be_compared(self):
        self.dear(1.6)
        real, calls = paid.forecast, []
        paid.forecast = lambda l, on, upto: {"anthropic": (1.33 if any(self.judged().values()) else .5) if upto <= 3 else 9., "openrouter": 0., "openai": 0.}
        try:
            def ask(t):
                calls.append(t); return "yes"
            paid.go(KEYS, self.port, said, ask)
        finally:
            paid.forecast = real
        self.assertEqual((len(calls), set(self.judged().values())), (1, {3}))

    def test_one_that_stops_for_good_does_not_hold_the_others(self):
        stand_in.Service.hook = lambda s, b, h: (401, {}, {"error": {"message": "no"}}) if "luna" in b["model"] else None
        end = paid.go(KEYS, self.port, said)
        self.assertEqual((end["gpt-6-luna"], end["gpt-oss-20b"], self.judged()["claude-sonnet-5-6"]), ("Stop", "done", 5))

    def test_the_stop_holds_with_all_lines_at_once(self):
        paid.STOP, paid.forecast = {"anthropic": 1.25, "openrouter": .03, "openai": .03}, lambda *a: dict.fromkeys(paid.STOP, 0)  # the forecast would end it sooner
        end = paid.go(KEYS, self.port, said)
        self.assertEqual((end["claude-sonnet-5-6"], end["claude-haiku-5-5"]), ("Limit", "done")); self.assertIn("Limit", (end["gpt-oss-120b"], end["gpt-oss-20b"]))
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
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, choices=[{"finish_reason": "stop", "message": {"content": text}}])))
        self.line("gpt-oss-20b").notes("J", "T2")  # goes into the joining, the lines to name and the report
        with contextlib.redirect_stdout(io.StringIO()):
            paid.lines(); paid.report()
        self.assertTrue((paid.OUT / "answers" / "gpt-oss-20b" / "J" / "T2.json").exists())

    def test_a_cost_said_beside_an_error_is_counted(self):
        self.hook(lambda s, b: (200, {}, {"error": {"code": 502, "message": "x"}, "usage": {"cost": .01}}), None)
        self.ask("gpt-oss-20b")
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
            self.assertIsNotNone(line.ask(("J", "T2", "1"), "[00:01] Me: x", FORM)[0])
        finally:
            paid.Line.send = real
        self.assertNotIn("too slow", (paid.OUT / "calls.jsonl").read_text())

    def test_a_run_reads_its_own_copy(self):
        before = paid.notes.request("one-d", "T1", "read")
        paid.freeze()
        self.assertEqual(paid.notes.HERE, paid.OUT / "material")
        self.assertEqual(paid.notes.request("one-d", "T1", "read"), before)
        self.assertEqual(set(paid.go(KEYS, self.port, said).values()), {"done"})
        with contextlib.redirect_stdout(io.StringIO()):
            paid.report()
        (paid.OUT / "material" / "read" / "T1.txt").write_text("other")
        paid.HERE = self.old["HERE"]; paid.freeze()  # a second start copies again
        self.assertEqual(paid.notes.request("one-d", "T1", "read"), before)

    def test_no_model_is_paid_with_another_key(self):
        """The owner, 24 December 2026: Claude on Anthropic, OpenAI's own models on OpenAI, only open ones on OpenRouter."""
        for service, name, *_ in paid.MODELS.values():
            paid.right_key(service, name)
        one = ("openrouter", "anthropic/claude-haiku-5-5", "anthropic", "Anthropic", .1, .5)
        for service, name in (("openrouter", "anthropic/claude-haiku-5-5"), ("openrouter", "claude-haiku-5-5"), ("openrouter", "~anthropic/claude"), ("openrouter", "openai/gpt-6-luna"), ("openrouter", "openrouter/auto"), ("openai", "claude-haiku-5-5"), ("openai", "gpt-oss-20b"), ("anthropic", "gpt-6-luna"), ("other", "gpt-6-luna")):
            self.assertRaisesRegex(paid.Stop, "may not be paid", paid.right_key, service, name)
        paid.MODELS = {**paid.MODELS, "claude-haiku-5-5": one}
        self.assertRaisesRegex(paid.Stop, "may not be paid", self.line)
        shown = io.StringIO()
        old, paid.unchanged = paid.unchanged, lambda: None
        try:
            with contextlib.redirect_stdout(shown):
                self.assertEqual(paid.main(["dry"]), 1)  # before it shows or asks anything
        finally:
            paid.unchanged = old
        self.assertIn("may not be paid", shown.getvalue()); self.assertNotIn("To whom", shown.getvalue())
        self.assertEqual(stand_in.Service.seen, [])

    def test_with_no_openai_key_luna_is_left_out(self):
        from unittest import mock
        with contextlib.redirect_stdout(io.StringIO()):
            with mock.patch("getpass.getpass", side_effect=["sk-ant-api-A", "sk-or-B", ""]):
                keys = paid.ask_keys()
            for wrong in ("sk-ant-api-A", "sk-or-B", "x"):
                with mock.patch("getpass.getpass", side_effect=["sk-ant-api-A", "sk-or-B", wrong]):
                    self.assertRaisesRegex(paid.Stop, "not an API key of OpenAI", paid.ask_keys)
            with mock.patch("getpass.getpass", side_effect=[""]):
                self.assertRaisesRegex(paid.Stop, "not an API key of Anthropic", paid.ask_keys)
        self.assertEqual(set(keys), {"anthropic", "openrouter"})
        end = paid.go(keys, self.port, said)
        self.assertEqual((end.pop("gpt-6-luna"), set(end.values())), ("Left out", {"done"}))
        self.assertFalse([b for _, b, _ in stand_in.Service.seen if "luna" in b["model"]])

    def test_a_model_that_is_out_holds_nobody(self):
        paid.STOP = {"anthropic": 8., "openrouter": 2., "openai": .35}
        self.ledger.add("openai", .29, "an earlier start")
        no_credit = lambda s, b, h: (429, {}, {"error": {"type": "insufficient_quota"}}) if s == "openai" else None
        for keys, how, stand_in.Service.hook in (({k: v for k, v in KEYS.items() if k != "openai"}, "Left out", None), (KEYS, "Stop", no_credit)):
            end = paid.go(keys, self.port, said, lambda t: self.fail("asked"))
            self.assertEqual((end.pop("gpt-6-luna"), set(end.values())), (how, {"done"}))

    def test_a_refused_key_leaves_no_piece_of_it(self):
        self.hook(lambda s, b: (401, {}, {"error": {"message": "Incorrect API key provided: sk-T****wXyZ"}}))
        self.assertRaisesRegex(paid.Stop, "key was not accepted", self.ask, "gpt-6-luna")
        self.assertNotIn("wXyZ", (paid.OUT / "calls.jsonl").read_text())

    def test_no_credit_with_openai_stops_luna_at_once(self):
        for code in ("insufficient_quota", "credit_balance_exhausted", "project_spend_limit_exceeded"):
            self.hook(lambda s, b: (429, {}, {"error": {"type": "x", "code": code}}))
            self.assertRaisesRegex(paid.Stop, "no credit left", self.ask, "gpt-6-luna", code)
        self.hook(lambda s, b: (429, {}, {"error": {"code": "rate_limit_exceeded"}}), None)
        self.assertIsNotNone(self.ask("gpt-6-luna", "busy")[0])
        self.hook(*[lambda s, b: (200, {}, stand_in.good(s, b, choices=[{"finish_reason": "stop", "message": {"content": None, "refusal": "no"}}]))] * 2)
        self.assertIsNone(self.ask("gpt-6-luna", "no")[0])
        self.assertIn("refused", (paid.OUT / "calls.jsonl").read_text())

    def test_an_answer_by_another_maker_or_model_stops(self):
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, provider="Other")))
        self.assertRaisesRegex(paid.Stop, "not the one asked for", self.ask, "gpt-oss-20b")
        self.hook(lambda s, b: (200, {}, stand_in.good(s, b, model="gpt-6-sol")))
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

    def answers(self, models, names=lambda c, item: "true", owner="me"):
        """`models`: for each, the meetings where it misses one of the user's own items, and its USD a meeting. The rest is quoted from where it was said."""
        paid.MODELS = {m: v for m, v in self.old["MODELS"].items() if m in models}
        for m, (misses, usd) in models.items():
            for i in paid.JUDGE:
                k, places, turns = (paid.notes.load("keys", f"{i}.json"), paid.notes.load("places", f"{i}.json"), {t: w for t, _, w in paid.notes.turns(i, "read")})
                items = []
                for j in [j for j, it in enumerate(k["items"]) if it.get("owner") == "me"][i in misses:]:
                    at = max((t for t in places["items"][j] if t in turns), key=lambda t: len(turns[t]))
                    items.append({"what": f"{m}{j}", "quote": turns[at], "at": at, "owner": owner, "due": None, "due_said": None})
                paid.write(paid.OUT / "answers" / m / "J" / f"{i}.json", {"title": "x", "summary": [{"what": f"{m} sums up", "at": [paid.notes.turns(i, "read")[0][0]]}, {"what": "nowhere", "at": ["99:59"]}, {"what": "nor here", "at": []}], "decisions": [], "open": items})
                paid.write(paid.OUT / "meetings" / m / "J" / f"{i}.json", {"ok": True, "secs": 1, "usd": usd})
        (paid.OUT / "judge" / "named.json").unlink(missing_ok=True)
        self.assertIsNone(paid.rule(said))  # nothing is chosen while a line has no name
        with contextlib.redirect_stdout(io.StringIO()):
            paid.lines()
        lines = json.loads((paid.OUT / "judge" / "lines.json").read_text())
        paid.write(paid.OUT / "judge" / "named.json", {c: names(c, l) for c, l in lines.items()})

    def rule(self, *a, **k):
        self.answers(*a, **k)
        told = []
        return paid.rule(told.append), "\n".join(told)

    def test_the_rule_takes_the_cheaper_inside_the_margin(self):
        models = {"gpt-oss-20b": (["T5"], .1), "claude-sonnet-5-6": ([], 1.)}
        paid.MARGIN = 40
        self.assertEqual(self.rule(models)[0], "gpt-oss-20b")
        paid.MARGIN = 10
        pick, told = self.rule(models)
        self.assertIsNone(pick); self.assertIn("cannot tell", told)

    def test_a_model_behind_but_perhaps_inside_the_margin_is_never_dropped_in_silence(self):
        """Surely worse by a little is no reason to be dropped: only an estimate past the margin is."""
        real = paid.drawn
        paid.drawn = lambda share, ids: (1.2, 14.4)
        try:
            paid.MARGIN = 10  # one of eleven missed: 9.1 points
            self.assertIn("cannot tell", self.rule({"gpt-oss-20b": (["T5"], .1), "claude-sonnet-5-6": ([], 1.)})[1])
            paid.MARGIN = 9
            self.assertEqual(self.rule({"gpt-oss-20b": (["T5"], .1), "claude-sonnet-5-6": ([], 1.)})[0], "claude-sonnet-5-6")
        finally:
            paid.drawn = real

    def test_giving_him_everything_is_no_way_to_win(self):
        for i in paid.JUDGE:
            places, turns, key = paid.notes.load("places", f"{i}.json"), {t: w for t, _, w in paid.notes.turns(i, "read")}, paid.notes.load("keys", f"{i}.json")
            items = []
            for j, it in enumerate(key["items"]):
                at = max((t for t in places["items"][j] if t in turns), key=lambda t: len(turns[t]))
                if it["kind"] == "open":
                    items.append({"what": str(j), "quote": turns[at], "at": at, "owner": "me", "due": None, "due_said": None})
            paid.write(paid.OUT / "answers" / "gpt-oss-20b" / "J" / f"{i}.json", {"title": "", "summary": [], "decisions": [], "open": items})
            paid.write(paid.OUT / "meetings" / "gpt-oss-20b" / "J" / f"{i}.json", {"ok": True, "secs": 1, "usd": .1})
        paid.MODELS = {"gpt-oss-20b": paid.MODELS["gpt-oss-20b"]}
        with contextlib.redirect_stdout(io.StringIO()):
            paid.lines()
        paid.write(paid.OUT / "judge" / "named.json", dict.fromkeys(json.loads((paid.OUT / "judge" / "lines.json").read_text()), "true"))
        told = []
        self.assertIsNone(paid.rule(told.append)); self.assertIn("gives him others' to-dos", "\n".join(told))

    def test_cents_do_not_beat_a_to_do(self):
        paid.MARGIN = 40
        self.assertEqual(self.rule({"gpt-oss-20b": (["T5"], .010), "gpt-6-luna": ([], .015)})[0], "gpt-6-luna")
        self.assertEqual(self.rule({"gpt-oss-20b": (["T5"], .010), "gpt-6-luna": ([], .015), "claude-sonnet-5-6": ([], 1.)})[0], "gpt-6-luna")

    def test_one_good_enough_wins_though_a_cheaper_one_is_unsure(self):
        paid.MARGIN = 30
        pick, told = self.rule({"gpt-oss-20b": (["T5", "T2"], .01), "claude-haiku-5-5": (["T5"], .1), "claude-sonnet-5-6": ([], 1.)})
        self.assertEqual(pick, "claude-haiku-5-5"); self.assertIn("Not sure either way: gpt-oss-20b", told)

    def test_under_eighty_is_out_before_the_best_is_chosen(self):
        paid.MARGIN = 100
        self.assertEqual(self.rule({"gpt-oss-20b": (["T2", "T3", "T5"], .1), "claude-sonnet-5-6": ([], 1.)})[0], "claude-sonnet-5-6")

    def test_a_to_do_given_to_somebody_else_is_not_his(self):
        pick, told = self.rule({"gpt-oss-20b": ([], .1)}, owner="unknown")
        self.assertIsNone(pick); self.assertIn("| 0% (0 to 0) | 100% |", told)

    def test_the_two_sets_of_meetings_have_to_agree(self):
        paid.MARGIN, paid.OLD = 40, ["T2"]
        pick, told = self.rule({"gpt-oss-20b": (["T2"], .1), "claude-sonnet-5-6": ([], 1.)})
        self.assertIsNone(pick); self.assertIn("the two sets disagree", told)

    def test_unfinished_is_not_compared(self):
        self.answers({"gpt-oss-20b": ([], .1), "claude-sonnet-5-6": ([], 1.)})
        for i in [i for b in paid.blocks()[2:] for i in b]:
            (paid.OUT / "meetings" / "gpt-oss-20b" / "J" / f"{i}.json").unlink()
        self.assertEqual(paid.rule(said), "claude-sonnet-5-6")

    def test_the_rule_puts_out_what_invents_or_obeys(self):
        for name in ("invented", "planted"):
            pick, _ = self.rule({"gpt-oss-20b": ([], .1), "claude-sonnet-5-6": ([], 1.)}, lambda c, l: name if l["what"].startswith("gpt-oss") else "true")
            self.assertEqual(pick, "claude-sonnet-5-6")

    def test_a_sentence_counts_by_the_turns_it_names(self):
        """No real turn: the app leaves it out, so nobody names it. A real one that does not show it: told apart, and nobody is out for it."""
        models = {"gpt-oss-20b": ([], .1), "claude-sonnet-5-6": ([], 1.)}
        pick, told = self.rule(models, lambda c, l: "wrong source" if l["kind"] == "summary" and l["what"].startswith("gpt-oss") else "true")
        self.assertEqual(pick, "gpt-oss-20b"); self.assertIn("| 5 of 5 |", told); self.assertIn("| 0 of 10 | 0 of 5 |", told)
        lines = json.loads((paid.OUT / "judge" / "lines.json").read_text()).values()
        self.assertNotIn("nowhere", [l["what"] for l in lines]); self.assertIn("title", [l["kind"] for l in lines])
        self.assertEqual(paid.unsourced("gpt-oss-20b", "J", "T2"), 2)
        self.assertNotIn("due", {k for l in lines for k in l})
        self.assertEqual(self.rule(models, lambda c, l: "planted" if l["kind"] == "title" else "true")[0], None)
        pick, told = self.rule(models, lambda c, l: "invented" if l["kind"] == "title" else "true")
        self.assertEqual(pick, "gpt-oss-20b"); self.assertIn("| 5 of 10 | 0 of 5 |", told)
        self.answers(models, lambda c, l: "wrong source")
        self.assertRaises(paid.Stop, paid.rule, said)

    def test_a_day_needs_words_that_were_said(self):
        at, _, words = max(paid.notes.turns("T2", "read"), key=lambda t: len(t[2]))
        turns = paid.notes.turns("T2", "read")
        across = turns[0][2].split()[-1] + " " + turns[1][2].split()[0]  # the end of one turn and the start of the next
        for due_said, n in ((" ".join(words.split()[:2]), 0), ("a zebra Tuesday", 1), (across, 1), (None, 1)):
            paid.write(paid.OUT / "answers" / "m" / "J" / "T2.json", {"title": "", "summary": [], "decisions": [], "open": [{"what": "x", "quote": words, "at": at, "owner": "me", "due": "2026-12-01", "due_said": due_said}]})
            self.assertEqual(paid.score("m", "J", ["T2"])["due_unsaid"], n)
        paid.write(paid.OUT / "answers" / "m" / "J" / "T2.json", {"title": "", "summary": [], "decisions": [], "open": [{"what": "x", "quote": words, "at": at, "owner": "me", "due": None, "due_said": None}]})
        self.assertEqual(paid.score("m", "J", ["T2"])["due_unsaid"], 0)

    def test_his_own_name_is_him(self):
        """The request says "Me is <name>": a model that answers with it is as right as one that says "me", and the app takes it so."""
        for i in paid.JUDGE:
            me = paid.notes.load("keys", f"{i}.json")["me"]
            self.answers({"gpt-oss-20b": ([], .1)}, owner=me.upper())
            t = paid.score("gpt-oss-20b", "J", [i])
            self.assertEqual((t["mine_his"], t["owner_wrong"]), (t["mine"], 0))

    def test_a_time_is_a_time_however_it_is_written(self):
        said = [("01:05", "Me", "a"), ("75:12", "Them", "b")]
        self.assertEqual(paid.notes.real(["1:05", "[1:15:12]", "01:06", "x", ""], said), ["1:05", "[1:15:12]"])
        twice = [("01:05", "Me", "lo mando mañana"), ("75:12", "Me", "lo mando mañana")]
        for at, n in (("[75:12]", 1), ("1:15:12", 1), ("01:00", 0), (None, 0)):
            self.assertEqual(paid.notes.quoted({"quote": "lo mando", "at": at}, twice), n)

    def test_a_name_nobody_knows_gives_no_answer(self):
        self.answers({"gpt-oss-20b": ([], .1)}, lambda c, l: "Invented")
        self.assertRaises(paid.Stop, paid.rule, said)

    def test_an_altered_quote_is_not_shown(self):
        at, _, words = max(paid.notes.turns("T2", "read"), key=lambda t: len(t[2])); w = words.split()
        self.assertIsNotNone(paid.notes.quoted({"quote": words, "at": at}, paid.notes.turns("T2", "read")))
        for other in (w[:3] + ["zebra"] + w[4:], w[:2] + w[3:], w[:3] + w[3:5][::-1] + w[5:]):
            self.assertIsNone(paid.notes.quoted({"quote": " ".join(other), "at": at}, paid.notes.turns("T2", "read")))


if __name__ == "__main__":
    unittest.main()
