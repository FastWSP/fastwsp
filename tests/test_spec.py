"""The design specification quotes the crate's registry, and cannot drift from it.

FASTWSP-SPEC-LLD.md carries the index as tables: the strata, the scoring components, the bands, the worked
examples, every capability and the notebook's check groups. tools/cds.py renders each of those blocks from the installed
crate; this test confirms that the specification quotes every block verbatim and names every capability code, and no
code the registry does not hold.
"""
import contextlib
import importlib.util
import io
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = ROOT / "FASTWSP-SPEC-LLD.md"


def load_tool():
    spec = importlib.util.spec_from_file_location("fastwsp_tools_cds", ROOT / "tools" / "cds.py")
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

    def test_the_spec_gives_every_cross_library_test_file_an_entry(self):
        """§9.2 lists each file of tests/ as an entry of its own, and no file that is not there."""
        text = SPEC.read_text(encoding="utf-8")
        section = text[text.index("### 9.2 "):text.index("### 9.3 ")]
        listed = re.findall(r"(?m)^- `(test_[\w.]+)`", section)
        files = sorted(p.name for p in (ROOT / "tests").glob("test_*") if p.suffix in (".py", ".mjs"))
        self.assertEqual(sorted(listed), files)
        self.assertEqual(len(listed), len(set(listed)), "a file listed twice")


if __name__ == "__main__":
    unittest.main()
