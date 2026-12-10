"""The index as CSV is what the crate's registry renders.

COREWSP-DETERMINISM-SCORE-INDEX-1.csv holds one row per capability: its code, stratum, module, name, entry, the four
CDS components and their sum, its band, its anchor in the notebook, its status and its credit. tools/cds.py renders
it from the installed crate, so it cannot drift from the code.
"""
import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load_tool():
    spec = importlib.util.spec_from_file_location("corewsp_tools_cds", ROOT / "tools" / "cds.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


class IndexCsv(unittest.TestCase):
    def test_the_csv_is_what_the_crate_renders(self):
        tool = load_tool()
        path = ROOT / tool.CSV_NAME
        self.assertEqual(path.read_text(encoding="utf-8"), tool.index_csv(tool.Index()),
                         "stale: run python tools/cds.py --csv " + tool.CSV_NAME)


if __name__ == "__main__":
    unittest.main()
