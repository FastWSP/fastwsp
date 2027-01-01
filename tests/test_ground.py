"""The ground stratum from Python: an interval of doubles that holds its exact value, the bound on float mode's error,
a seed's stream, an edit as a difference and as a projection, the validity gates and the spot check, a block of exact
numbers in its canonical form, read in place, a binary logarithm and a cosine in fixed point checked exactly against
their definitions with Fractions, int8 codes of vectors with their scales, similarity and bound checked the same way,
linear programs answered with certificates that Fractions check apart from verify, sets held as bitsets against
Python's sets, and a network scaled to whole
weights, exact in floats under its bound: at every point of D1 to D8 under seeds 0 to 99, and of the timing run's five
networks (tools/timing.py).

The vectors are D5's reference and its hot unit (unit 3). Each value is the one the npm package's tests pin, so the
three languages are held to the same answers.
"""
import ctypes
import hashlib
import math
import random
import struct
import sys
import unittest
from array import array
from fractions import Fraction as F
from pathlib import Path

import fastwsp
from fastwsp import GrammarError, OutsideDomain, Overflow
from fastwsp.ground.bits import Bits
from fastwsp.ground.block import Block
from fastwsp.ground.edit import Edit, apply, diff, project_out
from fastwsp.ground.gate import check, spot_check
from fastwsp.ground.graph import Propagated, Rows, propagate
from fastwsp.ground.lp import maximize, verify
from fastwsp.ground.net import Network, Scaled, forward, scaled
from fastwsp.ground.num import Interval, Rational, cos_fixed, float_error, log2_fixed
from fastwsp.ground.seed import Seed
from fastwsp.ground.text import parse, render
from fastwsp.ground.vec import Int8Vectors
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

    def test_interval_mode_holds_up_to_the_largest_double_and_refuses_past_it(self):
        # Each layer multiplies by 2^125: eight reach 2^1000, inside the doubles; a ninth leaves them.
        def chain(layers):
            return parse(f"arch {'-'.join(['1'] * (layers + 1))} {' '.join(['relu'] * layers)}\n"
                         + "\n".join(f"L{k}.W[:, :] = [{2**125}]" for k in range(1, layers + 1)))
        (y,) = forward(chain(8), [1], "interval", 0)
        self.assertTrue(y.lo <= 2.0**1000 <= y.hi and y.hi < 2.0**1001)
        with self.assertRaises(Overflow) as e:
            forward(chain(9), [1], "interval", 0)
        self.assertEqual(e.exception.operation, "interval multiplication")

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

    def test_a_diff_applied_gives_the_other_network(self):
        for s in range(40):
            widths = [3, 4, 2] if s % 2 == 0 else [2, 5, 3, 1]
            a, b = Network.random(widths, 2 * s), Network.random(widths, 2 * s + 1)
            self.assertEqual(apply(a, str(diff(a, b))), b, s)
            self.assertEqual(apply(b, diff(b, a)), a, s)
            self.assertEqual(len(diff(a, a)), 0)
            self.assertEqual(apply(a, diff(a, a)), a)

    def test_the_ends_of_i128_read_back_as_they_are_written(self):
        """A rational's numerator runs from -2**127 to 2**127 - 1, and its text, a network's and an edit's read back as
        they are written at both ends; a number past either end is refused, never wrapped."""
        least, most = -2**127, 2**127 - 1
        for v in (F(least), F(most), F(least + 1), F(least, most), F(least, 3), F(most, 2), F(1, most), F(-1, most)):
            r = Rational.parse(str(Rational(v.numerator, v.denominator)))
            self.assertEqual((r.numerator, r.denominator), (v.numerator, v.denominator))
        r = Rational.parse("-17014118346046923173168730371588410572.8")
        self.assertEqual(F(r.numerator, r.denominator), F(least, 10))
        for text in (f"{least - 1}", f"{most + 1}", f"{least - 1}/2", f"1/{most + 1}",
                     "-17014118346046923173168730371588410572.9", f"{-2**128}"):
            with self.assertRaisesRegex(Overflow, "reading a rational", msg=text):
                Rational.parse(text)
        net = Network.random([2, 3, 2], SEED, [least, most, -1, 1], [1, 3, most])
        self.assertIn(str(least), render(net))
        for layout in ("dense", "sparse", None):
            self.assertEqual(parse(render(net, layout)), net)
        zero = Network.zeros_like(net)
        e = diff(zero, net)
        self.assertEqual(apply(zero, Edit(str(e))), net)
        self.assertEqual(apply(zero, str(e)), net)
        self.assertEqual(apply(zero, e), net)
        with self.assertRaisesRegex(GrammarError, "a number too large for 128 bits"):
            parse(render(net).replace(str(least), str(least - 1)))

    def test_wide_layers_and_long_lists_draw_the_networks_they_drew_before(self):
        """Each digest is the SHA-256 of the network's text as 0.8.6 drew it, before a wide layer found its kept units
        by key and the values were counted only up to the widest layer's units (0.8.7): saturated layers, units whose
        keys collide, 2/2 as 1, a count that must run to the end, a long list cut short, and the ends of i128."""
        least, most = -2**127, 2**127 - 1
        cases = [
            ([2, 125, 1], [1, 2, 3, 4, 5], [1], "1a4f1fc8d7056d2e35c43b68d72c9e6d4e1a25764ba7b84853018936d05d0f2a"),
            ([9, 1000, 1], [1, 2], [1], "c9c3d288ae998b267bad0593fc919a4dcd57a7bfba0e2ea13d77e56b4ddbf71f"),
            ([3, 81, 1], [1, 2], [1, 2], "e23197b7b58096f42b3a679d453f3d6b6b2ed8c387c02b7882e054755e35fc64"),
            ([1, 144], list(range(1, 13)), [1], "706b7a17fc8a0a489cdb8f4ead1489fe595ea37f742d2405822d50e7ccbe9a91"),
            ([1, 1, 1], [n for n in range(-2000, 2001) if n], list(range(1, 41)),
             "48bbc385f1621e8c639de4d0acd61dddc087d92ba8b978bd95a2ec6f844dba80"),
            ([2, 100, 1], [least, most, -1, 1], [1, most], "35973b7b0c8f7c0e053a097f911c36e0293720d30da6ecd04dd00ee0cffbeb2d"),
        ]
        for widths, nums, dens, digest in cases:
            net = Network.random(widths, 20261220, nums, dens)
            self.assertEqual(hashlib.sha256(render(net).encode()).hexdigest(), digest, widths)
            for w, b, _ in net.layers():
                self.assertEqual(len({(*row, bias) for row, bias in zip(w, b)}), len(b), widths)
        with self.assertRaisesRegex(OutsideDomain, "12 distinct values cannot give 145 distinct units of 1 input"):
            Network.random([1, 145], 20261220, list(range(1, 13)), [1])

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

    def test_the_floor_ceiling_truncation_and_int_of_a_rational_are_exact(self):
        # A float would put the floor of 2^100 + 1 one below; each is read from the exact value, as Fraction does.
        lo, hi = -2**127, 2**127 - 1
        values = [F(2**100 + 1), F(-(2**100) - 1), F(lo), F(hi), F(lo, 3), F(hi, 2), F(-7, 2), F(7, 2), F(0)]
        values += [F(p, q) for p in range(-40, 41, 7) for q in range(1, 9)]
        for v in values:
            r = Rational(v.numerator, v.denominator)
            for f in (math.floor, math.ceil, math.trunc, int, round):
                self.assertIs(type(f(r)), int)
                self.assertEqual(f(r), f(v), (v, f))
        self.assertEqual(math.floor(Rational(2**100 + 1)), 2**100 + 1)
        self.assertNotEqual(math.floor(float(Rational(2**100 + 1))), 2**100 + 1)


if __name__ == "__main__":
    unittest.main()

# A 2-2-1 network of fractions, relu then linear; the same in the Rust unit tests and the Node test.
FRACTIONS = parse(
    "arch 2-2-1 relu linear\n"
    "L1.W[:, :] = [1/2, -1/3, 2/5, 1/7]\nL1.b[:] = [1/5, -1/4]\n"
    "L2.W[:, :] = [3/4, -5/6]\nL2.b[:] = [1/9]"
)



class Blocks(unittest.TestCase):
    def test_a_block_is_held_in_its_canonical_form(self):
        b = Block.from_i32([2, 3], array("i", [2, -4, 6, 8, 10, 12]), 14)
        self.assertEqual((b.shape, b.kind, b.denominator, len(b)), ([2, 3], "i32", 7, 6))
        self.assertEqual(b.values(), [F(n, 7) for n in (1, -2, 3, 4, 5, 6)])
        self.assertEqual((b.rows()[1], b.value(1)), ([F(4, 7), F(5, 7), F(6, 7)], F(-2, 7)))
        self.assertEqual(repr(b), 'Block(kind="i32", shape=[2, 3], denominator=7)')
        # The same numbers given any other way are the same block: equal, and the same hash, bytes and digest.
        for same in (Block.from_i32([2, 3], [1, -2, 3, 4, 5, 6], 7), Block.from_i64([2, 3], array("q", [1, -2, 3, 4, 5, 6]), 7),
                     Block.from_rationals([2, 3], b.values())):
            self.assertEqual((same, hash(same), same.bytes(), same.digest()), (b, hash(b), b.bytes(), b.digest()))
        wide = Block.from_i64([2], [1 << 40, 2], 4)
        self.assertEqual((wide.kind, wide.denominator, wide.values()), ("i64", 2, [F(1 << 38), F(1, 2)]))
        self.assertEqual((Block.from_i32([2], [0, 0], 9).denominator, Block.from_i32([0, 3], []).rows()), (1, []))

    def test_the_bytes_are_a_padded_header_then_the_numerators(self):
        b = Block.from_i32([2, 3], [1, -2, 3, 4, 5, 6], 7)
        data = b.bytes()
        self.assertEqual((data[:16], data[16:]), (b"block i32 2x3 7\n", struct.pack("<6i", 1, -2, 3, 4, 5, 6)))
        self.assertEqual((Block.read(data), b.digest()), (b, hashlib.sha256(data).hexdigest()))
        self.assertEqual(Block.from_i64([1], [1 << 40]).bytes(), b"block i64 1 1  \n" + struct.pack("<q", 1 << 40))
        with self.assertRaisesRegex(OutsideDomain, "not in its canonical form"):
            Block.read(b"block i32 2 4  \n" + struct.pack("<2i", 2, 4))
        with self.assertRaisesRegex(OutsideDomain, "padded to a multiple of 8 bytes"):
            Block.read(b"block i32 2 3\n" + struct.pack("<2i", 1, 2))

    def test_numpy_reads_the_numerators_in_place(self):
        # numpy.asarray(block) reads this: the numerators where the block holds them, read-only, so nothing is copied.
        order = "<" if sys.byteorder == "little" else ">"
        b = Block.from_i32([2, 3], [1, -2, 3, 4, 5, 6], 7)
        face = b.__array_interface__
        address, read_only = face["data"]
        self.assertEqual((face["version"], face["shape"], face["typestr"], read_only), (3, (2, 3), order + "i4", True))
        self.assertEqual(ctypes.string_at(address, 24), struct.pack(order + "6i", 1, -2, 3, 4, 5, 6))
        self.assertEqual(b.__array_interface__["data"][0], address)
        self.assertEqual(Block.from_i64([1], [1 << 40]).__array_interface__["typestr"], order + "i8")

    def test_what_a_block_refuses(self):
        with self.assertRaisesRegex(OutsideDomain, "the shape 2x2 has 4 places and there are 3 numerators"):
            Block.from_i32([2, 2], [1, 2, 3])
        with self.assertRaisesRegex(OutsideDomain, "a block has at least one dimension"):
            Block.from_i32([], [])
        with self.assertRaisesRegex(OutsideDomain, "the denominator is 0; it is positive"):
            Block.from_i64([1], [1], 0)
        with self.assertRaisesRegex(OutsideDomain, "1.5 is not a whole number"):
            Block.from_i32([1], [1.5])
        with self.assertRaisesRegex(OutsideDomain, "place 2 of a block of 2"):
            Block.from_i32([2], [1, 2]).value(2)
        for overflow in (lambda: Block.from_i32([1], [1 << 31]), lambda: Block.from_i32([1], [1], 1 << 63),
                         lambda: Block.from_rationals([1], [F(1, 1 << 63)])):
            with self.assertRaises(Overflow):
                overflow()

class FixedPoint(unittest.TestCase):
    """NUM-LOG2-FIXED and NUM-COS-FIXED, checked exactly: r <= floor(log2(x) 2^f) <= r + 1 is
    2^r <= x^(2^f) < 2^(r + 2), and c = floor(|cos| 2^f) is c^2 na nb <= d^2 4^f < (c + 1)^2 na nb."""

    def test_the_logarithm_is_the_floor_or_one_below(self):
        seed = Seed(20261217)
        for k in range(400):
            num = seed.draw("check.log2.num", k) % (1 << (1 + k % 60)) + 1
            den = seed.draw("check.log2.den", k) % (1 << (1 + (k * 7) % 60)) + 1
            x = F(num, den)
            for f in range(0, 9):
                r = log2_fixed(x, f)
                power = x ** (1 << f)
                self.assertTrue(F(2) ** r <= power < F(2) ** (r + 2), (x, f, r))
        self.assertEqual(log2_fixed(F(3, 2), 16), 38336)

    def test_the_logarithm_is_exact_at_every_power_of_two(self):
        for e in range(-126, 127):
            for f in (0, 16, 48):
                self.assertEqual(log2_fixed(F(2) ** e, f), e << f)

    def test_an_enclosure_and_a_logarithm_are_pinned_to_the_bit(self):
        """The doubles either side of a rational, each written in hex, found by division in whole numbers however
        large or small the value; and the logarithm at 48 places at the extremes of i128."""
        m = (1 << 127) - 1
        for x, lo, hi in [
            (F(1, 3), "0x1.5555555555555p-2", "0x1.5555555555556p-2"),
            (F(-1, 10), "-0x1.999999999999ap-4", "-0x1.9999999999999p-4"),
            (F((1 << 60) - 1), "0x1.fffffffffffffp+59", "0x1.0000000000000p+60"),
            (F(1, m), "0x1.0000000000000p-127", "0x1.0000000000001p-127"),
            (F(m, 3), "0x1.5555555555555p+125", "0x1.5555555555556p+125"),
            (F(1 << 100, (1 << 99) + 1), "0x1.fffffffffffffp+0", "0x1.0000000000000p+1"),
            (F(-7, 1 << 70), "-0x1.c000000000000p-68", "-0x1.c000000000000p-68"),
            (F(m), "0x1.fffffffffffffp+126", "0x1.0000000000000p+127"),
            (F(-m - 1), "-0x1.0000000000000p+127", "-0x1.0000000000000p+127"),
            (F(1, ((1 << 53) + 3) << 22), "0x1.ffffffffffffdp-76", "0x1.ffffffffffffep-76"),
            (F(5, (1 << 61) + 1), "0x1.3ffffffffffffp-59", "0x1.4000000000000p-59"),
        ]:
            i = Interval.of(x)
            self.assertEqual((i.lo.hex(), i.hi.hex()), (lo, hi), x)
        for x, r in [
            (F(m), 35747322042253311),
            (F(1, m), -35747322042253312),
            (F(m, m - 1), 0),
            (F(3, 1 << 100), -27701370388087850),
            (F((1 << 64) - 1), 18014398509481983),
            (F(m, 3), 35301194759275561),
            (F(12345678901234567890123, 98765), 15986290239400439),
        ]:
            self.assertEqual(log2_fixed(x, 48), r, x)

    def test_a_value_of_any_size_lies_between_two_adjacent_doubles(self):
        """Every rational is enclosed, and as tightly as doubles allow: both ends the value where it is a double,
        otherwise the doubles next to each other either side of it. Seeded, over values down to 2^-127 and up to
        2^127, of both signs, each checked against the fraction itself."""
        r = random.Random(817)
        for _ in range(4000):
            small, large = r.randrange(1, 1 << r.randrange(1, 64)), r.randrange(1 << 64, 1 << 127)
            for x in (F(small, large), F(large, small), F(large - 1, large), F(small, 1 << r.randrange(64, 127))):
                x *= r.choice((1, -1))
                i = Interval.of(x)
                self.assertLessEqual(F(i.lo), x)
                self.assertLessEqual(x, F(i.hi))
                if F(i.lo) == x or F(i.hi) == x:
                    self.assertEqual(i.lo, i.hi, x)
                else:
                    self.assertEqual(i.hi, math.nextafter(i.lo, math.inf), x)

    def test_the_logarithm_refuses_what_has_none(self):
        for x, f in ((0, 16), (-1, 16), (F(-1, 3), 0), (1, 49)):
            with self.assertRaises(OutsideDomain):
                log2_fixed(x, f)
        with self.assertRaises(fastwsp.InexactRefused):
            log2_fixed(0.1, 16)

    def test_the_cosine_is_the_exact_floor_with_the_dot_products_sign(self):
        seed = Seed(20261217)
        for k in range(2000):
            a = [seed.draw("check.cos.a", 12 * k + i) % 9 - 4 for i in range(12)]
            b = [seed.draw("check.cos.b", 12 * k + i) % 9 - 4 for i in range(12)]
            d, na, nb = sum(x * y for x, y in zip(a, b)), sum(x * x for x in a), sum(y * y for y in b)
            if na == 0 or nb == 0:
                continue
            for f in (0, 16, 62):
                c = cos_fixed(d, na, nb, f)
                self.assertTrue(c * d >= 0)
                self.assertTrue(c * c * na * nb <= d * d * 4 ** f < (abs(c) + 1) ** 2 * na * nb, (d, na, nb, f))
        self.assertEqual([cos_fixed(0, 2, 3, 16), cos_fixed(4, 4, 4, 16), cos_fixed(-4, 4, 4, 16)], [0, 65536, -65536])

    def test_the_cosine_refuses_what_no_two_vectors_give(self):
        for args in ((1, 0, 1, 16), (1, 1, -1, 16), (3, 2, 4, 16), (1, 1, 1, 63)):
            with self.assertRaises(OutsideDomain):
                cos_fixed(*args)
        with self.assertRaises(Overflow):
            cos_fixed(2 ** 127 - 1, 2 ** 127 - 1, 2 ** 127 - 1, 16)
        with self.assertRaises(Overflow):
            cos_fixed(2 ** 127, 1, 1, 16)
        with self.assertRaises(OutsideDomain):
            cos_fixed(True, 1, 1, 16)


def _double(bits):
    """The double with these 64 bits, its exponent field kept below 0x7ff so that it is finite."""
    bits &= ~(1 << 62) if (bits >> 52) & 0x7FF == 0x7FF else (1 << 64) - 1
    return struct.unpack("<d", struct.pack("<Q", bits))[0]


class Int8Codes(unittest.TestCase):
    """VEC-INT8, checked exactly with Fractions: the scale is the least m 2^e (2^23 <= m < 2^24) with 127 m 2^e >= the
    peak, each code is the value over the scale rounded half to even (Python's round of a Fraction), and the
    similarity lies within the bound of the dot product of the floats read."""

    def drawn(self, k, d, spread):
        seed = Seed(20261218)
        out = []
        for i in range(d):
            x = _double(seed.draw("check.int8.bits", d * k + i))
            mantissa, exponent = math.frexp(x)
            out.append(math.ldexp(mantissa, exponent % spread - spread // 2) if x else x)
        return out

    def test_the_scale_is_the_least_that_holds_the_peak_and_each_code_rounds_half_to_even(self):
        for k in range(300):
            d = 1 + k % 9
            values = self.drawn(k, d, 2000 if k % 3 == 0 else 40)
            v = Int8Vectors.from_f64(d, values)
            m, e = v.scale(0)
            peak = max(abs(F(x)) for x in values)
            if peak == 0:
                self.assertEqual((m, e, v.row(0)), (0, 0, [0] * d))
                continue
            s = F(m) * F(2) ** e
            self.assertTrue(1 << 23 <= m < 1 << 24)
            below = F(m - 1) * F(2) ** e if m > 1 << 23 else F((1 << 24) - 1) * F(2) ** (e - 1)
            self.assertTrue(127 * s >= peak > 127 * below, (values, m, e))
            self.assertEqual(v.row(0), [round(F(x) / s) for x in values])
            self.assertEqual(max(abs(q) for q in v.row(0)), 127)

    def test_the_similarity_lies_within_the_bound_and_the_cosine_is_cos_fixed_of_the_codes(self):
        held = 0
        for k in range(300):
            d = 1 + k % 17
            x, y = self.drawn(2 * k, d, 30), self.drawn(2 * k + 1, d, 30)
            v = Int8Vectors.from_f64(d, x + y)
            dot = sum(F(a) * F(b) for a, b in zip(x, y))
            similarity, bound = v.similarity(0, v, 1), v.bound(0, v, 1)
            self.assertTrue(abs(dot - similarity) <= bound, (x, y))
            (ma, ea), (mb, eb) = v.scale(0), v.scale(1)
            qa, qb = v.row(0), v.row(1)
            code_dot = sum(a * b for a, b in zip(qa, qb))
            self.assertEqual(v.code_dot(0, v, 1), code_dot)
            self.assertEqual(similarity, F(ma * mb * code_dot) * F(2) ** (ea + eb))
            self.assertEqual(bound, F(ma * mb) * F(2) ** (ea + eb) * (2 * sum(map(abs, qa)) + 2 * sum(map(abs, qb)) + d) / 4)
            if any(qa) and any(qb):
                self.assertEqual(v.cosine(0, v, 1, 30), cos_fixed(code_dot, sum(q * q for q in qa), sum(q * q for q in qb), 30))
            held += 1
        self.assertEqual(held, 300)

    def test_whole_numbers_read_as_floats_or_integers_give_the_same_codes(self):
        seed = Seed(20261218)
        ints = [seed.draw("check.int8.int", i) % (1 << 52) - (1 << 51) for i in range(64)]
        self.assertEqual(Int8Vectors.from_i64(8, ints), Int8Vectors.from_f64(8, [float(n) for n in ints]))
        self.assertEqual(Int8Vectors.from_i64(8, array("q", ints)), Int8Vectors.from_f64(8, array("d", map(float, ints))))
        self.assertEqual(Int8Vectors.from_i64(2, [-(1 << 63), (1 << 63) - 1]).row(0), [-127, 127])

    def test_the_bytes_are_a_padded_header_the_scales_then_the_codes(self):
        v = Int8Vectors.from_f64(3, [127.0, 2.5, 3.5, 0.0, 0.0, 0.0])
        self.assertEqual((len(v), v.dim, v.row(0), v.scale(0), v.scale(1)), (2, 3, [127, 2, 4], (1 << 23, -23), (0, 0)))
        data = v.bytes()
        self.assertEqual(data, b"int8 2 3       \n" + struct.pack("<Ii", 1 << 23, -23) + struct.pack("<Ii", 0, 0)
                         + struct.pack("<6b", 127, 2, 4, 0, 0, 0))
        self.assertEqual((Int8Vectors.read(data), v.digest()), (v, hashlib.sha256(data).hexdigest()))
        self.assertEqual(hash(Int8Vectors.read(data)), hash(v))
        for wrong in (data[:-1], data.replace(b"int8 2 3", b"int8 2 4"), data[:16] + struct.pack("<Ii", 1, -23) + data[24:],
                      data[:40] + struct.pack("<b", -128) + data[41:], data[:40] + struct.pack("<b", 126) + data[41:]):
            with self.assertRaises(OutsideDomain):
                Int8Vectors.read(wrong)

    def test_numpy_reads_the_codes_in_place(self):
        v = Int8Vectors.from_f64(2, [1.0, -1.0, 0.5, 2.0])
        face = v.__array_interface__
        address, read_only = face["data"]
        self.assertEqual((face["version"], face["shape"], face["typestr"], read_only), (3, (2, 2), "|i1", True))
        self.assertEqual(ctypes.string_at(address, 4), struct.pack("<4b", *v.codes()))
        self.assertEqual(v.codes(), [127, -127, 32, 127])

    def test_sparse_rows_give_the_vectors_their_values_written_out_give(self):
        from fastwsp.ground.lex import hashed_counts
        rows = [hashed_counts(["the", "cat", "sat", "on", "the", "mat"], 16), [], [(0, -(1 << 63)), (5, (1 << 63) - 1)],
                [(3, 7), (4, 0), (15, -2)]]
        dense = [0] * (16 * len(rows))
        for r, row in enumerate(rows):
            for i, v in row:
                dense[16 * r + i] = v
        sparse = Int8Vectors.from_sparse(16, rows)
        self.assertEqual(sparse, Int8Vectors.from_i64(16, dense))
        self.assertEqual(sparse.bytes(), Int8Vectors.from_i64(16, dense).bytes())
        self.assertEqual(len(Int8Vectors.from_sparse(4, [])), 0)
        for dim, wrong in ((0, []), (3, [[(3, 1)]]), (3, [[(-1, 1)]]), (3, [[(1, 1), (1, 2)]]), (3, [[], [(2, 1), (0, 2)]])):
            with self.assertRaises(OutsideDomain):
                Int8Vectors.from_sparse(dim, wrong)
        with self.assertRaises(Overflow):
            Int8Vectors.from_sparse(2, [[(0, 1 << 63)]])
        with self.assertRaises(Overflow):
            Int8Vectors.from_sparse((1 << 63) + 2, [[]])

    def test_cosines_are_each_cosine_in_order_and_none_for_zeros(self):
        other = Int8Vectors.from_i64(3, [1, 2, 3, 0, 0, 0, -3, 5, 7, 100, -100, 1])
        v = Int8Vectors.from_i64(3, [2, -1, 4])
        for f in (0, 16, 62):
            want = []
            for j in range(len(other)):
                try:
                    want.append(v.cosine(0, other, j, f))
                except OutsideDomain:
                    want.append(None)
            self.assertEqual(v.cosines(0, other, f), want)
        self.assertEqual(v.cosines(0, other, 16)[1], None)
        for call in (lambda: other.cosines(1, v, 16), lambda: v.cosines(1, other, 16), lambda: v.cosines(0, other, 63),
                     lambda: v.cosines(0, Int8Vectors.from_i64(2, [1, 1]), 16)):
            with self.assertRaises(OutsideDomain):
                call()

    def test_what_int8_vectors_refuse(self):
        for dim, values in ((0, []), (2, [1.0, 2.0, 3.0]), (1, [float("nan")]), (1, [float("inf")])):
            with self.assertRaises(OutsideDomain):
                Int8Vectors.from_f64(dim, values)
        with self.assertRaises(Overflow):
            Int8Vectors.from_i64(1, [1 << 63])
        v, w = Int8Vectors.from_f64(2, [1.0, 2.0]), Int8Vectors.from_f64(3, [1.0, 2.0, 3.0])
        for call in (lambda: v.code_dot(0, w, 0), lambda: v.row(1), lambda: v.scale(1), lambda: v.cosine(0, v, 1, 16)):
            with self.assertRaises(OutsideDomain):
                call()
        zeros = Int8Vectors.from_f64(2, [0.0, -0.0])
        with self.assertRaises(OutsideDomain):
            zeros.cosine(0, v, 0, 16)
        self.assertEqual((zeros.similarity(0, v, 0), zeros.bound(0, v, 0)), (0, 0))
        tiny = Int8Vectors.from_f64(1, [1e-30])
        with self.assertRaises(Overflow):
            tiny.similarity(0, tiny, 0)


def _dot(a, x):
    return sum((F(p) * F(q) for p, q in zip(a, x, strict=True)), F(0))


def _combined(rows, w, n):
    return [sum((F(wr) * F(a[j]) for wr, (a, _) in zip(w, rows, strict=True)), F(0)) for j in range(n)]


def _holds(rows, g, answer):
    """Whether an answer's certificate holds, checked with Fractions apart from verify."""
    tag, *parts = answer
    meets = lambda x: all(_dot(a, x) <= b for a, b in rows)  # noqa: E731
    if tag == "optimal":
        value, x, u = parts
        return (meets(x) and min(u, default=0) >= 0 and _combined(rows, u, len(g)) == g
                and _dot(g, x) == value == _dot(u, [b for _, b in rows]))
    if tag == "unbounded":
        x, ray = parts
        return meets(x) and all(_dot(a, ray) <= 0 for a, _ in rows) and _dot(g, ray) > 0
    (y,) = parts
    return min(y, default=0) >= 0 and set(_combined(rows, y, len(g))) <= {0} and _dot(y, [b for _, b in rows]) < 0


class LinearPrograms(unittest.TestCase):
    """The programs are those of the crate's tests, so the three languages are held to the same answers."""

    ROWS = [([1, 2], 4), ([3, 1], 6), ([-1, 0], 0), ([0, -1], 0)]

    def test_optimal_unbounded_and_infeasible_are_told_apart_each_with_its_certificate(self):
        cases = [
            (self.ROWS, [1, 1], ("optimal", F(14, 5), [F(8, 5), F(6, 5)], [F(2, 5), F(1, 5), 0, 0])),
            ([([-1], 0)], [1], None),
            ([([1], -1), ([-1], 0)], [1], ("infeasible", [1, 1])),
            # Both infeasible: g's second coordinate is in no row, so no multipliers give it.
            ([([1, 0], -1), ([-1, 0], 0)], [0, 1], ("infeasible", [1, 1])),
        ]
        for rows, g, want in cases:
            answer = maximize(rows, g)
            self.assertEqual(answer[0], want[0] if want else "unbounded")
            if want:
                self.assertEqual(answer, want)
            self.assertEqual(verify(rows, g, answer), [])
            self.assertTrue(_holds(rows, g, answer), answer)
            numbers = [v for part in answer[1:] for v in (part if isinstance(part, list) else [part])]
            self.assertTrue(all(isinstance(v, F) for v in numbers), answer)

    def test_no_variables_or_no_rows_is_still_one_of_the_three(self):
        self.assertEqual(maximize([([], 0), ([], 3)], []), ("optimal", 0, [], [0, 0]))
        self.assertEqual(maximize([([], 3), ([], -1)], []), ("infeasible", [0, 1]))
        self.assertEqual(maximize([], [2, -3, 0]), ("unbounded", [0, 0, 0], [1, -1, 1]))
        self.assertEqual(maximize([], [0, 0]), ("optimal", 0, [0, 0], []))

    def test_fractions_and_rationals_in_give_the_exact_answer(self):
        rows = [([F(1, 2), Rational(1)], Rational(7, 3)), ([-1, 0], 0), ([0, -1], 0)]
        answer = maximize(rows, [F(1, 2), 1])
        self.assertEqual(answer, ("optimal", F(7, 3), [0, F(7, 3)], [1, 0, 0]))
        self.assertEqual(verify(rows, [F(1, 2), 1], answer), [])

    def test_every_answer_over_random_programs_carries_a_certificate_that_holds(self):
        rng = random.Random(84)
        seen = {"optimal": 0, "unbounded": 0, "infeasible": 0}
        for _ in range(600):
            n, m = rng.randint(1, 3), rng.randint(0, 5)
            rows = [([rng.randint(-3, 3) for _ in range(n)], rng.randint(-4, 4)) for _ in range(m)]
            g = [rng.randint(-3, 3) for _ in range(n)]
            answer = maximize(rows, g)
            seen[answer[0]] += 1
            self.assertEqual(verify(rows, g, answer), [], (rows, g, answer))
            self.assertTrue(_holds(rows, g, answer), (rows, g, answer))
        self.assertTrue(all(k > 50 for k in seen.values()), seen)

    def test_a_certificate_that_does_not_hold_or_does_not_read_is_given_its_reasons(self):
        tag, value, x, u = maximize(self.ROWS, [1, 1])
        self.assertEqual(verify(self.ROWS, [1, 1], (tag, 3, x, u)),
                         ["g · x = 14/5, not the value 3", "Σ u_r β_r = 14/5, not the value 3"])
        self.assertEqual(verify(self.ROWS, [1, 1], ("optimal", value, x[:1], u)), ["x has 1 entries for 2 variables"])
        self.assertEqual(verify(self.ROWS, [1, 1], ["infeasible", [0, 0, 0, 0]]), ["Σ y_r β_r = 0, not negative"])
        for unread, reason in ((("nope",), 'an answer tagged "nope"'), ("optimal", "the answer is not a tuple"),
                               ((), "the answer is empty"), ((1, 2), "the answer's tag is not text"),
                               (("optimal", 1), "an optimal answer has 2 parts, not 4"),
                               (("unbounded", x, [0.5, 1]),
                                "the ray of an unbounded answer is not a list of exact numbers"),
                               (("optimal", 1.5, x, u), "the value of an optimal answer is not an exact number")):
            self.assertEqual(verify(self.ROWS, [1, 1], unread), [f"the answer does not read: {reason}"])

    def test_what_a_linear_program_refuses(self):
        with self.assertRaises(OutsideDomain):
            maximize([([1], 1)], [1, 1])
        with self.assertRaises(OutsideDomain):
            verify([([1], 1)], [1, 1], ("infeasible", [1]))
        for rows, g in (([([1 << 127], 1)], [1]), ([([1], 1)], [-(1 << 127) - 1])):
            with self.assertRaises(Overflow):
                maximize(rows, g)

    def test_extreme_numbers_are_exact_or_refused_as_overflow(self):
        top = (1 << 127) - 1
        self.assertEqual(maximize([([1], top), ([-1], 0)], [1]), ("optimal", top, [top], [1, 0]))
        rows = [([top, 1], top), ([1, top], top), ([-1, 0], 0), ([0, -1], 0)]
        try:
            answer = maximize(rows, [-top, top])
        except Overflow:
            return
        self.assertEqual(verify(rows, [-top, top], answer), [])


def _steps(edges, n, start, d, steps):
    """x_{t+1} = d·x_t·P + (1 − d)·v from x_0 = v, in Fractions, by the definition."""
    rows = {}
    for a, b, w in edges:
        rows.setdefault(a, {}).setdefault(b, 0)
        rows[a][b] += w
    v = [F(0)] * n
    for u, w in start:
        v[u] += F(w)
    x = list(v)
    for _ in range(steps):
        nxt = [(1 - d) * w for w in v]
        for a, row in rows.items():
            total = sum(row.values())
            if total:
                for b, w in row.items():
                    nxt[b] += d * x[a] * F(w, total)
        x = nxt
    return x


class Graphs(unittest.TestCase):
    """Weighted rows and a fixed number of propagation steps, each value enclosed exactly. The cases are the crate's,
    so the three languages are held to the same answers."""

    EDGES = [(0, 1, 3), (0, 2, 1), (1, 0, 1), (1, 3, 2), (2, 2, 1), (2, 4, 5), (3, 1, 7)]

    def test_rows_add_repeats_drop_zeros_and_keep_self_edges(self):
        rows = Rows(3, [(2, 0, 1), (0, 2, 4), (0, 1, 1), (0, 2, 2), (1, 1, 0)])
        self.assertEqual((rows.nodes, rows.edges), (3, 3))
        self.assertEqual(rows.row(0), ([1, 2], [1, 6]))
        self.assertEqual(rows.row(1), ([], []))
        self.assertEqual((rows.total(0), rows.share(0, 2), rows.share(0, 0)), (7, F(6, 7), 0))
        self.assertIsInstance(rows.share(0, 2), F)
        self.assertEqual(rows, Rows(3, [(0, 1, 1), (0, 2, 6), (2, 0, 1)]))
        self.assertEqual(rows.bytes, Rows(3, [(0, 1, 1), (0, 2, 6), (2, 0, 1)]).bytes)
        same = Rows.from_weights(2, [(0, 0, F(1, 3)), (0, 1, F(1, 6)), (0, 1, Rational(1, 6))])
        self.assertEqual((same.row(0), same.share(0, 1)), (([0, 1], [2, 2]), F(1, 2)))

    def test_what_rows_refuse(self):
        with self.assertRaises(OutsideDomain):
            Rows(2, [(0, 2, 1)])
        with self.assertRaises(OutsideDomain):
            Rows(2, [(0, 1, -1)])
        with self.assertRaises(Overflow):
            Rows(2, [(0, 1, 1 << 64)])
        with self.assertRaises(Overflow):
            Rows(2, [(0, 1, (1 << 64) - 1), (0, 1, 1)])
        with self.assertRaises(OutsideDomain):
            Rows.from_weights(2, [(0, 1, F(-1, 2))])
        with self.assertRaises(Overflow):
            Rows.from_weights(2, [(0, 0, F(1, (1 << 61) - 1)), (0, 1, F(1, (1 << 31) - 1))])
        top = (1 << 64) - 1
        big = Rows(2, [(0, 0, top), (0, 1, top)])
        self.assertEqual((big.total(0), big.share(0, 1)), (2 * top, F(1, 2)))

    def test_every_true_value_lies_in_its_interval(self):
        rows = Rows(5, self.EDGES)
        for d in (F(13, 20), F(17, 20), F(1, 3), F(0), F(1)):
            for start in ([(0, 1)], [(1, F(1, 3)), (3, F(2, 3))]):
                for steps in (0, 1, 3, 9):
                    p = propagate(rows, start, d, steps)
                    exact = _steps(self.EDGES, 5, start, d, steps)
                    for v, x in enumerate(exact):
                        self.assertLessEqual(p.lower(v), x)
                        self.assertLessEqual(x, p.upper(v))
                        self.assertEqual(p.upper(v) - p.lower(v), p.slack)
                    self.assertEqual(p.slack, F(p.scaled_slack, 1 << 62))
                    self.assertLess(p.scaled_slack, 1000)
        # The values JavaScript pins.
        p = propagate(rows, [(1, F(1, 3)), (3, F(2, 3))], F(13, 20), 3)
        self.assertEqual(p.scaled, [397112069542800037, 2219806241932407993, 95166731325869342, 1870284210051990584,
                                    29316765574319939])
        self.assertEqual((p.scaled_slack, p.top(3)), (19, [[1], [3], [0]]))

    def test_over_random_graphs_every_value_is_enclosed(self):
        rng = random.Random(811)
        for _ in range(150):
            n = rng.randint(1, 7)
            edges = [(rng.randrange(n), rng.randrange(n), rng.choice([1, 2, 3, 7, (1 << 60) + 7]))
                     for _ in range(rng.randint(0, 12))]
            rows = Rows(n, edges)
            d = F(rng.randint(0, 20), 20)
            a = rng.randrange(n)
            start = [(a, 1)] if rng.random() < 0.5 else [(a, F(1, 3)), (rng.randrange(n), F(2, 3))]
            steps = rng.randint(0, 6)
            p = propagate(rows, start, d, steps)
            for v, x in enumerate(_steps(edges, n, start, d, steps)):
                self.assertTrue(p.lower(v) <= x <= p.upper(v), (edges, start, d, steps, v))

    def test_one_step_from_an_exact_start_loses_exactly_its_slack(self):
        rows = Rows(4, [(0, 1, 3), (0, 2, 4), (1, 0, 1), (1, 3, 2), (2, 2, 5), (2, 3, 6), (3, 0, 9)])
        for d in (F(13, 20), F(1, 3), F(17, 20), F((1 << 64) - 3, (1 << 64) - 1)):
            p = propagate(rows, [(0, F(1, 2)), (1, F(1, 4)), (3, F(1, 4))], d, 1)
            self.assertEqual(p.scaled_slack, (1 << 62) - sum(p.scaled))
            self.assertGreater(p.scaled_slack, 0)

    def test_twins_are_one_group_and_the_path_is_exact(self):
        twins = Rows(3, [(0, 1, 1), (0, 2, 1), (1, 0, 1), (2, 0, 1)])
        self.assertEqual(propagate(twins, [(0, 1)], F(13, 20), 3).top(2), [[0], [1, 2]])
        self.assertEqual(propagate(twins, [(0, 1)], F(13, 20), 3).top(0), [])
        path = propagate(Rows(3, [(0, 1, 1), (1, 2, 1)]), [(0, 1)], F(1, 2), 2)
        self.assertEqual([path.lower(v) for v in range(3)], [F(1, 2), F(1, 4), F(1, 4)])
        self.assertEqual((path.slack, path.top(2)), (0, [[0], [1, 2]]))
        self.assertIsInstance(path, Propagated)

    def test_what_propagation_refuses(self):
        rows = Rows(3, [(0, 1, 1)])
        for start, d in (([(0, 1)], F(3, 2)), ([(0, 1)], F(-1, 2)), ([(0, F(1, 2))], F(1, 2)), ([(5, 1)], F(1, 2)),
                         ([(0, F(3, 2)), (1, F(-1, 2))], F(1, 2))):
            with self.assertRaises(OutsideDomain):
                propagate(rows, start, d, 1)
        with self.assertRaises(Overflow):
            propagate(rows, [(0, 1)], F(1, (1 << 66) + 1), 1)


class BitSets(unittest.TestCase):
    """Sets of members below n as bitsets, held to Python's sets on every size around the word boundaries."""

    def test_sets_meet_join_and_differ_as_python_sets_do(self):
        rng = random.Random(64)
        for n in [0, 1, 2, 63, 64, 65, 127, 128, 129, 200, 1000]:
            for _ in range(30):
                xa = [rng.randrange(n) for _ in range(rng.randrange(n + 1))] if n else []
                xb = [rng.randrange(n) for _ in range(rng.randrange(n + 1))] if n else []
                a, b = Bits(n, xa), Bits(n, xb)
                sa, sb = set(xa), set(xb)
                self.assertEqual(a.members, sorted(sa))
                self.assertEqual((a.count, len(a), a.is_empty, a.capacity), (len(sa), len(sa), not sa, n))
                self.assertEqual((a & b).members, sorted(sa & sb))
                self.assertEqual((a | b).members, sorted(sa | sb))
                self.assertEqual((a - b).members, sorted(sa - sb))
                self.assertEqual(a.intersection(b), a & b)
                self.assertEqual(a.intersection_count(b), len(sa & sb))
                for op, want in [("intersect_with", sa & sb), ("union_with", sa | sb), ("difference_with", sa - sb)]:
                    c = a.copy()
                    self.assertIsNone(getattr(c, op)(b))
                    self.assertEqual(c.members, sorted(want))
                self.assertEqual(a.members, sorted(sa))  # the copies changed, not a
                self.assertEqual(Bits.from_words(n, a.words), a)
                self.assertEqual(a.words, [sum(1 << (m % 64) for m in sa if m // 64 == w) for w in range(-(-n // 64))])
                for m in range(n + 2):
                    self.assertEqual((m in a, a.contains(m)), (m in sa, m in sa))
            full = Bits.full(n)
            self.assertEqual(full.members, list(range(n)))
            self.assertEqual(full.bytes - 8 * len(full.words), Bits(0).bytes)

    def test_insert_remove_and_refusals(self):
        s = Bits(70)
        self.assertTrue(s.insert(69))
        self.assertFalse(s.insert(69))
        self.assertTrue(s.remove(69))
        self.assertFalse(s.remove(69))
        self.assertFalse(s.remove(70))
        self.assertEqual(s.members, [])
        with self.assertRaises(OutsideDomain):
            s.insert(70)
        with self.assertRaises(OutsideDomain):
            Bits(10, [10])
        other = Bits(71)
        for op in ["intersection", "union", "difference", "intersect_with", "union_with", "difference_with", "intersection_count"]:
            with self.assertRaises(OutsideDomain):
                getattr(s, op)(other)
        with self.assertRaises(OutsideDomain):
            s & other
        with self.assertRaises(OutsideDomain):
            Bits.from_words(70, [0, 1 << 6])  # a bit past the 70 members
        with self.assertRaises(OutsideDomain):
            Bits.from_words(70, [0])
        with self.assertRaises(OutsideDomain):
            Bits(1 << 32)  # past 2^32 - 1 members, refused before anything is held
        with self.assertRaises(OutsideDomain):
            Bits(-1)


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
