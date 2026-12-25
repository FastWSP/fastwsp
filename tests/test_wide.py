"""fastwsp.ground.wide: whole numbers and fractions of any size under a budget of limbs, against Python's own integers."""
import importlib.util
import math
import random
import struct
import unittest
from fractions import Fraction
from pathlib import Path

import fastwsp
from fastwsp.ground.num import Rational
from fastwsp.ground.wide import (DigitDivision, Division, Root, WideInteger, WideRational, check_division,
                                 check_fraction, check_nearest, check_root, divide_digits)

MIN, MAX = -2**127, 2**127 - 1
EXTREMES = [MIN, MIN + 1, -2**64, -1, 0, 1, 2**64, MAX - 1, MAX]
TOP = 2**262144 - 1  # the largest number of 4,096 limbs


def euclid(n, d):
    """The Euclidean quotient and remainder: the remainder is never negative."""
    r = n % abs(d)
    return (n - r) // d, r


def frac(x):
    """A wide fraction as Python's own."""
    return Fraction(int(x.numerator), int(x.denominator))


def digits(n, bits):
    out = []
    while n:
        out.append(n & ((1 << bits) - 1))
        n >>= bits
    return out


class Integers(unittest.TestCase):
    def test_arithmetic_agrees_with_pythons_integers_at_the_extremes(self):
        for a in EXTREMES + [TOP, -TOP]:
            x = WideInteger(a, 4096)
            self.assertEqual((int(x), x.signum, x.bits, x.limbs),
                             (a, (a > 0) - (a < 0), a.bit_length(), -(-a.bit_length() // 64)))
            self.assertEqual(int(-x), -a)
            if abs(a) < TOP:  # Python's own decimal text stops at 4,300 digits
                self.assertEqual(str(x), str(a))
                self.assertEqual(int(WideInteger(str(a), 4096)), a)
                self.assertEqual(int(WideInteger.parse(str(a), 4096)), a)
            else:
                self.assertEqual((len(str(x)), str(x)[-6:]), (78914 + (a < 0), str(abs(a) % 10**6)))
            self.assertEqual((hash(x), x == WideInteger(a, 4096)), (hash(x.bytes()), True))
            for b in EXTREMES:
                y = WideInteger(b, 4096)
                self.assertEqual(int(x.gcd(y)), math.gcd(a, b))
                self.assertEqual((x < y, x <= y, x == y, x != y, x > y, x >= y),
                                 (a < b, a <= b, a == b, a != b, a > b, a >= b))
                if abs(a) < TOP:
                    self.assertEqual(int(x + y), a + b)
                    self.assertEqual(int(x - y), a - b)
                    self.assertEqual(int(x * y), a * b)
                if b:
                    d = x.div_rem(y)
                    self.assertEqual((int(d.quotient), int(d.remainder)), euclid(a, b))
                    if abs(a) < TOP:
                        self.assertTrue(check_division(x, y, d))

    def test_every_pair_of_small_values_divides_as_euclid_says(self):
        for a in range(-40, 41):
            for b in range(-40, 41):
                x, y = WideInteger(a), WideInteger(b)
                self.assertEqual((int(x + y), int(x - y), int(x * y)), (a + b, a - b, a * b))
                if b == 0:
                    with self.assertRaises(fastwsp.OutsideDomain) as e:
                        x.div_rem(y)
                    self.assertEqual(e.exception.operation, "wide division")
                    continue
                d = x.div_rem(y)
                self.assertEqual((int(d.quotient), int(d.remainder)), euclid(a, b))
                self.assertTrue(check_division(x, y, d))
                self.assertFalse(check_division(x, y, Division(d.quotient + 1, d.remainder - y)))
                self.assertFalse(check_division(x, y, Division(d.quotient, d.remainder + 1)))

    def test_an_int_on_either_side_is_read_at_the_others_budget(self):
        x = WideInteger(7, 2)
        self.assertEqual([int(v) for v in (x + 1, 1 + x, x - 9, 9 - x, x * -3, -3 * x)], [8, 8, -2, 2, -21, -21])
        self.assertEqual([(v.budget) for v in (x + 1, 1 + x, x * 3)], [2, 2, 2])
        same = WideInteger(7, 9)
        self.assertEqual((x == same, x != same, x < WideInteger(8), WideInteger(6) < x, hash(x) == hash(same)),
                         (True, False, True, True, True))
        # A comparison takes a WideInteger only: an int is not equal to one and has no order with one.
        self.assertEqual((x == 7, x != 7, x == "7", x == WideRational(7), x == 2**300), (False, True, False, False, False))
        for other in (8, "8", 8.0, None, WideRational(8)):
            with self.assertRaises(TypeError):
                x < other
        self.assertEqual(int(x.gcd(21)), 7)
        self.assertEqual(int(x.div_rem(-2).quotient), -3)
        self.assertEqual((x + WideInteger(1, 1)).budget, 1)
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            x + 2**128
        self.assertEqual(e.exception.budget, 2)
        self.assertEqual(repr(x), "WideInteger(7, 2)")
        self.assertEqual((len({WideInteger(5, 1), WideInteger(5, 9)}), len({WideInteger(5, 1), 5})), (1, 2))
        self.assertNotEqual(x, "7")

    def test_a_budget_is_stated_and_never_passed(self):
        for budget in (0, 4097, 2**40):
            with self.assertRaises(fastwsp.Refused):
                WideInteger(1, budget)
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            WideInteger(1, 0)
        self.assertEqual(e.exception.operation, "wide budget")
        for refused in (lambda: WideInteger(MAX, 1), lambda: WideInteger(MAX, 2).with_budget(1),
                        lambda: WideInteger(2**64, 2) * WideInteger(2**64, 2), lambda: WideInteger.parse(str(MAX), 1),
                        lambda: WideInteger(TOP + 1, 4096), lambda: WideInteger(-(2**(64 * 5000)), 4096),
                        lambda: WideInteger(TOP, 4096) + 1, lambda: WideInteger.read(WideInteger(MAX).bytes(), 1)):
            with self.assertRaises(fastwsp.BudgetSpent):
                refused()
        self.assertEqual(str(WideInteger(2**64, 3) * WideInteger(2**64, 3)), "340282366920938463463374607431768211456")
        self.assertEqual((WideInteger(1).budget, WideInteger(1, 7).budget, WideInteger(WideInteger(1, 7), 3).budget),
                         (64, 7, 3))
        # C(7785, 30), each step an exact division.
        c = WideInteger(1)
        for i in range(30):
            c = (c * (7785 - i)).div_rem(i + 1).quotient
        self.assertEqual((int(c), c.bits, c.limbs), (math.comb(7785, 30), 281, 5))

    def test_text_and_bytes_are_read_strictly(self):
        for text in ("", "+1", "1.5", " 1", "1/2", "\uff11", "1\uff11"):
            with self.assertRaises(fastwsp.GrammarError) as e:
                WideInteger.parse(text)
            self.assertEqual(e.exception.errors, [(1, f'"{text}" is not a whole number')])
        self.assertEqual((int(WideInteger("-0")), int(WideInteger("0007"))), (0, 7))
        vectors = [(0, b"wide integer 0 0       \n", "06fa855ad1466571f9e8611b84ebeeb0f38d1020c06b0a3d62140353bc526e0e"),
                   (-1, b"wide integer - 1       \n" + bytes.fromhex("0100000000000000"),
                    "da267325386de507e6485c934a62073e6abfdbeb3681ce4adc8c4ec949a061b0"),
                   (MIN, b"wide integer - 2       \n" + bytes.fromhex("00000000000000000000000000000080"),
                    "7ff8bb302c89684623f36bf361e58bebb696441e8d83b6311681b14ffe3d2a3d"),
                   (MAX, b"wide integer + 2       \n" + bytes.fromhex("ffffffffffffffffffffffffffffff7f"),
                    "8753dff40f8621cf6a611ecb7e237f15e4a502ef7a593b73271ce8317861a5fc")]
        for n, data, digest in vectors:
            x = WideInteger(n)
            self.assertEqual((x.bytes(), x.digest()), (data, digest))
            self.assertEqual((WideInteger.read(data), WideInteger.read(data, 2).budget), (x, 2))
        for wrong in (b"", b"wide integer + 1       \n", b"wide integer 0 1       \n" + bytes(8),
                      b"wide integer + 1       \n" + bytes(8), vectors[1][1] + b"\0", vectors[1][1][:-1]):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                WideInteger.read(wrong)
            self.assertEqual(e.exception.operation, "reading a wide integer")

    def test_what_is_not_a_whole_number_is_refused(self):
        with self.assertRaises(fastwsp.InexactRefused):
            WideInteger(1.0)
        for wrong in (True, None, Fraction(1, 2), [1]):
            with self.assertRaises(fastwsp.OutsideDomain):
                WideInteger(wrong)
        with self.assertRaises(fastwsp.InexactRefused):
            WideInteger(1) + 0.5
        with self.assertRaises(fastwsp.Refused):
            WideInteger(1, -1)


class Digits(unittest.TestCase):
    def test_every_division_of_base_4_is_right_and_the_rare_steps_are_counted(self):
        seen = [0, 0, 0, 0]
        for v in range(4, 64):
            dv = digits(v, 2)
            for u in range(1024):
                d = divide_digits(digits(u, 2), dv, 2)
                self.assertEqual((d.quotient, d.remainder), (digits(u // v, 2), digits(u % v, 2)))
                seen[0] += d.add_backs > 0
                seen[1] += d.corrections > 0
                seen[2] = max(seen[2], d.add_backs)
                seen[3] = max(seen[3], d.corrections)
        self.assertEqual(seen, [5321, 26551, 2, 7])

    def test_the_add_back_runs_at_every_digit_size(self):
        def run(u, v, bits):
            d = divide_digits(u, v, bits)
            self.assertIsInstance(d, DigitDivision)
            return d.quotient, d.remainder, d.corrections, d.add_backs
        self.assertEqual(run([3, 0, 1 << 63], [1, 0, 1 << 61], 64), ([3], [0, 0, 1 << 61], 0, 1))
        self.assertEqual(run([3, 0, 8], [1, 0, 2], 4), ([3], [0, 0, 2], 0, 1))
        self.assertEqual(run([3, 0, 4], [1, 0, 1], 3), ([3], [0, 0, 1], 0, 1))
        self.assertEqual(run([0, 0, 0, 1], [1, 0, 1], 4), ([15], [1, 15], 1, 1))
        self.assertEqual(run([0, 0, 0, 1], [2, 0, 1], 4), ([15], [2, 14], 2, 0))
        self.assertEqual(run([0, 0, 1, 1], [1, 1, 1], 4), ([15], [1, 0, 1], 2, 1))
        self.assertEqual(run([2**64 - 1, 2**64 - 1], [2**64 - 1], 64), ([1, 1], [], 0, 0))
        self.assertEqual(run([], [7], 4), ([], [], 0, 0))

    def test_what_is_not_a_digit_list_is_refused(self):
        for u, v, bits in (([1], [1], 0), ([1], [1], 65), ([4], [1], 2), ([1], [0, 0], 4), ([1], [], 4)):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                divide_digits(u, v, bits)
            self.assertEqual(e.exception.operation, "digit division")
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            divide_digits([0] * 262145, [1], 4)
        self.assertEqual(e.exception.budget, 262144)
        with self.assertRaises(fastwsp.Refused):
            divide_digits([-1], [1], 4)
        with self.assertRaises(fastwsp.Refused):
            divide_digits([2**64], [1], 64)


class Rationals(unittest.TestCase):
    def test_a_fraction_is_held_in_lowest_terms_and_agrees_with_fraction(self):
        values = [Fraction(a, b) for a in (MIN, -7, -1, 0, 1, 6, MAX) for b in (1, 2, 4, 9, MAX)]
        for f in values:
            x = WideRational(f.numerator, f.denominator)
            self.assertEqual((int(x.numerator), int(x.denominator), str(x)), (f.numerator, f.denominator, str(f)))
            self.assertEqual((frac(x), x == f, hash(x), x.budget), (f, False, hash(x.bytes()), 64))
            self.assertEqual(x, WideRational.parse(str(f)))
            self.assertEqual(WideRational.read(x.bytes()).digest(), x.digest())
            self.assertTrue(check_fraction(WideInteger(3 * f.numerator), WideInteger(3 * f.denominator), x))
            self.assertFalse(check_fraction(WideInteger(f.numerator + 1), WideInteger(f.denominator), x))
            for g in values[::3]:
                y = WideRational(g.numerator, g.denominator)
                self.assertEqual(tuple(frac(v) for v in (x + y, x - y, x * y, -x)), (f + g, f - g, f * g, -f))
                self.assertEqual((x < y, x <= y, x == y, x > y), (f < g, f <= g, f == g, f > g))
                if g:
                    self.assertEqual(frac(x / y), f / g)
                else:
                    with self.assertRaises(fastwsp.OutsideDomain) as e:
                        x / y
                    self.assertEqual(e.exception.operation, "wide rational")

    def test_numbers_of_python_on_either_side(self):
        x = WideRational(6, -4)
        self.assertEqual((str(x), repr(x)), ("-3/2", 'WideRational("-3/2", 64)'))
        self.assertEqual([str(v) for v in (x + 1, 1 + x, x - Fraction(1, 2), 1 - x, x * 4, 4 * x, x / 3, 3 / x)],
                         ["-1/2", "-1/2", "-2", "5/2", "-6", "-6", "-1/2", "-2"])
        self.assertEqual(str(x + Rational(1, 2) + WideInteger(5) + "0.25"), "17/4")
        # A wide integer on the left of a fraction: its own operator steps aside, and the fraction's answers.
        five, half = WideInteger(5, 9), WideRational(1, 2, 7)
        self.assertEqual([str(v) for v in (five + half, five - half, five * half, five / half, half - five)],
                         ["11/2", "9/2", "5/2", "10", "-9/2"])
        self.assertEqual([(five + half).budget, (five * half).budget, (half + five).budget], [7, 7, 7])
        self.assertEqual([str(Rational(1, 2) + half), str(Fraction(1, 2) - half), str(2 * half)], ["1", "0", "1"])
        # What is no whole number is still refused by the whole number's own operators.
        for other in (Fraction(1, 2), None, 0.5, Rational(1, 2)):
            with self.assertRaises(fastwsp.Refused):
                five + other
        same = WideRational.from_rational(Fraction(-3, 2), 9)
        self.assertEqual((x == same, hash(x) == hash(same), x == Fraction(-3, 2), x == -1.5), (True, True, False, False))
        # A comparison takes a WideRational only.
        for other in (1, Fraction(1, 2), WideInteger(1), 0.5, "1"):
            with self.assertRaises(TypeError):
                x < other
        self.assertEqual(str(WideRational("12", "-8", 3)), "-3/2")
        self.assertEqual(WideRational(WideInteger(6, 9), WideInteger(4, 5), 7).budget, 7)
        self.assertEqual((str(WideRational(5)), WideRational(5) == 5), ("5", False))
        with self.assertRaises(fastwsp.InexactRefused):
            x + 0.5
        with self.assertRaises(fastwsp.InexactRefused):
            WideRational(0.5)
        self.assertNotEqual(x, 1.5)
        self.assertNotEqual(x, "-3/2")

    def test_a_rational_goes_wide_and_back(self):
        for n in EXTREMES:
            for d in (1, 3, MAX):
                r = Rational(n, d)
                x = WideRational.from_rational(r, 2)
                self.assertEqual((x.to_rational(), x.budget), (r, 2))
                self.assertEqual(WideRational.from_rational(Fraction(n, d)), x)
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            WideRational.from_rational(MAX, 1)
        self.assertEqual(e.exception.budget, 1)
        power = WideRational(1)
        for _ in range(48):
            power = power * Fraction(7, 8)
        self.assertEqual(frac(power), Fraction(7, 8) ** 48)
        self.assertEqual((power.numerator.limbs, power.denominator.limbs, len(power.bytes())), (3, 3, 72))
        self.assertEqual(power.digest(), "1e6ce6fbf9806bccaa4afeae876117a274f61aeb6ed39bec8ea3047d84d9098a")
        with self.assertRaises(fastwsp.Overflow) as e:
            power.to_rational()
        self.assertEqual(e.exception.operation, "narrowing a wide rational")
        self.assertEqual(str(WideRational(1, 3) + WideRational(1, 2**130)),
                         "1361129467683753853853498429727072845827/4083388403051261561560495289181218537472")

    def test_the_budget_holds_for_each_part_of_the_reduced_result(self):
        step, power = WideRational(7, 8, 2), WideRational(1, 1, 2)
        for _ in range(42):
            power = power * step
        self.assertEqual((power.denominator.bits, power.budget), (127, 2))
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            power * step
        self.assertEqual(e.exception.budget, 2)
        self.assertEqual((str(power / power), str(power - power)), ("1", "0"))
        with self.assertRaises(fastwsp.BudgetSpent):
            power.with_budget(1)
        self.assertEqual(power.with_budget(9).budget, 9)

    def test_bytes_and_text_are_read_strictly(self):
        half = WideRational(6, -4)
        data = b"wide rational - 1 1    \n" + bytes.fromhex("03000000000000000200000000000000")
        self.assertEqual((half.bytes(), half.digest()),
                         (data, "9c1ce996c82ffa3eb2c18f8d183b6489b55fe3daec535081e46523984da2b65a"))
        zero = WideRational(0)
        self.assertEqual((zero.bytes(), zero.digest()),
                         (b"wide rational 0 0 1    \n" + bytes.fromhex("0100000000000000"),
                          "67b4c00dbabddf259026ca974a514d7b5fb362c50659419128f01ad2d1142747"))
        self.assertEqual(WideRational.read(data, 3).budget, 3)
        for wrong in (b"", data[:-1], data + bytes(8),
                      b"wide rational + 1 1    \n" + bytes.fromhex("02000000000000000400000000000000")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                WideRational.read(wrong)
            self.assertEqual(e.exception.operation, "reading a wide rational")
        for text in ("", "1/-2", "+1", "1/", ".5", "\uff11", "1/\uff11", "1.\uff11"):
            with self.assertRaises(fastwsp.GrammarError) as e:
                WideRational.parse(text)
            self.assertEqual(e.exception.errors, [(1, f'"{text}" is not a rational number')])
        for zero_denominator in (lambda: WideRational.parse("1/0"), lambda: WideRational(1, 0),
                                 lambda: check_fraction(WideInteger(1), WideInteger(0), half)):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                zero_denominator()
            self.assertEqual(e.exception.operation, "wide rational")
        self.assertEqual((str(WideRational.parse("-0.50")), str(WideRational.parse("6/3"))), ("-1/2", "2"))

    def test_a_check_past_the_ceiling_is_refused_never_passed(self):
        top = WideInteger(TOP, 4096)
        power = WideRational(7**48, 8**48, 4096)
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            check_fraction(top, top, power)
        self.assertEqual(e.exception.budget, 4096)
        self.assertTrue(check_fraction(top, top, WideRational(1)))
        division = WideInteger(-TOP, 4096).div_rem(WideInteger(2, 4096))
        self.assertEqual((int(division.quotient), int(division.remainder)), (-(2**262143), 1))
        with self.assertRaises(fastwsp.BudgetSpent):
            check_division(WideInteger(-TOP, 4096), WideInteger(2, 4096), division)
        self.assertEqual(repr(Division(WideInteger(3), WideInteger(1))), "Division(3, 1)")


# ---- against tests/reference/wide.py, a plain reference on Python's own integers that shares no code with the library ----

def _reference():
    spec = importlib.util.spec_from_file_location("reference_wide", Path(__file__).resolve().parent / "reference" / "wide.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref = _reference()


def built(call):
    """What the package answers: a value, or the class of its refusal and the field that class carries."""
    try:
        return "value", call()
    except fastwsp.BudgetSpent as e:
        return "BudgetSpent", e.budget
    except fastwsp.OutsideDomain as e:
        return "OutsideDomain", e.operation
    except fastwsp.Overflow as e:
        return "Overflow", e.operation
    except fastwsp.GrammarError:
        return "GrammarError", None


def said(call):
    """What the reference answers, in the same form."""
    try:
        return "value", call()
    except ref.Refused as e:
        return e.kind, None if e.kind == "GrammarError" else e.detail


def fields(d):
    return d.quotient, d.remainder, d.corrections, d.add_backs


def wide(n):
    return WideInteger(n, 4096)


def double_bits(x):
    """The 64 bits of a float, as an int."""
    return struct.unpack("<Q", struct.pack("<d", x))[0]


def from_bits(b):
    return struct.unpack("<d", struct.pack("<Q", b))[0]


LARGEST = (2**53 - 1) * 2**971  # the largest finite float
LIMIT = 2**1024 - 2**970  # the midpoint of it and 2**1024: from here on the nearest float is refused


class Roots(unittest.TestCase):
    def test_the_root_is_the_floor_with_its_remainder_at_the_extremes(self):
        for n, s, r in [(0, 0, 0), (1, 1, 0), (2, 1, 1), (3, 1, 2), (4, 2, 0), (2**64 - 1, 4294967295, 8589934590),
                        (2**64, 4294967296, 0), (MAX, 13043817825332782212, 9119501915260492783), (2**254, 2**127, 0),
                        (TOP, 2**131072 - 1, 2**131073 - 2)]:
            root = wide(n).sqrt_rem()
            self.assertIsInstance(root, Root)
            self.assertEqual((int(root.root), int(root.remainder)), (s, r))
            self.assertTrue(check_root(wide(n), root))
        self.assertEqual(wide(TOP).sqrt_rem().root.limbs, 2048)
        # Both parts at the number's budget.
        root = WideInteger(2**64 - 1, 1).sqrt_rem()
        self.assertEqual((root.root.budget, root.remainder.budget), (1, 1))
        for n in (-1, MIN, -TOP):
            for call in (lambda: wide(n).sqrt_rem(), lambda: check_root(wide(n), Root(wide(0), wide(0)))):
                with self.assertRaises(fastwsp.OutsideDomain) as e:
                    call()
                self.assertEqual(e.exception.operation, "a wide square root")

    def test_every_root_below_2_12_and_seeded_ones_keep_the_law(self):
        for n in range(1 << 12):
            root = wide(n).sqrt_rem()
            s, r = int(root.root), int(root.remainder)
            self.assertEqual((s, r), (math.isqrt(n), n - math.isqrt(n) ** 2))
        rng = random.Random(29)
        for bits in (1, 63, 64, 65, 127, 128, 129, 256, 4096, 20000):
            for _ in range(20):
                n = rng.getrandbits(bits)
                for m in (n, n * n, n * n - 1 if n else 0, n * n + 1):
                    root = wide(m).sqrt_rem()
                    s, r = int(root.root), int(root.remainder)
                    self.assertEqual(s, math.isqrt(m))
                    self.assertTrue(s * s + r == m and 0 <= r <= 2 * s)

    def test_a_root_that_is_not_the_floor_is_false(self):
        w = lambda n: WideInteger(n)
        self.assertEqual([check_root(w(17), Root(w(4), w(1))), check_root(w(17), Root(w(3), w(8))),
                          check_root(w(17), Root(w(5), w(-8))), check_root(w(16), Root(w(4), w(0)))],
                         [True, False, False, True])
        for n in range(0, 120):
            passed = [(s, r) for s in range(-2, 13) for r in range(-2, 26) if check_root(w(n), Root(w(s), w(r)))]
            self.assertEqual(passed, [(math.isqrt(n), n - math.isqrt(n) ** 2)])
        self.assertFalse(check_root(wide(TOP), Root(wide(TOP), wide(0))))
        self.assertFalse(check_root(wide(TOP), Root(wide(2**131072), wide(0))))
        for wrong in ((1, 0), (wide(1), 0), (None, wide(0))):
            with self.assertRaises(TypeError):
                Root(*wrong)


class Floats(unittest.TestCase):
    def test_the_nearest_floats_of_the_worked_examples_come_out_bit_for_bit(self):
        q = lambda n, d=1: WideRational(n, d, 4096)
        for x, bits in [(q(0), 0), (q(1, 3), 0x3fd5555555555555), (q(1, 10), 0x3fb999999999999a),
                        (q(-1, 10), 0xbfb999999999999a), (q(2**53 + 1), 0x4340000000000000),
                        (q(2**53 + 3), 0x4340000000000002), (q(MAX), 0x47e0000000000000), (q(MIN), 0xc7e0000000000000),
                        (q(2**64 - 1), 0x43f0000000000000), (q(LARGEST), 0x7fefffffffffffff),
                        (q(LIMIT - 1), 0x7fefffffffffffff), (q(1, 2**1074), 1), (q(-1, 2**1074), 0x8000000000000001),
                        (q(1, 2**1075), 0), (q(3, 2**1076), 1), (q(2**125 + 1, 2**1200), 1), (q(3, 2**1075), 2),
                        (q(5, 2**1075), 2), (q(1, 2**1050), 0x0000000001000000), (q(-1, 2**1076), 0x8000000000000000),
                        (q(1, 2**1022), 0x0010000000000000), (q(2**53 - 1, 2**1075), 0x0010000000000000),
                        (q(2**178 - 2**125 - 1, 2**1200), 0x000fffffffffffff),
                        (q(314159, 100000), 0x400921f9f01b866e), (q(12345678901234567 * 10**6), 0x4484ea15b273b38a),
                        (q(17976931348623158 * 10**292), 0x7fefffffffffffff), (q(1, TOP), 0), (q(-1, TOP), 1 << 63),
                        (q(TOP, TOP - 2), 0x3ff0000000000000)]:
            self.assertEqual(double_bits(x.nearest_f64()), bits, str(x)[:40])
            self.assertEqual(double_bits(float(x)), bits)
            self.assertTrue(check_nearest(x, from_bits(bits)))
        self.assertEqual(double_bits(q(1, 3).nearest_f64()) & (2**52 - 1) | 2**52, 6004799503160661)
        for past in (LIMIT, TOP, -LIMIT, -TOP, 2**1024):
            for call in (lambda: q(past).nearest_f64(), lambda: float(q(past))):
                with self.assertRaises(fastwsp.Overflow) as e:
                    call()
                self.assertEqual(e.exception.operation, "the nearest float")

    def test_a_claimed_float_is_checked_against_the_midpoints_to_its_neighbours(self):
        third = WideRational(1, 3)
        x = third.nearest_f64()
        b = double_bits(x)
        self.assertEqual([check_nearest(third, v) for v in (x, from_bits(b - 1), from_bits(b + 1), -x)],
                         [True, False, False, False])
        half = WideRational(1, 2**1075, 4096)
        self.assertEqual([check_nearest(half, v) for v in (0.0, from_bits(1), -0.0)], [True, False, False])
        largest = from_bits(0x7fefffffffffffff)
        self.assertEqual([check_nearest(WideRational(LIMIT - 1), largest), check_nearest(WideRational(LIMIT), largest)],
                         [True, False])
        zero = WideRational(0)
        self.assertEqual([check_nearest(zero, v) for v in (-0.0, 0.0, math.nan, math.inf, -math.inf)],
                         [False, True, False, False, False])
        self.assertEqual([check_nearest(third, v) for v in (math.nan, math.inf, -math.inf)], [False, False, False])
        near_one = WideRational(TOP, TOP - 2, 4096)
        self.assertEqual([check_nearest(near_one, v) for v in (1.0, from_bits(0x3fefffffffffffff),
                                                               from_bits(0x3ff0000000000001))], [True, False, False])
        # A claimed float that is not a float is refused, never read as one.
        for wrong in (1, Fraction(1, 3), "0.1", None, True):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                check_nearest(third, wrong)
            self.assertEqual(e.exception.operation, "a claimed float")

    def test_the_nearest_float_agrees_with_pythons_on_small_and_seeded_fractions(self):
        # Python's float of a Fraction rounds to nearest with ties to even, and raises past the largest float.
        cases = [Fraction(p, d) for p in range(-63, 64) for d in range(1, 64)]
        rng = random.Random(31)
        for _ in range(3000):
            n, d = rng.getrandbits(rng.choice((1, 8, 53, 54, 64, 200, 2000))), rng.getrandbits(rng.choice((1, 8, 64, 300)))
            if d == 0:
                continue
            shift = rng.randrange(-1200, 1100)
            x = Fraction(n * 2**shift, d) if shift >= 0 else Fraction(n, d * 2**-shift)
            cases.append(-x if rng.random() < 0.5 else x)
        # Ties at every scale, with the last bit even and odd, and the edges of the range.
        for e in range(-1080, 975, 7):
            for m in (2**52, 2**52 + 1, 2**53 - 1, 3, 1):
                cases += [Fraction(2 * m + 1) * Fraction(2)**(e - 1), Fraction(2 * m + 1) * Fraction(2)**(e - 1) * -1]
        cases += [Fraction(LIMIT - 1), Fraction(LIMIT), Fraction(1, 2**1075), Fraction(1, 2**1076)]
        values = []
        for x in cases:
            w = WideRational(x.numerator, x.denominator, 4096)
            try:
                expected = float(x)
            except OverflowError:
                with self.assertRaises(fastwsp.Overflow):
                    w.nearest_f64()
                self.assertGreaterEqual(abs(x), LIMIT)
                continue
            f = w.nearest_f64()
            self.assertEqual(double_bits(f), double_bits(expected), str(x)[:60])
            self.assertTrue(check_nearest(w, f))
            b = double_bits(f) & ~(1 << 63)
            if b:
                self.assertFalse(check_nearest(w, from_bits(double_bits(f) - 1)))
                self.assertEqual(double_bits((-w).nearest_f64()), double_bits(f) ^ (1 << 63))
            self.assertFalse(check_nearest(w, from_bits(double_bits(f) + 1)))
            values.append((x, f))
        values.sort(key=lambda v: v[0])
        self.assertTrue(all(a[1] <= b[1] for a, b in zip(values, values[1:])))
        # A value that is a float gives that float.
        for _ in range(500):
            f = from_bits(rng.getrandbits(64) & 0x7fefffffffffffff)
            x = Fraction(f)
            self.assertEqual(double_bits(WideRational(x.numerator, x.denominator, 4096).nearest_f64()), double_bits(f))


class ReferenceDigits(unittest.TestCase):
    def test_the_reference_gives_the_worked_divisions(self):
        self.assertEqual(ref.divide_digits([3, 0, 1 << 63], [1, 0, 1 << 61], 64), ([3], [0, 0, 1 << 61], 0, 1))
        self.assertEqual(ref.divide_digits([3, 0, 8], [1, 0, 2], 4), ([3], [0, 0, 2], 0, 1))
        self.assertEqual(ref.divide_digits([3, 0, 4], [1, 0, 1], 3), ([3], [0, 0, 1], 0, 1))
        for u, v, expected in (([0, 0, 2], [1, 0, 1], ([1], [15, 15], 0, 1)),
                               ([0, 0, 0, 1], [1, 0, 1], ([15], [1, 15], 1, 1)),
                               ([0, 0, 0, 1], [2, 0, 1], ([15], [2, 14], 2, 0)),
                               ([0, 0, 1, 1], [1, 1, 1], ([15], [1, 0, 1], 2, 1))):
            self.assertEqual(ref.divide_digits(u, v, 4), expected)

    def test_every_small_division_has_the_references_digits_and_counts(self):
        # Every dividend below `top` by every divisor of the range, in bases 2, 4 and 8: the digits and both counts.
        for bits, top, divisors in ((1, 256, range(1, 32)), (2, 1024, range(1, 64)), (3, 4096, range(8, 64))):
            lists = [ref.digits_of(n, bits) for n in range(top)]
            tally = [0, 0, 0, 0]
            for d in divisors:
                v = ref.digits_of(d, bits)
                for n, u in enumerate(lists):
                    expected = ref.divide_digits(u, v, bits)
                    if fields(divide_digits(u, v, bits)) != expected:
                        self.fail(f"{n} by {d} in base {1 << bits}: {fields(divide_digits(u, v, bits))}, not {expected}")
                    if (ref.number_of(expected[0], bits), ref.number_of(expected[1], bits)) != divmod(n, d):
                        self.fail(f"the reference is wrong at {n} by {d} in base {1 << bits}")
                    if n % 41 == 0 and fields(divide_digits(u + [0, 0], v + [0], bits)) != expected:
                        self.fail(f"zeros on top change {n} by {d} in base {1 << bits}")
                    if d >= 1 << bits:
                        tally[0] += expected[3] > 0
                        tally[1] += expected[2] > 0
                        tally[2] = max(tally[2], expected[3])
                        tally[3] = max(tally[3], expected[2])
            if bits == 2:  # the figures the design publishes for base 4
                self.assertEqual(tally, [5321, 26551, 2, 7])

    def test_seeded_divisions_at_every_digit_size_have_the_references_digits_and_counts(self):
        rng = random.Random(4096)
        for bits in (1, 2, 5, 13, 32, 63, 64):
            base = 1 << bits
            edge = sorted(d for d in {0, 1, 2, base // 2 - 1, base // 2, base // 2 + 1, base - 2, base - 1} if 0 <= d < base)
            for _ in range(1500):
                u = [rng.choice(edge) if rng.random() < 0.7 else rng.randrange(base) for _ in range(rng.randrange(9))]
                v = [rng.choice(edge) if rng.random() < 0.7 else rng.randrange(base) for _ in range(rng.randrange(1, 6))]
                expected = said(lambda: ref.divide_digits(u, v, bits))
                self.assertEqual(built(lambda: fields(divide_digits(u, v, bits))), expected, (u, v, bits))
                if expected[0] == "value":
                    q, r = expected[1][:2]
                    self.assertEqual((ref.number_of(q, bits), ref.number_of(r, bits)),
                                     divmod(ref.number_of(u, bits), ref.number_of(v, bits)))

    def test_what_is_not_a_digit_list_is_refused_as_the_reference_refuses_it(self):
        for u, v, bits in (([1], [1], 0), ([1], [1], 65), ([4], [1], 2), ([1], [4], 2), ([1], [0, 0], 4), ([1], [], 4),
                           ([], [], 1), ([], [1], 1), ([0, 0], [1], 64), ([2**64 - 1], [2**64 - 1], 64),
                           ([0] * 262_145, [1], 4), ([1], [1] + [0] * 262_144, 4), ([0] * 262_144, [1], 4)):
            self.assertEqual(built(lambda: fields(divide_digits(u, v, bits))), said(lambda: ref.divide_digits(u, v, bits)),
                             (len(u), len(v), bits))


class ReferenceBytes(unittest.TestCase):
    WHOLES = EXTREMES + [TOP, -TOP] + [s * (2**(64 * k) + e) for k in (1, 2, 3, 63, 64, 4095) for e in (-1, 0, 1)
                                        for s in (1, -1)]
    PARTS = [(-3, 2), (0, 1), (1, 3), (7**48, 8**48), (2**64, 3), (-1, 2**64), (TOP, TOP - 1), (-1, TOP), (TOP, 1),
             (2**(64 * 99) + 1, 2**(64 * 99) + 3), (2**(64 * 999) + 1, 2**(64 * 99) + 3), (MIN, MAX)]

    def test_the_reference_gives_the_published_digests(self):
        self.assertEqual([ref.digest(ref.integer_bytes(n)) for n in (0, -1, MIN, MAX)],
                         ["06fa855ad1466571f9e8611b84ebeeb0f38d1020c06b0a3d62140353bc526e0e",
                          "da267325386de507e6485c934a62073e6abfdbeb3681ce4adc8c4ec949a061b0",
                          "7ff8bb302c89684623f36bf361e58bebb696441e8d83b6311681b14ffe3d2a3d",
                          "8753dff40f8621cf6a611ecb7e237f15e4a502ef7a593b73271ce8317861a5fc"])
        self.assertEqual([ref.digest(ref.rational_bytes(p, q)) for p, q in ((-3, 2), (0, 1), (7**48, 8**48))],
                         ["9c1ce996c82ffa3eb2c18f8d183b6489b55fe3daec535081e46523984da2b65a",
                          "67b4c00dbabddf259026ca974a514d7b5fb362c50659419128f01ad2d1142747",
                          "1e6ce6fbf9806bccaa4afeae876117a274f61aeb6ed39bec8ea3047d84d9098a"])

    def test_bytes_and_digests_are_the_references(self):
        for a in self.WHOLES:
            x, data = wide(a), ref.integer_bytes(a)
            self.assertEqual((x.bytes(), x.digest(), x.limbs), (data, ref.digest(data), len(ref.limbs(a))))
            self.assertEqual(int(WideInteger.read(data, 4096)), a)
        for p, q in self.PARTS:
            f = Fraction(p, q)
            x, data = WideRational(p, q, 4096), ref.rational_bytes(f.numerator, f.denominator)
            self.assertEqual((x.bytes(), x.digest()), (data, ref.digest(data)))
            self.assertEqual(frac(WideRational.read(data, 4096)), f)
            self.assertEqual(ref.read_rational(data, 4096), (f.numerator, f.denominator))

    def forgeries(self, true):
        """The true bytes (the control) and every forgery of them: each byte swapped, the end cut, a tail added."""
        forged = {true}
        for i in range(len(true)):
            for swap in b" 0129+-\n\x00\x01\x7f\x80\xff":
                forged.add(true[:i] + bytes([swap]) + true[i + 1:])
        for cut in range(1, 10):
            forged.add(true[:-cut])
        for tail in (b"\x00", b" ", b"\n", bytes(8), b"\x01" + bytes(7)):
            forged.add(true + tail)
        return sorted(forged)

    def test_every_forged_byte_of_a_whole_number_is_read_or_refused_as_the_reference_says(self):
        one = (1).to_bytes(8, "little")
        shaped = [b"wide integer + 1\n" + one, b"wide integer + 1" + b" " * 15 + b"\n" + one,
                  b"wide integer + 01     \n" + one, b"wide integer  + 1     \n" + one, b"WIDE INTEGER + 1      \n" + one,
                  b"wide integer + 1\t      \n" + one, b"wide integer + +1     \n" + one, b"wide integer + 1      \r" + one,
                  b"wide integer + 4097   \n" + one * 4097, b"wide integer + 4096   \n" + one * 4096,
                  b"wide integer 0 1      \n" + bytes(8), b"wide integer + 1      \n" + bytes(8),
                  b"wide integer + 2      \n" + one + bytes(8), b"wide integer + 0      \n", b"wide integer - 0      \n",
                  b"wide rational 0 0 1    \n" + one, b"", b"\n", b"wide integer 0 0"]
        for a in (0, -1, 1, MAX, MIN, 2**128, 5 - 2**192):
            true = ref.integer_bytes(a)
            for data in self.forgeries(true) + shaped:
                for budget in (0, 1, 2, 3, 4096, 4097):
                    self.assertEqual(built(lambda: int(WideInteger.read(data, budget))),
                                     said(lambda: ref.read_integer(data, budget)), (data[:40], len(data), budget))
            self.assertEqual(built(lambda: int(WideInteger.read(true, 4096))), ("value", a))

    def test_every_forged_byte_of_a_fraction_is_read_or_refused_as_the_reference_says(self):
        one, two, four = ((n).to_bytes(8, "little") for n in (1, 2, 4))
        shaped = [b"wide rational + 1 1    \n" + two + four, b"wide rational + 1 1    \n" + two + one,
                  b"wide rational + 1 0    \n" + one, b"wide rational + 1 1    \n" + one + bytes(8),
                  b"wide rational 0 0 1    \n" + two, b"wide rational 0 0 0    \n", b"wide rational 0 1 1    \n" + bytes(8) + one,
                  b"wide rational - 0 1    \n" + one, b"wide rational + 1 1\n" + one + two,
                  b"wide rational + 1 1" + b" " * 12 + b"\n" + one + two, b"wide rational + 1  1   \n" + one + two,
                  b"wide rational + 01 1   \n" + one + two, b"wide rational + 4097 1 \n" + one * 4098,
                  b"wide rational + 1 4097 \n" + one * 4098, b"wide rational + 4096 4096" + b" " * 6 + b"\n" + one * 8192,
                  b"wide rational + 4096 1 \n" + one * 4097, b"wide integer + 1      \n" + one, b""]
        for p, q in ((-3, 2), (0, 1), (1, 3), (7**48, 8**48), (2**64, 3), (1, 2**64 + 1)):
            true = ref.rational_bytes(p, q)
            for data in self.forgeries(true) + shaped:
                for budget in (0, 1, 2, 3, 4096, 4097):
                    self.assertEqual(built(lambda: (lambda x: (int(x.numerator), int(x.denominator)))(WideRational.read(data, budget))),
                                     said(lambda: ref.read_rational(data, budget)), (data[:48], len(data), budget))
            self.assertEqual(built(lambda: frac(WideRational.read(true, 4096))), ("value", Fraction(p, q)))


class ReferenceChecks(unittest.TestCase):
    def test_a_forged_division_passes_nowhere_and_the_true_one_everywhere(self):
        whole = {n: WideInteger(n) for n in range(-25, 26)}
        claims = [(q, r, Division(whole[q], whole[r])) for q in range(-25, 26) for r in range(-8, 9)]
        for n in range(-20, 21):
            for d in range(-7, 8):
                if d == 0:
                    self.assertEqual(built(lambda: check_division(whole[n], whole[d], claims[0][2])),
                                     ("OutsideDomain", "wide division"))
                    continue
                passed = []
                for q, r, claim in claims:
                    got = check_division(whole[n], whole[d], claim)
                    if got != ref.check_division(n, d, q, r):
                        self.fail(f"{n} by {d}: the claim ({q}, {r}) is {got}")
                    if got:
                        passed.append((q, r))
                self.assertEqual(passed, [ref.div_rem(n, d)])  # the control: the true pair passes, and only it

    def test_a_forged_fraction_passes_nowhere_and_the_true_one_everywhere(self):
        whole = {n: WideInteger(n) for n in range(-12, 13)}
        claims = [(f, WideRational(f.numerator, f.denominator))
                  for f in sorted({Fraction(a, b) for a in range(-12, 13) for b in range(1, 8)})]
        for p in range(-12, 13):
            for q in range(-6, 7):
                if q == 0:
                    self.assertEqual(built(lambda: check_fraction(whole[p], whole[q], claims[0][1])),
                                     ("OutsideDomain", "wide rational"))
                    continue
                passed = []
                for f, claim in claims:
                    got = check_fraction(whole[p], whole[q], claim)
                    if got != ref.check_fraction(p, q, f.numerator, f.denominator):
                        self.fail(f"{p}/{q}: the claim {f} is {got}")
                    if got:
                        passed.append(f)
                self.assertEqual(passed, [Fraction(p, q)])  # the control

    def test_a_check_at_the_ceiling_is_refused_or_false_as_the_reference_says_and_never_wrongly_true(self):
        half = 2**262143
        for n, d in ((TOP, 3), (-TOP, 3), (TOP, TOP), (1 - TOP, half), (-TOP, TOP), (TOP, -TOP), (-TOP, 2),
                     (TOP, 2**64), (-half, half - 1), (TOP, -1), (-TOP, 1), (0, TOP), (half, -half)):
            q, r = euclid(n, d)
            claims = [(q, r), (q + 1, r), (q, r + 1), (q, -1), (TOP, 0), (-TOP, 0), (TOP, -1), (-TOP, abs(d)),
                      (TOP, abs(d) - 1), (0, abs(n)), (1, 0), (-1, 0), (TOP, TOP), (-TOP, TOP)]
            for cq, cr in claims:
                if max(abs(cq), abs(cr)) > TOP:
                    continue
                expected = said(lambda: ref.check_division(n, d, cq, cr))
                got = built(lambda: check_division(wide(n), wide(d), Division(wide(cq), wide(cr))))
                self.assertEqual(got, expected, (n.bit_length(), d.bit_length(), cq.bit_length(), cr.bit_length()))
                if (cq, cr) != (q, r):
                    self.assertNotEqual(got, ("value", True))
        for p, q, claim in ((TOP, TOP, Fraction(1)), (TOP, TOP, Fraction(7**48, 8**48)), (TOP, 3, Fraction(TOP, 3)),
                            (TOP, TOP - 1, Fraction(TOP, TOP - 1)), (half, 3, Fraction(half, 3)), (0, TOP, Fraction(0)),
                            (TOP, -1, Fraction(-TOP)), (1, TOP, Fraction(1, TOP)), (1, TOP, Fraction(1, TOP - 1)),
                            (TOP, -TOP, Fraction(-1)), (TOP, -TOP, Fraction(1)), (-TOP, half, Fraction(-TOP, half))):
            expected = said(lambda: ref.check_fraction(p, q, claim.numerator, claim.denominator))
            got = built(lambda: check_fraction(wide(p), wide(q), WideRational(claim.numerator, claim.denominator, 4096)))
            self.assertEqual(got, expected, (p.bit_length(), q.bit_length()))
            if claim != Fraction(p, q):
                self.assertNotEqual(got, ("value", True))


class ReferenceBudgets(unittest.TestCase):
    EDGE = [0, 1, 2, 2**63, 2**64 - 1, 2**64, 2**64 + 1, 2**127, 2**128 - 1, 2**128, 2**191, 2**192 - 1]

    def test_a_whole_number_is_refused_only_where_the_result_passes_the_smaller_budget(self):
        rng = random.Random(64)

        def whole(budget):
            while True:
                n = rng.choice(self.EDGE) * rng.choice((1, -1)) + rng.randrange(-2, 3)
                if len(ref.limbs(n)) <= budget:
                    return n

        for _ in range(3000):
            bx, by = rng.randrange(1, 4), rng.randrange(1, 4)
            a, b, least = whole(bx), whole(by), min(bx, by)
            x, y = WideInteger(a, bx), WideInteger(b, by)
            for name, call, plain in (("+", lambda: x + y, a + b), ("-", lambda: x - y, a - b), ("*", lambda: x * y, a * b),
                                      ("gcd", lambda: x.gcd(y), math.gcd(a, b))):
                self.assertEqual(built(lambda: (lambda v: (int(v), v.budget))(call())),
                                 said(lambda: (ref.held(plain, least), least)), (name, a, bx, b, by))
            self.assertEqual(built(lambda: (lambda v: (int(v.quotient), int(v.remainder), v.quotient.budget, v.remainder.budget))(x.div_rem(y))),
                             said(lambda: ref.div_rem(a, b, least) + (least, least)), ("div_rem", a, bx, b, by))
            self.assertEqual((x < y, x == y, x > y), (a < b, a == b, a > b))

    def test_a_fraction_is_refused_only_where_a_part_of_the_reduced_result_passes_the_smaller_budget(self):
        rng = random.Random(128)
        parts = [1, 2, 3, 7, 2**32, 2**63, 2**64 - 1, 2**64, 2**64 + 1, 2**127 - 1, 2**128 - 1]

        def value(budget):
            while True:
                f = Fraction(rng.choice(parts + [0]) * rng.choice((1, -1)), rng.choice(parts))
                if max(len(ref.limbs(f.numerator)), len(ref.limbs(f.denominator))) <= budget:
                    return f

        for _ in range(3000):
            bx, by = rng.randrange(1, 3), rng.randrange(1, 3)
            f, g = value(bx), value(by)
            x, y = WideRational(f.numerator, f.denominator, bx), WideRational(g.numerator, g.denominator, by)
            for name, call in (("+", lambda: x + y), ("-", lambda: x - y), ("*", lambda: x * y), ("/", lambda: x / y)):
                self.assertEqual(built(lambda: (lambda v: (frac(v), v.budget))(call())),
                                 said(lambda: ref.combine(name, f, bx, g, by)), (name, f, bx, g, by))
            self.assertEqual((x < y, x == y, x > y), (f < g, f == g, f > g))

    def test_text_is_read_as_the_reference_reads_it(self):
        texts = ["", "-", "+1", "1.5", " 1", "1 ", "-0", "007", "-007", "\uff11", "1\uff11", "\u0663", "\u00b2", "1/-2",
                 "1/0", "0/0", "1/", "/1", "1.", ".5", "1e3", "0x10", "1_000", "1\n", "\n1", "-1/2", "-0/5", "1.50",
                 "-0.0", "1/02", "--1", "1/2/3", "1.2.3", "1/2.5", "1\x00", "-", "-/1", "- 1", "1 /2", "0", "-0/1", "0.0",
                 "12345678901234567890123456789012345678901234567890", "-18446744073709551616", "18446744073709551615",
                 "18446744073709551616/18446744073709551617", "0.00000000000000000001", "4/6", "-10/4", "3.140"]
        for text in texts:
            for budget in (1, 64):
                self.assertEqual(built(lambda: int(WideInteger.parse(text, budget))),
                                 said(lambda: ref.parse_integer(text, budget)), (text, budget))
                self.assertEqual(built(lambda: frac(WideRational.parse(text, budget))),
                                 said(lambda: ref.parse_rational(text, budget)), (text, budget))

    def test_a_part_of_a_fraction_written_past_twice_the_ceiling_is_refused_before_it_is_reduced(self):
        # 2^524288, the first number of 8,193 limbs, has 157,827 digits.
        fits, past, zeros = "9" * 157_826, "9" * 157_828, "0" * 200_000
        import sys
        limit = sys.get_int_max_str_digits()
        sys.set_int_max_str_digits(0)  # the reference reads these texts with Python's own int
        try:
            for text, budget in ((f"{fits}/{fits}", 1), (f"{past}/{past}", 1), (f"1/{past}", 4096), (f"0.{past}", 4096),
                                 (f"{zeros}6/{zeros}4", 1), (f"{past}/0", 1), (f"{fits}/7", 4096), (f"-{past}", 4096)):
                self.assertEqual(built(lambda: frac(WideRational.parse(text, budget))),
                                 said(lambda: ref.parse_rational(text, budget)), (text[:12], len(text), budget))
        finally:
            sys.set_int_max_str_digits(limit)
        self.assertEqual(built(lambda: WideRational.parse(f"{past}/{past}")), ("BudgetSpent", 8192))
        self.assertEqual(str(WideRational.parse(f"{fits}/{fits}", 1)), "1")


class Source(unittest.TestCase):
    """The worked numbers of Brent & Zimmermann's Modern Computer Arithmetic (2010, version 0.5.9), by the printed page."""

    def test_the_division_of_page_16_comes_out_at_every_digit_size(self):
        # The example of Algorithm 1.6 (BasecaseDivRem): A by B gives the quotient Q and the remainder R.
        a, b, q, r = 766970544842443844, 862664913, 889071217, 778334723
        d = wide(a).div_rem(wide(b))
        self.assertEqual((int(d.quotient), int(d.remainder)), (q, r))
        self.assertTrue(check_division(wide(a), wide(b), d))
        # Through the one kernel wherever the divisor holds two digits or more, with the reference's two counts.
        for bits in range(1, 30):
            self.assertGreaterEqual(len(digits(b, bits)), 2)
            d = divide_digits(digits(a, bits), digits(b, bits), bits)
            self.assertEqual((d.quotient, d.remainder), (digits(q, bits), digits(r, bits)))
            self.assertEqual(fields(d), ref.divide_digits(digits(a, bits), digits(b, bits), bits))

    def test_the_square_root_of_page_26_comes_out(self):
        # SqrtRem on m = 123 456 789 gives s = 11 111 and r = 2 468; SqrtInt ends at the same root.
        root = wide(123456789).sqrt_rem()
        self.assertEqual((int(root.root), int(root.remainder)), (11111, 2468))
        self.assertTrue(check_root(wide(123456789), root))
        self.assertFalse(check_root(wide(123456789), Root(wide(11112), wide(123456789 - 11112**2))))

    def test_the_products_of_pages_3_and_4_come_out(self):
        self.assertEqual(int(wide(6006004009001003) * wide(7001002001007)), 42048046085072086042070010021)
        self.assertEqual(int(wide(123) * wide(456)), 56088)

    def test_the_steps_of_euclids_algorithm_of_page_30_come_out(self):
        a, b = 427419669081, 321110693270
        first = wide(a).div_rem(wide(b))
        self.assertEqual((int(first.quotient), int(first.remainder)), (1, 106308975811))
        second = wide(b).div_rem(first.remainder)
        self.assertEqual((int(second.quotient), int(second.remainder)), (3, 2183765837))
        self.assertEqual(int(first.remainder.div_rem(second.remainder).quotient), 48)
        self.assertEqual(int(wide(a) - wide(b)), 106308975811)
        self.assertEqual(int(wide(-3) * wide(a) + wide(4) * wide(b)), 2183765837)
        x, y = wide(-148) * wide(a) + wide(197) * wide(b), wide(441) * wide(a) - wide(587) * wide(b)
        self.assertEqual((int(x), int(y)), (695550202, 97115231))
        # Each pair may take the place of the one before it, so the three have one greatest common divisor.
        common = int(wide(a).gcd(wide(b)))
        self.assertEqual((int(first.remainder.gcd(second.remainder)), int(x.gcd(y))), (common, common))


# ---- the square root and the nearest float, against the reference ----

from fastwsp.ground.wide import Root as _Root, check_nearest as _check_nearest, check_root as _check_root  # noqa: E402

_T = 2**262144 - 1
_L = 2**1024 - 2**970  # the midpoint of the largest double and 2^1024
_K = 2**262089 + 1
# Values at the edges and the bits of their nearest double: the reference gives each (the first test holds it to
# them), and tests/test_js_wide.mjs holds the npm package to the same rows.
EDGES = [
    ("0", 0, 1, "0000000000000000"), ("1/3", 1, 3, "3fd5555555555555"), ("1/10", 1, 10, "3fb999999999999a"),
    ("-1/10", -1, 10, "bfb999999999999a"), ("2^53 + 1", 2**53 + 1, 1, "4340000000000000"),
    ("2^53 + 3", 2**53 + 3, 1, "4340000000000002"), ("2^54 - 1", 2**54 - 1, 1, "4350000000000000"),
    ("i128::MAX", 2**127 - 1, 1, "47e0000000000000"), ("i128::MIN", -2**127, 1, "c7e0000000000000"),
    ("u64::MAX", 2**64 - 1, 1, "43f0000000000000"), ("the largest double", (2**53 - 1) * 2**971, 1, "7fefffffffffffff"),
    ("the boundary less one", _L - 1, 1, "7fefffffffffffff"),
    ("the boundary less 2^-1100", _L * 2**1100 - 1, 2**1100, "7fefffffffffffff"), ("the boundary", _L, 1, "Overflow"),
    ("the boundary and 2^-1100", _L * 2**1100 + 1, 2**1100, "Overflow"), ("-(the boundary)", -_L, 1, "Overflow"),
    ("-(the boundary less one)", -(_L - 1), 1, "ffefffffffffffff"), ("2^1024", 2**1024, 1, "Overflow"),
    ("2^262144 - 1", _T, 1, "Overflow"), ("-(2^262144 - 1)", -_T, 1, "Overflow"),
    ("2^-1074", 1, 2**1074, "0000000000000001"), ("-2^-1074", -1, 2**1074, "8000000000000001"),
    ("2^-1075", 1, 2**1075, "0000000000000000"), ("-2^-1075", -1, 2**1075, "8000000000000000"),
    ("2^-1075 and 2^-1200", 2**125 + 1, 2**1200, "0000000000000001"), ("3/2^1076", 3, 2**1076, "0000000000000001"),
    ("-2^-1076", -1, 2**1076, "8000000000000000"), ("1/(2^262144 - 1)", 1, _T, "0000000000000000"),
    ("-1/(2^262144 - 1)", -1, _T, "8000000000000000"), ("2^-1050", 1, 2**1050, "0000000001000000"),
    ("the least normal less half a step", 2**53 - 1, 2**1075, "0010000000000000"),
    ("that less 2^-1200", 2**178 - 2**125 - 1, 2**1200, "000fffffffffffff"),
    ("the largest subnormal", 2**52 - 1, 2**1074, "000fffffffffffff"), ("the least normal", 1, 2**1022, "0010000000000000"),
    ("314159/100000", 314159, 100000, "400921f9f01b866e"),
    ("12345678901234567e6", 12345678901234567 * 10**6, 1, "4484ea15b273b38a"),
    ("17976931348623158e292", 17976931348623158 * 10**292, 1, "7fefffffffffffff"),
    ("a tie above 1 at 4,096 limbs", (2**53 + 1) * _K, 2**53 * _K, "3ff0000000000000"),
    ("a hair above it", (2**53 + 1) * _K + 1, 2**53 * _K, "3ff0000000000001"),
    ("a hair below it", (2**53 + 1) * _K - 1, 2**53 * _K, "3ff0000000000000"),
    ("(2^262144 - 1)/(2^262144 - 3)", _T, _T - 2, "3ff0000000000000"),
    ("-(2^262144 - 1)/(2^262144 - 3)", -_T, _T - 2, "bff0000000000000"),
    ("(2^262144 - 3)/(2^262144 - 1)", _T - 2, _T, "3ff0000000000000"),
    ("3/2 at 4,096 limbs", 3 * 2**262142 + 1, 2**262143 + 1, "3ff8000000000000"),
    ("2^-1075 and a hair, at 4,096 limbs", 2**261069, _T, "0000000000000001"),
    ("2^-1075 less a hair, at 4,096 limbs", 2**261069 - 1, _T, "0000000000000000"),
    ("2^-1076 and a hair, at 4,096 limbs", 2**261068, _T, "0000000000000000"),
    ("2^-1076 less a hair, at 4,096 limbs", 2**261068 - 1, _T, "0000000000000000"),
    ("2^-1074 and a hair, at 4,096 limbs", 2**261070, _T, "0000000000000001"),
    ("-(2^-1074 less a hair), at 4,096 limbs", -(2**261070 - 1), _T, "8000000000000001"),
    ("2^1025 and a hair, at 4,096 limbs", _T, 2**261119 - 1, "Overflow"),
    ("2^1100, at 4,096 limbs", _T, 2**261044, "Overflow"),
]


def _bits(d):
    return f"{ref.bits_of(d):016x}"


def _nearest_of(p, q):
    """The package's nearest double to p/q, as its bits, or the class of its refusal and the field it carries."""
    answer = built(lambda: WideRational(p, q, 4096).nearest_f64())
    return _bits(answer[1]) if answer[0] == "value" else answer


def _said_nearest(p, q):
    answer = said(lambda: ref.nearest(p, q))
    return _bits(answer[1]) if answer[0] == "value" else answer


def _forgeries(d):
    """Claims other than d: a step either way, the other sign, the zero of the other sign, the least and the largest
    subnormal, the least normal, the largest double, a NaN and both infinities."""
    out = [math.nextafter(d, math.inf), math.nextafter(d, -math.inf), -d, math.copysign(0.0, -math.copysign(1.0, d)),
           5e-324, -5e-324, ref.double_of(2**52 - 1), ref.double_of(2**52), ref.double_of(ref.LARGEST), math.nan,
           math.inf, -math.inf]
    return [c for c in out if not (c == d and math.copysign(1.0, c) == math.copysign(1.0, d))]


class ReferenceRoots(unittest.TestCase):
    def test_the_reference_gives_the_worked_roots(self):
        self.assertEqual(ref.sqrt_rem(123456789), (11111, 2468))  # Brent & Zimmermann (2010), p. 26
        for n, root in ((0, 0), (1, 1), (2, 1), (3, 1), (4, 2), (2**64 - 1, 4294967295), (2**64, 4294967296),
                        (2**127 - 1, 13043817825332782212), (2**254, 2**127), (17, 4), (16, 4)):
            self.assertEqual(ref.sqrt_rem(n), (root, n - root * root))
        self.assertTrue(ref.is_floor_root(_T, 2**131072 - 1))
        self.assertEqual(said(lambda: ref.sqrt_rem(-1)), ("OutsideDomain", "a wide square root"))

    def test_every_root_to_2_16_is_the_bisections_and_passes_its_check(self):
        for n in range(2**16 + 1):
            x = WideInteger(n, 1 + n % 3)
            root = x.sqrt_rem()
            s, r = int(root.root), int(root.remainder)
            if (s, r) != ref.sqrt_rem(n):
                self.fail(f"the root of {n} is ({s}, {r}), not {ref.sqrt_rem(n)}")
            self.assertEqual((root.root.budget, root.remainder.budget), (x.budget, x.budget))
            self.assertTrue(_check_root(x, root))

    def test_squares_and_their_neighbours_at_and_around_every_power_of_two_to_the_cap(self):
        powers = sorted(set(range(0, 260)) | {64 * j + d for j in (5, 8, 16, 32, 63, 64, 128, 256, 512, 1024, 2047, 2048)
                                              for d in (-1, 0, 1)})
        for k in powers:
            for m in (2**k - 1, 2**k, 2**k + 1):
                for n, s in ((m * m - 1, m - 1), (m * m, m), (m * m + 1, m if m else 1)):
                    if n < 0 or n > _T:
                        continue
                    x = wide(n)
                    root = x.sqrt_rem()
                    got = (int(root.root), int(root.remainder))
                    self.assertTrue(ref.is_floor_root(n, got[0]), (k, m, n - m * m))
                    self.assertEqual(got, (s, n - s * s), (k, m, n - m * m))
                    if n.bit_length() <= 1024:
                        self.assertEqual(got, ref.sqrt_rem(n))
                    self.assertTrue(_check_root(x, root))
                    self.assertTrue(ref.check_root(n, *got))

    def test_the_ends_of_u64_and_i128_and_one_past_the_cap(self):
        for n in (2**64 - 1, 2**64, 2**127 - 1, 2**127, 2**128 - 1, _T):
            root = wide(n).sqrt_rem()
            self.assertTrue(ref.is_floor_root(n, int(root.root)))
            self.assertEqual(int(root.remainder), n - int(root.root)**2)
        self.assertEqual(built(lambda: WideInteger(_T + 1, 4096)), ("BudgetSpent", 4096))
        for n in (-1, -2**127, -_T):
            self.assertEqual(built(lambda: wide(n).sqrt_rem()), said(lambda: ref.sqrt_rem(n)))
            self.assertEqual(built(lambda: _check_root(wide(n), _Root(wide(0), wide(0)))),
                             said(lambda: ref.check_root(n, 0, 0)))
            self.assertEqual(said(lambda: ref.check_root(n, 0, 0)), ("OutsideDomain", "a wide square root"))

    def test_seeded_roots_of_up_to_4096_limbs_hold_the_law(self):
        rng = random.Random(2025)
        for size in (1, 2, 3, 7, 64, 65, 128, 1000, 4096, 2**16, 2**18 - 1, 2**18):
            for _ in range(40 if size <= 4096 else 3):
                n = rng.getrandbits(size) | (1 << (size - 1)) if rng.random() < 0.8 else (1 << size) - 1
                root = wide(n).sqrt_rem()
                s, r = int(root.root), int(root.remainder)
                self.assertTrue(ref.is_floor_root(n, s) and r == n - s * s and 0 <= r <= 2 * s, size)
                if size <= 4096:
                    self.assertEqual((s, r), ref.sqrt_rem(n))

    def test_forged_roots_are_refused_where_the_reference_refuses_them(self):
        def claims(s, r):
            out = [(s, r), (s + 1, r), (s - 1, r), (s, r + 1), (s, r - 1), (s - 1, r + 2 * s - 1), (s + 1, r - 2 * s - 1),
                   (-s, r), (s, -r), (-s - 1, r - 2 * s - 1), (0, r + s * s), (2 * s, r - 3 * s * s)]
            remainders = range(-3, 2 * s + 5) if s < 100 else (-1, 0, 1, r - 1, r + 1, 2 * s, 2 * s + 1)
            return out + [(a, b) for a in range(s - 3, s + 4) for b in remainders]
        cases = list(range(0, 130)) + [2**64 - 1, 2**127 - 1, 2**128 - 1, 10**40 + 7, _T]
        for n in cases:
            s, r = ref.sqrt_rem(n) if n < 2**1024 else (2**131072 - 1, 2**131073 - 2)
            passed = 0
            for a, b in claims(s, r):
                if max(abs(a), abs(b)) > _T:
                    continue
                verdict = ref.check_root(n, a, b)
                passed += verdict
                self.assertEqual(_check_root(wide(n), _Root(wide(a), wide(b))), verdict, (n, a, b))
                self.assertEqual(verdict, (a, b) == (s, r))
            self.assertGreater(passed, 0)
        # A root of far more bits than half those of n is false before any product, at any size; so is a remainder
        # past twice the root; and a pair at a small budget is checked past that budget.
        for n, a, b in ((0, _T, 0), (5, _T, 0), (5, 2**130000, 5), (5, 0, _T), (5, -_T, _T)):
            self.assertEqual(_check_root(wide(n), _Root(wide(a), wide(b))), ref.check_root(n, a, b))
            self.assertFalse(ref.check_root(n, a, b))
        n = (2**64 - 1)**2 + 5
        self.assertTrue(_check_root(WideInteger(n, 2), _Root(WideInteger(2**64 - 1, 1), WideInteger(5, 1))))


class ReferenceNearest(unittest.TestCase):
    def test_the_reference_gives_the_rows_and_the_package_gives_the_reference(self):
        for name, p, q, want in EDGES:
            said_bits = _said_nearest(p, q)
            self.assertEqual(said_bits if isinstance(said_bits, str) else said_bits[0], want, name)
            self.assertEqual(_nearest_of(p, q), said_bits, name)
            if isinstance(said_bits, str):
                x = WideRational(p, q, 4096)
                self.assertEqual(_bits(float(x)), want, name)
                self.assertTrue(_check_nearest(x, ref.double_of(int(want, 16))), name)
            else:
                self.assertEqual(said_bits, ("Overflow", "the nearest float"))
                with self.assertRaises(fastwsp.Overflow) as e:
                    float(WideRational(p, q, 4096))
                self.assertEqual(e.exception.operation, "the nearest float")
        # where the refusal starts, by the definition: the least magnitude refused is the midpoint of the largest
        # double and 2^1024
        self.assertEqual(ref.OVERFLOW_AT, (ref.TWO_1024 + Fraction(ref.double_of(ref.LARGEST))) / 2)

    def test_every_fraction_of_parts_below_2_8_is_the_references(self):
        for q in range(1, 256):
            for p in range(-255, 256):
                x = WideRational(p, q)
                d = x.nearest_f64()
                want = ref.nearest(p, q)
                if ref.bits_of(d) != ref.bits_of(want):
                    self.fail(f"{p}/{q}: {d!r}, not {want!r}")
                if ref.bits_of(float(x)) != ref.bits_of(want) or not _check_nearest(x, d):
                    self.fail(f"{p}/{q}: float() or the check of the nearest")
                if q < 32 and p % 3 == 0:
                    for c in _forgeries(d):
                        if _check_nearest(x, c) != ref.check_nearest(p, q, c) or ref.check_nearest(p, q, c):
                            self.fail(f"{p}/{q}: the claim {c!r}")

    def test_every_double_its_midpoints_and_their_neighbours_at_every_exponent(self):
        # Every exponent of the normal doubles with three significands (2^52, where the step below is half the step
        # above), the subnormals, and at each the double, the midpoints to its neighbours (ties) and a hair either side
        # of each; both signs, each the other's negation bit for bit; and in order, the nearest never falls.
        doubles = [ref.double_of(b) for b in (1, 2, 3, 2**51, 2**52 - 2, 2**52 - 1)]
        for e in range(-1074, 972):
            for n in (2**52, 2**52 + 1, 2**53 - 1):
                doubles.append(math.ldexp(float(n), e))
        values = []
        for d in doubles:
            g = Fraction(d)
            down = Fraction(math.nextafter(d, 0.0))
            up = ref.TWO_1024 if d == ref.double_of(ref.LARGEST) else Fraction(math.nextafter(d, math.inf))
            for mid in ((down + g) / 2, (g + up) / 2):
                hair = Fraction(1, 2**1200) * (mid - down if mid < g else up - mid)
                values += [mid, mid - hair, mid + hair]
            values.append(g)
        last = -math.inf
        for v in sorted(set(values)):
            for x in (v, -v):
                p, q = x.numerator, x.denominator
                want = said(lambda: ref.nearest(p, q))
                got = built(lambda: WideRational(p, q, 4096).nearest_f64())
                if want[0] != "value":
                    if got != want:
                        self.fail(f"{x}: {got}, not {want}")
                    continue
                if got[0] != "value" or ref.bits_of(got[1]) != ref.bits_of(want[1]):
                    self.fail(f"{float(x)!r} = {p}/{q}: {got}, not {want[1]!r}")
                if not _check_nearest(WideRational(p, q, 4096), want[1]):
                    self.fail(f"{p}/{q}: the check refuses the nearest")
                if x < 0:
                    self.assertEqual(ref.bits_of(got[1]), ref.bits_of(-ref.nearest(-p, q)))
                else:
                    self.assertGreaterEqual(got[1], last)
                    last = got[1]

    def test_forged_doubles_are_refused_where_the_reference_refuses_them(self):
        values = [(p, q) for _, p, q, _ in EDGES]
        rng = random.Random(1075)
        for _ in range(300):
            p = rng.getrandbits(rng.randrange(1, 300)) * rng.choice((1, -1))
            q = rng.getrandbits(rng.randrange(1, 300)) + 1
            values.append((p << rng.randrange(0, 1100) if rng.random() < 0.3 else p,
                           q << rng.randrange(0, 1150) if rng.random() < 0.4 else q))
        for k in range(1, 60):  # ties of either parity, and the other neighbour at each
            values += [(2 * (2**52 + k) + 1, 2**(53 + k)), (2 * (2**52 + k) + 1, 2), (-(2 * (2**52 - 1 - k) + 1), 2**1076)]
        for p, q in values:
            x = WideRational(p, q, 4096)
            truth = said(lambda: ref.nearest(p, q))
            claims = _forgeries(truth[1]) + [truth[1]] if truth[0] == "value" else [
                ref.double_of(ref.LARGEST), -ref.double_of(ref.LARGEST), math.inf, 0.0, 1.0, math.nan]
            for c in claims:
                verdict = ref.check_nearest(p, q, c)
                self.assertEqual(_check_nearest(x, c), verdict, (p, q, c))
                self.assertEqual(verdict, truth[0] == "value" and _bits(c) == _bits(truth[1]), (p, q, c))
                self.assertEqual(verdict, said(lambda: ref.nearest(p, q)) == ("value", c)
                                 and math.copysign(1.0, c) == math.copysign(1.0, truth[1]), (p, q, c))

    def test_a_claim_that_is_not_a_float_is_refused_as_one_whatever_it_is(self):
        x = WideRational(1, 3)
        for claimed in (1, True, 0, "0.333", None, Fraction(1, 3), 10**5000, -10**5000, [0.5] * 3, b"\x00" * 8):
            with self.assertRaises(fastwsp.OutsideDomain, msg=type(claimed)) as e:
                _check_nearest(x, claimed)
            self.assertEqual(e.exception.operation, "a claimed float")

        class Double(float):
            pass

        self.assertTrue(_check_nearest(x, Double(1 / 3)))
        self.assertFalse(_check_nearest(x, Double(-1 / 3)))


if __name__ == "__main__":
    unittest.main()
