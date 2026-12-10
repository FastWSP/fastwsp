"""Bounds, shrinking and the general reader from Python: exact intervals, unit status, each shrink undoing its growth,
readings of networks no compiler wrote, and the smallest reading proved within a class of comparisons.

The network N0 is a fixed 3-4-4-2 relu network with small rational weights. Each shrink is checked against the growth
move it undoes, which must come back weight for weight and name for name, and `drop_dead` against a unit that is dead
on one box and unstable on a larger one.
"""
import unittest
from fractions import Fraction as F

import corewsp
from corewsp.ground.edit import apply
from corewsp.ground.text import parse, render
from corewsp.know.bound import complete, decision_safe, interval, linear, query, unit_status, verify
from corewsp.know.read import general, grade, smallest
from corewsp.know.shrink import drop_dead, drop_identity_layers, drop_unheard, merge_duplicates
from corewsp.make.data import from_rule
from corewsp.make.fault import plant
from corewsp.make.grow import add_identity_layer, add_silent_unit, split_unit

N0 = ("arch 3-4-4-2 relu relu linear\n"
      "L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n"
      "L1.b[:] = [1/2, -1, 1/4, 0]\n"
      "L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n"
      "L2.b[:] = [-1/4, 1/2, 0, 3/4]\n"
      "L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n"
      "L3.b[:] = [0, 1/4]")


def cube(lo, hi):
    return [(F(lo), F(hi))] * 3


class Bounds(unittest.TestCase):
    def setUp(self):
        self.n0 = parse(N0)

    def test_the_interval_is_exact(self):
        self.assertEqual(interval(self.n0, cube(-2, 2)), [(F(-133, 8), F(243, 16)), (F(-235, 32), F(193, 8))])
        layers = interval(self.n0, cube(-2, 2), layers=True)
        self.assertEqual(len(layers), 3)
        self.assertEqual(layers[-1], interval(self.n0, cube(-2, 2)))

    def test_linear_bounds_sit_inside_the_interval(self):
        self.assertEqual(linear(self.n0, cube(-2, 2)), [(F(-133, 8), F(1297, 112)), (F(-1241, 224), F(193, 8))])
        self.assertEqual(linear(self.n0, cube(-2, 2), layers=True)[0], interval(self.n0, cube(-2, 2), layers=True)[0])

    def test_a_decision_is_safe_only_strictly(self):
        line = parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]")
        self.assertFalse(decision_safe(line, [F(1)], F(0)))
        self.assertTrue(decision_safe(line, [F(2)], F(1, 7)))
        self.assertFalse(decision_safe(line, [F(2)], F(1, 6)))
        with self.assertRaises(corewsp.OutsideDomain):
            decision_safe(line, [F(2)], F(-1, 2))

    def test_branch_and_bound_proves_the_exact_maximum(self):
        y0 = ([F(1), F(0)], F(0))
        cert = complete(self.n0, cube(-2, 2), y0)
        self.assertEqual((cert["bound"], cert["x"]), (F(9), [F(2), F(-2), F(2)]))
        self.assertEqual((cert["leaves"], cert["branches"], cert["fixed"]), (71, 70, 74))
        self.assertEqual(verify(self.n0, cube(-2, 2), y0, cert), [])
        self.assertEqual(query(self.n0, cube(-2, 2), y0, F(9)), ("proven", F(9)))
        self.assertEqual(query(self.n0, cube(-2, 2), y0, F(8)), ("counterexample", [F(2), F(-2), F(2)]))
        with self.assertRaises(corewsp.OutsideDomain):
            complete(self.n0, cube(-2, 2), y0, cap=2)

    def test_the_checker_gives_reasons_for_a_forgery(self):
        y0 = ([F(1), F(0)], F(0))
        cert = complete(self.n0, cube(-2, 2), y0)
        self.assertNotEqual(verify(self.n0, cube(-2, 2), y0, dict(cert, bound=cert["bound"] - F(1, 1000))), [])
        tag, active, _ = cert["tree"] if cert["tree"][0] == "branch" else (None, None, None)
        self.assertEqual(tag, "branch")
        reasons = verify(self.n0, cube(-2, 2), y0, dict(cert, tree=("branch", active)))
        self.assertEqual(len(reasons), 1)
        self.assertIn("missing a child", reasons[0])

    def test_unit_status_names_each_relu_unit(self):
        self.assertEqual(unit_status(self.n0, cube(-2, 2)), [["unstable"] * 4, ["unstable"] * 4, None])
        self.assertNotIn("unstable", sum(unit_status(self.n0, cube(0, 0))[:2], []))

    def test_a_bad_box_or_a_float_is_refused(self):
        with self.assertRaises(corewsp.OutsideDomain):
            interval(self.n0, cube(-2, 2)[:2])
        with self.assertRaises(corewsp.OutsideDomain):
            interval(self.n0, cube(2, -2))
        with self.assertRaises(corewsp.InexactRefused):
            interval(self.n0, [(-2.0, 2.0)] * 3)


class Shrinks(unittest.TestCase):
    def setUp(self):
        self.n0 = parse(N0)

    def test_each_shrink_undoes_its_growth_exactly(self):
        grown = [
            (add_silent_unit(self.n0, "L1", [F(1), F(-2), F(3)], F(-3)), drop_unheard),
            (split_unit(self.n0, "L2", 2), merge_duplicates),
            (add_identity_layer(self.n0, "L1"), drop_identity_layers),
            (add_identity_layer(self.n0, "L1", paired=True), drop_identity_layers),
        ]
        for net, shrink in grown:
            self.assertEqual(render(shrink(net)), render(self.n0), shrink.__name__)

    def test_a_dead_unit_goes_on_its_box_only(self):
        dead = apply(add_silent_unit(self.n0, "L1", [F(1)] * 3, F(-7)), "L2.W[:, 4] = [9, -9, 9, -9]")
        self.assertEqual(render(drop_dead(dead, cube(-2, 2))), render(self.n0))
        self.assertEqual(render(drop_dead(dead, cube(-2, 3))), render(dead))


class GeneralReader(unittest.TestCase):
    D5 = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"

    def test_it_reads_the_reference_and_its_faults(self):
        table = from_rule("D5")
        self.assertEqual(str(general(table.reference, table.domain)), self.D5)
        hot = plant(table.reference, "hot_unit", unit=3)
        r = general(hot, table.domain)
        self.assertEqual(str(r), "if x0 < 2: 1\nelif x1 >= 2: 0\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1")
        self.assertEqual(grade(r, hot, table.domain), (1, 4))
        self.assertIsNone(general(hot, table.domain, cap=3))

    def test_a_network_no_compiler_wrote(self):
        net = parse("arch 1-1-2 relu linear\nL1.W[:, :] = [1]\nL1.b[:] = [-2]\nL2.W[:, :] = [0, 1]\nL2.b[:] = [1/2, 0]")
        self.assertEqual(str(general(net, [[0, 1, 2, 3, 4]])), "if x0 >= 3: 1\nelse: 0")
        with self.assertRaises(corewsp.InexactRefused):
            general(net, [[0.5, 1]])

    def test_the_smallest_reading_is_proved_within_its_class(self):
        table = from_rule("D5")
        lower, best, exact = smallest(table.reference, table.domain, weight=1, cap=4)
        self.assertEqual((lower, str(best), exact),
                         (3, "if x0 < 2: 1\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1", True))
        self.assertEqual(grade(best, table.reference, table.domain), (1, 3))
        lower, best, exact = smallest(table.reference, table.domain, cap=2)
        self.assertEqual((lower, str(best), exact), (3, self.D5, False))
        for weight in (0, 10, -1, True):
            with self.assertRaises(corewsp.OutsideDomain):
                smallest(table.reference, table.domain, weight=weight, cap=1)
        for cap in (-1, True, 1.0):
            with self.assertRaises(corewsp.OutsideDomain):
                smallest(table.reference, table.domain, cap=cap)
            with self.assertRaises(corewsp.OutsideDomain):
                general(table.reference, table.domain, cap=cap)


if __name__ == "__main__":
    unittest.main()
