"""The design specification quotes the crate's registry, and cannot drift from it.

SPEC.COREWSP-LLD-v0.0.14.md carries the index as tables: the strata, the scoring components, the bands, the worked
examples, every capability and the release ladder. tools/cds.py renders each of those blocks from the installed
crate; this test confirms that the specification quotes every block verbatim and names every capability code, and no
code the registry does not hold.
"""
import contextlib
import importlib.util
import io
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = ROOT / "SPEC.COREWSP-LLD-v0.0.14.md"


def load_tool():
    spec = importlib.util.spec_from_file_location("corewsp_tools_cds", ROOT / "tools" / "cds.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


class Spec(unittest.TestCase):
    def test_the_spec_quotes_every_generated_block_and_names_every_capability(self):
        tool = load_tool()
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            consistent = tool.check(tool.Index(), SPEC)
        self.assertTrue(consistent, "\n" + out.getvalue() + "see: python tools/cds.py --check " + SPEC.name)


if __name__ == "__main__":
    unittest.main()
