"""The README is one text in three places, and its capability index is generated from the crate.

The root README is the one GitHub shows; lib/rust/README.md is the one crates.io shows and lib/python/README.md
the one PyPI shows. Its index section must be exactly what tools/cds.py renders from the installed crate.
"""
import contextlib
import importlib.util
import io
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
READMES = [ROOT / "README.md", ROOT / "lib" / "rust" / "README.md", ROOT / "lib" / "python" / "README.md"]


def load_tool():
    spec = importlib.util.spec_from_file_location("corewsp_tools_cds", ROOT / "tools" / "cds.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


class Readme(unittest.TestCase):
    def test_the_three_readmes_are_one_text(self):
        texts = {path.relative_to(ROOT).as_posix(): path.read_text(encoding="utf-8") for path in READMES}
        self.assertEqual(len(set(texts.values())), 1, "they differ: " + ", ".join(texts))

    def test_each_python_example_prints_what_it_says(self):
        text = READMES[0].read_text(encoding="utf-8")
        blocks = [part.split("```", 1)[0] for part in text.split("```python\n")[1:]]
        self.assertEqual(len(blocks), 2)
        for i, block in enumerate(blocks):
            with self.subTest(example=i):
                code = "\n".join(line for line in block.splitlines() if not line.startswith("# "))
                said = [line[2:] for line in block.splitlines() if line.startswith("# ")]
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    exec(compile(code, f"README.md (python example {i})", "exec"), {})
                self.assertEqual(out.getvalue().splitlines(), said)

    def test_the_index_section_is_what_the_crate_renders(self):
        tool = load_tool()
        section = tool.readme_section(tool.Index())
        for path in READMES:
            with self.subTest(readme=path.relative_to(ROOT).as_posix()):
                self.assertEqual(tool.readme_parts(path)[1], section,
                                 "stale: run python tools/cds.py --readme README.md lib/rust/README.md "
                                 "lib/python/README.md")


if __name__ == "__main__":
    unittest.main()
