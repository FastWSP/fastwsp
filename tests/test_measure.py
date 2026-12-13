"""The measure stratum from Python: the aim a programmer is handed, the exact re-score, and the statistics of a
comparison: standard errors, the false gain of choosing the best, width against depth, and the gains of a run.

Each closed form is checked against its formula computed here with `Fraction`, and each value is the one the npm
package's tests pin, so the three languages are held to the same answers. The vectors are D5's reference, its hot unit
(unit 3) and its output bias (row 0), on the split drawn with seed 20261204.
"""
import math
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.oracle import Aim, Budget, Host, rescore_exact
from fastwsp.measure.stat import (Gains, depth, gains, offer, random_pick, random_pick_cases, se, se_paired,
                                  se_paired_variance, se_variance, selection_gain, width)
from fastwsp.search.arm import no_edit, reference

SEED = 20261204


class Oracle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.parts = split(cls.table, SEED, 16)
        cls.ref = cls.table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def test_the_aim_shares_the_host_s_budget(self):
        host = Host(self.table, self.parts, Budget(2))
        aim = host.aim
        self.assertIsInstance(aim, Aim)
        self.assertEqual(aim.evaluate(self.ref), (F(1), []))
        self.assertEqual(aim.evaluate(self.hot), (F(109, 255), []))
        self.assertEqual((host.calls, host.remaining, aim.calls, aim.remaining), (2, 0, 2, 0))
        with self.assertRaises(fastwsp.BudgetSpent):
            aim.evaluate(self.ref)

    def test_the_exact_re_score_is_the_share_decided_right(self):
        self.assertEqual(rescore_exact(self.ref, self.table.points), 1)
        self.assertEqual(rescore_exact(self.hot, self.table.points), F(7, 16))
        self.assertEqual(rescore_exact(plant(self.ref, "output_bias", row=0), self.table.points), F(11, 32))


class Statistics(unittest.TestCase):
    def test_the_standard_error_and_its_square(self):
        p, m = F(1, 2), 100
        self.assertEqual(se_variance(p, m), p * (1 - p) / m)
        self.assertEqual(se(p, m), 0.05)
        self.assertEqual(se_variance(F(3, 4), 12), F(1, 64))
        with self.assertRaises(fastwsp.InexactRefused):
            se(0.5, 100)

    def test_the_paired_standard_error_and_its_square(self):
        for w, l, m in [(3, 1, 10), (7, 2, 128)]:
            want = (w + l - F((w - l) ** 2, m)) / m**2
            self.assertEqual(se_paired_variance(w, l, m), want)
            self.assertAlmostEqual(se_paired(w, l, m), math.sqrt(want), places=15)
        # NB §8.1: 7 won and 2 lost on one batch of 128 items.
        self.assertEqual(se_paired_variance(7, 2, 128), F(1127, 2097152))

    def test_the_false_gain_of_choosing_the_best_of_k(self):
        gain, bound = selection_gain(4, F(1, 2), 20, 10, 1)
        self.assertEqual((gain, bound), (F(4, 25), 0.1861648705529517))
        self.assertAlmostEqual(bound, math.sqrt(2 * math.log(4)) * se(F(1, 2), 20), places=15)
        self.assertEqual(selection_gain(4, F(1, 2), 20, 10, 1), (gain, bound))

    def test_width_is_the_offer_and_depth_revises_one_candidate(self):
        q, rho = F(1, 2), F(1, 4)
        for k in range(1, 6):
            self.assertEqual(offer(q, k), 1 - (1 - q) ** k)
            self.assertEqual(width(q, k), offer(q, k))
            self.assertEqual(depth(q, rho, k), 1 - (1 - q) * (1 - rho) ** (k - 1))
        self.assertEqual((width(q, 3), depth(q, rho, 3), depth(q, 0, 3)), (F(7, 8), F(23, 32), q))

    def test_a_pick_at_random_scores_the_share_right(self):
        self.assertEqual(random_pick(F(1, 3), 5), F(1, 3))
        self.assertEqual(random_pick_cases([(1, 2), (0, 3)]), F(1, 4))
        self.assertEqual(random_pick_cases([(2, 3)]), F(2, 3))
        with self.assertRaises(fastwsp.OutsideDomain):
            random_pick_cases([(3, 2)])


class Gained(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        table = from_rule("D5", SEED)
        cls.parts = split(table, SEED, 16)
        cls.table, cls.ref = table, table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def host(self, calls):
        return Host(self.table, self.parts, Budget(calls))

    def test_the_gains_of_one_run_and_of_several(self):
        fields = lambda g: (g.seen, g.true, g.held_out, g.in_place, g.recovery, g.full, g.runs)
        ran = reference(self.host(8), self.hot, self.ref)
        g = gains(ran)
        self.assertIsInstance(g, Gains)
        self.assertEqual(fields(g), (None, F(146, 255), F(69, 130), F(69, 130), F(1), 1, 1))
        both = gains([no_edit(self.host(8), self.hot), ran])
        self.assertEqual(fields(both), (None, F(73, 255), F(69, 260), F(69, 260), F(1, 2), 1, 2))
        with self.assertRaises(fastwsp.OutsideDomain):
            gains([])


if __name__ == "__main__":
    unittest.main()
