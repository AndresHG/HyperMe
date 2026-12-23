"""python3 -m unittest test_second    No key, no network: test_compare's stand-in answers on this Mac."""
import hashlib, json, re, subprocess, tempfile, unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from unittest import mock
import compare, second
from test_compare import KEY, Server
import test_compare
pilot = compare.pilot
REAL = compare.HERE


class Second(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup); here = Path(t.name); (here / "texts").mkdir(); self.said = []
        for k in range(1, 9):  # the new meetings are stood in for by the old ones
            (here / "texts" / f"L{k}.txt").write_bytes((REAL / "texts" / f"L{(k - 1) % 4 + 1}.txt").read_bytes())
        (here / "texts.sha256").write_text("".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in (here / "texts").iterdir()))
        old = {k: getattr(compare, k) for k in ("HERE", "OUT", "LIMIT_USD", "LONG", "SHORT", "MODELS", "run", "check", "report", "__doc__")}
        self.addCleanup(lambda: [setattr(compare, k, v) for k, v in old.items()])
        second.settle(); compare.HERE, compare.OUT = here, here / "out"; compare.OUT.mkdir()

    def go(self, **k):
        s = Server(**k); self.addCleanup(s.s.server_close); self.addCleanup(s.s.shutdown)
        return second.run(KEY, s.url, self.said.append), s

    def book(self, run, t, name="book"): return json.loads((compare.OUT / "runs/openai_gpt-6-luna" / run / t / f"{name}.json").read_text())

    def test_luna_alone_reads_the_new_ones_in_order_and_the_old_ones_together(self):
        end, s = self.go(); self.assertEqual(end, {second.LUNA: "done"}); self.assertEqual(set(s.n), {second.LUNA}); self.assertTrue(s.overlap)
        self.assertEqual({p.parent.parent.name: 4 for p in compare.OUT.glob("runs/*/*/*/book.json")}, {r: 4 for r in ("1", "2", "3", "together-1", "together-2", "together-3")})
        self.assertEqual({b["reasoning"]["effort"] for *_, b in s.seen}, {"medium"})

    def test_a_part_sent_together_hears_of_no_other_and_one_in_order_does(self):
        class Fake:  # notes one fact about a word that stands in every part
            def __init__(self, d): self.d, self.heard = d, []
            def ask(self, system, text, schema):
                if system == compare.CHANGES_PROMPT: return {"ended": []}
                self.heard.append(text); i, l = next((i, l) for i, l in re.findall(r"^(\d+): (.*)$", text.split("<source")[1], re.M) if len(l.split()) > 6)
                return {"names": [{"name": "de", "type": "context", "aliases": []}], "present": [], "facts": [{"text": "x", "kind": "other", "about": ["de"], "critical": 1, "open": False, "sensitive": False, "line": int(i),
                        "quote": " ".join(l.split()[:6]), "other_language": "", "replaces": ["f00000"]}]}
        source, order, same = compare.texts()["L1"], Fake(compare.OUT), Fake(compare.OUT)
        pilot.extract(order, source, pilot.Book()); before, after, lost, took = second.together(lambda k: same, source)
        self.assertEqual(sorted(t.split("</known>")[1] for t in same.heard), sorted(t.split("</known>")[1] for t in order.heard), "the same parts")
        self.assertTrue(all("f0000" in t for t in order.heard[1:])); self.assertFalse(any("f0000" in t for t in same.heard))
        self.assertEqual((len(before["facts"]), lost, [f["replaced_by"] for f in after["facts"]]), (len(order.heard), 0, [None] * len(order.heard)), "it cannot replace what it never heard of")

    def test_the_notes_are_put_together_in_the_order_of_the_talk_and_an_ended_one_goes(self):
        self.go(); before, after = self.book("together-1", "L1", "before"), self.book("together-1", "L1")
        lines = [f["line"] for f in before["facts"]]; self.assertEqual(lines, sorted(lines)); self.assertGreater(len(lines), 1)
        self.assertEqual([f["id"] for f in after["facts"]], [f["id"] for f in before["facts"]][1:]); self.assertGreaterEqual(after["seconds"][1], after["seconds"][0])

    def test_a_part_without_an_answer_is_counted_as_lost_and_the_rest_is_kept(self):
        self.go(script=lambda m, n: "length"); self.assertEqual((self.book("together-1", "L1")["lost_parts"], self.book("together-1", "L1")["facts"]), (len(list(pilot.parts(compare.texts()["L1"][0]))), []))

    def test_starting_again_pays_nothing_twice_and_a_kept_answer_gives_no_time(self):
        self.go(); (compare.OUT / "runs/openai_gpt-6-luna/together-1/L1/book.json").unlink()
        end, s = self.go(); self.assertEqual((end, s.n), ({second.LUNA: "done"}, {})); self.assertIsNone(self.book("together-1", "L1")["seconds"])

    def test_never_passes_its_own_limit(self):
        end, s = self.go(cost=0.009); self.assertEqual(end, {second.LUNA: "limit"}); self.assertLessEqual(compare.Ledger(compare.OUT / "spend.jsonl").total(), 0.50)

    def test_the_report_and_the_check_run(self):
        self.go(); o = StringIO()
        with redirect_stdout(o): compare.main(["report"]); compare.main(["check"])
        self.assertEqual(o.getvalue().count("| 4 |"), 6); self.assertIn("USD 0.29 in all", o.getvalue())

    def test_run_sh_second_starts_this_program_and_nothing_else_is_taken(self):
        with mock.patch.object(compare, "HERE", REAL):
            real = subprocess.run
            for word, ran in ("second", "second.py run"), ("other", None):
                with mock.patch.object(subprocess, "run", lambda a, **k: real([*a, word], **k)):
                    d, r = test_compare.Tests.shell(self, '{"openrouter": "sk-or-MINE"}')
                self.assertEqual((d / "args").read_text().splitlines()[-1] if ran else (d / "args").exists(), ran or False); self.assertEqual((d / "asked").exists(), bool(ran))


if __name__ == "__main__":
    unittest.main()
