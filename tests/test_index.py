"""The index as CSV is what the crate's registry renders.

FASTWSP-DETERMINISM-SCORE-INDEX.csv holds one row per capability: its code, stratum, module, name, entry, the four
CDS components and their sum, its band, its anchor in the notebook, its status, its credit, the published method it
implements and how it relates to it. tools/cds.py renders it from the installed crate, so it cannot drift from the
code.
"""
import importlib.util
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


if __name__ == "__main__":
    unittest.main()
