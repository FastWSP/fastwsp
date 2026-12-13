"""The ground stratum from Python: an interval of doubles that holds its exact value, the bound on float mode's error,
a seed's stream, an edit as a difference and as a projection, the validity gates and the spot check.

The vectors are D5's reference and its hot unit (unit 3). Each value is the one the npm package's tests pin, so the
three languages are held to the same answers.
"""
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.edit import Edit, apply, diff, project_out
from fastwsp.ground.gate import check, spot_check
from fastwsp.ground.num import Interval, float_error
from fastwsp.ground.seed import Seed
from fastwsp.ground.text import parse, render
from fastwsp.make.data import from_rule
from fastwsp.make.fault import plant

SEED = 20261204


class Ground(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.ref = cls.table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def test_an_interval_of_doubles_holds_its_exact_value(self):
        a = Interval(1.0, 2.0)
        self.assertEqual((a.lo, a.hi, a.contains(F(3, 2)), a.contains(3), str(a)), (1.0, 2.0, True, False, "[1e0, 2e0]"))
        third = Interval.of(F(1, 3))
        self.assertEqual((third.lo, third.hi, third.contains(F(1, 3))), (0.3333333333333333, 0.33333333333333337, True))
        self.assertLess(third.lo, F(1, 3))
        self.assertGreater(third.hi, F(1, 3))
        near = Interval.around(1, F(1, 1000))
        self.assertEqual((near.lo, near.hi), (0.999, 1.0010000000000001))
        self.assertEqual((Interval.of(3).lo, Interval.of(3).hi), (3.0, 3.0))
        self.assertEqual(a, Interval(1.0, 2.0))
        self.assertNotEqual(a, Interval(1.0, 3.0))
        for lo, hi in [(2.0, 1.0), (float("nan"), 1.0)]:
            with self.assertRaisesRegex(fastwsp.OutsideDomain, "is not a finite interval with lo ≤ hi"):
                Interval(lo, hi)

    def test_float_mode_error_is_bounded_and_zero_where_every_value_is_a_double(self):
        self.assertEqual(float_error(self.ref, self.table.domain), 0)
        third = parse("arch 1-1 linear\nL1.W[:, :] = [1/3]\nL1.b[:] = [1/10]")
        self.assertEqual(float_error(third, [[0, 1, 3]]), 3.053113317719185e-16)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "the crate's tanh has no proven error bound yet"):
            float_error(parse("arch 1-1 tanh\nL1.W[:, :] = [1]\nL1.b[:] = [0]"), [[0]])

    def test_a_seed_names_its_stream_and_draws_the_same_every_time(self):
        s = Seed(SEED)
        self.assertEqual((s.value, repr(s)), (SEED, f"Seed({SEED})"))
        first = s.draw("arm.search", 0)
        self.assertEqual(Seed(SEED).draw("arm.search", 0), first)
        self.assertNotEqual(s.draw("arm.search", 1), first)
        self.assertNotEqual(s.draw("sym.copy", 0), first)
        self.assertEqual(Seed(7).draw("net.random", 0), 137845189797195496)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "-1 is below 0"):
            Seed(-1)
        with self.assertRaises(fastwsp.Overflow):
            Seed(2**64)

    def test_an_edit_is_the_difference_and_applies_whole(self):
        e = diff(self.ref, self.hot)
        self.assertIsInstance(e, Edit)
        self.assertEqual((str(e), len(e)), ("L1.W[3, 1] = 20\nL1.b[3] = -20", 2))
        self.assertEqual(Edit(str(e)), e)
        self.assertEqual(apply(self.ref, e), self.hot)
        self.assertEqual(len(diff(self.ref, self.ref)), 0)

    def test_a_projection_removes_a_direction_exactly(self):
        e = project_out(self.ref, "L1", [1, 1, 0, 0, 0, 0], [0, 1])
        self.assertEqual((str(e), len(e)), ("L1.W[:, 0] = [0, 0, 0, 0, 1, 1]", 1))
        self.assertEqual(apply(self.ref, e).weights("L1")[:8], [0, 0, 0, 0, 0, 0, 0, 1])
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "d is zero, so it names no direction"):
            project_out(self.ref, "L1", [0, 0, 0, 0, 0, 0], [0])

    def test_the_gates_name_what_fails_and_never_raise(self):
        self.assertEqual(check(self.ref, 3, 3, 57), [])
        self.assertEqual(check(render(self.ref), 3, 3, 56), ["size"])
        self.assertEqual(check("nonsense", 3, 3, 57), ["shape"])
        self.assertEqual(check(self.ref, 3, 2, 57), ["shape"])

    def test_the_spot_check_names_each_case_got_wrong(self):
        wrong = spot_check(self.hot, self.table.points)
        self.assertEqual((len(wrong), wrong[:3]), (288, [144, 145, 146]))
        self.assertEqual(spot_check(self.ref, self.table.points), [])
        self.assertEqual(spot_check(self.ref, [((0, 2, 5), [1, 10, 0]), ((0, 2, 5), [1, 10, 1])]), [1])


if __name__ == "__main__":
    unittest.main()
