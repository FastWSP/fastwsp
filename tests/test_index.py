"""CAPABILITIES.csv: the index as the crate's registry renders it, and the second scoring beside it.

It holds one row per capability. Its first columns are the index: the code, stratum, module, name, entry, the four
CDS components and their sum, the band, the anchor in the notebook, the status, the credit, the published method it
implements and how it relates to it, what it rests on, carries and is checked by, and its level. tools/cds.py renders
them from the installed crate, so they cannot drift from the code.

Its last columns are the second, independent scoring (LLD §4.5): the first scores, the second with its reasons, and how
each disagreement was settled. They are data, written once and carried from the file, so tools/cds.py checks them
against the crate: every capability once, and a ruling exactly where the first, the second and the final score do not
all agree, each of a kind that fits the three and citing the readings of LLD §4.4.
"""
import csv
import importlib.util
import io
import unittest
from pathlib import Path

from fastwsp import registry

ROOT = Path(__file__).resolve().parents[1]


def load_tool():
    spec = importlib.util.spec_from_file_location("fastwsp_tools_cds", ROOT / "tools" / "cds.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


class IndexCsv(unittest.TestCase):
    def test_the_csv_is_what_the_crate_renders(self):
        tool = load_tool()
        path = ROOT / tool.CSV_NAME
        self.assertEqual(path.read_text(encoding="utf-8"), tool.index_csv(tool.Index()),
                         "stale: run python tools/cds.py --csv " + tool.CSV_NAME)

    def test_the_second_scoring_is_carried_and_the_index_is_rendered(self):
        tool = load_tool()
        ix = tool.Index()
        text = (ROOT / tool.CSV_NAME).read_text(encoding="utf-8")
        rows = list(csv.DictReader(io.StringIO(text)))
        self.assertEqual(list(rows[0]), tool.CSV_COLUMNS + tool.SECOND_COLUMNS[1:])
        rows[0]["second_reason_G"] += " Read again."
        rows[0]["name"] = "a name the crate does not give"
        out = io.StringIO()
        w = csv.DictWriter(out, fieldnames=list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
        again = next(csv.DictReader(io.StringIO(tool.index_csv(ix, out.getvalue()))))
        self.assertTrue(again["second_reason_G"].endswith(" Read again."), "a data column is carried")
        self.assertEqual(again["name"], "exact rationals", "an index column is rendered from the crate")


class Methods(unittest.TestCase):
    def test_a_capability_names_its_published_method_and_how_it_relates_to_it(self):
        for c in registry.capabilities():
            with self.subTest(code=c.code):
                self.assertIn(c.relation, ("as published", "extended", "own"))
                self.assertEqual(c.method == "", c.relation == "own", "a method unless fastwsp's own")
                self.assertEqual(c.departure != "", c.relation == "extended", "a departure when extended")
        wider = {c.code: c for c in registry.capabilities()}
        self.assertEqual((wider["GROW-NET2WIDER"].method, wider["GROW-NET2WIDER"].relation),
                         ("Net2WiderNet", "as published"))
        self.assertEqual((wider["SHRINK-MERGE"].method, wider["SHRINK-MERGE"].relation),
                         ("Net2WiderNet", "extended"))
        self.assertTrue(wider["SHRINK-MERGE"].departure.startswith("run backwards"))


class Edges(unittest.TestCase):
    def test_a_capability_names_what_it_rests_on_carries_and_is_checked_by(self):
        caps = {c.code: c for c in registry.capabilities()}
        order = list(caps)
        for c in caps.values():
            with self.subTest(code=c.code):
                for codes in (c.rests_on, c.carries, c.checked_by):
                    self.assertIsInstance(codes, tuple)
                    self.assertEqual(list(codes), sorted(set(codes), key=order.index), "each once, in index order")
                    self.assertNotIn(c.code, codes)
                    self.assertLessEqual(set(codes), set(caps))
                self.assertFalse(set(c.rests_on) & set(c.carries), "rests on or carries, never both")
        winnow = caps["REPAIR-WINNOW"]
        self.assertEqual((winnow.rests_on, winnow.carries, winnow.checked_by),
                         (("NUM-RATIONAL", "NET-VALUE", "EDIT-DIFF"), ("TABLE-AGREEMENT", "REPAIR-PERCEPTRON"), ()))
        self.assertEqual(caps["SYM-CANONICAL"].checked_by, ("SYM-PERMUTE", "SYM-RESCALE", "SYM-SIGN-FLIP"))
        self.assertEqual(sum(len(c.rests_on) for c in caps.values()), 400)
        # A batch draws itself on the stream it is given, and the host rests on the batch.
        batch, host = caps["ORACLE-BATCH"], caps["ORACLE-HOST"]
        self.assertEqual((batch.entry, batch.rests_on), (("oracle::Batch", "oracle::Batch::draw"), ("SEED-STREAMS",)))
        self.assertIn("ORACLE-BATCH", host.rests_on)
        self.assertNotIn("ORACLE-BATCH", host.carries)

    def test_the_protocol_runs_cost_is_polynomial(self):
        run = next(c for c in registry.capabilities() if c.code == "PROTOCOL-RUN")
        self.assertEqual((run.guarantee, run.k, run.c, run.s, run.cds, run.band), ("E", 25, 15, 10, 90, "Proof"))

    def test_the_levels_are_parnas_and_the_tree_is_the_transitive_reduction(self):
        tool = load_tool()
        caps = {c.code: c for c in registry.capabilities()}
        level, tree = tool.levels(caps.values()), tool.reduction(caps.values())
        for a, c in caps.items():
            with self.subTest(code=a):
                self.assertEqual(level[a], 1 + max((level[b] for b in c.rests_on), default=-1))
                self.assertLessEqual(set(tree[a]), set(c.rests_on))
                # An edge is left out of the tree exactly when a longer path implies it.
                for b in c.rests_on:
                    implied = any(b in tool.below(caps, x) for x in c.rests_on if x != b)
                    self.assertEqual(b not in tree[a], implied, b)
        self.assertEqual(level["NUM-RATIONAL"], 0)
        self.assertEqual(tree["SHRINK-DEAD"], ("BOUND-UNIT-STATUS",))

    def test_a_loop_has_no_levels(self):
        tool = load_tool()
        Cap = type("Cap", (), {})
        def cap(code, *on):
            c = Cap()
            c.code, c.rests_on = code, on
            return c
        with self.assertRaisesRegex(ValueError, "B, C rest on one another"):
            tool.levels([cap("A"), cap("B", "A", "C"), cap("C", "B")])
        self.assertEqual(tool.levels([cap("A"), cap("B", "A"), cap("C", "A", "B")]), {"A": 0, "B": 1, "C": 2})
        self.assertEqual(tool.reduction([cap("A"), cap("B", "A"), cap("C", "A", "B")]),
                         {"A": (), "B": ("A",), "C": ("B",)})


class SecondScoring(unittest.TestCase):
    def setUp(self):
        self.tool = load_tool()
        self.ix = self.tool.Index()
        self.text = (ROOT / self.tool.CSV_NAME).read_text(encoding="utf-8")

    def refusal(self, text):
        with self.assertRaises(ValueError) as caught:
            self.tool.second_scoring(self.ix, text)
        return str(caught.exception)

    def edit(self, code, column, value):
        rows = list(csv.DictReader(io.StringIO(self.text)))
        row = next(r for r in rows if r["code"] == code)
        row[column] = value
        out = io.StringIO()
        w = csv.DictWriter(out, fieldnames=list(rows[0]), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
        return out.getvalue()

    def test_it_holds_every_capability_once_and_a_ruling_where_the_scores_differ(self):
        rows = self.tool.second_scoring(self.ix)
        self.assertEqual([r["code"] for r in rows], [c.code for c in registry.capabilities()])
        ruled = [r["code"] for r in rows if any(r["settled_" + c] for c in "GKCS")]
        self.assertEqual(len(ruled), 80)
        self.assertEqual(sum(r["exposed"] == "yes" for r in rows), 64)

    def test_the_design_names_every_code_marked_exposed_beside_the_fourteen_of_0_5_0(self):
        """LLD §4.5, "What it could see besides": the fourteen re-scored by 0.5.0, and then every other code marked
        exposed, by name."""
        text = (ROOT / "FASTWSP-SPEC-LLD.md").read_text(encoding="utf-8")
        line = next(t for t in text.splitlines() if t.startswith("**What it could see besides.**"))
        listed = line.split("and so are ", 1)[1].split(", whose second scorers", 1)[0]
        named = [w.strip() for w in listed.replace(" and ", ", ").split(",")]
        exposed = [r["code"] for r in self.tool.second_scoring(self.ix) if r["exposed"] == "yes"]
        self.assertEqual(sorted(set(named) - set(exposed)), [])
        self.assertEqual(len(exposed), 14 + len(named), sorted(set(exposed) - set(named)))

    def test_a_disagreement_without_its_ruling_is_refused(self):
        self.assertIn("NUM-RATIONAL C", self.refusal(self.edit("NUM-RATIONAL", "settled_C", "")))

    def test_a_ruling_where_all_three_agree_is_refused(self):
        text = self.edit("COUNT-PARAMS", "settled_G", "first: the closed form (recompute)")
        self.assertIn("COUNT-PARAMS G", self.refusal(text))

    def test_a_ruling_must_fit_the_scores_it_settles(self):
        # NUM-RATIONAL's C is the second's 20 against the first's 15: "first" does not fit it.
        text = self.edit("NUM-RATIONAL", "settled_C", "first: one pass (pass)")
        self.assertIn("NUM-RATIONAL C", self.refusal(text))

    def test_a_ruling_cites_only_readings_the_design_names(self):
        text = self.edit("NUM-RATIONAL", "settled_C", "second: i128 bounds every gcd (fast)")
        self.assertIn("fast", self.refusal(text))

    def test_a_sum_that_is_not_its_components_is_refused(self):
        self.assertIn("NUM-RATIONAL", self.refusal(self.edit("NUM-RATIONAL", "second_CDS", "96")))


if __name__ == "__main__":
    unittest.main()
