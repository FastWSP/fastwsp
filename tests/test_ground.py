"""The ground stratum from Python: an interval of doubles that holds its exact value, the bound on float mode's error,
a seed's stream, an edit as a difference and as a projection, the validity gates and the spot check, and a network
scaled to whole weights, exact in floats under its bound: at every point of D1 to D8 under seeds 0 to 99, and of the
timing run's five networks (tools/timing.py).

The vectors are D5's reference and its hot unit (unit 3). Each value is the one the npm package's tests pin, so the
three languages are held to the same answers.
"""
import sys
import unittest
from fractions import Fraction as F
from pathlib import Path

import fastwsp
from fastwsp.ground.edit import Edit, apply, diff, project_out
from fastwsp.ground.gate import check, spot_check
from fastwsp.ground.net import Network, Scaled, forward, scaled
from fastwsp.ground.num import Interval, float_error
from fastwsp.ground.seed import Seed
from fastwsp.ground.text import parse, render
from fastwsp.make.data import from_rule
from fastwsp.make.fault import plant

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import timing  # noqa: E402

SEED = 20261204
TABLES = ["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8"]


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

# A 2-2-1 network of fractions, relu then linear; the same in the Rust unit tests and the Node test.
FRACTIONS = parse(
    "arch 2-2-1 relu linear\n"
    "L1.W[:, :] = [1/2, -1/3, 2/5, 1/7]\nL1.b[:] = [1/5, -1/4]\n"
    "L2.W[:, :] = [3/4, -5/6]\nL2.b[:] = [1/9]"
)


class ScaledNetwork(unittest.TestCase):
    def holds(self, what, net, domain, points):
        """Holds net scaled over domain to the law at each point: whole weights, a bound under 2**53,
        N'(D x) = C N(x), and floats giving N(x) exactly. Returns how many points it held."""
        s = scaled(net, domain)
        self.assertTrue(all(w.denominator == 1 for w in s.network.weights()), what)
        self.assertTrue(s.exact, f"{what}: its bound {s.bound} reaches 2**53")
        for x in points:
            want = forward(net, x)
            self.assertEqual(forward(s.network, [v * s.input_scale for v in x]), [v * s.scale for v in want],
                             f"{what} at {x}")
            self.assertEqual(s.forward(x), want, f"{what} at {x}")
        return len(points)

    def test_every_table_scales_to_c_times_its_outputs_under_every_seed(self):
        held = 0
        for seed in range(100):
            for name in TABLES:
                t = from_rule(name, seed)
                held += self.holds(f"{name} under seed {seed}", t.reference, t.domain, [x for x, _ in t.points])
        # 16 + 32 + 4 + 64 + 512 + 256 + 100 + 65 points a seed.
        self.assertEqual(held, 1049 * 100)

    def test_every_timing_network_scales_to_c_times_its_outputs(self):
        points = timing.points()
        for kind, nums, dens in timing.KINDS:
            net = Network.random(timing.WIDTHS, timing.SEED, nums, dens)
            self.assertEqual(self.holds(kind, net, [range(6)] * timing.WIDTHS[0], points), 1000)

    def test_a_scaled_network_has_whole_weights_and_gives_c_times_the_outputs(self):
        domain = [[0, F(1, 2), 1, F(3, 2)], [-2, 0, 3]]
        s = scaled(FRACTIONS, domain)
        self.assertIsInstance(s, Scaled)
        # D = 2; d_1 = lcm(2, 3, 5, 7) = 210; d_2 = lcm(4, 6, 3) = 12, since 420 / 9 = 140/3. C = 2 * 210 * 12.
        self.assertEqual((s.input_scale, s.scale, s.exact), (2, 5040, True))
        self.assertTrue(all(w.denominator == 1 for w in s.network.weights()))
        for a in domain[0]:
            for b in domain[1]:
                want = forward(FRACTIONS, [a, b])
                self.assertEqual(forward(s.network, [a * 2, b * 2]), [v * 5040 for v in want])
                self.assertEqual(s.forward([a, b]), want)
        self.assertEqual(repr(s), f"Scaled(scale=5040, input_scale=2, bound={s.bound}, exact=True)")
        self.assertEqual(s, scaled(FRACTIONS, domain))

    def test_it_refuses_what_its_bound_does_not_hold(self):
        s = scaled(FRACTIONS, [[0, 1], [0, 1]])
        for x in ([2, 0], [F(1, 2), 0], [0]):
            with self.assertRaises(fastwsp.OutsideDomain):
                s.forward(x)
        with self.assertRaises(fastwsp.OutsideDomain):
            scaled(parse("arch 1-1 tanh\nL1.W[:, :] = [1]\nL1.b[:] = [0]"), [[0]])
        with self.assertRaises(fastwsp.OutsideDomain):
            scaled(FRACTIONS, [[0], []])
        # 2**27 * 2**27 reaches 2**54: scaled, and its float path refused.
        wide = parse(f"arch 1-1 linear\nL1.W[:, :] = [{2**27}]\nL1.b[:] = [0]")
        s = scaled(wide, [[0, 2**27]])
        self.assertEqual((s.bound, s.exact), (2**54, False))
        with self.assertRaises(fastwsp.InexactRefused):
            s.forward([1])
        s = scaled(wide, [[0, 2**25]])
        self.assertEqual((s.bound, s.exact, s.forward([2**25])), (2**52, True, [2**52]))
        far = parse(f"arch 1-1-1 relu linear\nL1.W[:, :] = [1/{2**100}]\nL1.b[:] = [0]\n"
                    f"L2.W[:, :] = [1/{3**40}]\nL2.b[:] = [0]")
        with self.assertRaises(fastwsp.Overflow):
            scaled(far, [[0]])
