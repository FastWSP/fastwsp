"""fastwsp.ground.num: a decimal as shown, read as every value that rounds to it (NUM-SHOWN), held against the worked
readings of its design to the byte and the digest, against Fraction and Python's own round on small values, at the
widest number of digits and one past it, and against forged ends and sides."""

import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.num import Rational, Shown, verify_reading

I128 = (1 << 127) - 1
SIDES = ("below", "at-or-above", "cannot-tell")


def side(lo, hi, q):
    return "below" if hi < q else "at-or-above" if lo >= q else "cannot-tell"


class Worked(unittest.TestCase):
    def test_a_half_shown_to_two_places(self):
        s = Shown.read("0.50")
        self.assertEqual((s.value, s.digits, s.lo, s.hi), (F(1, 2), 2, F(99, 200), F(101, 200)))
        self.assertEqual([s.against(q) for q in (F(1, 2), F(101, 200), F(51, 100), F(99, 200), F(49, 100))],
                         ["cannot-tell", "cannot-tell", "below", "at-or-above", "at-or-above"])
        self.assertEqual(s.text(), "num-shown\nvalue 1/2\ndigits 2\nlo 99/200\nhi 101/200\n")
        self.assertEqual(s.bytes(), s.text().encode())
        self.assertEqual(len(s.bytes()), 50)
        self.assertEqual(s.digest(), "7eaa6993f80ed1e801a41c305ed97d4ea00d82483aa4542bedf60d601ebdbb90")
        self.assertEqual(s.decimal(), "0.50")
        self.assertEqual(s, Shown(F(1, 2), 2))
        self.assertEqual(s.against(Rational(1, 2)), "cannot-tell")

    def test_the_other_worked_readings(self):
        s = Shown.read("0.5")
        self.assertEqual((s.lo, s.hi), (F(9, 20), F(11, 20)))
        self.assertEqual((s.against(F(27, 50)), Shown.read("0.50").against(F(27, 50))), ("cannot-tell", "below"))
        s = Shown.read("-0.0")
        self.assertEqual((s.value, s.digits, s.lo, s.hi, s.decimal()), (0, 1, F(-1, 20), F(1, 20), "0.0"))
        s = Shown.read("7")
        self.assertEqual((s.digits, s.lo, s.hi), (0, F(13, 2), F(15, 2)))
        self.assertEqual([s.against(q) for q in (F(13, 2), F(15, 2), 8, I128, -I128 - 1)],
                         ["at-or-above", "cannot-tell", "below", "below", "at-or-above"])
        s = Shown.read("0.2")
        self.assertEqual((s.lo, s.hi, s.against(F(1, 4))), (F(3, 20), F(1, 4), "cannot-tell"))
        s = Shown.read("-1.25")
        self.assertEqual((s.value, s.lo, s.hi), (F(-5, 4), F(-251, 200), F(-249, 200)))
        self.assertEqual(s.text(), "num-shown\nvalue -5/4\ndigits 2\nlo -251/200\nhi -249/200\n")
        self.assertEqual(s.digest(), "f7f0e7f2478e8eb07c31d0d9276e1bbf0dd20f86c19190c0ff2268bfeb00ce27")
        s = Shown.read("007.10")
        self.assertEqual((s.value, s.digits, s.lo, s.hi, s.decimal()), (F(71, 10), 2, F(1419, 200), F(1421, 200), "7.10"))

    def test_the_widest_readings(self):
        nines = "9" * 36
        lo, hi = F(10 ** 37 - 15, 10), F(10 ** 37 - 5, 10)
        self.assertEqual((Shown.read(nines).lo, Shown.read(nines).hi), (lo, hi))
        self.assertEqual((Shown.read("-" + nines).lo, Shown.read("-" + nines).hi), (-hi, -lo))
        self.assertEqual(Shown(10 ** 36 - 1, 0), Shown.read(nines))
        tiny = "0." + "0" * 34 + "1"
        s = Shown.read(tiny)
        self.assertEqual((s.value, s.lo, s.hi, s.against(0), s.decimal()),
                         (F(1, 10 ** 35), F(1, 2 * 10 ** 35), F(3, 2 * 10 ** 35), "at-or-above", tiny))
        self.assertEqual((Shown(F(1, 4), 2).lo, Shown(5, 0).hi), (F(49, 200), F(11, 2)))


class Refusals(unittest.TestCase):
    def refused(self, variant, call, *args):
        with self.assertRaises(variant) as caught:
            call(*args)
        return caught.exception

    def test_a_text_outside_the_grammar_then_one_too_long(self):
        bad = ["", "-", "1e3", "+1", ".5", "5.", "1/2", "1,5", " 1", "1 ", "--1", "0x10", "1.2.3", "\u0661", "1." + "9" * 40 + "x"]
        for t in bad:
            with self.subTest(text=t):
                e = self.refused(fastwsp.GrammarError, Shown.read, t)
                self.assertEqual(e.errors[0][0], 1)
                self.refused(fastwsp.GrammarError, verify_reading, t, 0, 0, 0, "below")
        for t in ["9" * 37, "0." + "0" * 36, str(I128), str(-I128 - 1)]:
            with self.subTest(text=t):
                e = self.refused(fastwsp.OutsideDomain, Shown.read, t)
                self.assertEqual(e.operation, "a shown number")
                self.refused(fastwsp.OutsideDomain, verify_reading, t, 0, 0, 0, "below")
        self.assertIn("37 digits", str(self.refused(fastwsp.OutsideDomain, Shown.read, "9" * 37)))

    def test_a_value_not_on_its_places_or_too_wide(self):
        for value, digits in [(F(1, 3), 2), (F(1, 4), 1), (10 ** 36, 0), (F(1, 10 ** 36), 36), (I128, 0),
                              (-I128 - 1, 0), (0, 36), (F(1, I128), 35)]:
            with self.subTest(value=value, digits=digits):
                self.refused(fastwsp.OutsideDomain, Shown, value, digits)
        self.refused(fastwsp.InexactRefused, Shown, 0.5, 1)
        self.refused(fastwsp.InexactRefused, Shown(1, 0).against, 0.5)
        self.refused(fastwsp.InexactRefused, verify_reading, "1", 0.5, F(1, 2), F(3, 2), "below")
        for digits, variant in [(1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
                                (2 ** 32, fastwsp.Overflow), (2 ** 64, fastwsp.Overflow)]:
            with self.subTest(digits=digits):
                self.refused(variant, Shown, 1, digits)

    def test_a_side_that_is_not_a_word_of_the_three(self):
        for word in ["above", "Below", "", "at_or_above"]:
            self.refused(fastwsp.OutsideDomain, verify_reading, "1", 0, F(1, 2), F(3, 2), word)

    def test_not_refusals(self):
        for t in ["000", "-0", "-0.000", "0." + "0" * 34 + "1", "9" * 36, "-" + "9" * 36]:
            self.assertEqual(Shown.read(Shown.read(t).decimal()), Shown.read(t))


class Laws(unittest.TestCase):
    def test_the_ends_hold_every_value_python_rounds_to_the_text(self):
        # S1 and S2, against Fraction and Python's own round, a tie going to the even neighbour.
        for d in (1, 2, 3, 4, 5, 8, 16, 40, 400, 2000):
            for p in range(-300, 301, 7):
                x = F(p, d)
                for k in range(3):
                    shown = round(x, k)
                    s = Shown(shown, k)
                    self.assertEqual((s.lo, s.hi), (shown - F(1, 2 * 10 ** k), shown + F(1, 2 * 10 ** k)))
                    self.assertTrue(s.lo <= x <= s.hi)
                    self.assertEqual(Shown.read(s.decimal()), s)
                    self.assertEqual(F(s.decimal()), shown)

    def test_the_side_and_its_certificate(self):
        # S3, S4 and S7, by the definition stated directly.
        qs = sorted({F(a, b) for a in range(-25, 26) for b in (1, 2, 4, 5, 8, 10, 20)})
        for text in ["0", "0.5", "-0.25", "1.0", "-2", "0.125", "-0.0"]:
            s = Shown.read(text)
            ranks = []
            for q in qs:
                want = side(s.lo, s.hi, q)
                self.assertEqual(s.against(q), want)
                self.assertEqual(verify_reading(text, q, s.lo, s.hi, want), [])
                for other in SIDES:
                    if other != want:
                        self.assertNotEqual(verify_reading(text, q, s.lo, s.hi, other), [])
                ranks.append({"at-or-above": 0, "cannot-tell": 1, "below": 2}[want])
            self.assertEqual(ranks, sorted(ranks))

    def test_a_zero_appended_narrows_the_ends(self):
        for t in ["0", "0.5", "-1.25", "7", "12.345"]:
            longer = t + "0" if "." in t else t + ".0"
            a, b = Shown.read(t), Shown.read(longer)
            self.assertEqual((b.value, b.digits), (a.value, a.digits + 1))
            self.assertTrue(a.lo < b.lo and b.hi < a.hi)


class Forged(unittest.TestCase):
    def test_each_end_and_the_side_forged(self):
        for text, q in [("0.50", F(1, 2)), ("-1.25", F(-5, 4)), ("7", 8), ("-0.0", 0), ("9" * 36, I128)]:
            s = Shown.read(text)
            true = s.against(q)
            self.assertEqual(verify_reading(text, q, s.lo, s.hi, true), [])
            tiny = F(1, 10 ** 30) if abs(s.lo) < 10 ** 6 else F(1, 2)
            for other in (s.lo + tiny, s.lo - tiny, I128, -I128 - 1, s.hi):
                self.assertNotEqual(verify_reading(text, q, other, s.hi, true), [], (text, other))
            for other in (s.hi + tiny, s.hi - tiny, I128, -I128 - 1, s.lo):
                self.assertNotEqual(verify_reading(text, q, s.lo, other, true), [], (text, other))
            for other in SIDES:
                if other != true:
                    self.assertNotEqual(verify_reading(text, q, s.lo, s.hi, other), [])


if __name__ == "__main__":
    unittest.main()
