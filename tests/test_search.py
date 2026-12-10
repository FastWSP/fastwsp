"""Choosing among k candidates, and the trained arm, from Python.

The candidates are the dispatch reference and two of its faults. The host ranks them on its select part, which costs
no call, and a candidate that does not read or fails a free gate is never kept. The trained arm fits the reference's
architecture on labels of the aim part: it spends no call, and the same seed gives the same network.
"""
import unittest
from fractions import Fraction as F

import corewsp
from corewsp.ground.text import render
from corewsp.make.data import from_rule, split
from corewsp.make.fault import plant
from corewsp.measure.oracle import Budget, Host
from corewsp.search.arm import trained
from corewsp.search.choose import pick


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
        with self.assertRaises(corewsp.OutsideDomain):
            pick(self.host, [])


    def test_the_trained_arm_pays_in_labels_not_calls(self):
        run = trained(self.host, self.table.reference, 64, 300, F(1, 10), 0)
        self.assertEqual((run.reported, run.calls), (F(107, 130), 0))
        with self.assertRaises(corewsp.OutsideDomain):
            trained(self.host, self.table.reference, 0, 300, F(1, 10), 0)


if __name__ == "__main__":
    unittest.main()
