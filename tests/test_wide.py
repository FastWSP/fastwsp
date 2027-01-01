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

    def test_a_check_at_the_ceiling_answers_and_never_passes_what_is_false(self):
        # Each check forms its products with no budget, so it answers what div_rem and WideRational give at the
        # ceiling, where 0.9.21 and before refused with BudgetSpent(4096).
        top = WideInteger(TOP, 4096)
        self.assertFalse(check_fraction(top, top, WideRational(7**48, 8**48, 4096)))
        self.assertTrue(check_fraction(top, top, WideRational(1)))
        below = 2**262143 + 1
        value = WideRational(TOP, below, 4096)
        self.assertEqual(Fraction(int(value.numerator), int(value.denominator)), Fraction(TOP, below))
        for p, q, claim, holds in ((TOP, below, value, True), (-TOP, -below, value, True), (-TOP, below, -value, True),
                                   (TOP, -below, -value, True), (TOP, below, -value, False),
                                   (TOP, below, WideRational(TOP // 3 + 1, below // 3, 4096), False)):
            self.assertIs(check_fraction(WideInteger(p, 4096), WideInteger(q, 4096), claim), holds)
        n, two = WideInteger(-TOP, 4096), WideInteger(2, 4096)
        division = n.div_rem(two)
        self.assertEqual((int(division.quotient), int(division.remainder)), (-(2**262143), 1))
        self.assertTrue(check_division(n, two, division))
        turned = n.div_rem(-two)
        self.assertEqual((int(turned.quotient), int(turned.remainder)), (2**262143, 1))
        self.assertTrue(check_division(n, -two, turned))
        self.assertFalse(check_division(n, two, Division(division.quotient + 1, division.remainder)))
        self.assertTrue(check_division(top, two, top.div_rem(two)))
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

    def test_a_check_at_the_ceiling_answers_as_the_reference_says_and_never_wrongly_true(self):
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


# ---- a wide fraction as a double in a chosen direction, and a double as a wide fraction ----

from fastwsp.ground.wide import (check_enclosure, check_f64, check_f64_exact, check_nearest_exact,  # noqa: E402
                                 f64_of, nearest_f64_of)
from fastwsp.measure.score import pairs_in_order  # noqa: E402

DIRECTIONS = ("nearest_even", "floor", "ceiling", "towards_zero")
SIDES = ("refuse", "extended", "largest")
TOP_DOUBLE = from_bits(0x7fefffffffffffff)
_MAX = Fraction(LARGEST)
_HAIR = Fraction(1, 2**1100)
NEAR = "the nearest float"


def _down_up(a):
    """For a Fraction 0 <= a < 2^1024: the largest double g <= a, and the next value above g among the doubles with
    2^1024 after the largest, found with Python's own float of a Fraction and math.nextafter."""
    g = float(a) if a <= _MAX else TOP_DOUBLE
    while Fraction(g) > a:
        g = math.nextafter(g, 0.0)
    while True:
        up = math.nextafter(g, math.inf)
        upper = Fraction(2**1024) if up == math.inf else Fraction(up)
        if upper > a:
            return g, upper
        g = up


def _model(x, rounding, edge):
    """The double a direction gives for the Fraction x by its definition, the exponent unbounded, and then the edge:
    a float, or "Overflow". A zero result has the sign of x."""
    if x == 0:
        return 0.0
    negative, a = x < 0, abs(x)
    away = {"nearest_even": None, "nearest_away": None, "floor": negative, "ceiling": not negative,
            "towards_zero": False, "away_from_zero": True}[rounding]
    beyond, m = True, None
    if a < 2**1024:
        g, upper = _down_up(a)
        if away is None:
            low, high = a - Fraction(g), upper - a
            tie_up = rounding == "nearest_away" or double_bits(g) % 2 == 1
            up = high < low or (high == low and tie_up)
        else:
            up = away and Fraction(g) != a
        beyond = up and upper == 2**1024
        m = math.nextafter(g, math.inf) if up else g
    if beyond:
        if edge == "refuse":
            return "Overflow"
        m = TOP_DOUBLE if edge == "largest" or away is False else math.inf
    return -m if negative else m


def _w(x):
    x = Fraction(x)
    return WideRational(x.numerator, x.denominator, 4096)


def _given(call):
    """A double as its bits, or the class of a refusal and its operation."""
    answer = built(call)
    return double_bits(answer[1]) if answer[0] == "value" else answer


def _expected(x, rounding, edge):
    m = _model(x, rounding, edge)
    return ("Overflow", "the nearest float") if m == "Overflow" else double_bits(m)


def _at_the_edges():
    """The largest double, where each direction passes it, the zeros, the least subnormal and the least normal, each
    with a hair either side, in both signs."""
    out = [Fraction(0), _HAIR, -_HAIR, Fraction(2**1100), -Fraction(2**1100)]
    for b in (_MAX, Fraction(2**1024 - 2**970), Fraction(2**1024), Fraction(1, 2**1074), Fraction(1, 2**1075),
              Fraction(3, 2**1076), Fraction(1, 2**1022), Fraction(1)):
        for v in (b - b * _HAIR, b, b + b * _HAIR):
            out += [v, -v]
    return out


class WideFloats(unittest.TestCase):
    def test_the_worked_figures_come_out_in_every_direction_and_edge(self):
        largest, infinite = 0x7fefffffffffffff, 0x7ff0000000000000
        over = ("Overflow", "the nearest float")
        rows = [
            (Fraction(1, 3), [0x3fd5555555555555, 0x3fd5555555555555, 0x3fd5555555555556, 0x3fd5555555555555]),
            (Fraction(-1, 3), [0xbfd5555555555555, 0xbfd5555555555556, 0xbfd5555555555555, 0xbfd5555555555555]),
            (Fraction(1, 10), [0x3fb999999999999a, 0x3fb9999999999999, 0x3fb999999999999a, 0x3fb9999999999999]),
            (Fraction(1, 2**1100), [0, 0, 1, 0]),
            (Fraction(-1, 2**1100), [1 << 63, 0x8000000000000001, 1 << 63, 1 << 63]),
            (Fraction(0), [0, 0, 0, 0]),
        ]
        for x, bits in rows:
            for edge in SIDES:
                self.assertEqual([_given(lambda: _w(x).to_f64(d, edge)) for d in DIRECTIONS], bits, (x, edge))
        # Past the largest double: refused, read on the doubles with the two infinities, or the largest double.
        edges = {
            Fraction(2**1024 - 2**971 + 1): {"refuse": [largest, largest, over, largest],
                                             "extended": [largest, largest, infinite, largest],
                                             "largest": [largest] * 4},
            Fraction(2**1100): {"refuse": [over] * 4, "extended": [infinite, largest, infinite, largest],
                                "largest": [largest] * 4},
            Fraction(-2**1100): {"refuse": [over] * 4,
                                 "extended": [0xfff0000000000000, 0xfff0000000000000, 0xffefffffffffffff,
                                              0xffefffffffffffff],
                                 "largest": [0xffefffffffffffff] * 4},
        }
        for x, by_edge in edges.items():
            for edge, bits in by_edge.items():
                self.assertEqual([_given(lambda: _w(x).to_f64(d, edge)) for d in DIRECTIONS], bits, (edge, x > 0))
        # The example of Rational's own float, to nearest and in each direction.
        v1 = Rational(1252281126245216946637, 9938239455012149)
        self.assertEqual([double_bits(f64_of(v1, d)) for d in DIRECTIONS],
                         [0x40fec3655a9483fb, 0x40fec3655a9483fa, 0x40fec3655a9483fb, 0x40fec3655a9483fa])
        self.assertEqual((double_bits(nearest_f64_of(v1)), double_bits(float(v1))), (0x40fec3655a9483fb, 0x40fec3655a9483fd))
        # The enclosures of the worked values.
        for x, pair in [(Fraction(1, 3), (0.3333333333333333, 0.33333333333333337)),
                        (Fraction(-1, 3), (-0.33333333333333337, -0.3333333333333333)),
                        (Fraction(1, 10), (0.09999999999999999, 0.1)), (Fraction(1, 2**1100), (0.0, 5e-324)),
                        (Fraction(0), (0.0, 0.0)), (Fraction(-1, 2**1100), (-5e-324, -0.0))]:
            for edge in ("refuse", "extended"):
                got = _w(x).enclose_f64(edge)
                self.assertIsInstance(got, tuple)
                self.assertEqual([double_bits(e) for e in got], [double_bits(e) for e in pair])
                self.assertTrue(check_enclosure(_w(x), *pair, edge))
                self.assertFalse(check_enclosure(_w(x), pair[1], pair[0], edge) and pair[0] != pair[1])
        with self.assertRaises(fastwsp.Overflow) as e:
            _w(2**1100).enclose_f64()
        self.assertEqual(e.exception.operation, "the nearest float")
        self.assertEqual(_w(2**1100).enclose_f64("extended"), (TOP_DOUBLE, math.inf))
        self.assertEqual(_w(-2**1100).enclose_f64("extended"), (-math.inf, -TOP_DOUBLE))
        for x in (0, 1, Fraction(1, 3), 2**1100):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                _w(x).enclose_f64("largest")
            self.assertEqual(e.exception.operation, "an enclosure")
            self.assertIn("a saturated end does not hold the value", str(e.exception))

    def test_every_direction_under_every_edge_at_the_edges_is_the_definitions(self):
        for x in _at_the_edges():
            w = _w(x)
            for edge in SIDES:
                for d in DIRECTIONS:
                    want = _expected(x, d, edge)
                    self.assertEqual(_given(lambda: w.to_f64(d, edge)), want, (x > 0, d, edge))
                    if d == "nearest_even":
                        reference = said(lambda: ref.nearest(x.numerator, x.denominator))
                        expected = double_bits(reference[1]) if reference[0] == "value" else ("Overflow", NEAR)
                        self.assertEqual(_expected(x, d, "refuse"), expected)
                    # The checkers pass the result and nothing else: its neighbours, the other zero, the largest
                    # double, the infinities and a NaN.
                    claims = [0.0, -0.0, 5e-324, -5e-324, TOP_DOUBLE, -TOP_DOUBLE, math.inf, -math.inf, math.nan]
                    if isinstance(want, int):
                        m = from_bits(want)
                        claims += [m, math.nextafter(m, math.inf), math.nextafter(m, -math.inf)]
                    for c in claims:
                        truth = isinstance(want, int) and double_bits(c) == want
                        self.assertIs(check_f64(w, c, d, edge), truth, (d, edge, c))
                        if math.isfinite(c):
                            result = from_bits(want) if isinstance(want, int) else math.nan
                            exact_truth = math.isfinite(result) and Fraction(c) == Fraction(result)
                            self.assertIs(check_f64_exact(w, Fraction(c), d, edge), exact_truth, (d, edge, c))
                    # Negation: Floor and Ceiling trade places, the others are odd.
                    if x != 0:
                        other = {"floor": "ceiling", "ceiling": "floor"}.get(d, d)
                        minus = _given(lambda: (-w).to_f64(other, edge))
                        self.assertEqual(minus, want if not isinstance(want, int) else want ^ (1 << 63))
                # Floor and Ceiling hold the value where both are given, the nearest is one of them, and
                # the edges agree wherever the first is given.
                lo, hi = (_given(lambda: w.to_f64(d, edge)) for d in ("floor", "ceiling"))
                if isinstance(lo, int) and isinstance(hi, int) and (edge != "largest" or abs(x) <= _MAX):
                    a, b = from_bits(lo), from_bits(hi)
                    self.assertTrue((a == -math.inf or Fraction(a) <= x) and (b == math.inf or x <= Fraction(b)))
                    self.assertEqual(lo == hi, abs(x) <= _MAX and Fraction(float(x)) == x)
                    near = _given(lambda: w.to_f64("nearest_even", edge))
                    self.assertTrue(not isinstance(near, int) or near in (lo, hi))
                for d in DIRECTIONS:
                    first = _given(lambda: w.to_f64(d, "refuse"))
                    if isinstance(first, int):
                        self.assertEqual(_given(lambda: w.to_f64(d, edge)), first)
                # The enclosure is Floor and Ceiling under its edge, and its checker passes it alone.
                if edge == "largest":
                    self.assertEqual(built(lambda: w.enclose_f64(edge))[0], "OutsideDomain")
                    self.assertFalse(check_enclosure(w, -TOP_DOUBLE, TOP_DOUBLE, edge))
                elif isinstance(lo, int) and isinstance(hi, int):
                    pair = w.enclose_f64(edge)
                    self.assertEqual((double_bits(pair[0]), double_bits(pair[1])), (lo, hi))
                    self.assertTrue(check_enclosure(w, *pair, edge))
                    for forged in [(pair[0], math.nextafter(pair[1], math.inf)),
                                   (math.nextafter(pair[0], -math.inf), pair[1]),
                                   (pair[0], pair[0]) if lo != hi else (pair[0], -pair[0]), (-pair[1], -pair[0])]:
                        if double_bits(forged[0]) != lo or double_bits(forged[1]) != hi:
                            self.assertFalse(check_enclosure(w, *forged, edge), (x > 0, forged, edge))
                else:
                    self.assertEqual(built(lambda: w.enclose_f64(edge)), ("Overflow", "the nearest float"))
                    self.assertFalse(check_enclosure(w, -TOP_DOUBLE, TOP_DOUBLE, edge))
                    self.assertFalse(check_enclosure(w, TOP_DOUBLE, math.inf, edge))

    def test_a_double_is_read_as_its_exact_fraction_and_back(self):
        for x, value, limbs in [(0.1, Fraction(3602879701896397, 36028797018963968), 1), (5e-324, Fraction(1, 2**1074), 17),
                                (2.2250738585072014e-308, Fraction(1, 2**1022), 16), (TOP_DOUBLE, _MAX, 16),
                                (-0.0, Fraction(0), 1), (1.0, Fraction(1), 1), (-2.5, Fraction(-5, 2), 1)]:
            w = WideRational.from_f64(x)
            self.assertEqual((frac(w), max(w.numerator.limbs, w.denominator.limbs), w.budget), (value, limbs, 64))
            self.assertEqual(frac(WideRational.from_f64(x, limbs)), value)
            if limbs > 1:
                with self.assertRaises(fastwsp.BudgetSpent) as e:
                    WideRational.from_f64(x, limbs - 1)
                self.assertEqual(e.exception.budget, limbs - 1)
        # The reader of the float first, then the budget, then a value that is not finite.
        for x, budget, refusal in [(1, 0, "a float"), (True, 64, "a float"), (Fraction(1, 2), 64, "a float"),
                                   ("0.5", 64, "a float"), (math.nan, 0, "wide budget"), (1.0, 4097, "wide budget"),
                                   (math.nan, 64, "an exact float"), (math.inf, 64, "an exact float"),
                                   (-math.inf, 1, "an exact float")]:
            with self.assertRaises(fastwsp.OutsideDomain, msg=(x, budget)) as e:
                WideRational.from_f64(x, budget)
            self.assertEqual(e.exception.operation, refusal)
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            WideRational.from_f64(1)
        self.assertIn("a value of the type int is not a float", str(e.exception))

        class Double(float):
            pass

        self.assertEqual(frac(WideRational.from_f64(Double(0.75))), Fraction(3, 4))
        # The round trip on every boundary double and seeded bit patterns, -0.0 coming back as +0.0.
        rng = random.Random(2025)
        patterns = [0, 1 << 63, 1, (1 << 63) | 1, 2**52 - 1, 2**52, 0x3ff0000000000000, 0x7fefffffffffffff,
                    0xffefffffffffffff] + [rng.getrandbits(64) for _ in range(3000)]
        for b in patterns:
            x = from_bits(b)
            if not math.isfinite(x):
                continue
            w = WideRational.from_f64(x, 17)
            self.assertEqual(frac(w), Fraction(x))
            self.assertEqual(double_bits(w.nearest_f64()), b & ~(1 << 63) if x == 0 else b)
            for d in DIRECTIONS:
                for edge in SIDES:
                    self.assertEqual(double_bits(w.to_f64(d, edge)), double_bits(w.nearest_f64()))
            self.assertEqual(w.enclose_f64(), (x + 0.0, x + 0.0) if x == 0 else (x, x))

    def test_an_exact_claim_and_a_float_claim_agree(self):
        third, tenth = Fraction(1, 3), Fraction(1, 10)
        cases = [(third, third, False), (third, Fraction(0.3333333333333333), True), (Fraction(1, 2), 1, False),
                 (1, 1, True), (Fraction(1, 2), Fraction(1, 2), True), (Fraction(-1, 2**1080), 0, True),
                 (Fraction(1, 2**1080), 0, True), (0, 0, True), (LIMIT, Fraction(TOP_DOUBLE), False),
                 (LIMIT - 1, Fraction(TOP_DOUBLE), True), (Fraction(1, 2**1075), 0, True),
                 (Fraction(3, 2**1076), Fraction(5e-324), True), (tenth, tenth, False), (tenth, Fraction(0.1), True)]
        for value, claim, truth in cases:
            self.assertIs(check_nearest_exact(value, claim), truth, (value, claim))
            self.assertIs(check_f64_exact(value, claim), truth)
            self.assertIs(check_nearest_exact(_w(value), _w(claim)), truth)
        # The two paths agree, a zero claimed by its value matching either zero.
        rng = random.Random(7)
        values = [Fraction(n, d) for n in range(-9, 10) for d in (1, 2, 3, 7, 10)] + [
            Fraction(rng.getrandbits(80) - 2**79, rng.getrandbits(70) + 1) for _ in range(150)] + _at_the_edges()
        for v in values:
            x = _given(lambda: _w(v).nearest_f64())
            claims = [0.0, -0.0, 5e-324, 1.0, -1.0, TOP_DOUBLE]
            if isinstance(x, int):
                claims += [from_bits(x), from_bits(x ^ 1), from_bits(x ^ (1 << 63))]
            for c in claims:
                if not math.isfinite(c):
                    continue
                if c == 0:
                    self.assertIs(check_nearest_exact(v, 0), check_nearest(v, 0.0) or check_nearest(v, -0.0))
                else:
                    self.assertIs(check_nearest_exact(v, Fraction(c)), check_nearest(v, c), (v, c))
                    self.assertIs(check_nearest_exact(v, WideRational.from_f64(c, 17)), check_nearest(v, c))
        # Neither path reads a claim the other way: a float to the exact path is inexact, and text is not a number.
        for call in (lambda: check_nearest_exact(third, 0.5), lambda: check_nearest_exact(0.5, third),
                     lambda: check_f64_exact(third, 1.0), lambda: nearest_f64_of(0.5),
                     lambda: f64_of(0.5, "floor"), lambda: WideRational.from_rational(0.5)):
            self.assertRaises(fastwsp.InexactRefused, call)
        for call in (lambda: check_nearest_exact(third, "1/3"), lambda: check_nearest("1/3", 0.25),
                     lambda: check_f64("1/3", 0.25), lambda: WideRational.from_rational("1/3")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, "an exact number")
        for call in (lambda: check_f64(third, 1), lambda: check_f64(third, Fraction(1, 3)),
                     lambda: check_enclosure(third, 0, 1.0), lambda: check_enclosure(third, 0.25, "1")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, "a claimed float")
        # The value of check_nearest is read as an exact number of any size.
        self.assertEqual([check_nearest(third, 1 / 3), check_nearest(Rational(1, 3), 1 / 3), check_nearest(1, 1.0),
                          check_nearest(WideInteger(2**2000, 64), TOP_DOUBLE), check_nearest(2**2000, math.inf)],
                         [True, True, True, False, False])
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            check_nearest_exact(True, 1)
        self.assertEqual(e.exception.operation, "an integer")

    def test_a_rational_goes_to_its_double_in_every_direction(self):
        rng = random.Random(11)
        extremes = [(MIN, 1), (MIN + 1, 1), (MAX, 1), (1, MAX), (-1, MAX), (MIN, MAX),
                    (1252281126245216946637, 9938239455012149)]
        seeded = [(rng.getrandbits(127) - 2**126 >> rng.randrange(127), (rng.getrandbits(127) >> rng.randrange(1, 127)) or 1)
                  for _ in range(2000)]
        differ = 0
        for n, d in extremes + seeded:
            r, x = Rational(n, d), Fraction(n, d)
            near = nearest_f64_of(r)
            self.assertEqual(double_bits(near), double_bits(ref.nearest(n, d)))
            self.assertEqual(double_bits(near), double_bits(WideRational.from_rational(r, 2).nearest_f64()))
            self.assertEqual(double_bits(near), double_bits(nearest_f64_of(x)))
            for dr in DIRECTIONS:
                self.assertEqual(double_bits(f64_of(r, dr)), double_bits(WideRational.from_rational(r, 2).to_f64(dr)))
                self.assertEqual(double_bits(f64_of(x, dr)), _expected(x, dr, "refuse"))
            lo, hi = f64_of(r, "floor"), f64_of(r, "ceiling")
            self.assertTrue(Fraction(lo) <= x <= Fraction(hi))
            differ += double_bits(float(r)) != double_bits(near)
        # Rational's own float, within three units, is not the nearest on a share of them.
        self.assertTrue(0 < differ < len(extremes) + len(seeded), differ)
        self.assertEqual(double_bits(f64_of(MIN, "floor")), double_bits(-2.0**127))
        self.assertEqual([nearest_f64_of(True), f64_of(False, "ceiling")], [1.0, 0.0])
        for call in (lambda: nearest_f64_of(2**127), lambda: f64_of(Fraction(1, 2**127), "floor")):
            with self.assertRaises(fastwsp.Overflow) as e:
                call()
            self.assertEqual(e.exception.operation, "an exact number")

    def test_from_rational_reads_numbers_of_any_size_under_its_budget(self):
        for x, budget, value in [(2**127, 3, Fraction(2**127)), (Fraction(2**127, 3), 3, Fraction(2**127, 3)),
                                 (-2**200, 4, Fraction(-2**200)), (Rational(MIN, MAX), 2, Fraction(MIN, MAX)),
                                 (WideRational(2**130, 3, 9), 3, Fraction(2**130, 3)), (WideInteger(-5, 9), 1, Fraction(-5)),
                                 (7, 64, Fraction(7))]:
            w = WideRational.from_rational(x, budget)
            self.assertEqual((frac(w), w.budget), (value, budget))
        self.assertEqual(WideRational.from_rational(1).budget, 64)
        for x, budget in [(2**64, 1), (Fraction(1, 2**64), 1), (WideRational(2**130, 1, 9), 2)]:
            with self.assertRaises(fastwsp.BudgetSpent) as e:
                WideRational.from_rational(x, budget)
            self.assertEqual(e.exception.budget, budget)
        for x, refusal in [(True, "an integer"), (False, "an integer"), ("1/3", "an exact number")]:
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                WideRational.from_rational(x)
            self.assertEqual(e.exception.operation, refusal)
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            WideRational.from_rational(1, 0)
        self.assertEqual(e.exception.operation, "wide budget")

    def test_a_choice_is_read_by_its_word_and_the_defaults_are_the_released_ones(self):
        third = _w(Fraction(1, 3))
        self.assertEqual(third.to_f64(), third.nearest_f64())
        self.assertEqual(third.to_f64(edge="largest"), third.nearest_f64())
        self.assertEqual(f64_of(Fraction(1, 3)), nearest_f64_of(Fraction(1, 3)))
        self.assertTrue(check_f64(third, 1 / 3) and check_f64_exact(third, Fraction(1 / 3)))
        self.assertTrue(check_enclosure(third, 0.3333333333333333, 0.33333333333333337))
        with self.assertRaises(fastwsp.Overflow):
            _w(LIMIT).to_f64()
        for call, word in [(lambda: third.to_f64("down"), "down"), (lambda: third.to_f64("Floor"), "Floor"),
                           (lambda: f64_of(1, "nearest"), "nearest"), (lambda: check_f64(third, 0.5, "up"), "up"),
                           (lambda: check_f64_exact(third, 1, "away"), "away")]:
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, "a rounding")
            self.assertIn(f'"{word}" is not "nearest_even", "floor", "ceiling", "towards_zero", "away_from_zero" or "nearest_away"', str(e.exception))
        for call in (lambda: third.to_f64("floor", "saturate"), lambda: third.enclose_f64("saturate"),
                     lambda: check_f64(third, 0.5, "floor", "saturate"),
                     lambda: check_enclosure(third, 0.25, 0.5, "saturate")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, "an edge")
            self.assertIn('"saturate" is not "refuse", "extended" or "largest"', str(e.exception))
        self.assertRaises(TypeError, lambda: third.to_f64(1))
        # None is each default: nearest_even and refuse
        self.assertEqual((third.to_f64(None, None), third.enclose_f64(None), f64_of(Fraction(1, 3), None)),
                         (third.nearest_f64(), third.enclose_f64(), nearest_f64_of(Fraction(1, 3))))
        self.assertTrue(check_f64(third, 1 / 3, None, None) and check_f64_exact(third, Fraction(1 / 3), None, None))
        self.assertTrue(check_enclosure(third, 0.3333333333333333, 0.33333333333333337, None))

    def test_a_share_goes_to_its_double_and_back_exactly(self):
        share = pairs_in_order([3, 2, 2, 1], [2, 1, 0]).share
        self.assertEqual(share, Fraction(19, 24))
        x = nearest_f64_of(share)
        self.assertEqual(x, 19 / 24)
        self.assertTrue(check_nearest_exact(share, WideRational.from_f64(x)))
        self.assertTrue(check_nearest(share, x))
        lo, hi = _w(share).enclose_f64()
        self.assertTrue(Fraction(lo) < share < Fraction(hi) and math.nextafter(lo, 1.0) == hi)
        self.assertTrue(check_enclosure(share, lo, hi))


# ---- a double in a chosen direction and a double as a fraction, against tests/reference/wide.py ----

from fastwsp.ground.wide import f64_of as _f64_of, nearest_f64_of as _nearest_f64_of  # noqa: E402

ROUNDINGS, EDGE_CHOICES = ref.ROUNDINGS, ref.EDGES
TINY = Fraction(1, 2**1074)
TWO_1024 = Fraction(2**1024)
MAXV = Fraction(LARGEST)


def said_bits(call):
    """What the reference answers, a double given by its bits."""
    kind, out = said(call)
    return (kind, double_bits(out)) if kind == "value" else (kind, out)


def built_bits(call):
    kind, out = built(call)
    return (kind, double_bits(out)) if kind == "value" and isinstance(out, float) else (kind, out)


def wr(v):
    """A Fraction as a WideRational at the ceiling."""
    return WideRational(v.numerator, v.denominator, 4096)


def step(x, k):
    """The double k encodings above x in the order of the doubles (−0.0 and +0.0 one apart), the infinities ends."""
    for _ in range(abs(k)):
        x = math.nextafter(x, math.inf if k > 0 else -math.inf)
    return x


def edge_values():
    """Each direction's threshold past the largest double and a hair either side, the largest double and its
    neighbours, both signs; the zeros, the least subnormal and its midpoints, the least normal."""
    hair = Fraction(1, 2**1100)
    marks = [MAXV, TWO_1024 - 2**970, TWO_1024, Fraction(2**1100), TWO_1024 - 2**971 + 1, Fraction(LARGEST - 2**971),
             TINY, TINY / 2, 3 * TINY / 2, TINY / 3, Fraction(1, 2**1022), Fraction(1, 2**1022) - TINY / 2, Fraction(1)]
    out = {Fraction(0)}
    for m in marks:
        for h in (-hair * m, 0, hair * m):
            out |= {m + h, -(m + h)}
    return sorted(out)


def double_values():
    """Doubles of three significands at a wide sample of exponents, the subnormals, the least normal, 1 and the
    largest, each with its two midpoints and a hair either side of each, both signs."""
    out = set()
    exps = sorted(set(list(range(-1074, -1040)) + list(range(-1040, 940, 37)) + list(range(940, 972)) + [-1022, 0, -52, 52]))
    for e in exps:
        for m in (2**52, 2**52 + 1, 2**53 - 1, 3, 1):
            if e > -1074 and m < 2**52:
                continue
            d = Fraction(m) * Fraction(2) ** e
            if d > MAXV:
                continue
            x = float(d)
            for n in (step(x, -1), step(x, 1)):
                mid = (d + Fraction(n)) / 2 if math.isfinite(n) else (d + TWO_1024) / 2
                h = abs(mid) / 2**70
                out |= {mid - h, mid, mid + h}
            out.add(d)
    out = {v for v in out if v >= 0}
    return sorted(out | {-v for v in out})


def small_fractions(bound=64):
    return sorted({Fraction(p, q) for p in range(-bound + 1, bound) for q in range(1, bound)})


class ReferenceDirections(unittest.TestCase):
    """Every rounding and every edge held to the reference on the small, at the edges and at the ceiling."""

    def assert_value(self, v, rows=None):
        x = wr(v)
        for e in EDGE_CHOICES:
            for d in ROUNDINGS:
                want = said_bits(lambda: ref.to_f64(v, d, e))
                self.assertEqual(built_bits(lambda: x.to_f64(d, e)), want, (v, d, e))
                if rows is not None:
                    rows.append((v, d, e, want))
            wl = said(lambda: ref.enclose_f64(v, e))
            got = built(lambda: x.enclose_f64(e))
            if wl[0] == "value":
                self.assertEqual(got[0], "value", (v, e))
                self.assertEqual(tuple(map(double_bits, got[1])), tuple(map(double_bits, wl[1])), (v, e))
            else:
                self.assertEqual(got, wl, (v, e))

    def test_every_small_fraction_in_every_direction_under_every_edge(self):
        for v in small_fractions():
            self.assert_value(v)

    def test_every_threshold_of_every_direction_and_a_hair_either_side(self):
        for v in edge_values():
            self.assert_value(v)

    def test_doubles_their_midpoints_and_a_hair_either_side_at_every_scale(self):
        for v in double_values():
            self.assert_value(v)

    def test_fractions_whose_parts_fill_the_budget(self):
        rk = 2**262089 + 1
        for v in [Fraction(TOP, TOP - 2), Fraction(TOP - 2, TOP), Fraction((2**53 + 1) * rk, 2**53 * rk),
                  Fraction((2**53 + 1) * rk + 1, 2**53 * rk), Fraction((2**53 + 1) * rk - 1, 2**53 * rk),
                  Fraction(2**261069, TOP), Fraction(2**261069 - 1, TOP), Fraction(2**261070, TOP),
                  Fraction(TOP, 2**261119 - 1), Fraction(TOP, 2**261044), Fraction(1, TOP), Fraction(TOP)]:
            self.assert_value(v)
            self.assert_value(-v)

    def test_a_rational_of_i128_parts_in_every_direction(self):
        rng = random.Random(20261225)
        values = [Fraction(a, b) for a in EXTREMES for b in (1, MAX, 3, 2**64 + 1)]
        values += [Fraction(1252281126245216946637, 9938239455012149)]
        values += [Fraction(rng.randint(MIN, MAX), max(1, rng.randint(1, MAX) >> rng.randrange(127))) for _ in range(2000)]
        for v in values:
            r = Rational(v.numerator, v.denominator)
            for d in ROUNDINGS:
                want = said_bits(lambda: ref.f64_of(v, d))
                self.assertEqual(want[0], "value")
                self.assertEqual(built_bits(lambda: _f64_of(r, d)), want, (v, d))
                self.assertEqual(built_bits(lambda: _f64_of(v, rounding=d)), want, (v, d))
            self.assertEqual(built_bits(lambda: _nearest_f64_of(r)), said_bits(lambda: ref.f64_of(v)), v)
            self.assertEqual(double_bits(_nearest_f64_of(r)), double_bits(WideRational.from_rational(r, 2).nearest_f64()))

    def test_every_double_is_read_as_its_exact_value_and_goes_back_to_its_bits(self):
        rng = random.Random(1075)
        patterns = [0, 1, 2, 2**52 - 1, 2**52, 2**52 + 1, 0x3FF0000000000000, LARGEST_BITS - 1, LARGEST_BITS]
        patterns += [rng.getrandbits(63) for _ in range(3000)]
        for b in patterns:
            for s in (0, 1 << 63):
                bits = b | s
                if (bits >> 52) & 0x7FF == 0x7FF:
                    continue
                x = from_bits(bits)
                want = ref.from_f64(x, 17)
                self.assertEqual(want, Fraction(x))  # Python's own reading, a second opinion
                got = WideRational.from_f64(x, 17)
                self.assertEqual(frac(got), want, hex(bits))
                self.assertEqual(got.budget, 17)
                self.assertEqual(double_bits(got.nearest_f64()), 0 if bits == 1 << 63 else bits, hex(bits))
                for d in ROUNDINGS:
                    self.assertEqual(double_bits(got.to_f64(d, "refuse")), 0 if bits == 1 << 63 else bits)
                self.assertTrue(check_nearest_exact(got, got))
        for x, limbs in [(5e-324, 17), (2.2250738585072014e-308, 16), (1.7976931348623157e308, 16), (0.1, 1),
                         (-0.0, 1), (1.0, 1), (-2.5, 1)]:
            self.assertEqual(said(lambda: ref.from_f64(x, limbs)), built(lambda: frac(WideRational.from_f64(x, limbs))))
            self.assertEqual(said(lambda: ref.from_f64(x, limbs - 1)) if limbs > 1 else ("value", None),
                             built(lambda: frac(WideRational.from_f64(x, limbs - 1))) if limbs > 1 else ("value", None))
        self.assertEqual(built(lambda: WideRational.from_f64(5e-324, 16)), ("BudgetSpent", 16))
        self.assertEqual(frac(WideRational.from_f64(1.5)), Fraction(3, 2))
        self.assertEqual(WideRational.from_f64(1.5).budget, 64)

    def test_from_f64_refuses_in_its_order_and_words(self):
        class Sub(float):
            pass
        self.assertEqual(frac(WideRational.from_f64(Sub(0.75), 1)), Fraction(3, 4))
        for x, budget in [(math.nan, 0), (math.inf, 4097), (1.0, 0), (1.0, 4097)]:
            self.assertEqual(built(lambda: WideRational.from_f64(x, budget)), said(lambda: ref.from_f64(x, budget)))
            self.assertEqual(built(lambda: WideRational.from_f64(x, budget)), ("OutsideDomain", "wide budget"))
        for x in (math.nan, math.inf, -math.inf):
            self.assertEqual(built(lambda: WideRational.from_f64(x, 1)), ("OutsideDomain", "an exact float"))
            self.assertEqual(said(lambda: ref.from_f64(x, 1)), ("OutsideDomain", "an exact float"))
        for x, name in [(1, "int"), (True, "bool"), (Fraction(1, 2), "Fraction"), ("0.5", "str"), (None, "NoneType"),
                        (10**5000, "int"), (Rational(1, 2), "Rational"), (WideRational(1, 2), "WideRational")]:
            for budget in (1, 0):
                self.assertEqual(built(lambda: WideRational.from_f64(x, budget)), ("OutsideDomain", "a float"), name)
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                WideRational.from_f64(x)
            self.assertIn(f"a value of the type {name} is not a float", str(e.exception))

    def test_the_worked_figures_of_the_choices(self):
        for v, (ne, fl, ce, tz) in [
                (Fraction(1, 3), ("3fd5555555555555", "3fd5555555555555", "3fd5555555555556", "3fd5555555555555")),
                (Fraction(-1, 3), ("bfd5555555555555", "bfd5555555555556", "bfd5555555555555", "bfd5555555555555")),
                (Fraction(1, 10), ("3fb999999999999a", "3fb9999999999999", "3fb999999999999a", "3fb9999999999999")),
                (Fraction(1, 2**1100), ("0000000000000000", "0000000000000000", "0000000000000001", "0000000000000000")),
                (Fraction(-1, 2**1100), ("8000000000000000", "8000000000000001", "8000000000000000", "8000000000000000")),
                (Fraction(0), ("0000000000000000",) * 4),
                (Fraction(1252281126245216946637, 9938239455012149),
                 ("40fec3655a9483fb", "40fec3655a9483fa", "40fec3655a9483fb", "40fec3655a9483fa"))]:
            for e in EDGE_CHOICES:
                for d, want in zip(ROUNDINGS, (ne, fl, ce, tz)):
                    self.assertEqual(f"{double_bits(wr(v).to_f64(d, e)):016x}", want, (v, d, e))
                    self.assertEqual(said_bits(lambda: ref.to_f64(v, d, e)), ("value", int(want, 16)))
        m, inf = "7fefffffffffffff", "7ff0000000000000"
        table = {
            (TWO_1024 - 2**971 + 1, "refuse"): (m, m, "Overflow", m),
            (TWO_1024 - 2**971 + 1, "extended"): (m, m, inf, m),
            (TWO_1024 - 2**971 + 1, "largest"): (m, m, m, m),
            (Fraction(2**1100), "refuse"): ("Overflow",) * 4,
            (Fraction(2**1100), "extended"): (inf, m, inf, m),
            (Fraction(2**1100), "largest"): (m,) * 4,
            (-Fraction(2**1100), "refuse"): ("Overflow",) * 4,
            (-Fraction(2**1100), "extended"): ("fff0000000000000", "fff0000000000000", "ffefffffffffffff", "ffefffffffffffff"),
            (-Fraction(2**1100), "largest"): ("ffefffffffffffff",) * 4}
        for (v, e), wants in table.items():
            for d, want in zip(ROUNDINGS, wants):
                got = built_bits(lambda: wr(v).to_f64(d, e))
                self.assertEqual(got, ("Overflow", "the nearest float") if want == "Overflow" else ("value", int(want, 16)))
                self.assertEqual(said_bits(lambda: ref.to_f64(v, d, e)), got)
        # E1 to E6, under refuse and extended
        for v, lo, hi in [(Fraction(1, 3), 0.3333333333333333, 0.33333333333333337),
                          (Fraction(-1, 3), -0.33333333333333337, -0.3333333333333333),
                          (Fraction(1, 10), 0.09999999999999999, 0.1), (Fraction(1, 2**1100), 0.0, 5e-324), (Fraction(0), 0.0, 0.0)]:
            for e in ("refuse", "extended"):
                got = wr(v).enclose_f64(e)
                self.assertEqual(tuple(map(double_bits, got)), (double_bits(lo), double_bits(hi)))
                self.assertTrue(check_enclosure(wr(v), lo, hi, e))
        self.assertEqual(built(lambda: wr(Fraction(2**1100)).enclose_f64()), ("Overflow", "the nearest float"))
        self.assertEqual(tuple(map(double_bits, wr(Fraction(2**1100)).enclose_f64("extended"))),
                         (LARGEST_BITS, 0x7FF0000000000000))
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            wr(Fraction(1, 3)).enclose_f64("largest")
        self.assertEqual(e.exception.operation, "an enclosure")
        self.assertIn("a saturated end does not hold the value", str(e.exception))
        # X1 to X7 and C1 to C14
        self.assertEqual(frac(WideRational.from_f64(0.1)), Fraction(3602879701896397, 36028797018963968))
        cases = [(Fraction(1, 3), Fraction(1, 3), False), (Fraction(1, 3), Fraction(0.3333333333333333), True),
                 (Fraction(1, 2), Fraction(1), False), (Fraction(1), Fraction(1), True), (Fraction(1, 2), Fraction(1, 2), True),
                 (Fraction(-1, 2**1080), Fraction(0), True), (Fraction(1, 2**1080), Fraction(0), True),
                 (Fraction(0), Fraction(0), True), (TWO_1024 - 2**970, MAXV, False), (TWO_1024 - 2**970 - 1, MAXV, True),
                 (Fraction(1, 2**1075), Fraction(0), True), (Fraction(3, 2**1076), TINY, True),
                 (Fraction(1, 10), Fraction(1, 10), False), (Fraction(1, 10), Fraction(0.1), True)]
        for v, c, want in cases:
            self.assertEqual(ref.check_nearest_exact(v, c), want, (v, c))
            self.assertEqual(check_nearest_exact(v, c), want, (v, c))
            self.assertEqual(check_nearest_exact(wr(v), wr(c)), want, (v, c))
        v1 = Rational(1252281126245216946637, 9938239455012149)
        self.assertEqual(double_bits(float(v1)), 0x40FEC3655A9483FD)
        self.assertEqual(double_bits(_nearest_f64_of(v1)), 0x40FEC3655A9483FB)

    def test_the_laws_of_the_directions_hold_on_every_value_tried(self):
        values = small_fractions(24) + edge_values() + double_values()[::5]
        for v in values:
            x, nx = wr(v), wr(-v)
            for e in EDGE_CHOICES:
                res = {d: built_bits(lambda: x.to_f64(d, e)) for d in ROUNDINGS}
                neg = {d: built_bits(lambda: nx.to_f64(d, e)) for d in ROUNDINGS}
                fl, ce, ne, tz = res["floor"], res["ceiling"], res["nearest_even"], res["towards_zero"]
                # Floor and Ceiling hold the value, one double where it is one, the nearest one of them
                if e != "largest" or abs(v) <= MAXV:
                    if fl[0] == ce[0] == "value":
                        lo, hi = from_bits(fl[1]), from_bits(ce[1])
                        self.assertTrue((lo == -math.inf or Fraction(lo) <= v) and (hi == math.inf or v <= Fraction(hi)))
                        self.assertEqual(fl[1] == ce[1], ref.is_double_value(v) and abs(v) <= MAXV, v)
                    if ne[0] == "value":
                        self.assertIn(ne, (fl, ce))
                else:
                    self.assertEqual(set(res.values()), {("value", LARGEST_BITS if v > 0 else LARGEST_BITS | 1 << 63)})
                self.assertEqual(tz, fl if v >= 0 else ce)
                if e == "extended":
                    self.assertEqual(fl[0], "value")
                    self.assertEqual(ce[0], "value")
                # the edges agree wherever Refuse gives a double
                for d in ROUNDINGS:
                    r, xx, la = (built_bits(lambda: x.to_f64(d, g)) for g in EDGE_CHOICES)
                    if r[0] == "value":
                        self.assertEqual((r, r), (xx, la))
                # negation turns Floor into Ceiling and keeps the other two
                if v != 0:
                    flip = lambda t: t if t[0] != "value" else ("value", t[1] ^ (1 << 63))  # noqa: E731
                    self.assertEqual(neg["floor"], flip(ce), v)
                    self.assertEqual(neg["nearest_even"], flip(ne), v)
                    self.assertEqual(neg["towards_zero"], flip(tz), v)
                # the checkers pass what the methods give
                for d in ROUNDINGS:
                    if res[d][0] == "value":
                        y = from_bits(res[d][1])
                        self.assertTrue(check_f64(x, y, d, e), (v, d, e))
                        if math.isfinite(y):
                            self.assertTrue(check_f64_exact(x, wr(Fraction(y)), d, e), (v, d, e))
                            self.assertTrue(check_f64_exact(v, Fraction(y), d, e), (v, d, e))
                enc = built(lambda: x.enclose_f64(e))
                if enc[0] == "value":
                    self.assertTrue(check_enclosure(x, *enc[1], e))
        # negation does not hold at zero: every direction gives +0.0 there
        z = WideRational(0, 1)
        self.assertEqual(double_bits(z.to_f64("floor")), 0)
        self.assertEqual(double_bits(z.to_f64("ceiling")), 0)

    def test_the_exact_and_the_float_paths_agree(self):
        """The exact and the float claims agree on every double tried, and f64_of is to_f64 of the same Rational."""
        rng = random.Random(55)
        values = small_fractions(16) + edge_values()[::3] + double_values()[::11]
        claims = [0.0, -0.0, 5e-324, -5e-324, 1.0, from_bits(LARGEST_BITS)]
        for v in values:
            x = wr(v)
            near = built(lambda: x.nearest_f64())
            cs = list(claims) + ([near[1], step(near[1], 1), step(near[1], -1)] if near[0] == "value" else [])
            for c in cs:
                if not math.isfinite(c):
                    continue
                if c == 0:
                    want = check_nearest(x, 0.0) or check_nearest(x, -0.0)
                else:
                    want = check_nearest(x, c)
                self.assertEqual(check_nearest_exact(x, WideRational.from_f64(c, 17)), want, (v, c))
                self.assertEqual(ref.check_nearest_exact(v, Fraction(c)), want, (v, c))
        for _ in range(300):
            r = Rational(rng.randint(MIN, MAX), rng.randint(1, MAX))
            for d in ROUNDINGS:
                self.assertEqual(double_bits(_f64_of(r, d)), double_bits(WideRational.from_rational(r, 2).to_f64(d, "refuse")))
            self.assertEqual(double_bits(_nearest_f64_of(r)), double_bits(_f64_of(r)))

    def test_limits_at_their_value_and_one_past(self):
        self.assertEqual(double_bits(_nearest_f64_of(MAX)), 0x47E0000000000000)
        self.assertEqual(double_bits(_nearest_f64_of(MIN)), 0xC7E0000000000000)
        self.assertEqual(double_bits(_f64_of(MIN, "floor")), 0xC7E0000000000000)
        self.assertEqual(double_bits(_f64_of(MAX, "floor")), 0x47DFFFFFFFFFFFFF)
        for x in (MAX + 1, MIN - 1, Fraction(1, MAX + 1), Fraction(MAX + 1, 3)):
            self.assertEqual(built(lambda: _nearest_f64_of(x)), ("Overflow", "an exact number"))
            self.assertEqual(built(lambda: _f64_of(x, "ceiling")), ("Overflow", "an exact number"))
        for f in (lambda x: _nearest_f64_of(x), lambda x: _f64_of(x), lambda x: check_nearest_exact(x, 0)):
            with self.assertRaises(fastwsp.InexactRefused):
                f(0.5)
        self.assertEqual(double_bits(_nearest_f64_of(True)), 0x3FF0000000000000)  # the Rational reader reads True as 1
        self.assertEqual(check_nearest_exact(TOP, TOP), False)
        self.assertEqual(check_f64_exact(Fraction(1, TOP), 0, "floor"), True)
        self.assertEqual(built(lambda: check_nearest_exact(TOP + 1, 0)), ("BudgetSpent", 4096))
        self.assertEqual(built(lambda: check_f64_exact(1, TOP + 1)), ("BudgetSpent", 4096))
        for bad in (True, "1/2"):
            self.assertEqual(built(lambda: check_nearest_exact(bad, 1))[0], "OutsideDomain")
            self.assertEqual(built(lambda: check_f64_exact(1, bad))[0], "OutsideDomain")
        self.assertEqual(built(lambda: check_nearest_exact("1/2", 1)), ("OutsideDomain", "an exact number"))
        self.assertEqual(built(lambda: check_nearest_exact(True, 1)), ("OutsideDomain", "an integer"))
        for v in (Fraction(1, 3), 1, WideInteger(5), WideRational(1, 3), Rational(1, 3), TOP):
            fv = _as_frac(v)
            self.assertEqual(check_nearest(v, 0.5), ref.check_nearest(fv.numerator, fv.denominator, 0.5), v)

    def test_the_repaired_from_rational_reads_any_size_and_refuses_as_it_says(self):
        for x in (2**127, -2**127 - 1, Fraction(2**127, 3), Fraction(-3, 2**200), 10**1000, Rational(MIN, MAX)):
            for budget in (64, 1, 4096):
                want = said(lambda: ref.from_rational(x, budget))
                self.assertEqual(built(lambda: frac(WideRational.from_rational(x, budget))), want, (x, budget))
        self.assertEqual(frac(WideRational.from_rational(2**127)), Fraction(2**127))
        self.assertEqual(frac(WideRational.from_rational(Fraction(2**127, 3))), Fraction(2**127, 3))
        self.assertEqual(built(lambda: WideRational.from_rational(2**64, 1)), ("BudgetSpent", 1))
        self.assertEqual(built(lambda: WideRational.from_rational("1/3")), ("OutsideDomain", "an exact number"))
        self.assertEqual(built(lambda: WideRational.from_rational(True)), ("OutsideDomain", "an integer"))
        self.assertEqual(built(lambda: WideRational.from_rational(False, 1)), ("OutsideDomain", "an integer"))
        with self.assertRaises(fastwsp.InexactRefused):
            WideRational.from_rational(0.5)
        self.assertEqual(WideRational.from_rational(WideRational(1, 3, 4096), 2).budget, 2)
        self.assertEqual(WideRational.from_rational(WideInteger(7, 9), 3).budget, 3)
        self.assertEqual(frac(WideRational.from_rational(WideInteger(7, 9), 3)), Fraction(7))
        self.assertEqual(built(lambda: WideRational.from_rational(WideRational(2**64, 3, 4096), 1)), ("BudgetSpent", 1))

    def test_the_choices_are_named_alike_with_the_released_defaults(self):
        x = wr(Fraction(1, 3))
        self.assertEqual(double_bits(x.to_f64()), double_bits(x.nearest_f64()))
        self.assertEqual(double_bits(x.to_f64("nearest_even", "refuse")), double_bits(x.nearest_f64()))
        self.assertEqual(double_bits(x.to_f64(rounding="ceiling", edge="extended")), 0x3FD5555555555556)
        self.assertEqual(tuple(map(double_bits, x.enclose_f64())), tuple(map(double_bits, x.enclose_f64(edge="refuse"))))
        self.assertTrue(check_f64(x, 1 / 3))
        self.assertTrue(check_f64_exact(x, Fraction(1 / 3)))
        self.assertTrue(check_f64(x, 0.33333333333333337, rounding="ceiling", edge="refuse"))
        self.assertEqual(built(lambda: wr(Fraction(2**1100)).to_f64("floor")), ("Overflow", "the nearest float"))
        self.assertTrue(check_enclosure(x, 1 / 3, 0.33333333333333337, edge="refuse"))
        for word in ("Nearest_even", "nearest-even", "", "down", "up", "toward_zero", " floor"):
            for call in (lambda: x.to_f64(word), lambda: _f64_of(1, word), lambda: check_f64(x, 0.5, word),
                         lambda: check_f64_exact(x, 1, word)):
                with self.assertRaises(fastwsp.OutsideDomain) as e:
                    call()
                self.assertEqual(e.exception.operation, "a rounding")
                self.assertEqual(e.exception.reason, f'{word!r}'.replace("'", '"') + ' is not "nearest_even", "floor", "ceiling", "towards_zero", "away_from_zero" or "nearest_away"')
                self.assertEqual(said(lambda: ref.to_f64(Fraction(1), word)), ("OutsideDomain", "a rounding"))
        for word in ("Refuse", "saturate", "", "infinite"):
            for call in (lambda: x.to_f64("floor", word), lambda: x.enclose_f64(word), lambda: check_f64(x, 0.5, "floor", word),
                         lambda: check_f64_exact(x, 1, "floor", word), lambda: check_enclosure(x, 0.25, 0.5, word)):
                with self.assertRaises(fastwsp.OutsideDomain) as e:
                    call()
                self.assertEqual(e.exception.operation, "an edge")
                self.assertEqual(e.exception.reason, f'"{word}" is not "refuse", "extended" or "largest"')


def _as_frac(v):
    if isinstance(v, (WideInteger, WideRational)):
        return Fraction(int(v.numerator), int(v.denominator)) if isinstance(v, WideRational) else Fraction(int(v))
    if isinstance(v, Rational):
        return Fraction(int(v.numerator), int(v.denominator))
    return Fraction(v)


LARGEST_BITS = 0x7FEFFFFFFFFFFFFF


class ForgedDirectedClaims(unittest.TestCase):
    """Claims forged one way at a time, each refused by its checker exactly where the reference refuses it,
    the true claim passing."""

    def forged_floats(self, r):
        out = [step(r, 1), step(r, -1), -r, 0.0, -0.0, 5e-324, -5e-324, math.inf, -math.inf, math.nan,
               from_bits(LARGEST_BITS), -from_bits(LARGEST_BITS), 1 / 3]
        if math.isfinite(r):
            out += [step(r, 2), step(r, -2)]
        return out

    def check_value(self, v):
        x = wr(v)
        for e in EDGE_CHOICES:
            for d in ROUNDINGS:
                truth = said(lambda: ref.to_f64(v, d, e))
                if truth[0] == "value":
                    r = truth[1]
                    self.assertTrue(check_f64(x, r, d, e), (v, d, e))
                    forged = self.forged_floats(r)
                else:
                    forged = self.forged_floats(from_bits(LARGEST_BITS)) + [from_bits(LARGEST_BITS)]
                for c in forged:
                    want = ref.check_f64(v, c, d, e)
                    self.assertEqual(check_f64(x, c, d, e), want, (v, c, d, e))
                    if want:
                        self.assertEqual(double_bits(c), double_bits(truth[1]))
                exact_claims = [Fraction(1, 3), Fraction(0), TINY, -TINY, MAXV, -MAXV, TWO_1024, v]
                if truth[0] == "value" and math.isfinite(truth[1]):
                    t = Fraction(truth[1])
                    exact_claims += [t, t + TINY, t - TINY, t + t / 2**60, -t]
                    exact_claims += [Fraction(step(truth[1], k)) for k in (1, -1) if math.isfinite(step(truth[1], k))]
                for c in exact_claims:
                    want = ref.check_f64_exact(v, c, d, e)
                    self.assertEqual(check_f64_exact(x, wr(c), d, e), want, (v, c, d, e))
                    if d == "nearest_even" and e == "refuse":
                        self.assertEqual(check_nearest_exact(x, wr(c)), want, (v, c))
            # the enclosure: the true pair, either end moved one step inwards or outwards, the ends swapped
            truth = said(lambda: ref.enclose_f64(v, e))
            pairs = [(0.0, 0.0), (-0.0, 0.0), (-from_bits(LARGEST_BITS), from_bits(LARGEST_BITS)), (-math.inf, math.inf)]
            if truth[0] == "value":
                lo, hi = truth[1]
                self.assertTrue(check_enclosure(x, lo, hi, e), (v, e))
                pairs += [(step(lo, 1), hi), (lo, step(hi, -1)), (hi, lo), (step(lo, -1), hi), (lo, step(hi, 1)),
                          (-hi, -lo), (lo, lo), (hi, hi)]
            for lo, hi in pairs:
                want = ref.check_enclosure(v, lo, hi, e)
                self.assertEqual(check_enclosure(x, lo, hi, e), want, (v, lo, hi, e))

    def test_forged_claims_on_the_small_at_the_edges_and_at_every_scale(self):
        for v in small_fractions(12) + edge_values() + double_values()[::23]:
            self.check_value(v)

    def test_at_a_tie_the_other_neighbour_is_refused(self):
        for e in range(-1074, 972, 13):
            for m in (2**52, 2**52 + 1, 2**53 - 2, 3, 2):
                lo = Fraction(m) * Fraction(2) ** e
                if lo + Fraction(2) ** e > MAXV or (e > -1074 and m < 2**52):
                    continue
                for s in (1, -1):
                    v = s * (lo + Fraction(2) ** (e - 1))  # halfway between m·2^e and (m + 1)·2^e
                    even = s * (lo if m % 2 == 0 else lo + Fraction(2) ** e)
                    odd = s * (lo if m % 2 == 1 else lo + Fraction(2) ** e)
                    self.assertTrue(check_f64(wr(v), float(even)))
                    self.assertFalse(check_f64(wr(v), float(odd)))
                    self.assertTrue(check_nearest_exact(wr(v), wr(even)))
                    self.assertFalse(check_nearest_exact(wr(v), wr(odd)))
                    self.assertEqual(ref.check_f64(v, float(odd)), False)

    def test_no_checker_refuses_what_the_methods_give(self):
        rng = random.Random(1100)
        for _ in range(400):
            p = rng.getrandbits(rng.randint(1, 1300)) * rng.choice((1, -1))
            q = rng.getrandbits(rng.randint(1, 1300)) + 1
            v = Fraction(p, q)
            x = wr(v)
            for e in EDGE_CHOICES:
                for d in ROUNDINGS:
                    got = built(lambda: x.to_f64(d, e))
                    self.assertEqual(said_bits(lambda: ref.to_f64(v, d, e)), built_bits(lambda: x.to_f64(d, e)))
                    if got[0] == "value":
                        self.assertTrue(check_f64(x, got[1], d, e))
                        if math.isfinite(got[1]):
                            self.assertTrue(check_f64_exact(x, WideRational.from_f64(got[1], 17), d, e))
                enc = built(lambda: x.enclose_f64(e))
                if enc[0] == "value":
                    self.assertTrue(check_enclosure(x, *enc[1], e))



# ---- WIDE-ROUND: whole numbers, decimal places and quotients in a chosen direction, and Python's protocols ----

from fastwsp.ground.wide import (check_division_rounded, check_rounded, check_whole, round_of,  # noqa: E402
                                 whole_of)

FCTN = ("floor", "ceiling", "towards_zero", "nearest_even")  # the order of the worked figures


def defined_whole(v, rounding):
    """The whole number a direction gives of a Fraction, by its definition on Python's own int."""
    floor = v.numerator // v.denominator
    ceiling = -((-v.numerator) // v.denominator)
    if rounding == "floor":
        return floor
    if rounding == "ceiling":
        return ceiling
    if rounding == "towards_zero":
        return floor if v >= 0 else ceiling
    if rounding == "away_from_zero":
        return ceiling if v >= 0 else floor
    gap = v - floor
    if rounding == "nearest_away":
        return floor if gap < Fraction(1, 2) or (gap == Fraction(1, 2) and v < 0) else ceiling
    return floor if gap < Fraction(1, 2) or (gap == Fraction(1, 2) and floor % 2 == 0) else ceiling


def defined_quotient(n, d, rounding):
    """The quotient and remainder a direction gives, written on int: the floor is divmod, the truncation the sign
    times |n| // |d|."""
    if rounding == "towards_zero":
        q = (1 if (n >= 0) == (d > 0) else -1) * (abs(n) // abs(d))
    else:
        q = defined_whole(Fraction(n, d), rounding)
    return q, n - d * q


def _refusal(test, error, call):
    with test.assertRaises(error) as e:
        call()
    return e.exception


W_ROWS = [
    (Fraction(-7, 2), (-4, -3, -3, -4)), (Fraction(5, 2), (2, 3, 2, 2)), (Fraction(7, 2), (3, 4, 3, 4)),
    (Fraction(-5, 2), (-3, -2, -2, -2)), (Fraction(1, 3), (0, 1, 0, 0)), (Fraction(-1, 3), (-1, 0, 0, 0)),
    (Fraction(0), (0, 0, 0, 0)), (Fraction(2**100 + 1), (2**100 + 1,) * 4),
    (Fraction(2**100 + 1, 2), (2**99, 2**99 + 1, 2**99, 2**99)),
    (Fraction(MAX, 2), (2**126 - 1, 2**126, 2**126 - 1, 2**126)),
    (Fraction(MIN, 3), (-56713727820156410577229101238628035243, -56713727820156410577229101238628035242,
                        -56713727820156410577229101238628035242, -56713727820156410577229101238628035243)),
]
R_ROWS = [
    (Fraction(1, 4), 1, ("1/5", "3/10", "1/5", "1/5")), (Fraction(-1, 4), 1, ("-3/10", "-1/5", "-1/5", "-1/5")),
    (Fraction(1250), -2, ("1200", "1300", "1200", "1200")), (Fraction(-1250), -2, ("-1300", "-1200", "-1200", "-1200")),
    (Fraction(2, 3), 3, ("333/500", "667/1000", "333/500", "667/1000")),
    (Fraction(-2, 3), 3, ("-667/1000", "-333/500", "-333/500", "-667/1000")),
    (Fraction(3, 200), 2, ("1/100", "1/50", "1/100", "1/50")), (Fraction(1, 40), 2, ("1/50", "3/100", "1/50", "1/50")),
]
_B = 422550200076076467165567735126
D_ROWS = [
    (-7, 2, (-4, 1), ((-4, 1), (-3, -1), (-3, -1), (-4, 1))),
    (7, -2, (-3, 1), ((-4, -1), (-3, 1), (-3, 1), (-4, -1))),
    (-7, -2, (4, 1), ((3, -1), (4, 1), (3, -1), (4, 1))),
    (7, 2, (3, 1), ((3, 1), (4, -1), (3, 1), (4, -1))),
    (-6, 4, (-2, 2), ((-2, 2), (-1, -2), (-1, -2), (-2, 2))),
    (6, -4, (-1, 2), ((-2, -2), (-1, 2), (-1, 2), (-2, -2))),
    (-5, 10, (-1, 5), ((-1, 5), (0, -5), (0, -5), (0, -5))),
    (15, 10, (1, 5), ((1, 5), (2, -5), (1, 5), (2, -5))),
    (-(2**100 + 1), 3, (-_B, 1), ((-_B, 1), (-_B + 1, -2), (-_B + 1, -2), (-_B, 1))),
]


def _wq(n):
    return WideInteger(n, 4096)


def _pair(d):
    return int(d.quotient), int(d.remainder)


class WideRound(unittest.TestCase):
    def test_the_checkers_pass_the_worked_figures_and_refuse_their_neighbours(self):
        for v, answers in W_ROWS:
            for rounding, c in zip(FCTN, answers):
                self.assertTrue(check_whole(v, c, rounding), (v, rounding))
                self.assertTrue(check_whole(WideRational(v.numerator, v.denominator), WideInteger(c, 4), rounding))
                for k in (-1, 1):
                    self.assertFalse(check_whole(v, c + k, rounding))
        for v, d, answers in R_ROWS:
            for rounding, c in zip(FCTN, map(Fraction, answers)):
                self.assertTrue(check_rounded(v, d, c, rounding), (v, d, rounding))
                for off in (Fraction(1, 10**d) if d >= 0 else 10**-d, Fraction(1, 10**(d + 1)) if d >= -1 else 10**(-d - 1)):
                    self.assertFalse(check_rounded(v, d, c + off, rounding))
                    self.assertFalse(check_rounded(v, d, c - off, rounding))
        for n, d, _, answers in D_ROWS:
            for rounding, (q, r) in zip(FCTN, answers):
                self.assertTrue(check_division_rounded(n, d, Division(_wq(q), _wq(r)), rounding))
                for q2, r2 in answers:
                    if (q2, r2) != (q, r):
                        self.assertFalse(check_division_rounded(n, d, Division(_wq(q2), _wq(r2)), rounding))
                self.assertFalse(check_division_rounded(n, d, Division(_wq(q + 1), _wq(r - d)), rounding))

    def test_the_methods_and_functions_give_the_worked_figures(self):
        for v, answers in W_ROWS:
            x = WideRational(v.numerator, v.denominator)
            for rounding, c in zip(FCTN, answers):
                got = x.whole(rounding)
                self.assertIsInstance(got, WideInteger)
                self.assertEqual((int(got), got.budget), (c, x.budget))
                self.assertEqual(frac(x.round_to(0, rounding)), c)
                if MIN <= v.numerator <= MAX:
                    self.assertEqual(whole_of(v, rounding), c)
                    self.assertEqual(whole_of(Rational(v.numerator, v.denominator), rounding=rounding), c)
        for v, d, answers in R_ROWS:
            x = WideRational(v.numerator, v.denominator)
            for rounding, c in zip(FCTN, map(Fraction, answers)):
                self.assertEqual(frac(x.round_to(d, rounding)), c)
                got = round_of(v, d, rounding)
                self.assertIsInstance(got, Rational)
                self.assertEqual(Fraction(got.numerator, got.denominator), c)
        for n, d, euclidean, answers in D_ROWS:
            self.assertEqual(_pair(WideInteger(n).div_rem(WideInteger(d))), euclidean)
            for rounding, pair in zip(FCTN, answers):
                got = WideInteger(n).div_rem_rounded(d, rounding)
                self.assertIsInstance(got, Division)
                self.assertEqual(_pair(got), pair)
        # The defaults are the released tie to the even one; div_rem_rounded and its checker take no default.
        self.assertEqual(int(WideRational(5, 2).whole()), 2)
        self.assertEqual(frac(WideRational(1, 4).round_to(1)), Fraction(1, 5))
        self.assertEqual(whole_of(Fraction(7, 2)), 4)
        self.assertEqual(round_of(Rational(1, 4), 1), Rational(1, 5))
        self.assertTrue(check_whole(Fraction(5, 2), 2) and check_rounded(Fraction(1, 4), 1, Fraction(1, 5)))
        with self.assertRaises(TypeError):
            WideInteger(7).div_rem_rounded(2)  # noqa
        with self.assertRaises(TypeError):
            check_division_rounded(7, 2, Division(_wq(3), _wq(1)))  # noqa

    def test_every_claim_near_the_answer_is_decided(self):
        for p in range(-30, 31):
            for q in range(1, 9):
                v = Fraction(p, q)
                for rounding in FCTN:
                    c = defined_whole(v, rounding)
                    self.assertEqual(int(WideRational(p, q).whole(rounding)), c)
                    self.assertEqual([check_whole(v, c + k, rounding) for k in range(-2, 3)],
                                     [False, False, True, False, False])
                    for d in (-1, 0, 1, 2):
                        answer = frac(WideRational(p, q).round_to(d, rounding))
                        step = Fraction(1, 10**(d + 1))
                        verdicts = [check_rounded(v, d, answer + k * step, rounding) for k in range(-11, 12)]
                        self.assertEqual(verdicts, [k == 0 for k in range(-11, 12)], (v, d, rounding))
        for n in range(-25, 26):
            for d in [x for x in range(-6, 7) if x]:
                for rounding in FCTN:
                    q, r = defined_quotient(n, d, rounding)
                    for q2 in range(q - 2, q + 3):
                        for shift in (-1, 0, 1):
                            claim = Division(_wq(q2), _wq(n - d * q2 + shift))
                            self.assertEqual(check_division_rounded(n, d, claim, rounding), q2 == q and shift == 0)

    def test_a_rational_rounds_as_round_and_as_a_wide_fraction(self):
        rng = random.Random(2026122604)
        values = [Fraction(e, den) for e in EXTREMES for den in (1, 2, 3, 7, 10, MAX)]
        values += [Fraction(p, q) for p in range(-12, 13) for q in range(1, 7)]
        values += [Fraction(rng.randrange(MIN, MAX + 1) >> rng.randrange(127), (rng.randrange(1, MAX) >> rng.randrange(126)) or 1)
                   for _ in range(250)]
        for v in values:
            r = Rational(v.numerator, v.denominator)
            two = WideRational.from_rational(r, 2)
            self.assertEqual(whole_of(r), round(r))  # L1
            for rounding in FCTN:
                self.assertEqual(whole_of(r, rounding), int(two.whole(rounding)))  # L2
                self.assertEqual(whole_of(r, rounding), defined_whole(v, rounding))
            for d in range(-40, 41, 3):
                try:
                    released = round(r, d)
                except fastwsp.Overflow as e:
                    released = ("Overflow", e.operation)
                try:
                    got = round_of(r, d)
                except fastwsp.Overflow as e:
                    got = ("Overflow", e.operation)
                self.assertEqual(got, released, (v, d))
                for rounding in FCTN:
                    try:
                        one = round_of(r, d, rounding)
                    except fastwsp.Overflow:
                        continue
                    self.assertEqual(frac(two.round_to(d, rounding)), Fraction(one.numerator, one.denominator))
        # Refused exactly as round refuses a Rational, with its operation.
        big = Rational(MAX)
        for rounding in FCTN:
            self.assertEqual(_refusal(self, fastwsp.Overflow, lambda: round_of(big, 1, rounding)).operation,
                             "rational multiplication")
            for d in (39, -39, 2**31 - 1, -2**31, 2**31, 2**100):
                self.assertEqual(_refusal(self, fastwsp.Overflow, lambda: round_of(Rational(1, 3), d, rounding)).operation,
                                 "rational rounding")
            self.assertEqual(_refusal(self, fastwsp.OutsideDomain, lambda: round_of(Rational(1, 3), True, rounding)).operation,
                             "an integer")
            self.assertEqual(whole_of(MIN, rounding), MIN)
        self.assertEqual(round_of(big, -1, "floor"), Rational(MAX - 7))
        self.assertEqual(_refusal(self, fastwsp.Overflow, lambda: round_of(big, -1, "ceiling")).operation,
                         "rational multiplication")
        # r is read as f64_of reads it: within i128, a float refused.
        _refusal(self, fastwsp.InexactRefused, lambda: whole_of(0.5))
        _refusal(self, fastwsp.Overflow, lambda: whole_of(Fraction(2**127)))

    def test_quotients_keep_boutes_conditions_and_pythons_floor(self):
        rng = random.Random(2026122605)
        pairs = [(n, d) for n in range(-40, 41) for d in range(-9, 10) if d]
        pairs += [(n, d) for n in EXTREMES for d in EXTREMES + [2, -2, 3, -7] if d]
        pairs += [(rng.getrandbits(rng.randint(1, 64 * 64)) * rng.choice((1, -1)),
                   (rng.getrandbits(rng.randint(1, 64 * 64)) or 1) * rng.choice((1, -1))) for _ in range(300)]
        for n, d in pairs:
            wn = WideInteger(n, 4096)
            for rounding in FCTN:
                got = wn.div_rem_rounded(d, rounding)
                self.assertEqual(_pair(got), defined_quotient(n, d, rounding), (n, d, rounding))
                q, r = _pair(got)
                self.assertTrue(n == d * q + r and abs(r) < abs(d))
                self.assertTrue(check_division_rounded(n, d, got, rounding))
            self.assertEqual(_pair(wn.div_rem_rounded(d, "floor")), divmod(n, d))
            euclid_by_sign = "floor" if d > 0 else "ceiling"
            self.assertEqual(_pair(wn.div_rem(WideInteger(d, 4096))), _pair(wn.div_rem_rounded(d, euclid_by_sign)))
            # Python's floor operators, and the three with an int on the left.
            self.assertEqual(int(wn // d), n // d)
            self.assertEqual(int(wn % d), n % d)
            dm = divmod(wn, d)
            self.assertIsInstance(dm, tuple)
            self.assertEqual(tuple(map(int, dm)), divmod(n, d))
            if d.bit_length() <= 64 * 4096:
                wd = WideInteger(d, 4096)
                self.assertEqual(int(n // wd), n // d)
                self.assertEqual(int(n % wd), n % d)
                self.assertEqual(tuple(map(int, divmod(n, wd))), divmod(n, d))
                self.assertIsInstance(divmod(n, wd)[0], WideInteger)
        # A divisor of zero is OutsideDomain where int raises ZeroDivisionError; the smaller budget is kept.
        for call in (lambda: WideInteger(7) // 0, lambda: WideInteger(7) % 0, lambda: divmod(WideInteger(7), 0),
                     lambda: 7 // WideInteger(0), lambda: 7 % WideInteger(0), lambda: divmod(7, WideInteger(0)),
                     lambda: WideInteger(7).div_rem_rounded(0, "floor"),
                     lambda: check_division_rounded(7, 0, Division(_wq(0), _wq(7)), "floor")):
            self.assertEqual(_refusal(self, fastwsp.OutsideDomain, call).operation, "wide division")
        self.assertEqual(divmod(WideInteger(-7, 3), WideInteger(2, 1))[0].budget, 1)
        self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: WideInteger(2**200, 4) // WideInteger(3, 1)).budget, 1)
        # A fraction has no floor division here: Python is told so, as before.
        with self.assertRaises(TypeError):
            WideInteger(7) // WideRational(1, 2)
        with self.assertRaises(TypeError):
            WideRational(7, 2) // 2

    def test_pythons_protocols_are_exact_at_every_size(self):
        rng = random.Random(2026122606)
        values = [Fraction(p, q) for p in range(-255, 256, 3) for q in range(1, 256, 5)]
        values += [Fraction(e, den) for e in EXTREMES for den in (1, 2, 3, MAX)]
        values += [Fraction(2**100 + 1), Fraction(-(2**100) - 1), Fraction(2**200 + 1, 3)]
        values += [Fraction(rng.getrandbits(rng.randint(1, 64 * 64)) * rng.choice((1, -1)),
                            rng.getrandbits(rng.randint(1, 64 * 64)) or 1) for _ in range(150)]
        protocols = (math.floor, math.ceil, math.trunc, int, round)
        # Every p/q with |p| and q below 2^8, on both classes.
        for p in range(-255, 256):
            for q in range(1, 256):
                v = Fraction(p, q)
                want = [f(v) for f in protocols]
                for x in (WideRational(p, q), Rational(p, q)):
                    self.assertEqual([f(x) for f in protocols], want, v)
        for v in values:
            classes = [WideRational(v.numerator, v.denominator, 4096)]
            if MIN <= v.numerator <= MAX and v.denominator <= MAX:
                classes.append(Rational(v.numerator, v.denominator))
            for x in classes:
                for f in protocols:
                    got = f(x)
                    self.assertIs(type(got), int)
                    self.assertEqual(got, f(v), (v, f))
                for n in (-3, -1, 0, 1, 2, 5):
                    try:
                        got = round(x, n)
                    except (fastwsp.Overflow, fastwsp.BudgetSpent):
                        continue
                    self.assertIs(type(got), type(x))
                    self.assertEqual(Fraction(int(got.numerator), int(got.denominator)), round(v, n))
        # Past 2^53 a float would be wrong: the floor and the ceiling are not read through one.
        self.assertEqual(math.floor(Rational(2**100 + 1)), 2**100 + 1)
        self.assertEqual(math.floor(WideRational(2**200 + 1, 1)), 2**200 + 1)
        self.assertEqual(math.ceil(Rational(-(2**100) - 1)), -(2**100) - 1)
        self.assertEqual(math.floor(WideRational(TOP, 2, 4096)), (TOP - 1) // 2)
        self.assertEqual(round(Rational(5, 2), 0), Rational(2, 1))
        self.assertEqual(round(WideRational(5, 2), 0), WideRational(2))
        # n is read as round reads it on a Rational: a bool refused, and outside i32 the power refused.
        for x in (Rational(1, 3), WideRational(1, 3)):
            self.assertEqual(_refusal(self, fastwsp.OutsideDomain, lambda: round(x, True)).operation, "an integer")
        self.assertEqual(_refusal(self, fastwsp.Overflow, lambda: round(Rational(1, 3), 39)).operation, "rational rounding")
        self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: round(WideRational(1, 3), 2**31)).budget, 64)
        self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: round(WideRational(1, 3), 1280)).budget, 64)

    def test_choices_and_digits_are_read_as_released(self):
        x = WideRational(7, 2)
        calls = [lambda w: x.whole(w), lambda w: x.round_to(1, w), lambda w: WideInteger(7).div_rem_rounded(2, w),
                 lambda w: whole_of(Fraction(7, 2), w), lambda w: round_of(Fraction(7, 2), 1, w),
                 lambda w: check_whole(x, 3, w), lambda w: check_rounded(x, 0, 3, w),
                 lambda w: check_division_rounded(7, 2, Division(_wq(3), _wq(1)), w)]
        for call in calls:
            for word in ("nearest", "Floor", "up", ""):
                e = _refusal(self, fastwsp.OutsideDomain, lambda: call(word))
                self.assertEqual(e.operation, "a rounding")
                self.assertIn(repr(word).replace("'", '"'), e.reason)
            with self.assertRaises(TypeError):
                call(1)
        # digits: an int, not a bool; past a budget BudgetSpent at the value's budget, before any power is formed.
        for budget in (1, 2, 64):
            third = WideRational(1, 3, budget)
            for d in (20 * budget, -20 * budget, 2**31 - 1, -2**31, 2**31, -2**40):
                self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: third.round_to(d, "floor")).budget, budget)
            self.assertEqual(_refusal(self, fastwsp.OutsideDomain, lambda: third.round_to(False)).operation, "an integer")
        self.assertEqual(_refusal(self, fastwsp.Overflow, lambda: WideRational(1, 3).round_to(2**200)).operation, "an integer")
        self.assertEqual(frac(WideRational(0, 1, 2).round_to(38, "ceiling")), 0)
        self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: WideRational(0, 1, 2).round_to(39)).budget, 2)
        self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: check_rounded(1, 2**31, 1)).budget, 4096)
        self.assertEqual(_refusal(self, fastwsp.BudgetSpent, lambda: check_rounded(1, 81920, 1)).budget, 4096)
        # The checkers read a value as any exact number and a whole claim as an int or a WideInteger.
        _refusal(self, fastwsp.InexactRefused, lambda: check_whole(0.5, 0))
        _refusal(self, fastwsp.InexactRefused, lambda: check_whole(Fraction(1, 2), 0.0))
        self.assertEqual(_refusal(self, fastwsp.OutsideDomain, lambda: check_whole(1, "1")).operation, "an exact number")
        self.assertEqual(_refusal(self, fastwsp.OutsideDomain, lambda: check_whole(1, True)).operation, "an integer")
        self.assertEqual(_refusal(self, fastwsp.OutsideDomain, lambda: check_division_rounded("7", 2, Division(_wq(3), _wq(1)), "floor")).operation, "an exact number")
        self.assertTrue(check_division_rounded(WideInteger(7), WideInteger(2), Division(_wq(3), _wq(1)), "floor"))

    def test_the_answers_at_the_ceiling_are_checked_and_never_refused(self):
        for v in (Fraction(TOP, 2), Fraction(-TOP, 2)):
            x = WideRational(v.numerator, v.denominator, 4096)
            for rounding in FCTN:
                c = x.whole(rounding)
                self.assertEqual(int(c), defined_whole(v, rounding))
                self.assertTrue(check_whole(x, c, rounding))
        for n, d in ((TOP, 2), (-TOP, 2), (TOP, -2), (-TOP, -2)):
            for rounding in FCTN:
                got = WideInteger(n, 4096).div_rem_rounded(d, rounding)
                self.assertEqual(_pair(got), defined_quotient(n, d, rounding))
                self.assertTrue(check_division_rounded(n, d, got, rounding))

    def test_a_decimal_enclosure_holds_seeded_wide_fractions(self):
        rng = random.Random(2026122607)
        for _ in range(200):
            v = Fraction(rng.getrandbits(rng.randint(1, 900)) * rng.choice((1, -1)), rng.getrandbits(rng.randint(1, 900)) or 1)
            x = WideRational(v.numerator, v.denominator, 64)
            for d in (-5, 0, 3, 40):
                try:
                    lo, hi = frac(x.round_to(d, "floor")), frac(x.round_to(d, "ceiling"))
                except fastwsp.BudgetSpent:
                    continue
                self.assertTrue(lo <= v <= hi)
                self.assertIn(hi - lo, (0, Fraction(1, 10**d) if d >= 0 else 10**-d))



# ---- WIDE-ROUND and Python's protocols, against tests/reference/wide.py ----

class TwoMoreDirections(unittest.TestCase):
    def test_away_from_zero_and_the_nearest_with_a_tie_away_are_their_definitions(self):
        # Each value at the edges and each small fraction, under every edge; the ties 2^53 + 1, 5/2 and 1/8 among them.
        values = _at_the_edges() + [Fraction(p, q) for p in range(-9, 10) for q in (1, 2, 3, 8)] + [Fraction(2**53 + 1)]
        for rounding in ("away_from_zero", "nearest_away"):
            for x in values:
                for edge in SIDES:
                    want = _expected(x, rounding, edge)
                    self.assertEqual(_given(lambda: _w(x).to_f64(rounding, edge)), want, (x, rounding, edge))
                    if not isinstance(want, tuple):
                        self.assertTrue(check_f64(_w(x), from_bits(want), rounding, edge))
            for x in [Fraction(p, q) for p in range(-12, 13) for q in range(1, 9)]:
                c = defined_whole(x, rounding)
                self.assertEqual(int(_w(x).whole(rounding)), c, (x, rounding))
                self.assertTrue(_rr_check_whole(_w(x), WideInteger(c), rounding))
                self.assertEqual(_rr_whole_of(Rational(x.numerator, x.denominator), rounding), c)
                self.assertEqual(Fraction(_rr_q(_w(x).round_to(1, rounding))), Fraction(defined_whole(x * 10, rounding), 10))
            for n in range(-9, 10):
                for d in (-4, -3, -2, 2, 3, 4):
                    q, r = defined_quotient(n, d, rounding)
                    got = WideInteger(n).div_rem_rounded(WideInteger(d), rounding)
                    self.assertEqual(_rr_div(got), (q, r), (n, d, rounding))
                    self.assertTrue(_rr_check_division(WideInteger(n), WideInteger(d), got, rounding))
        self.assertEqual((int(_w(Fraction(5, 2)).whole("nearest_away")), int(_w(Fraction(5, 2)).whole())), (3, 2))


from fastwsp.ground.wide import (check_division_rounded as _rr_check_division, check_rounded as _rr_check_rounded,  # noqa: E402
                                 check_whole as _rr_check_whole, round_of as _rr_round_of, whole_of as _rr_whole_of)

RR_WAYS = ("floor", "ceiling", "towards_zero", "nearest_even")
RR_I32 = (-(2**31), 2**31 - 1)


def _rr_q(x):
    """A WideRational or a Rational as a Fraction."""
    return Fraction(int(x.numerator), int(x.denominator))


def _rr_div(d):
    return int(d.quotient), int(d.remainder)


def _rr_small(bound):
    """Every p/q with |p| <= bound and 1 <= q <= bound, in lowest terms or not (the reduced value is what counts)."""
    return [Fraction(p, q) for p in range(-bound, bound + 1) for q in range(1, bound + 1)]


def _rr_said(call):
    return said(call)


def _rr_built(call):
    return built(call)


def _rr_seeded(rng, limbs):
    n = rng.getrandbits(64 * rng.randint(1, limbs))
    return -n if rng.random() < 0.5 else n


class ReferenceRounding(unittest.TestCase):
    def test_the_reference_gives_the_worked_examples(self):
        W = {
            Fraction(-7, 2): (-4, -3, -3, -4), Fraction(5, 2): (2, 3, 2, 2), Fraction(7, 2): (3, 4, 3, 4),
            Fraction(-5, 2): (-3, -2, -2, -2), Fraction(1, 3): (0, 1, 0, 0), Fraction(-1, 3): (-1, 0, 0, 0),
            Fraction(0): (0, 0, 0, 0), Fraction(2**100 + 1): (2**100 + 1,) * 4,
            Fraction(2**100 + 1, 2): (2**99, 2**99 + 1, 2**99, 2**99),
            Fraction(2**127 - 1, 2): (2**126 - 1, 2**126, 2**126 - 1, 2**126),
            Fraction(-(2**127), 3): (-56713727820156410577229101238628035243, -56713727820156410577229101238628035242,
                                     -56713727820156410577229101238628035242, -56713727820156410577229101238628035243),
        }
        for v, want in W.items():
            self.assertEqual(tuple(ref.whole(v, m) for m in RR_WAYS), want)
            x = WideRational(v.numerator, v.denominator, 4)
            self.assertEqual(tuple(int(x.whole(m)) for m in RR_WAYS), want, v)
            if abs(v.numerator) <= MAX:
                self.assertEqual(tuple(_rr_whole_of(Rational(v.numerator, v.denominator), m) for m in RR_WAYS), want)
        F = Fraction
        R = [(F(1, 4), 1, (F(1, 5), F(3, 10), F(1, 5), F(1, 5))), (F(-1, 4), 1, (F(-3, 10), F(-1, 5), F(-1, 5), F(-1, 5))),
             (F(1250), -2, (1200, 1300, 1200, 1200)), (F(-1250), -2, (-1300, -1200, -1200, -1200)),
             (F(2, 3), 3, (F(333, 500), F(667, 1000), F(333, 500), F(667, 1000))),
             (F(-2, 3), 3, (F(-667, 1000), F(-333, 500), F(-333, 500), F(-667, 1000))),
             (F(3, 200), 2, (F(1, 100), F(1, 50), F(1, 100), F(1, 50))), (F(1, 40), 2, (F(1, 50), F(3, 100), F(1, 50), F(1, 50)))]
        for v, d, want in R:
            want = tuple(Fraction(w) for w in want)
            self.assertEqual(tuple(ref.round_to(v, d, m) for m in RR_WAYS), want)
            x = WideRational(v.numerator, v.denominator)
            self.assertEqual(tuple(_rr_q(x.round_to(d, m)) for m in RR_WAYS), want)
            self.assertEqual(tuple(_rr_q(_rr_round_of(Rational(v.numerator, v.denominator), d, m)) for m in RR_WAYS), want)
            for m, w in zip(RR_WAYS, want):
                self.assertTrue(_rr_check_rounded(x, d, WideRational(w.numerator, w.denominator), m))
        big = 422550200076076467165567735126
        D = [((-7, 2), (-4, 1), ((-4, 1), (-3, -1), (-3, -1), (-4, 1))), ((7, -2), (-3, 1), ((-4, -1), (-3, 1), (-3, 1), (-4, -1))),
             ((-7, -2), (4, 1), ((3, -1), (4, 1), (3, -1), (4, 1))), ((7, 2), (3, 1), ((3, 1), (4, -1), (3, 1), (4, -1))),
             ((-6, 4), (-2, 2), ((-2, 2), (-1, -2), (-1, -2), (-2, 2))), ((6, -4), (-1, 2), ((-2, -2), (-1, 2), (-1, 2), (-2, -2))),
             ((-5, 10), (-1, 5), ((-1, 5), (0, -5), (0, -5), (0, -5))), ((15, 10), (1, 5), ((1, 5), (2, -5), (1, 5), (2, -5))),
             ((-(2**100 + 1), 3), (-big, 1), ((-big, 1), (-big + 1, -2), (-big + 1, -2), (-big, 1)))]
        for (n, d), euclid_want, want in D:
            self.assertEqual(ref.euclidean_div_rem(n, d), euclid_want)
            self.assertEqual(ref.div_rem(n, d), euclid_want)
            self.assertEqual(_rr_div(WideInteger(n).div_rem(d)), euclid_want)
            self.assertEqual(tuple(ref.div_rem_rounded(n, d, m) for m in RR_WAYS), want)
            self.assertEqual(tuple(_rr_div(WideInteger(n).div_rem_rounded(WideInteger(d), m)) for m in RR_WAYS), want)
            for m, (q, r) in zip(RR_WAYS, want):
                self.assertTrue(_rr_check_division(WideInteger(n), WideInteger(d), Division(WideInteger(q), WideInteger(r)), m))
        self.assertEqual(ref.CEILING_DIGITS, max(k for k in (78912, 78913, 78914) if 10**k < 2**262144))
        self.assertTrue(10**1233 < 2**4096 < 10**1234)

    def test_every_small_fraction_in_every_direction_is_the_references(self):
        for v in _rr_small(36):
            x, r = WideRational(v.numerator, v.denominator, 1), Rational(v.numerator, v.denominator)
            for m in RR_WAYS:
                want = ref.whole(v, m)
                got = x.whole(m)
                self.assertEqual((int(got), got.budget), (want, 1), (v, m))
                self.assertEqual(_rr_whole_of(r, m), want)
                self.assertEqual(_rr_whole_of(v, m), want)
                self.assertIs(type(_rr_whole_of(r, m)), int)
        for v in (Fraction(MIN), Fraction(MAX), Fraction(MIN, 3), Fraction(MAX, 2), Fraction(1, MAX), Fraction(-1, MAX),
                  Fraction(MIN + 1, MAX), Fraction(MAX, MAX - 1), Fraction(MIN, MAX)):
            for m in RR_WAYS:
                self.assertEqual(_rr_whole_of(Rational(v.numerator, v.denominator), m), ref.whole_of(v, m))
                self.assertEqual(int(WideRational(v.numerator, v.denominator, 2).whole(m)), ref.whole(v, m))

    def test_every_small_quotient_in_every_direction_is_the_references(self):
        for n in range(-40, 41):
            for d in range(-12, 13):
                for m in RR_WAYS:
                    want = _rr_said(lambda: ref.div_rem_rounded(n, d, m, 1))
                    got = _rr_built(lambda: _rr_div(WideInteger(n, 1).div_rem_rounded(WideInteger(d, 1), m)))
                    self.assertEqual(got, want, (n, d, m))
                    if d:
                        q, r = want[1]
                        # Boute's three conditions, and the side the direction gives
                        self.assertTrue(n == d * q + r and abs(r) < abs(d))
                self.assertEqual(_rr_built(lambda: _rr_div(WideInteger(n).div_rem(d))), _rr_said(lambda: ref.euclidean_div_rem(n, d)))
        for n in EXTREMES + [TOP, -TOP]:
            for d in EXTREMES + [TOP, -TOP, 2, -2, 3, -3]:
                for m in RR_WAYS:
                    want = _rr_said(lambda: ref.div_rem_rounded(n, d, m))
                    self.assertEqual(_rr_built(lambda: _rr_div(WideInteger(n, 4096).div_rem_rounded(WideInteger(d, 4096), m))), want)

    def test_the_budget_of_a_quotient_is_the_smaller_and_refused_past_it(self):
        for n, nb, d, db in ((2**64, 2, 1, 1), (-(2**64), 2, -1, 1), (2**64, 2, 3, 1), (2**128 - 1, 2, -1, 1), (5, 1, 2**64, 2),
                             (-5, 1, 2**64 + 1, 2), (2**64 - 1, 1, -(2**70), 2)):
            for m in RR_WAYS:
                want = _rr_said(lambda: ref.div_rem_rounded(n, d, m, min(nb, db)))
                got = _rr_built(lambda: _rr_div(WideInteger(n, nb).div_rem_rounded(WideInteger(d, db), m)))
                self.assertEqual(got, want, (n, d, m))
                if got[0] == "value":
                    self.assertEqual(WideInteger(n, nb).div_rem_rounded(WideInteger(d, db), m).quotient.budget, min(nb, db))

    def test_decimal_places_at_digits_from_minus_6_to_6_and_at_the_ends_of_i128_are_the_references(self):
        grid = [Fraction(p, q) for p in range(-60, 61, 7) for q in (1, 2, 3, 4, 7, 8, 40, 125, 999)]
        ends = [Fraction(a, b) for a in EXTREMES for b in (1, 3, 10, MAX, 2**64 + 1)]
        for v in grid + ends:
            r = Rational(v.numerator, v.denominator)
            for d in range(-6, 7):
                released = _rr_built(lambda: _rr_q(round(r, d)))
                for m in RR_WAYS:
                    want = _rr_said(lambda: ref.round_of(v, d, m))
                    got = _rr_built(lambda: _rr_q(_rr_round_of(r, d, m)))
                    self.assertEqual(got, want, (v, d, m))
                    if m == "nearest_even":
                        self.assertEqual(got, released)  # L1: the released round(r, d), refusals and all
                    for b in (2, 64):
                        want = _rr_said(lambda: ref.round_to(v, d, m, b))
                        got = _rr_built(lambda: _rr_q(WideRational(v.numerator, v.denominator, b).round_to(d, m)))
                        self.assertEqual(got, want, (v, d, m, b))
        for v in ends:
            r = Rational(v.numerator, v.denominator)
            for d in (-39, -38, -37, -20, 20, 37, 38, 39, 40) + RR_I32:
                for m in RR_WAYS:
                    want = _rr_said(lambda: ref.round_of(v, d, m))
                    self.assertEqual(_rr_built(lambda: _rr_q(_rr_round_of(r, d, m))), want, (v, d, m))
                    if m == "nearest_even":
                        self.assertEqual(_rr_built(lambda: _rr_q(round(r, d))), want)

    def test_every_limit_of_digits_at_its_value_and_one_past(self):
        for b in (1, 2, 64, 4096):
            for v in (Fraction(0), Fraction(1), Fraction(-1, 3), Fraction(7, 2)):
                x = WideRational(v.numerator, v.denominator, b)
                for d in sorted({20 * b, 20 * b - 1, -20 * b, -20 * b + 1, 19, -19, 38, -38, 39} | set(RR_I32)):
                    for m in RR_WAYS:
                        want = _rr_said(lambda: ref.round_to(v, d, m, b))
                        got = _rr_built(lambda: _rr_q(x.round_to(d, m)))
                        self.assertEqual(got, want, (v, b, d, m))
        # 10^38 at two limbs is formed, and 10^19 at one; the checker at its ceiling, and one past
        self.assertEqual(_rr_q(WideRational(1, 3, 2).round_to(38, "ceiling")), Fraction(10**38 // 3 + 1, 10**38))
        self.assertEqual(_rr_q(WideRational(1, 1, 1).round_to(19, "floor")), 1)
        third = WideRational(1, 3, 4096)
        for d in (78913, -78913):
            for m in ("floor", "nearest_even"):
                answer = ref._multiple(Fraction(1, 3), d, m)  # the checker's answer has no budget but the ceiling's
                claim = WideRational(answer.numerator, answer.denominator, 4096)
                self.assertTrue(_rr_check_rounded(third, d, claim, m))
                self.assertEqual(_rr_check_rounded(third, d, claim, "ceiling"), ref.check_rounded(Fraction(1, 3), d, answer, "ceiling"))
        for d in (78914, -78914) + RR_I32:
            self.assertEqual(_rr_built(lambda: _rr_check_rounded(third, d, third, "floor")), ("BudgetSpent", 4096))
            self.assertEqual(_rr_said(lambda: ref.check_rounded(Fraction(1, 3), d, Fraction(1, 3), "floor")), ("BudgetSpent", 4096))

    def test_parts_that_fill_the_budget_and_the_answers_at_the_ceiling(self):
        values = [Fraction(TOP, 2), Fraction(-TOP, 2), Fraction(TOP), Fraction(-TOP), Fraction(TOP, 3), Fraction(1, TOP),
                  Fraction(-1, TOP), Fraction(TOP - 2, TOP), Fraction(2**262143 + 1, 2**262143)]
        for v in values:
            x = WideRational(v.numerator, v.denominator, 4096)
            for m in RR_WAYS:
                want = ref.whole(v, m)
                got = x.whole(m)
                self.assertEqual((int(got), got.budget), (want, 4096))
                self.assertTrue(_rr_check_whole(x, got, m))
                self.assertFalse(_rr_check_whole(x, WideInteger(want + 1, 4096) if abs(want + 1) <= TOP else WideInteger(want - 1, 4096), m))
                for d in (0, 1, -1):
                    want_r = _rr_said(lambda: ref.round_to(v, d, m, 4096))
                    got_r = _rr_built(lambda: _rr_q(x.round_to(d, m)))
                    self.assertEqual(got_r, want_r, (v, d, m))
                    if got_r[0] == "value":
                        c = WideRational(got_r[1].numerator, got_r[1].denominator, 4096)
                        self.assertTrue(_rr_check_rounded(x, d, c, m))
        for n, d in ((TOP, 2), (-TOP, 2), (TOP, -2), (-TOP, -2), (TOP, 3), (-TOP, TOP), (TOP, -(TOP - 1))):
            for m in RR_WAYS:
                q, r = ref.div_rem_rounded(n, d, m)
                got = WideInteger(n, 4096).div_rem_rounded(WideInteger(d, 4096), m)
                self.assertEqual(_rr_div(got), (q, r))
                self.assertTrue(_rr_check_division(WideInteger(n, 4096), WideInteger(d, 4096), got, m))

    def test_the_laws_hold_on_the_built_package(self):
        vals = _rr_small(14)
        for v in vals:
            x = WideRational(v.numerator, v.denominator, 2)
            w = {m: int(x.whole(m)) for m in RR_WAYS}
            # L3, order
            self.assertTrue(w["floor"] <= v <= w["ceiling"])
            self.assertEqual(w["ceiling"] - w["floor"], 0 if v.denominator == 1 else 1)
            self.assertEqual(w["towards_zero"], w["floor"] if v >= 0 else w["ceiling"])
            self.assertIn(w["nearest_even"], (w["floor"], w["ceiling"]))
            self.assertLessEqual(abs(v - w["nearest_even"]), Fraction(1, 2))
            if abs(v - w["floor"]) == Fraction(1, 2):
                self.assertEqual(w["nearest_even"] % 2, 0)
            # L4, sign
            nx = -x
            self.assertEqual(int(nx.whole("floor")), -w["ceiling"])
            self.assertEqual(int(nx.whole("towards_zero")), -w["towards_zero"])
            self.assertEqual(int(nx.whole("nearest_even")), -w["nearest_even"])
            # L5, whole shifts
            for k in (-3, -2, -1, 1, 2, 3):
                s = WideRational(v.numerator + k * v.denominator, v.denominator, 2)
                for m in ("floor", "ceiling"):
                    self.assertEqual(int(s.whole(m)), w[m] + k)
                half = (2 * v).denominator == 1 and v.denominator == 2
                if k % 2 == 0 or not half:
                    self.assertEqual(int(s.whole("nearest_even")), w["nearest_even"] + k)
                if (v >= 0 and v + k >= 0) or (v <= 0 and v + k <= 0):
                    self.assertEqual(int(s.whole("towards_zero")), w["towards_zero"] + k)
            # L7, decimal places
            for d in (-2, -1, 0, 1, 2):
                for m in RR_WAYS:
                    got = _rr_q(x.round_to(d, m))
                    if d >= 0:
                        want = Fraction(int(WideRational(v.numerator * 10**d, v.denominator, 2).whole(m)), 10**d)
                    else:
                        want = int(WideRational(v.numerator, v.denominator * 10**-d, 2).whole(m)) * 10**-d
                    self.assertEqual(got, want)
        # L5's exceptions are real: an odd shift at a tie moves the even neighbour
        self.assertEqual((int(WideRational(1, 2).whole()), int(WideRational(3, 2).whole())), (0, 2))
        # L6, monotone
        ordered = sorted(set(vals))
        for a, b in zip(ordered, ordered[1:]):
            xa, xb = WideRational(a.numerator, a.denominator), WideRational(b.numerator, b.denominator)
            for m in RR_WAYS:
                self.assertLessEqual(int(xa.whole(m)), int(xb.whole(m)))
                for d in (-1, 0, 1):
                    self.assertLessEqual(_rr_q(xa.round_to(d, m)), _rr_q(xb.round_to(d, m)))
        # L8 and F2: the quotient against Python's int, and the Euclidean division by the divisor's sign
        rng = random.Random(20261226)
        pairs = [(rng.choice((rng.randint(-50, 50), _rr_seeded(rng, 64))), rng.choice((rng.randint(-9, 9), _rr_seeded(rng, 64))))
                 for _ in range(300)] + [(a, b) for a in EXTREMES for b in EXTREMES]
        for n, d in pairs:
            if d == 0:
                continue
            got = {m: _rr_div(WideInteger(n, 64).div_rem_rounded(WideInteger(d, 64), m)) for m in RR_WAYS}
            self.assertEqual(got["floor"], divmod(n, d))
            t = (1 if (n >= 0) == (d > 0) else -1) * (abs(n) // abs(d))
            self.assertEqual(got["towards_zero"], (t, n - d * t))
            self.assertEqual(_rr_div(WideInteger(n, 64).div_rem(WideInteger(d, 64))), got["floor" if d > 0 else "ceiling"])
            for m, (q, r) in got.items():
                self.assertTrue(n == d * q + r and abs(r) < abs(d))
                self.assertEqual(q, ref.whole(Fraction(n, d), m))
        # L2 and F1: two paths agree, at the ends of i128, every direction, digits from -40 to 40
        rs = [Fraction(a, b) for a in EXTREMES for b in (1, 2, 3, 7, 10, MAX)]
        for _ in range(40):
            rs.append(Fraction(rng.randint(MIN, MAX), rng.randint(1, MAX) >> rng.randint(0, 126) or 1))
        for v in rs:
            r = Rational(v.numerator, v.denominator)
            for m in RR_WAYS:
                self.assertEqual(_rr_whole_of(r, m), int(WideRational.from_rational(r, 2).whole(m)))
            for d in range(-40, 41, 3):
                for m in RR_WAYS:
                    a = _rr_built(lambda: _rr_q(_rr_round_of(r, d, m)))
                    b2 = _rr_built(lambda: _rr_q(WideRational.from_rational(r, 2).round_to(d, m)))
                    b64 = _rr_built(lambda: _rr_q(WideRational.from_rational(r, 64).round_to(d, m)))
                    if a[0] == "value":
                        self.assertEqual(b2, a, (v, d, m))
                    if b64[0] == "value" and a[0] == "value":
                        self.assertEqual(a, b64)

    def test_unknown_and_missing_choices_are_refused_alike(self):
        x, n = WideRational(7, 2), WideInteger(7)
        calls = [lambda w: x.whole(w), lambda w: x.round_to(1, w), lambda w: n.div_rem_rounded(2, w),
                 lambda w: _rr_whole_of(Rational(7, 2), w), lambda w: _rr_round_of(Rational(7, 2), 1, w),
                 lambda w: _rr_check_whole(x, WideInteger(4), w), lambda w: _rr_check_rounded(x, 1, x, w),
                 lambda w: _rr_check_division(n, WideInteger(2), Division(WideInteger(3), WideInteger(1)), w)]
        for call in calls:
            for word in ("", "Floor", "nearest", "away", "nearest_even "):
                self.assertEqual(built(lambda: call(word)), ("OutsideDomain", "a rounding"), word)
            for word in (1, b"floor"):
                with self.assertRaises(TypeError):
                    call(word)
        # None is the default, nearest_even, where Python has one; the two divisions have none
        for call in calls[:2] + calls[3:7]:
            self.assertEqual(built(lambda: call(None)), built(lambda: call("nearest_even")))
        for call in (calls[2], calls[7]):
            with self.assertRaises(TypeError):
                call(None)
        # the defaults: nearest_even where Python has one, none for the two divisions
        self.assertEqual((int(x.whole()), _rr_q(x.round_to(0)), _rr_whole_of(Rational(5, 2)), _rr_q(_rr_round_of(Rational(5, 2), 0))),
                         (4, 4, 2, 2))
        self.assertTrue(_rr_check_whole(x, WideInteger(4)) and _rr_check_rounded(x, 0, WideRational(4)))
        with self.assertRaises(TypeError):
            n.div_rem_rounded(2)  # noqa
        with self.assertRaises(TypeError):
            _rr_check_division(n, WideInteger(2), Division(WideInteger(3), WideInteger(1)))  # noqa
        # digits: an int, not a bool
        for call in (lambda k: x.round_to(k), lambda k: _rr_round_of(Rational(7, 2), k), lambda k: round(Rational(7, 2), k),
                     lambda k: round(x, k)):
            for k in (True, False, 1.0, "1", Fraction(1)):
                self.assertEqual(built(lambda: call(k)), ("OutsideDomain", "an integer"), k)

    def test_pythons_protocols_are_the_definitions_and_fractions_at_every_size(self):
        rng = random.Random(1992)
        values = _rr_small(30) + [Fraction(a, b) for a in EXTREMES for b in (1, 2, 3, MAX)]
        values += [Fraction(2**100 + 1), Fraction(-(2**100) - 1), Fraction(2**200 + 1, 1), Fraction(2**53 + 1, 2)]
        values += [Fraction(_rr_seeded(rng, 64), abs(_rr_seeded(rng, 64)) or 1) for _ in range(60)]
        for v in values:
            xs = [WideRational(v.numerator, v.denominator, 64)]
            if abs(v.numerator) <= MAX and v.denominator <= MAX:
                xs.append(Rational(v.numerator, v.denominator))
            for x in xs:
                kind = type(x).__name__
                for name, f in (("floor", math.floor), ("ceil", math.ceil), ("trunc", math.trunc), ("int", int), ("round", round)):
                    got = f(x)
                    self.assertIs(type(got), int)
                    self.assertEqual(got, ref.protocol(name, v, kind=kind))
                    self.assertEqual(got, f(v))
                for n in (-3, -1, 0, 1, 2, 5):
                    want = _rr_said(lambda: ref.protocol("round", v, n, kind, 64))
                    got = built(lambda: round(x, n))
                    if got[0] == "value":
                        self.assertIs(type(got[1]), type(x))
                        got = ("value", _rr_q(got[1]))
                        self.assertEqual(got[1], round(v, n))
                    self.assertEqual(got, want, (v, n, kind))
        self.assertEqual(math.floor(Rational(2**100 + 1)), 2**100 + 1)
        self.assertEqual(math.ceil(Rational(-(2**100) - 1)), -(2**100) - 1)
        self.assertEqual(math.floor(WideRational(2**200 + 1, 1)), 2**200 + 1)
        for n in RR_I32 + (RR_I32[0] - 1, RR_I32[1] + 1, 2**200):
            for x, kind in ((Rational(1, 3), "Rational"), (WideRational(1, 3, 7), "WideRational")):
                self.assertEqual(built(lambda: round(x, n)), _rr_said(lambda: ref.protocol("round", Fraction(1, 3), n, kind, 7)), (n, kind))
        self.assertEqual(built(lambda: round(Rational(1, 3), 39)), ("Overflow", "rational rounding"))

    def test_floor_division_of_wide_integers_is_ints(self):
        rng = random.Random(7)
        nums = list(range(-13, 14)) + EXTREMES + [_rr_seeded(rng, 8) for _ in range(30)]
        for a in nums:
            for b in nums[::3]:
                x, y = WideInteger(a, 8), WideInteger(b, 8)
                if b == 0:
                    for call in (lambda: x // y, lambda: x % y, lambda: divmod(x, y), lambda: a // y, lambda: a % y,
                                 lambda: divmod(a, y), lambda: x // 0, lambda: x % 0, lambda: divmod(x, 0)):
                        self.assertEqual(built(call), ("OutsideDomain", "wide division"))
                    continue
                q, r = ref.floor_division(a, b)
                for got_q, got_r in ((x // y, x % y), (a // y, a % y), (x // b, x % b), divmod(x, y), divmod(a, y), divmod(x, b)):
                    self.assertIs(type(got_q), WideInteger)
                    self.assertEqual((int(got_q), int(got_r)), (q, r))
                    self.assertEqual((int(got_q), int(got_r)), divmod(a, b))
                d = divmod(x, y)
                self.assertIs(type(d), tuple)
                self.assertEqual(len(d), 2)
        # the smaller budget, and an int on the left read at the WideInteger's budget
        self.assertEqual((divmod(WideInteger(5, 3), WideInteger(2, 2))[0].budget, (WideInteger(5, 1) // WideInteger(2, 4)).budget), (2, 1))
        self.assertEqual(built(lambda: (2**64) // WideInteger(3, 1)), ("BudgetSpent", 1))
        self.assertEqual(built(lambda: divmod(2**64, WideInteger(3, 1))), ("BudgetSpent", 1))
        # a WideRational or a Rational has no //, % or divmod, a WideInteger on the right of it or a WideRational on its
        # left: a TypeError, missing and not wrong
        two = WideInteger(2)
        for half in (WideRational(7, 2), Rational(7, 2)):
            calls = [lambda: half // two, lambda: half % two, lambda: divmod(half, two)]
            if isinstance(half, WideRational):
                calls += [lambda: two // half, lambda: two % half, lambda: divmod(two, half)]
            for call in calls:
                with self.assertRaises(TypeError):
                    call()


class ForgedRoundedClaims(unittest.TestCase):
    def test_forged_whole_numbers_are_refused_where_the_reference_refuses_them(self):
        for v in _rr_small(20) + [Fraction(MAX, 2), Fraction(MIN, 3), Fraction(TOP, 2), Fraction(-TOP, 2)]:
            x = WideRational(v.numerator, v.denominator, 4096)
            for m in RR_WAYS:
                w = ref.whole(v, m)
                claims = {w, w + 1, w - 1, -w, w + 2, w - 2, ref.whole(v, "floor"), ref.whole(v, "ceiling")}
                for c in claims:
                    if abs(c) > TOP:
                        continue
                    self.assertEqual(_rr_check_whole(x, WideInteger(c, 4096), m), ref.check_whole(v, c, m), (v, m, c))
                    self.assertEqual(ref.check_whole(v, c, m), c == w)

    def test_forged_decimal_places_are_refused_where_the_reference_refuses_them(self):
        grid = [Fraction(p, q) for p in range(-30, 31, 3) for q in (1, 2, 3, 4, 8, 40)]
        for v in grid + [Fraction(MAX, 3), Fraction(MIN, 7)]:
            x = WideRational(v.numerator, v.denominator, 8)
            for d in (-2, -1, 0, 1, 2, 3):
                step = ref._step(d)
                for m in RR_WAYS:
                    a = ref.round_to(v, d, m, 8)
                    claims = {a, a + step, a - step, -a, a + step / 10, a - step / 10, ref.round_to(v, d + 1, m, 8),
                              ref.round_to(v, d - 1, m, 8), ref.round_to(v, d, "floor", 8), ref.round_to(v, d, "ceiling", 8)}
                    for c in claims:
                        got = _rr_check_rounded(x, d, WideRational(c.numerator, c.denominator, 8), m)
                        self.assertEqual(got, ref.check_rounded(v, d, c, m), (v, d, m, c))
                        self.assertEqual(got, c == a)

    def test_forged_quotients_are_refused_where_the_reference_refuses_them(self):
        cases = [(n, d) for n in range(-25, 26) for d in range(-7, 8) if d]
        cases += [(a, b) for a in (MIN, MAX, TOP, -TOP) for b in (2, -2, 3, -7, MAX) if b]
        for n, d in cases:
            for m in RR_WAYS:
                q, r = ref.div_rem_rounded(n, d, m)
                claims = {(q, r), (q + 1, r - d), (q - 1, r + d), (q, r + 1), (q, r - 1), (-q, r), (q, -r), (-q, -r)}
                claims |= {ref.div_rem_rounded(n, d, o) for o in RR_WAYS}
                claims |= {ref.euclidean_div_rem(n, d)}
                for s in (1, -1):  # a remainder of magnitude |d|, its quotient made to fit
                    rr = s * abs(d)
                    if (n - rr) % d == 0:
                        claims.add(((n - rr) // d, rr))
                for cq, cr in claims:
                    if abs(cq) > TOP or abs(cr) > TOP:
                        continue
                    got = _rr_check_division(WideInteger(n, 4096), WideInteger(d, 4096), Division(WideInteger(cq, 4096), WideInteger(cr, 4096)), m)
                    self.assertEqual(got, ref.check_division_rounded(n, d, cq, cr, m), (n, d, m, cq, cr))
                    self.assertEqual(got, (cq, cr) == (q, r))
        for m in RR_WAYS:
            self.assertEqual(built(lambda: _rr_check_division(WideInteger(5), WideInteger(0), Division(WideInteger(0), WideInteger(5)), m)),
                             ("OutsideDomain", "wide division"))


# ---- WIDE-ULPS: the doubles between two doubles, and a double's error against a value ----

from fastwsp.ground.wide import check_float_error, check_float_steps, float_error, float_steps  # noqa: E402

UNITS = ("exact", "claim_ulp", "value_ulp")
STEPS = [  # from, to, under "same", under "apart"
    (0.0, -0.0, 0, -1), (-0.0, 0.0, 0, 1), (0.0, 5e-324, 1, 1), (-5e-324, 5e-324, 2, 3),
    (1.0, 1.0000000000000002, 1, 1), (1.0, 2.0, 2**52, 2**52), (0.1, 0.2, 2**52, 2**52),
    (-1.0, 1.0, 9214364837600034816, 9214364837600034817), (TOP_DOUBLE, math.inf, 1, 1),
    (-math.inf, math.inf, 18437736874454810624, 18437736874454810625),
    (from_bits(0x0010000000000000), from_bits(0x000fffffffffffff), -1, -1),
    (from_bits(0x40fec3655a9483fb), from_bits(0x40fec3655a9483fd), 2, 2),
]


def _place(x, zeros):
    """A double's place by its definition: its bits with the sign bit cleared, negated below zero, -0.0 one below
    +0.0 under "apart"."""
    b = double_bits(x)
    m = b & ~(1 << 63)
    return m if b >> 63 == 0 else (-m if zeros == "same" else -m - 1)


def _unit(x):
    """The unit in the last place of the binade holding |x|, a Fraction: 2^max(t - 52, -1074) for 2^t <= |x| <
    2^(t+1), the exponent unbounded above, and 2^-1074 for 0; for a double it is math.ulp's."""
    x = abs(Fraction(x))
    if x == 0:
        return Fraction(1, 2**1074)
    t = x.numerator.bit_length() - x.denominator.bit_length()
    if x < Fraction(2) ** t:
        t -= 1
    return Fraction(2) ** max(t - 52, -1074)


def _error(v, c, unit):
    e = Fraction(c) - v
    return e if unit == "exact" else e / (_unit(c) if unit == "claim_ulp" else _unit(v))


class Ulps(unittest.TestCase):
    def test_the_steps_between_two_doubles_are_their_places_apart(self):
        for a, b, same, apart in STEPS:
            for zeros, want in (("same", same), ("apart", apart)):
                self.assertEqual(float_steps(a, b, zeros), want)
                self.assertEqual(float_steps(b, a, zeros), -want)
                self.assertEqual(want, _place(b, zeros) - _place(a, zeros))
                self.assertTrue(check_float_steps(a, b, want, zeros))
                for forged in (want + 1, want - 1, -want - 1):
                    self.assertFalse(check_float_steps(a, b, forged, zeros))
            self.assertEqual(float_steps(a, b), float_steps(a, b, None), same)
            self.assertTrue(check_float_steps(a, b, same))
        # Seeded doubles of every kind: the places, the laws, one step by math.nextafter, the checker.
        rng = random.Random(20270101)
        xs = [from_bits(rng.getrandbits(64)) for _ in range(3000)] + [0.0, -0.0, 5e-324, -5e-324, math.inf, -math.inf]
        xs = [x for x in xs if not math.isnan(x)]
        for a, b in zip(xs, xs[1:]):
            for zeros in ("same", "apart"):
                s = float_steps(a, b, zeros)
                self.assertEqual(s, _place(b, zeros) - _place(a, zeros))
                self.assertEqual(s > 0, a < b)
                self.assertTrue(check_float_steps(a, b, s, zeros))
                self.assertFalse(check_float_steps(a, b, s + 1, zeros))
                if a != math.inf:
                    up = math.nextafter(a, math.inf)
                    one = 2 if zeros == "apart" and double_bits(a) == double_bits(-0.0) else 1
                    self.assertEqual(float_steps(a, up, zeros), one, a)
        # A NaN at either end is refused by both; an end that is not a float, or a wrong word, is refused.
        for call in (lambda: float_steps(math.nan, 1.0), lambda: float_steps(1.0, -math.nan, "apart"),
                     lambda: check_float_steps(math.nan, 1.0, 0), lambda: check_float_steps(1.0, math.nan, 0, "apart")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual((e.exception.operation, e.exception.reason),
                             ("the doubles between", "NaN has no place among the doubles"))
        for call in (lambda: float_steps(1, 2.0), lambda: check_float_steps(1.0, Fraction(2), 0)):
            self.assertEqual(built(call), ("OutsideDomain", "a claimed float"))
        for call in (lambda: float_steps(1.0, 2.0, "both"), lambda: check_float_steps(1.0, 2.0, 0, "Same")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, "the zeros")
            self.assertIn('is not "same" or "apart"', e.exception.reason)
        with self.assertRaises(TypeError):
            float_steps(1.0, 2.0, 1)

    def test_the_error_of_a_double_is_its_exact_value_less_the_value_in_its_unit(self):
        example = Fraction(1252281126245216946637, 9938239455012149)
        rows = [  # value, claim, exact, claim_ulp, value_ulp
            (example, from_bits(0x40fec3655a9483fb), Fraction(1864503952677367, 682950615025504691802865664),
             Fraction(1864503952677367, 9938239455012149), Fraction(1864503952677367, 9938239455012149)),
            (example, from_bits(0x40fec3655a9483fd), Fraction(21740982862701665, 682950615025504691802865664),
             Fraction(21740982862701665, 9938239455012149), Fraction(21740982862701665, 9938239455012149)),
            (Fraction(1, 10), 0.1, Fraction(1, 180143985094819840), Fraction(2, 5), Fraction(2, 5)),
            (1 - Fraction(1, 2**53), 1.0, Fraction(1, 2**53), Fraction(1, 2), Fraction(1)),
            (1 - Fraction(1, 3 * 2**54), 1.0, Fraction(1, 54043195528445952), Fraction(1, 12), Fraction(1, 6)),
            (Fraction(1, 2**1075), 0.0, -Fraction(1, 2**1075), Fraction(-1, 2), Fraction(-1, 2)),
        ]
        for v, c, *wants in rows:
            for unit, want in zip(UNITS, wants):
                self.assertEqual(want, _error(v, c, unit))
                got = float_error(v, c, unit)
                self.assertIsInstance(got, WideRational)
                self.assertEqual(frac(got), want)
                self.assertEqual(frac(float_error(-v, -c, unit)), -want)
                self.assertTrue(check_float_error(v, c, want, unit))
                self.assertTrue(check_float_error(_w(v), c, got, unit))
                self.assertFalse(check_float_error(v, c, want + Fraction(1, 2**3000), unit))
            self.assertEqual(frac(float_error(v, c)), frac(float_error(v, c, None)), wants[0])
            self.assertTrue(check_float_error(v, c, wants[0]))
        # Every direction of small fractions and of the edges: the definition, within half a unit for the nearest
        # and below one for the others, each checked.
        values = _at_the_edges() + [Fraction(p, q) for p in range(-9, 10) for q in (1, 3, 7, 10)]
        for x in values:
            for rounding in ("nearest_even", "floor", "ceiling", "towards_zero", "away_from_zero", "nearest_away"):
                try:
                    c = _w(x).to_f64(rounding)
                except fastwsp.Overflow:
                    continue
                for unit in UNITS:
                    e = _error(x, c, unit)
                    self.assertEqual(frac(float_error(_w(x), c, unit)), e, (x, rounding, unit))
                    self.assertTrue(check_float_error(_w(x), c, e, unit))
                    if unit != "exact":
                        self.assertTrue(abs(e) <= Fraction(1, 2) if rounding.startswith("nearest") else abs(e) < 1)
        # The result is at the value's budget; a claim past it, a NaN or an infinite claim, and a wrong word, are
        # refused, and the checker answers at any budget.
        self.assertEqual(float_error(WideRational(1, 3, 17), 5e-324).budget, 17)
        self.assertEqual(built(lambda: float_error(WideRational(1, 3, 16), 5e-324, "claim_ulp")), ("BudgetSpent", 16))
        self.assertTrue(check_float_error(WideRational(1, 3, 16), 5e-324, float_error(WideRational(1, 3, 17), 5e-324)))
        for c in (math.nan, math.inf, -math.inf):
            for call in (lambda: float_error(1, c), lambda: check_float_error(1, c, 0, "value_ulp")):
                self.assertEqual(built(call), ("OutsideDomain", "an exact float"))
        for call in (lambda: float_error(1, 1.0, "ulp"), lambda: check_float_error(1, 1.0, 0, "Exact")):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, "an error unit")
            self.assertIn('is not "exact", "claim_ulp" or "value_ulp"', e.exception.reason)
        self.assertEqual(built(lambda: float_error(1, 1)), ("OutsideDomain", "a claimed float"))
        with self.assertRaises(fastwsp.InexactRefused):
            float_error(1.5, 1.5)


if __name__ == "__main__":
    unittest.main()
