"""The index as CSV is what the crate's registry renders.

FASTWSP-DETERMINISM-SCORE-INDEX.csv holds one row per capability: its code, stratum, module, name, entry, the four
CDS components and their sum, its band, its anchor in the notebook, its status, its credit, the published method it
implements and how it relates to it. tools/cds.py renders it from the installed crate, so it cannot drift from the
code.

FASTWSP-DETERMINISM-SECOND-SCORING.csv holds the second, independent scoring (LLD §4.5): for each capability the first
scores, the second with its reasons, and how each disagreement was settled. It is data, not rendered, so tools/cds.py
checks it against the crate: every capability once, and a ruling exactly where the first, the second and the final
score do not all agree, each of a kind that fits the three and citing the readings of LLD §4.4.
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


class SecondScoring(unittest.TestCase):
    def setUp(self):
        self.tool = load_tool()
        self.ix = self.tool.Index()
        self.text = (ROOT / self.tool.SECOND_NAME).read_text(encoding="utf-8")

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
        self.assertEqual(len(ruled), 65)
        self.assertEqual(sum(r["exposed"] == "yes" for r in rows), 14)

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
