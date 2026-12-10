"""Choosing among k candidates, and the trained arm, from Python.

The candidates are the dispatch reference and two of its faults. The host ranks them on its select part, which costs
no call, and a candidate that does not read or fails a free gate is never kept. The trained arm fits the reference's
architecture on labels of the aim part: it spends no call, the same seed gives the same network, and its rate is exact
in either mode.
"""
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.text import render
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.oracle import Budget, Host
from fastwsp.search.arm import trained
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


if __name__ == "__main__":
    unittest.main()
