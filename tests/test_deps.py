"""What each capability's code reaches (tools/deps.py): every public item of the core has an owner (T0), no capability
reaches one of a later stratum (T1), rests-on has no loop (T2), every reach is declared rested on or carried and every
carry is reached (T6), and the tool finds what it is for on small cores planted with each fault.
"""
import csv
import importlib.util
import pathlib
import tempfile
import textwrap
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("deps", ROOT / "tools" / "deps.py")
deps = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(deps)


def core(files, caps):
    """A small core in a temporary directory: `files` maps a module path (`ground/a`) to its source, and `caps` lists
    (code, stratum, entry) in the index's order, or (code, stratum, entry, rests_on, carries) with what each declares.
    Gives the Graph the tool builds from it."""
    tmp = pathlib.Path(tempfile.mkdtemp())
    for mod, text in files.items():
        path = tmp / "src" / f"{mod}.rs"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(textwrap.dedent(text))
    with open(tmp / "index.csv", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["code", "stratum", "entry", "rests_on", "carries"][:len(caps[0])])
        w.writerows(caps)
    return deps.Graph(deps.Source(tmp / "src"), tmp / "index.csv")


GROUND = """\
    //! - A-ONE the one: [`one`], [`Unit`], [`LIMIT`], implemented
    pub struct Unit;
    impl Unit {
        pub fn size(&self) -> u8 { helper() }
    }
    fn helper() -> u8 { 1 }
    pub const LIMIT: u8 = 3;
    pub fn one() -> Unit { Unit }
"""

LAW = """\
    //! - B-TWO the two: [`two`], [`kept`], implemented
    use crate::ground::a::{one, Unit};
    pub fn two() -> u8 { one().size() + 1 }
    pub fn kept(u: &Unit) -> bool { true }
    #[cfg(test)]
    mod tests {
        pub fn not_public_api() {}
    }
"""


class TheCore(unittest.TestCase):
    """The laws hold on the core as it is."""

    @classmethod
    def setUpClass(cls):
        cls.g = deps.Graph()

    def test_every_public_item_has_an_owner_and_no_capability_reaches_a_later_stratum(self):
        self.assertEqual(self.g.faults(), [])

    def test_every_reach_is_declared_and_rests_on_has_no_loop(self):
        self.assertIsNotNone(self.g.declared, "the index declares what each capability rests on and carries")
        rests, carries = self.g.declared
        self.assertEqual(sum(map(len, rests.values())), 304)
        self.assertEqual(self.g.rederived(), [])
        # The one loop of the reach (NUM-FLOAT with the network) is carried one way, so rests-on has none.
        self.assertIn("NUM-FLOAT", carries["NET-VALUE"])
        self.assertIn("NET-VALUE", rests["NUM-FLOAT"])

    def test_every_capability_is_in_the_graph(self):
        self.assertEqual(len(self.g.order), len(set(self.g.order)))
        self.assertEqual(set(self.g.edges), set(self.g.order))

    def test_an_item_two_capabilities_name_is_shared_and_makes_no_edge_between_them(self):
        owners = {label: o for _, label, o in self.g.public_items()}
        self.assertEqual(owners["measure/stat::inter_coder"], {"STAT-COHEN-KAPPA", "STAT-SCOTT-PI"})
        self.assertNotIn("STAT-SCOTT-PI", self.g.edges["STAT-COHEN-KAPPA"])
        self.assertNotIn("STAT-COHEN-KAPPA", self.g.edges["STAT-SCOTT-PI"])

    def test_a_tables_digest_is_owned_with_its_bytes(self):
        owners = {label: o for _, label, o in self.g.public_items()}
        for t in ("Table", "Split", "Observed", "SplitGiven"):
            self.assertEqual(owners[f"make/data::{t}::digest"], owners[f"make/data::{t}::bytes"], t)

    def test_a_type_only_edge_is_told_from_a_call(self):
        # REPAIR-WINNOW holds the perceptron's types and calls none of its code (plan's example of carries).
        self.assertEqual(self.g.edges["REPAIR-WINNOW"]["REPAIR-PERCEPTRON"], "type")
        self.assertEqual(self.g.edges["SHRINK-DEAD"]["BOUND-UNIT-STATUS"], "calls")


class Planted(unittest.TestCase):
    """Each fault the tool is for, planted in a small core."""

    CAPS = [("A-ONE", "ground", "a::one"), ("B-TWO", "law", "b::two")]

    def test_a_clean_core_has_no_fault_and_the_edges_it_should(self):
        g = core({"ground/a": GROUND, "law/b": LAW}, self.CAPS)
        self.assertEqual(g.faults(), [])
        # B reaches A by a call through `one` and through the method of a type A owns.
        self.assertEqual(g.edges, {"A-ONE": {}, "B-TWO": {"A-ONE": "calls"}})

    def test_a_public_item_named_by_nothing_is_a_fault(self):
        g = core({"ground/a": textwrap.dedent(GROUND) + "pub fn stray() {}\npub struct Loose;\npub const LONE: u8 = 1;\n",
                  "law/b": LAW}, self.CAPS)
        self.assertEqual(sorted(g.faults()), [
            "T0: the public const ground/a::LONE has no owner",
            "T0: the public fn ground/a::stray has no owner",
            "T0: the public type ground/a::Loose has no owner",
        ])

    def test_a_method_goes_with_its_type_and_a_test_module_is_not_public(self):
        g = core({"ground/a": GROUND, "law/b": LAW}, self.CAPS)
        owners = {label: o for _, label, o in g.public_items()}
        self.assertEqual(owners["ground/a::Unit::size"], {"A-ONE"})
        self.assertNotIn("law/b::not_public_api", owners)

    def test_reaching_a_later_stratum_is_a_fault(self):
        upward = GROUND.replace("pub fn one() -> Unit { Unit }", "pub fn one() -> Unit { crate::law::b::two(); Unit }")
        g = core({"ground/a": upward, "law/b": LAW}, self.CAPS)
        self.assertEqual(g.faults(), ["T1: A-ONE (ground) reaches B-TWO (law), a later stratum"])

    def test_a_name_in_a_capability_line_that_is_no_item_of_its_module_is_a_fault(self):
        g = core({"ground/a": GROUND.replace("[`LIMIT`]", "[`LIMIT`], [`two`]"), "law/b": LAW}, self.CAPS)
        self.assertEqual(g.faults(), ["T0: A-ONE's line in ground/a names two, which is no item of ground/a"])

    def test_a_reach_declared_neither_rested_on_nor_carried_is_a_fault(self):
        caps = [("A-ONE", "ground", "a::one", "", ""), ("B-TWO", "law", "b::two", "", "")]
        g = core({"ground/a": GROUND, "law/b": LAW}, caps)
        self.assertEqual(g.faults(), ["T6: B-TWO reaches A-ONE (calls), and declares it neither rested on nor carried"])
        caps[1] = ("B-TWO", "law", "b::two", "A-ONE", "")
        self.assertEqual(core({"ground/a": GROUND, "law/b": LAW}, caps).faults(), [])
        caps[1] = ("B-TWO", "law", "b::two", "", "A-ONE")
        self.assertEqual(core({"ground/a": GROUND, "law/b": LAW}, caps).faults(), [])

    def test_a_carry_the_code_does_not_reach_is_a_fault_and_a_rest_it_does_not_is_rederived(self):
        caps = [("A-ONE", "ground", "a::one", "", "B-TWO"), ("B-TWO", "ground", "b::two", "A-ONE", "")]
        g = core({"ground/a": GROUND, "ground/b": LAW}, caps)
        self.assertEqual(g.faults(), ["T6: A-ONE declares it carries B-TWO, which its code does not reach"])
        caps[0] = ("A-ONE", "ground", "a::one", "", "")
        caps.append(("C-THREE", "ground", "c::three", "A-ONE", ""))
        g = core({"ground/a": GROUND, "ground/b": LAW, "ground/c": "//! - C-THREE the three: [`three`], implemented\n"
                  "pub fn three() -> u8 { 3 }\n"}, caps)
        self.assertEqual(g.faults(), [])
        self.assertEqual(g.rederived(), [("C-THREE", "A-ONE")])

    def test_resting_on_one_another_is_a_fault(self):
        caps = [("A-ONE", "ground", "a::one", "B-TWO", ""), ("B-TWO", "ground", "b::two", "A-ONE", "")]
        g = core({"ground/a": GROUND, "ground/b": LAW}, caps)
        self.assertEqual(g.faults(), ["T2: A-ONE, B-TWO rest on one another"])

    def test_comments_literals_and_tests_reach_nothing(self):
        quiet = LAW.replace("pub fn two() -> u8 { one().size() + 1 }",
                            'pub fn two() -> u8 { let _ = "one()"; /* one() */ 2 } // one()')
        g = core({"ground/a": GROUND, "law/b": quiet}, self.CAPS)
        # The call through `one` is gone; `kept` still names A's type, so B carries it.
        self.assertEqual(g.edges["B-TWO"], {"A-ONE": "type"})


class Pieces(unittest.TestCase):
    def test_strongly_connected_components_as_tarjan_finds_them(self):
        # Aho, Garey & Ullman 1972, Fig. 1(a): v1 ⇄ v2 ⇄ v3 is one component.
        fig = {"v1": ["v2"], "v2": ["v3", "v1"], "v3": ["v2"]}
        self.assertEqual([sorted(c) for c in deps.components(fig)], [["v1", "v2", "v3"]])
        dag = {"a": ["b", "c"], "b": ["c"], "c": []}
        self.assertEqual(sorted(map(tuple, deps.components(dag))), [("a",), ("b",), ("c",)])
        two = {"a": ["b"], "b": ["a"], "c": ["d"], "d": ["c", "a"]}
        self.assertEqual(sorted(sorted(c) for c in deps.components(two)), [["a", "b"], ["c", "d"]])
        # A component's root is found after every component it reaches.
        self.assertEqual(deps.components({"x": ["y"], "y": []}), [["y"], ["x"]])

    def test_a_long_chain_needs_no_deep_recursion(self):
        n = 50_000
        chain = {i: [i + 1] for i in range(n)}
        self.assertEqual(len(deps.components(chain)), n + 1)
        ring = {i: [(i + 1) % n] for i in range(n)}
        self.assertEqual([len(c) for c in deps.components(ring)], [n])

    def test_a_use_tree_expands_to_paths(self):
        self.assertEqual(deps.expand("crate::a::{b, c::{d, e}}"), ["crate::a::b", "crate::a::c::d", "crate::a::c::e"])
        self.assertEqual(deps.expand("crate::a::b"), ["crate::a::b"])

    def test_scrub_blanks_comments_and_literals_and_keeps_lines_and_lifetimes(self):
        text = 'fn f<\'a>(x: &\'a str) {\n    let s = "a(b)\\"c"; // g()\n    let r = r#"h("i")"#; /* j()\n */ k(\'(\')\n}\n'
        out = deps.scrub(text)
        self.assertEqual(out.count("\n"), text.count("\n"))
        for gone in ("a(b)", "g()", "h(", "j()", "'('"):
            self.assertNotIn(gone, out)
        self.assertIn("<'a>", out)
        self.assertIn("k(", out)


if __name__ == "__main__":
    unittest.main()
