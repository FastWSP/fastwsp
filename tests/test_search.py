"""Choosing among k candidates, the arms and the repairs, from Python.

The candidates are the dispatch reference and two of its faults. The host ranks them on its select part, which costs
no call, and a candidate that does not read or fails a free gate is never kept. The trained arm fits the reference's
architecture on labels of the aim part: it spends no call, the same seed gives the same network, and its rate is exact
in either mode.

The arms run their whole loop on the host: the reference and the placebo spend no call, random search spends the
budget, and each run is the one the npm package's tests pin. The repairs find the output bias by structure, and the
structure reader's reading of the reference is already the specification.
"""
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.text import render
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.oracle import Budget, Host
from fastwsp.know.read import RuleList
from fastwsp.search.arm import placebo, random_search, reference, trained
from fastwsp.search.repair import from_reading, invisible, invisible_candidates, visible
from fastwsp.search.choose import pick


class Search(unittest.TestCase):
    def setUp(self):
        table = from_rule("D5")
        self.host = Host(table, split(table, seed=20261204), budget=Budget(0))
        self.table = table
        self.d5 = render(table.reference)
        self.hot = render(plant(table.reference, "hot_unit", unit=3))

    def test_the_best_on_select_is_kept(self):
        self.assertEqual(pick(self.host, [self.hot, self.d5]), 1)
        self.assertEqual(pick(self.host, [self.d5, self.d5]), 0)
        self.assertEqual(pick(self.host, ["not a network", self.hot]), 1)
        self.assertIsNone(pick(self.host, ["not a network", "arch 3-2 linear"]))
        self.assertEqual(self.host.calls, 0)

    def test_no_candidates_is_refused(self):
        with self.assertRaises(fastwsp.OutsideDomain):
            pick(self.host, [])

    def test_the_trained_arm_pays_in_labels_not_calls(self):
        run = trained(self.host, self.table.reference, 64, 300, F(1, 10), 0)
        self.assertEqual((run.reported, run.calls), (F(107, 130), 0))
        self.assertEqual(render(run.final).splitlines()[0], self.d5.splitlines()[0])
        for mode in ("exact", "float"):
            host = Host(self.table, split(self.table, seed=20261204), budget=Budget(0), mode=mode)
            with self.assertRaises(fastwsp.InexactRefused) as refusal:
                trained(host, self.table.reference, 8, 10, 0.1, 0)
            self.assertNotIn("exact mode", str(refusal.exception))
            self.assertIn("give an int or a Fraction", str(refusal.exception))
            self.assertEqual(trained(host, self.table.reference, 8, 10, F(1, 10), 0).calls, 0)
        with self.assertRaises(fastwsp.OutsideDomain):
            trained(self.host, self.table.reference, 0, 300, F(1, 10), 0)


class Arms(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", 20261204)
        cls.parts = split(cls.table, 20261204, 16)
        cls.ref = cls.table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def host(self, calls):
        return Host(self.table, self.parts, Budget(calls))

    @staticmethod
    def shown(run):
        return run.calls, run.seen, run.aim, run.held_out, run.reported, run.ceiling

    def test_the_reference_arm_puts_the_reference_in_place_for_no_call(self):
        run = reference(self.host(8), self.hot, self.ref)
        self.assertEqual(run.final, self.ref)
        self.assertEqual(self.shown(run), (0, None, (F(109, 255), F(1)), (F(61, 130), F(1)), F(1), F(1)))

    def test_the_placebo_edits_at_random_and_scores_nothing(self):
        run = placebo(self.host(8), self.hot, 2, 7)
        self.assertEqual(self.shown(run), (0, None, (F(109, 255), F(31, 51)), (F(61, 130), F(42, 65)), F(42, 65), F(1)))
        self.assertEqual(placebo(self.host(8), self.hot, 2, 7).final, run.final)

    def test_random_search_spends_the_budget_and_keeps_its_best(self):
        run = random_search(self.host(8), self.hot, 2, 7)
        self.assertEqual(self.shown(run), (8, (F(109, 255), F(137, 255)), (F(109, 255), F(137, 255)),
                                           (F(61, 130), F(7, 13)), F(7, 13), F(1)))
        self.assertEqual(random_search(self.host(8), self.hot, 2, 7).final, run.final)
        self.assertEqual(random_search(self.host(0), self.hot, 2, 7).final, self.hot)


class Repairs(unittest.TestCase):
    SPEC = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"

    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", 20261204)
        cls.ref = cls.table.reference
        cls.bias = plant(cls.ref, "output_bias", row=0)
        cls.spec = RuleList(cls.SPEC, 3, 3)

    def test_a_visible_fault_is_repaired_by_structure(self):
        self.assertEqual(visible(self.bias, self.spec, self.table.domain), (self.ref, ("program", "L3.b[0] = 1")))

    def test_an_invisible_repair_tries_each_transposition_in_order(self):
        self.assertEqual(invisible(self.bias, self.spec, self.table.domain), (None, None))
        candidates = invisible_candidates(self.ref)
        self.assertEqual((len(candidates), candidates[0][1]), (6, ("outputs", [1, 0, 2])))
        swapped = plant(self.ref, "swapped_outputs", rows=(0, 1))
        fixed, move = invisible(swapped, self.spec, self.table.domain)
        self.assertEqual((fixed, move), (self.ref, ("outputs", [1, 0, 2])))

    def test_the_reading_of_a_network_that_meets_its_specification_needs_no_renaming(self):
        self.assertEqual(from_reading(self.ref, self.spec, self.table.domain), (self.ref, None))


if __name__ == "__main__":
    unittest.main()
