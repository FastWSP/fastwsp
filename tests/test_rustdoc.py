"""The crate's page on docs.rs: its two generated pages, and an example on each capability's entry item.

lib/rust/doc/index.md, the front page's capability index, and lib/rust/doc/levels.md, the levels and the tree on the
registry's page, must be exactly what tools/cds.py renders from the installed crate, as the README's index is. Each
capability's first entry item carries a runnable example, counted from the source, except the capabilities
tools/cds.py's NO_EXAMPLE names, each with its reason; one named there that has gained an example is refused, so the
list only shrinks. `cargo test` runs the examples; this test counts them.
"""
import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "lib" / "rust" / "src"


def load_tool():
    spec = importlib.util.spec_from_file_location("fastwsp_tools_cds", ROOT / "tools" / "cds.py")
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


class Pages(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tool = load_tool()
        cls.ix = cls.tool.Index()

    def test_the_two_pages_are_what_the_crate_renders(self):
        for name, text in (("index", self.tool.rustdoc_index(self.ix)), ("levels", self.tool.rustdoc_levels(self.ix))):
            with self.subTest(page=name):
                self.assertEqual(self.tool.RUSTDOC[name].read_text(encoding="utf-8"), text,
                                 "stale: run python tools/cds.py --rustdoc")

    def test_each_page_is_included_where_it_belongs(self):
        self.assertIn('#![doc = include_str!("../doc/index.md")]', (SRC / "lib.rs").read_text(encoding="utf-8"))
        self.assertIn('#![doc = include_str!("../doc/levels.md")]', (SRC / "registry.rs").read_text(encoding="utf-8"))

    def test_each_code_links_to_its_entry_item_once(self):
        text = self.tool.RUSTDOC["index"].read_text(encoding="utf-8")
        for c in self.ix.caps:
            with self.subTest(code=c.code):
                self.assertEqual(text.count(f"[`{c.code}`](crate::{c.stratum}::"), 1)

    def test_an_item_behind_a_feature_is_linked_through_its_module(self):
        trained = next(c for c in self.ix.caps if c.code == "ARM-TRAINED")
        self.assertEqual(self.tool.entry_link(trained), "[`ARM-TRAINED`](crate::search::arm) (feature `trained`)")
        rational = next(c for c in self.ix.caps if c.code == "NUM-RATIONAL")
        self.assertEqual(self.tool.entry_link(rational), "[`NUM-RATIONAL`](crate::ground::num::Rational)")


class Examples(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tool = load_tool()
        cls.ix = cls.tool.Index()
        cls.count = cls.tool.examples(cls.ix)

    def test_each_capability_has_an_example_or_is_declared_with_its_reason(self):
        self.assertEqual(self.tool.example_problems(self.ix, self.count), [])

    def test_an_entry_of_each_form_is_found(self):
        # module::item, module::Type::method in an impl, module::Enum::Variant
        for code, line in (("NUM-RATIONAL", "pub struct Rational {"), ("ORACLE-HOST", "pub fn evaluate("),
                           ("SOCKET-RECIPE", "Recipe,")):
            with self.subTest(code=code):
                c = next(c for c in self.ix.caps if c.code == code)
                _, lines, i = self.tool.entry_item(c)
                self.assertEqual(lines[i].strip(), line)

    def test_only_a_block_that_runs_is_counted(self):
        doc = [" ```", " run();", " ```", " ```text", " shown", " ```", " ```no_run", " ```", " ```rust", " ```"]
        self.assertEqual(self.tool.runnable(doc), 2)
        self.assertEqual(self.tool.runnable([" ```ignore", " ```", " ```compile_fail", " ```"]), 0)

    def test_every_example_is_under_an_example_heading(self):
        self.assertEqual(self.tool.unheaded_examples(), [])

    def test_an_example_before_its_heading_is_found(self):
        self.assertEqual(self.tool.unheaded([" Adds.", "", " ```", " add();", " ```"]), 1)
        self.assertEqual(self.tool.unheaded([" Adds.", "", " # Example", "", " ```", " add();", " ```"]), 0)
        self.assertEqual(self.tool.unheaded([" # Examples", " ```rust", " ```", " ```", " ```"]), 0)
        # a formula shown as text needs no heading, and a line of a block is never read as a heading
        self.assertEqual(self.tool.unheaded([" ```text", " x = 1", " ```", " ```", " # Example", " ```"]), 1)

    def test_a_missing_example_and_a_stale_declaration_are_refused(self):
        count = dict(self.count, **{"NUM-RATIONAL": 0})
        self.assertEqual(self.tool.example_problems(self.ix, count),
                         ["NUM-RATIONAL: no runnable example on its first entry item, and not declared"])
        self.assertEqual(self.tool.example_problems(self.ix, count, {"NUM-RATIONAL": "a value, shown elsewhere"}), [])
        gained = dict(self.count, **{"NUM-RATIONAL": 1})
        self.assertEqual(self.tool.example_problems(self.ix, gained, {"NUM-RATIONAL": "a value, shown elsewhere"}),
                         ["NUM-RATIONAL: declared without an example, and has 1; remove it from NO_EXAMPLE"])
        self.assertEqual(self.tool.example_problems(self.ix, count, {"NUM-RATIONAL": " ", "NUM-NOTHING": "gone"}),
                         ["NUM-NOTHING: declared, and not a capability", "NUM-RATIONAL: declared without a reason"])


if __name__ == "__main__":
    unittest.main()
