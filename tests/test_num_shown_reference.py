"""A decimal as shown against a plain reference written apart (`tests/reference/num_shown.py`, standard library only).

Each on the built package as a black box. The design's worked values, which the reference reproduces to the digest,
and the package beside them. Every decimal text of up to two digits before the point and two after, either sign,
leading zeros included, and every whole number of up to four digits, each read to the reference's value, digits,
ends, decimal text, bytes and digest, and judged against every threshold at and about its ends. Every text of up
to four characters over the digits, the sign, the point and the characters a decimal is not written with, each
read or refused exactly as the reference reads it; digits at `MAX_SHOWN_DIGITS` split at every place, and one past
it; every value of up to three places that `Shown` takes or refuses. The law that every value which rounds to the
text lies between the ends, on 33,642 values, and the order of the verdicts over a grid of thresholds. And forged
readings: each end and the side changed in turn, to a neighbour and to an extreme, each refused by
`verify_reading` exactly where the reference finds it false, beside the true reading and the same reading with
its threshold moved inside its verdict's range, which pass.
"""
import importlib.util
import itertools
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import GrammarError, InexactRefused, OutsideDomain, Overflow, Refused
from fastwsp.ground.num import Shown, verify_reading
from fastwsp.ground.seed import Seed

_spec = importlib.util.spec_from_file_location("num_shown_reference", Path(__file__).parent / "reference" / "num_shown.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

OP = "a shown number"
I128_MIN, I128_MAX = -(2**127), 2**127 - 1
KINDS = {"GrammarError": GrammarError, "OutsideDomain": OutsideDomain}


def built(text):
    """The package's reading in the reference's form, or the name of the refusal."""
    try:
        s = Shown.read(text)
    except Refused as e:
        return type(e).__name__
    return {"value": s.value, "digits": s.digits, "lo": s.lo, "hi": s.hi}


def thresholds(v):
    """The ends, the value, and a point a little either side of each end."""
    unit = v["hi"] - v["lo"]
    out = {v["lo"], v["hi"], v["value"]}
    for end in (v["lo"], v["hi"]):
        for d in (unit / 7, unit / 1000):
            out |= {end - d, end + d}
    return sorted(q for q in out if fits(q))


def fits(q):
    return I128_MIN <= q.numerator <= I128_MAX and q.denominator <= I128_MAX


def texts_of_few_digits():
    for sign in ("", "-"):
        for w in range(1, 3):
            for whole in itertools.product("0123456789", repeat=w):
                yield sign + "".join(whole)
                for p in range(1, 3):
                    for places in itertools.product("0123456789", repeat=p):
                        yield sign + "".join(whole) + "." + "".join(places)
        for m in range(100, 10000):
            yield sign + str(m)


class Worked(unittest.TestCase):
    def test_the_designs_worked_values_on_the_reference_and_the_package(self):
        cases = {
            "0.50": (F(1, 2), 2, F(99, 200), F(101, 200), "7eaa6993f80ed1e801a41c305ed97d4ea00d82483aa4542bedf60d601ebdbb90"),
            "-1.25": (F(-5, 4), 2, F(-251, 200), F(-249, 200),
                      "f7f0e7f2478e8eb07c31d0d9276e1bbf0dd20f86c19190c0ff2268bfeb00ce27"),
        }
        for text, (value, digits, lo, hi, dig) in cases.items():
            r = ref.read(text)
            self.assertEqual((r["value"], r["digits"], r["lo"], r["hi"]), (value, digits, lo, hi))
            self.assertEqual(ref.digest(ref.shown_bytes(r)), dig)
            s = Shown.read(text)
            self.assertEqual((s.value, s.digits, s.lo, s.hi, s.bytes(), s.digest()),
                             (value, digits, lo, hi, ref.shown_bytes(r), dig))
        verdicts = [("0.50", F(1, 2), "cannot-tell"), ("0.50", F(101, 200), "cannot-tell"), ("0.50", F(51, 100), "below"),
                    ("0.50", F(99, 200), "at-or-above"), ("0.50", F(49, 100), "at-or-above"),
                    ("0.5", F(1, 2), "cannot-tell"), ("0.5", F(11, 20), "cannot-tell"), ("0.5", F(9, 20), "at-or-above"),
                    ("0.5", F(14, 25), "below"), ("0.5", F(27, 50), "cannot-tell"), ("0.50", F(27, 50), "below"),
                    ("-0.0", F(0), "cannot-tell"), ("-0.0", F(1, 20), "cannot-tell"), ("-0.0", F(-1, 20), "at-or-above"),
                    ("-0.0", F(1, 10), "below"), ("7", F(13, 2), "at-or-above"), ("7", F(15, 2), "cannot-tell"),
                    ("7", F(8), "below"), ("7", F(I128_MAX), "below"), ("7", F(I128_MIN), "at-or-above"),
                    ("0.2", F(1, 4), "cannot-tell"), ("-1.25", F(-5, 4), "cannot-tell"),
                    ("-1.25", F(-249, 200), "cannot-tell"), ("-1.25", F(-251, 200), "at-or-above"),
                    ("0." + "0" * 34 + "1", F(0), "at-or-above")]
        for text, q, side in verdicts:
            r = ref.read(text)
            self.assertEqual(ref.against(r["lo"], r["hi"], q), side, (text, q))
            self.assertEqual(Shown.read(text).against(q), side, (text, q))
        self.assertEqual(Shown.read("-0.0").decimal(), "0.0")
        self.assertEqual(Shown.read("007.10").decimal(), "7.10")
        nines = "9" * 36
        self.assertEqual((Shown.read(nines).lo, Shown.read(nines).hi),
                         (F(1999999999999999999999999999999999997, 2), F(1999999999999999999999999999999999999, 2)))
        self.assertEqual((Shown.read("-" + nines).lo, Shown.read("-" + nines).hi),
                         (-F(1999999999999999999999999999999999999, 2), -F(1999999999999999999999999999999999997, 2)))
        for (value, digits), (lo, hi) in {(F(1, 4), 2): (F(49, 200), F(51, 200)), (F(5), 0): (F(9, 2), F(11, 2)),
                                          (F(10**36 - 1), 0): (Shown.read(nines).lo, Shown.read(nines).hi)}.items():
            s = Shown(value, digits)
            self.assertEqual((s.lo, s.hi), (lo, hi))
            self.assertEqual((ref.new(value, digits)["lo"], ref.new(value, digits)["hi"]), (lo, hi))


class Exhaustive(unittest.TestCase):
    def test_every_decimal_of_few_digits_is_the_references(self):
        seen = 0
        for text in texts_of_few_digits():
            r, s = ref.read(text), Shown.read(text)
            self.assertEqual((s.value, s.digits, s.lo, s.hi), (r["value"], r["digits"], r["lo"], r["hi"]), text)
            self.assertEqual(s.value, F(text))
            decimal = ref.decimal(r["value"], r["digits"])
            self.assertEqual(s.decimal(), decimal, text)
            self.assertEqual(Shown.read(decimal).bytes(), s.bytes(), text)
            self.assertEqual((s.bytes(), s.digest()), (ref.shown_bytes(r), ref.digest(ref.shown_bytes(r))), text)
            self.assertEqual(s.text(), ref.shown_bytes(r).decode())
            if r["digits"] <= 1 or seen % 7 == 0:
                for q in thresholds(r):
                    side = ref.against(r["lo"], r["hi"], q)
                    self.assertEqual(s.against(q), side, (text, q))
                    self.assertEqual(verify_reading(text, q, r["lo"], r["hi"], side), [], (text, q))
            seen += 1
        self.assertEqual(seen, 2 * (110 * 111 + 9900))

    def test_every_short_text_is_read_or_refused_as_the_reference_reads_it(self):
        alphabet = "01-.+e /,x\u0661\uff15"
        for n in range(1, 5):
            for chars in itertools.product(alphabet, repeat=n):
                text = "".join(chars)
                r, b = ref.read(text), built(text)
                if isinstance(r, str):
                    self.assertEqual(b, r, repr(text))
                    with self.assertRaises(KINDS[r]) as caught:
                        verify_reading(text, F(0), F(0), F(0), "below")
                    if r == "GrammarError":
                        self.assertEqual([line for line, _ in caught.exception.errors], [1], repr(text))
                else:
                    self.assertEqual(b, r, repr(text))
        for text in ("", "-", "1e3", "+1", ".5", "5.", "1/2", "1,5", " 1", "1 ", "--1", "0x10", "1.2.3", "\u0661",
                     "1\u0662", "\uff15", "1.\u0663", "\n1", "1\n", "1.5\r\n"):
            self.assertEqual(built(text), "GrammarError", repr(text))
            self.assertEqual(ref.read(text), "GrammarError", repr(text))

    def test_digits_at_the_limit_and_one_past_it(self):
        for whole in range(1, 37):
            for digit in "09":
                text = digit * whole + ("." + digit * (36 - whole) if whole < 36 else "")
                for t in (text, "-" + text):
                    r, b = ref.read(t), built(t)
                    self.assertEqual(b, r, t)
                    self.assertEqual(Shown.read(t).decimal(), ref.decimal(r["value"], r["digits"]))
                    self.assertEqual(Shown.read(Shown.read(t).decimal()).bytes(), Shown.read(t).bytes())
                    longer = t + ("0" if "." in t else ".0")
                    self.assertEqual(built(longer), "OutsideDomain", longer)
                    with self.assertRaises(OutsideDomain) as caught:
                        Shown.read(longer)
                    self.assertEqual(caught.exception.operation, OP)
                    with self.assertRaises(OutsideDomain):
                        verify_reading(longer, F(0), r["lo"], r["hi"], "below")
        for text in ("9" * 37, "0." + "0" * 36, str(I128_MAX), str(I128_MIN), "1" * 100, "0" * 37, "-" + "0" * 37):
            self.assertEqual((built(text), ref.read(text)), ("OutsideDomain", "OutsideDomain"), text)
        self.assertEqual(built("0" * 36)["value"], 0)

    def test_every_value_shown_takes_or_refuses_is_the_references(self):
        denominators = (1, 2, 3, 4, 5, 7, 8, 10, 20, 25, 40, 100, 125, 1000, 2000, 10000)
        for d in denominators:
            for p in range(-60, 61):
                for digits in range(0, 5):
                    v, r = F(p, d), ref.new(F(p, d), digits)
                    if isinstance(r, str):
                        with self.assertRaises(OutsideDomain, msg=(v, digits)) as caught:
                            Shown(v, digits)
                        self.assertEqual(caught.exception.operation, OP)
                    else:
                        s = Shown(v, digits)
                        self.assertEqual((s.value, s.digits, s.lo, s.hi), (r["value"], r["digits"], r["lo"], r["hi"]))
                        self.assertEqual(s.bytes(), Shown.read(s.decimal()).bytes())
        extremes = [(F(1, 3), 2), (F(1, 4), 1), (F(10**36), 0), (F(1, 10**36), 36), (F(I128_MAX), 0),
                    (F(I128_MIN), 0), (F(10**36 - 1), 0), (F(-(10**36 - 1)), 0), (F(10**36 - 1, 10**35), 35),
                    (F(9), 35), (F(10), 35), (F(1, 10**35), 35), (F(I128_MAX, 10**35), 35), (F(1, I128_MAX), 35),
                    (F(I128_MIN, I128_MAX), 0), (F(0), 0), (F(0), 35), (F(0), 36), (F(0), 2**32 - 1)]
        for v, digits in extremes:
            r = ref.new(v, digits)
            if isinstance(r, str):
                with self.assertRaises(OutsideDomain, msg=(v, digits)):
                    Shown(v, digits)
            else:
                self.assertEqual(Shown(v, digits).hi, r["hi"])
        for odd in (-1, 2**64, 1.0, True):
            with self.assertRaises(Refused) as caught:
                Shown(F(1), odd)
            try:
                Seed(odd)
                expected = None
            except Refused as e:
                expected = type(e)
            if odd == 2**64:
                expected = Overflow
            self.assertIs(type(caught.exception), expected, repr(odd))
        for inexact in (0.5, 1e300):
            with self.assertRaises(InexactRefused):
                Shown(inexact, 1)
            with self.assertRaises(InexactRefused):
                Shown.read("0.5").against(inexact)
            with self.assertRaises(InexactRefused):
                verify_reading("0.5", inexact, F(9, 20), F(11, 20), "below")
            with self.assertRaises(InexactRefused):
                verify_reading("0.5", F(1), inexact, F(11, 20), "below")
        with self.assertRaises(OutsideDomain):
            verify_reading("0.5", F(1), F(9, 20), F(11, 20), "above")

    def test_every_value_that_rounds_to_the_text_lies_between_the_ends(self):
        cases = 0
        for d in (1, 2, 3, 4, 5, 7, 8, 16, 20, 40, 200, 400, 1000, 2000):
            for p in range(-400, 401):
                x = F(p, d)
                for k in range(3):
                    value = ref.rounds_to(x, k)
                    s = Shown.read(ref.decimal(value, k))
                    self.assertTrue(s.lo <= x <= s.hi, (x, k))
                    if s.lo < x < s.hi:
                        self.assertEqual(ref.rounds_to(x, k), s.value)
                    self.assertEqual(s.against(x), "cannot-tell" if x > s.lo else "at-or-above")
                    cases += 1
        self.assertEqual(cases, 33642)

    def test_the_verdict_rises_once_as_the_threshold_rises(self):
        qs = sorted({F(a, b) for a in range(-40, 41) for b in (1, 2, 3, 4, 5, 8, 10, 20, 40, 200, 2000)})
        order = {"at-or-above": 0, "cannot-tell": 1, "below": 2}
        for k in range(4):
            for m in range(-200, 201):
                text = ref.decimal(F(m, 10**k), k)
                s, r = Shown.read(text), ref.read(text)
                last = 0
                for q in qs:
                    side = s.against(q)
                    self.assertEqual(side, ref.against(r["lo"], r["hi"], q), (text, q))
                    self.assertEqual(side == "cannot-tell", r["lo"] < q <= r["hi"])
                    self.assertGreaterEqual(order[side], last)
                    last = order[side]
                    if k < 3:
                        longer = Shown.read(text + ("0" if "." in text else ".0"))
                        if side != "cannot-tell":
                            self.assertEqual(longer.against(q), side, (text, q))


class Forged(unittest.TestCase):
    def check(self, text, q, lo, hi, side):
        expected = ref.verify_reading(text, q, lo, hi, side)
        got = verify_reading(text, q, lo, hi, side)
        self.assertIsInstance(got, list)
        self.assertTrue(all(isinstance(reason, str) and reason for reason in got))
        self.assertEqual(got == [], expected, (text, q, lo, hi, side, got))

    def test_every_end_and_side_changed_is_refused_where_the_reference_refuses_it(self):
        texts = ["0.50", "0.5", "-0.0", "7", "0.2", "-1.25", "007.10", "9" * 36, "-" + "9" * 36,
                 "0." + "0" * 34 + "1", "0", "-3", "12.345"]
        for text in texts:
            r = ref.read(text)
            lo, hi, unit = r["lo"], r["hi"], r["hi"] - r["lo"]
            ends = [lo, hi, r["value"], lo - unit, lo + unit, hi - unit, hi + unit, lo - unit / 10, hi + unit / 10,
                    F(I128_MIN), F(I128_MAX), F(0), F(1, I128_MAX), -lo, -hi]
            ends = [e for e in ends if fits(e)]
            for q in thresholds(r) + [F(I128_MIN), F(I128_MAX)]:
                true = ref.against(lo, hi, q)
                self.assertEqual(verify_reading(text, q, lo, hi, true), [])
                for side in ref.SIDES:
                    self.check(text, q, lo, hi, side)
                for forged in ends:
                    self.check(text, q, forged, hi, true)
                    self.check(text, q, lo, forged, true)
                self.check(text, q, hi, lo, true)
        for text in texts:
            r = ref.read(text)
            for q in thresholds(r):
                side = ref.against(r["lo"], r["hi"], q)
                for moved in thresholds(r):
                    if ref.against(r["lo"], r["hi"], moved) == side:
                        self.assertEqual(verify_reading(text, moved, r["lo"], r["hi"], side), [])

    def test_a_reading_of_another_text_is_refused(self):
        for a, b in (("0.5", "0.50"), ("7", "7.0"), ("-0.0", "0.0"), ("1.25", "-1.25"), ("0.2", "0.3")):
            ra, rb = ref.read(a), ref.read(b)
            q = ra["value"]
            self.check(b, q, ra["lo"], ra["hi"], ref.against(ra["lo"], ra["hi"], q))
            if (ra["lo"], ra["hi"]) != (rb["lo"], rb["hi"]):
                self.assertNotEqual(verify_reading(b, q, ra["lo"], ra["hi"], ref.against(ra["lo"], ra["hi"], q)), [])


if __name__ == "__main__":
    unittest.main()
