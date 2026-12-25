"""The association ratio against a plain reference written apart (`tests/reference/tally_association.py`, standard
library only).

Four kinds of test, each on the built package as a black box. The source's worked values and the design's, which
the reference reproduces to the unit and to the digest, and the package beside it. Every sequence of marks over two
words and a cut up to seven marks at every reach up to 4, every five numbers the constructor takes with up to twelve
tokens and a reach up to 3, and every ordered pair of those with up to six tokens, each held to the reference: the
counts, the domain and its refusals, the ratio, the threshold at every whole number of bits from -8 to 8, both
enclosures to the unit, whether they hold the value (decided by the reference's own ladder of powers of two, not by
the package's logarithm), the order, the bytes, the digest and the reading back. The extremes: counts at 0, 1,
2^64 - 1 and past it, the reach at its limits and past them, the bits at both ends of a 32-bit signed number and past
them. And forged values: every byte of two canonical forms changed, dropped or doubled, each read exactly where the
reference reads it; every count of a true association changed in turn, each answered by `check_association` exactly
as the reference counts the marks; and ends moved, exchanged, split below a unit, taken from the other form or far
past 128 bits, each refused by `check_enclosure` wherever they do not hold the value, beside the true ends and
widened ones, which pass.
"""
import importlib.util
import itertools
import random
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.ground.lex import pair_likelihood
from fastwsp.ground.num import log2_fixed
from fastwsp.ground.tally import Association, PairFold, check_association, check_enclosure, order

_spec = importlib.util.spec_from_file_location(
    "tally_association_reference", Path(__file__).parent / "reference" / "tally_association.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

OP = "the association"
UNIT = ref.UNIT
M = 2**64 - 1
I32_MIN, I32_MAX = -(2**31), 2**31 - 1
I128_MIN, I128_MAX = -(2**127), 2**127 - 1
SENTENCE = "Library workers were prohibited from saving books from this heap of ruins".split()
BUDGET = 1 << 20

_LOG2 = {}


def log2(m, places):
    """The fixed-point logarithm of the library, which defines the method's ends; kept apart from the reference."""
    key = (m, places)
    if key not in _LOG2:
        _LOG2[key] = log2_fixed(m, places)
    return _LOG2[key]


def five(a):
    return a.pair(), a.first(), a.second(), a.tokens(), a.reach()


def units(ends):
    """Two ends handed out as fractions, in whole units of 2^-48 (refused if either is not a whole number of them)."""
    out = []
    for end in ends:
        q = F(end.numerator, end.denominator) * UNIT
        assert q.denominator == 1, end
        out.append(q.numerator)
    return tuple(out)


def fraction(n):
    return F(n, UNIT)


def fold_with_cuts(marks, reach, cutting=None):
    f = PairFold(reach, BUDGET)
    run = []
    for m in marks:
        if m is None:
            push(f, run, cutting)
            run = []
            f.cut()
        else:
            run.append(m)
    push(f, run, cutting)
    return f


def push(f, run, cutting):
    if cutting is None:
        f.push(run)
    else:
        for i in range(0, len(run), cutting):
            f.push(run[i:i + cutting])


class Worked(unittest.TestCase):
    """The source's figures and the design's vectors, by the reference and by the package."""

    def test_the_sentence_and_its_window(self):
        # Church & Hanks 1990, p. 24: f(prohibited) = 1, f(from) = 2, f(prohibited, from) = 2 in a window of five
        # words; a window of w words is a reach of w - 1.
        self.assertEqual(ref.counts(SENTENCE, 4, "prohibited", "from"), (2, 1, 2, 12))
        self.assertEqual(ref.counts(SENTENCE, 3, "prohibited", "from"), (1, 1, 2, 12))
        for reach, want in ((4, (2, 1, 2, 12, 4)), (3, (1, 1, 2, 12, 3))):
            a = Association.of(fold_with_cuts(SENTENCE, reach), "prohibited", "from")
            self.assertEqual(five(a), want)
            self.assertEqual(a, Association(*want))
            self.assertTrue(check_association(SENTENCE, "prohibited", "from", a))
        v = (2, 1, 2, 12, 4)
        a = Association(*v)
        self.assertEqual(F(*_nd(a.ratio())), 12)
        self.assertTrue(a.exceeds(3))
        self.assertFalse(a.exceeds(4))
        self.assertEqual(ref.enclosure(log2, v, False), (1009077236399061, 1009077236399065))
        self.assertEqual(ref.enclosure(log2, v, True), (446127282977749, 446127282977753))
        self.assertEqual(units(a.information()), (1009077236399061, 1009077236399065))
        self.assertEqual(units(a.adjusted()), (446127282977749, 446127282977753))
        want = b"record 17\ntally-association\nreach 1\n4\npair 1\n2\nfirst 1\n1\nsecond 1\n2\ntokens 2\n12\n"
        self.assertEqual(ref.encode(v), want)
        self.assertEqual(a.bytes(), want)
        self.assertEqual(a.digest(), "1caedc450f96e8242a8f4535afb04538a31f272d8f901e88ae2ec6ddb7c7955e")
        self.assertEqual(ref.digest(v), a.digest())

    def test_table_4_and_the_threshold_of_six_bits(self):
        # p. 25, N = 44,344,077, f(set) = 13,046. The row "set up" prints 7.3 where its counts give 7.157.
        rows = [(64601, 2713, 2014607218940403, 2014607218940419, 7.157323),
                (20693, 463, 1758917807693099, 1758917807693115, 6.248931),
                (47956, 301, 1242744148951105, 1242744148951121, 4.415114),
                (258170, 162, 307597636773270, 307597636773286, 1.092806),
                (739932, 795, 525991177703575, 525991177703591, 1.868696),
                (82319, 16, -168327571934397, -168327571934385, -0.598020)]
        for second, pair, low, high, value in rows:
            v = (pair, 13046, second, 44344077, 1)
            a = Association(*v)
            self.assertEqual(ref.enclosure(log2, v, False), (low, high))
            self.assertEqual(units(a.information()), (low, high))
            self.assertTrue(ref.holds(v, False, low, high))
            self.assertLess(abs((low + high) / 2 / UNIT - value), 1e-6)
        a = Association(463, 13046, 20693, 44344077, 1)
        self.assertEqual(len(a.bytes()), 96)
        self.assertEqual(a.digest(), "a791ad94e0c1e36cf45b5a7bd614bdbff9c69c413b4676d15a1827445afe7893")
        self.assertTrue(a.exceeds(6))
        self.assertFalse(a.exceeds(7))
        self.assertEqual(F(*_nd(a.ratio())), F(20531307651, 269960878))

    def test_section_7_and_tables_3_and_7(self):
        for v, r, low, high in (((7, 84, 481, 4112943, 1), F(1370981, 1924), 2667505720907643, 2667505720907651),
                                ((29, 660, 195, 4112943, 1), F(39758449, 42900), 2774236543007371,
                                 2774236543007387)):
            a = Association(*v)
            self.assertEqual(F(*_nd(a.ratio())), r)
            self.assertEqual(units(a.information()), (low, high))
            self.assertEqual(ref.enclosure(log2, v, False), (low, high))
        n = 15_000_000
        table3 = [(12, 111, 621, 11.3), (8, 1105, 44, 11.3), (30, 1105, 241, 10.7), (8, 1105, 154, 9.4),
                  (6, 275, 621, 9.0), (11, 1105, 317, 8.9), (25, 621, 1407, 8.7), (6, 621, 350, 8.7),
                  (19, 1105, 676, 8.6), (6, 241, 1105, 8.4)]
        below = [(6, 621, 73785, 0.96), (41, 284690, 1105, 0.95), (12, 84716, 1105, 0.93)]
        table7 = [(6, 170, 9.5), (6, 180, 9.4), (37, 1697, 8.8), (6, 301, 8.7), (7, 447, 8.3), (20, 2001, 7.7),
                  (64, 6776, 7.6), (36, 4875, 7.2), (8, 1668, 6.6), (7, 1719, 6.4), (6, 1481, 6.4), (9, 2590, 6.2),
                  (6, 2311, 5.7), (6, 2387, 5.7), (7, 3141, 5.5), (24, 10880, 5.5), (39, 20846, 5.3),
                  (8, 4398, 5.2), (6, 3513, 5.1), (7, 4590, 5.0), (7, 5798, 4.6), (7, 6028, 4.6), (15, 13010, 4.6),
                  (8, 7434, 4.5), (15, 14296, 4.4), (64, 61262, 4.4), (23, 23258, 4.3), (25, 27367, 4.2),
                  (8, 9249, 4.1), (6, 7114, 4.1)]
        rows = [(c, a, b, p, True) for c, a, b, p in table3] + [(c, a, b, p, False) for c, a, b, p in below]
        rows += [(c, 724, b, p, True) for c, b, p in table7]
        for c, a, b, printed, interesting in rows:
            v = (c, a, b, n, 1)
            assoc = Association(*v)
            low, high = units(assoc.information())
            self.assertEqual((low, high), ref.enclosure(log2, v, False))
            self.assertTrue(ref.holds(v, False, low, high))
            self.assertLess(abs(low / UNIT - printed), 0.1)
            self.assertLess(abs(high / UNIT - printed), 0.1)
            self.assertEqual(assoc.exceeds(3), interesting)
        # The window's shift, "from 0.96 down to - 1.04", at reach 4.
        v = (6, 621, 73785, n, 4)
        low, high = units(Association(*v).adjusted())
        self.assertEqual((low, high), (-288812389813786, -288812389813774))
        self.assertLess(abs(low / UNIT + 1.04), 0.1)
        info = ref.enclosure(log2, v, False)
        self.assertTrue(ref.holds(v, True, info[0] - 2 * UNIT - 20, info[1] - 2 * UNIT + 20))

    def test_powers_of_two_extremes_and_the_spare_unit(self):
        for v, point in (((1, 2, 2, 8, 1), 1), ((1, 2, 4, 8, 1), 0), ((1, 4, 4, 8, 1), -1), ((M, M, M, M, 1), 0)):
            self.assertEqual(units(Association(*v).information()), (point * UNIT, point * UNIT))
            self.assertEqual(ref.enclosure(log2, v, False), (point * UNIT, point * UNIT))
        for v, adjusted, low, high in (((1, 1, 1, M, 1), False, 18014398509481982, 18014398509481986),
                                       ((1, M, M, M, 1), False, -18014398509481986, -18014398509481982),
                                       ((1, M, M, M, 1024), True, -20829148276588546, -20829148276588542),
                                       ((M, 2**63, 2**63, M, 1024), True, -2251799813685252, -2251799813685244),
                                       ((1, 1, 1, 12146769, 1), False, 6624251601652713, 6624251601652717)):
            a = Association(*v)
            got = units(a.adjusted() if adjusted else a.information())
            self.assertEqual(got, (low, high))
            self.assertEqual(ref.enclosure(log2, v, adjusted), got)
            self.assertTrue(ref.holds(v, adjusted, low, high))
            self.assertTrue(check_enclosure(a, adjusted, fraction(low), fraction(high)))
        # The spare unit: the library's logarithm is one below the floor here, and the ends still hold the value.
        self.assertEqual(log2_fixed(12146769, 48), 6624251601652714)
        self.assertEqual(ref.floor_units(F(12146769)), 6624251601652715)
        a = Association(1, 1, 1, 12146769, 1)
        self.assertEqual((len(a.bytes()), a.digest()),
                         (86, "a78f1b8b9d52e1469c3b2fbd700a6bdc3df375478679c8840ea384d6eb518b06"))
        big = Association(M, M, M, M, 1024)
        self.assertEqual((len(big.bytes()), big.digest()),
                         (162, "5fc5568295cfea3ab41bdea97c54b5a06a89513043f7034577cd73384566bac3"))
        self.assertEqual(ref.digest((M, M, M, M, 1024)), big.digest())

    def test_what_the_reduction_and_the_order_are(self):
        # At a power of two the reduced numbers are powers of two, not all 1: 1·8 over 2·2 is 1·2 over 1·1.
        self.assertEqual(ref.reduce((1, 2, 2, 8, 1), False), ([1, 2], [1, 1]))
        self.assertEqual(units(Association(1, 2, 2, 8, 1).information()), (UNIT, UNIT))
        # The order is that of the ratios over their reaches, not of the ratios: 12 / 4 is below 8 / 1.
        v, w = (2, 1, 2, 12, 4), (1, 1, 1, 8, 1)
        self.assertGreater(ref.ratio(v), ref.ratio(w))
        self.assertEqual(ref.order(v, w), -1)
        self.assertEqual(order(Association(*v), Association(*w)), -1)

    def test_the_order_where_the_enclosures_cannot_tell(self):
        l, m = (2**50 - 1, 2**50, 2**50, 2**62, 1), (2**50 - 2, 2**50, 2**50, 2**62, 1)
        self.assertEqual(units(Association(*l).information()), (3377699720527870, 3377699720527874))
        self.assertEqual(units(Association(*m).information()), (3377699720527870, 3377699720527874))
        self.assertEqual(ref.order(l, m), 1)
        self.assertEqual(order(Association(*l), Association(*m)), 1)
        self.assertEqual(order(Association(*m), Association(*l)), -1)

    def test_dunning_table_2_through_the_likelihood(self):
        rows = [(270.72, 110, 2552, 221), (263.90, 29, 42, 152), (256.84, 31, 54, 170), (167.23, 10, 10, 13),
                (157.21, 76, 180, 2552)]
        for printed, c, a, b in rows:
            got = Association(c, a, b, 31777, 1).likelihood()
            self.assertEqual(got, pair_likelihood(c, a, b, 31777))
            low, high = got.ratio.lo, got.ratio.hi
            self.assertLessEqual(low - 0.005, printed)
            self.assertLessEqual(printed, high + 0.005)


def _nd(x):
    return x.numerator, x.denominator


class Marks(unittest.TestCase):
    """Every sequence of marks over {a, b, cut} up to seven marks, at every reach up to 4, each ordered pair."""

    def test_every_small_sequence(self):
        cases = taken = refused = zero = 0
        seen = set()
        for length in range(8):
            for marks in itertools.product(("a", "b", None), repeat=length):
                marks = list(marks)
                for reach in range(1, 5):
                    f = fold_with_cuts(marks, reach)
                    g = fold_with_cuts(marks, reach, cutting=1)
                    for x, y in itertools.product("ab", repeat=2):
                        cases += 1
                        want = ref.counts(marks, reach, x, y)
                        if want is None:
                            refused += 1
                            with self.assertRaises(OutsideDomain) as caught:
                                Association.of(f, x, y)
                            self.assertEqual(caught.exception.operation, OP)
                            self.assertFalse(check_association(marks, x, y, Association(1, 1, 1, 1, reach)))
                            continue
                        taken += 1
                        v = want + (reach,)
                        zero += v[0] == 0
                        seen.add(v)
                        a = Association.of(f, x, y)
                        self.assertEqual(five(a), v, (marks, reach, x, y))
                        self.assertEqual(a, Association(*v))
                        self.assertEqual(Association.of(g, x, y), a)
                        self.assertTrue(check_association(marks, x, y, a))
                        other = "b" if x == "a" else "a"
                        if other not in marks:
                            self.assertFalse(check_association(marks, other, y, a))
                            self.assertFalse(check_association(marks, x, "z", a))
                        for i in range(5):
                            for delta in (-1, 1):
                                forged = list(v)
                                forged[i] += delta
                                if forged[i] < 0 or ref.refusal(*forged) is not None:
                                    with self.assertRaises(OutsideDomain):
                                        Association(*forged)
                                    continue
                                expect = ref.counts(marks, forged[4], x, y) == tuple(forged[:4])
                                self.assertEqual(check_association(marks, x, y, Association(*forged)), expect,
                                                 (marks, x, y, forged))
        self.assertEqual((cases, taken, refused, zero, len(seen)), (52480, 46424, 6056, 20392, 633))

    def test_long_runs_at_the_longest_reach(self):
        # 3,000 marks of two words in a fixed pattern, cut every 700 places or never, at reaches 1, 7 and 1024.
        for cut in (0, 700):
            marks = [None if cut and i % cut == cut - 1 else ("a" if (i * 7) % 5 < 2 else "b") for i in range(3000)]
            for reach in (1, 7, 1024):
                f = fold_with_cuts(marks, reach)
                for x, y in (("a", "b"), ("b", "a"), ("a", "a")):
                    v = ref.counts(marks, reach, x, y) + (reach,)
                    a = Association.of(f, x, y)
                    self.assertEqual(five(a), v)
                    self.assertTrue(check_association(marks, x, y, a))
                    for d in (-1, 1):
                        forged = (v[0] + d,) + v[1:]
                        if forged[0] < 0 or ref.refusal(*forged) is not None:
                            continue
                        self.assertFalse(check_association(marks, x, y, Association(*forged)), forged)

    def test_empty_and_unseen(self):
        empty = PairFold(1, BUDGET)
        for x, y in (("x", "x"), ("x", "y")):
            with self.assertRaises(OutsideDomain) as caught:
                Association.of(empty, x, y)
            self.assertEqual(caught.exception.operation, OP)
        self.assertFalse(check_association([], "x", "x", Association(0, 1, 1, 1, 1)))
        self.assertFalse(check_association([None, None], "x", "x", Association(0, 1, 1, 1, 1)))
        one = fold_with_cuts(["x"], 1)
        a = Association.of(one, "x", "x")
        self.assertEqual(five(a), (0, 1, 1, 1, 1))
        self.assertEqual(len(a.bytes()), 79)
        self.assertTrue(check_association(["x"], "x", "x", a))
        with self.assertRaises(OutsideDomain):
            Association.of(one, "x", "y")

    def test_a_fold_read_from_bytes_with_counts_no_marks_give(self):
        f = fold_with_cuts(["x", "y"], 1)
        data = f.bytes()
        tail = b"pairs 1\n1\nfirst 1\nx\nsecond 1\ny\ncount 1\n1\n"
        self.assertTrue(data.endswith(tail))
        forged = data[: -len(tail)] + tail.replace(b"count 1\n1\n", b"count 1\n3\n")
        try:
            g = PairFold.read(forged, BUDGET)
        except (OutsideDomain, Overflow):
            return  # the fold's own reading refuses it; the case is moot
        self.assertEqual((g.count("x"), g.count("y"), g.pair("x", "y")), (1, 1, 3))
        with self.assertRaises(OutsideDomain) as caught:
            Association.of(g, "x", "y")
        self.assertEqual(caught.exception.operation, OP)


class Values(unittest.TestCase):
    """Every five numbers `new` takes with up to twelve tokens and a reach up to 3, and the order of every two."""

    def test_the_domain_and_its_refusals(self):
        took = 0
        for r in range(0, 5):
            for n in range(0, 13):
                for a in range(0, n + 2):
                    for b in range(0, n + 2):
                        for c in range(0, max(r, 1) * max(min(a, b), 1) + 2):
                            v = (c, a, b, n, r)
                            if ref.refusal(*v) is None:
                                took += 1
                                self.assertEqual(five(Association(*v)), v)
                            else:
                                with self.assertRaises(OutsideDomain) as caught:
                                    Association(*v)
                                self.assertEqual(caught.exception.operation, OP)
        self.assertEqual(took, len(ref.domain(12, 4)))

    def test_every_small_value(self):
        values = ref.domain(12, 3)
        self.assertEqual(len(values), 16146)
        exact = enclosures = widest = 0
        for v in values:
            a = Association(*v)
            c, _, _, _, r = v
            q = ref.ratio(v)
            self.assertEqual(F(*_nd(a.ratio())), q)
            for t in range(-8, 9):
                self.assertEqual(a.exceeds(t), ref.exceeds(v, t), (v, t))
            self.assertEqual(a.exceeds(I32_MAX), False)
            self.assertEqual(a.exceeds(I32_MIN), c >= 1)
            data = a.bytes()
            self.assertEqual(data, ref.encode(v))
            self.assertEqual(a.digest(), ref.digest(v))
            self.assertEqual(Association.read(data), a)
            self.assertIn(str(v[0]), repr(a))
            if c == 0:
                for method in (a.information, a.adjusted):
                    with self.assertRaises(OutsideDomain) as caught:
                        method()
                    self.assertEqual(caught.exception.operation, OP)
                for adjusted in (False, True):
                    self.assertFalse(check_enclosure(a, adjusted, F(-(2**60)), F(2**60)))
            else:
                info, adj = units(a.information()), units(a.adjusted())
                self.assertEqual(info, ref.enclosure(log2, v, False), v)
                self.assertEqual(adj, ref.enclosure(log2, v, True), v)
                if r == 1:
                    self.assertEqual(info, adj)
                for adjusted, (low, high), width in ((False, info, 16), (True, adj, 20)):
                    enclosures += 1
                    widest = max(widest, high - low)
                    self.assertLessEqual(high - low, width)
                    self.assertTrue(ref.holds(v, adjusted, low, high), (v, adjusted))
                    value = ref.adjusted_ratio(v) if adjusted else q
                    point = value.numerator & (value.numerator - 1) == 0 and \
                        value.denominator & (value.denominator - 1) == 0
                    self.assertEqual(low == high, point, (v, adjusted))
                    exact += point
                    self.assertTrue(check_enclosure(a, adjusted, fraction(low), fraction(high)))
                    self.assertTrue(check_enclosure(a, adjusted, fraction(low - 1), fraction(high + 1)))
                    self.assertTrue(check_enclosure(a, adjusted, fraction(low - 5 * UNIT), fraction(high)))
                for t in range(-8, 9):
                    if a.exceeds(t):
                        self.assertGreater(info[1], t * UNIT)
                    else:
                        self.assertLessEqual(info[0], t * UNIT)
            if r == 1:
                self.assertLikelihood(a, v)
            else:
                with self.assertRaises(OutsideDomain) as caught:
                    a.likelihood()
                self.assertEqual(caught.exception.operation, OP)
        self.assertEqual((enclosures, exact, widest), (28392, 3142, 20))

    def assertLikelihood(self, a, v):
        c, x, y, n, _ = v
        try:
            want = pair_likelihood(c, x, y, n)
        except (OutsideDomain, Overflow) as e:
            with self.assertRaises(type(e)) as caught:
                a.likelihood()
            self.assertEqual(caught.exception.operation, e.operation)
            self.assertNotEqual(caught.exception.operation, OP)
            return
        self.assertEqual(a.likelihood(), want)

    def test_the_order_of_every_two(self):
        values = ref.domain(6, 3)
        self.assertEqual(len(values), 1449)
        made = [Association(*v) for v in values]
        keys = [F(v[0] * v[3], v[4] * v[1] * v[2]) for v in values]
        self.assertEqual(len(set(keys)), 118)
        pairs = 0
        for i, left in enumerate(made):
            ki = keys[i]
            for j, right in enumerate(made):
                kj = keys[j]
                want = (ki > kj) - (ki < kj)
                self.assertEqual(order(left, right), want)
                pairs += 1
        self.assertEqual(pairs, 2099601)
        # The reference's order is that of the fractions, and the enclosures never say otherwise.
        sample = values[::37]
        for v in sample:
            for w in sample:
                self.assertEqual(ref.order(v, w), (F(v[0] * v[3], v[4] * v[1] * v[2]) >
                                                   F(w[0] * w[3], w[4] * w[1] * w[2])) -
                                 (F(v[0] * v[3], v[4] * v[1] * v[2]) < F(w[0] * w[3], w[4] * w[1] * w[2])))
                if v[0] and w[0] and ref.order(v, w) == 1:
                    self.assertGreater(ref.enclosure(log2, v, True)[1], ref.enclosure(log2, w, True)[0])


class Extremes(unittest.TestCase):
    """Counts at 0, 1, 2^64 - 1 and past it; the reach at its limits; the bits at the ends of i32 and past them."""

    def test_counts_reach_and_bits(self):
        ok = (1, 1, 1, 1, 1)
        for i in range(5):
            for x, outcome in ((-1, OutsideDomain), (I128_MIN, OutsideDomain), (2**64, Overflow),
                               (I128_MAX, Overflow), (2**128, Overflow), (1.5, OutsideDomain), (True, OutsideDomain),
                               (1.0, OutsideDomain), ("1", OutsideDomain)):
                v = list(ok)
                v[i] = x
                with self.assertRaises(outcome, msg=(i, x)):
                    Association(*v)
        with self.assertRaises(Overflow):
            Association(1, 1, 1, 1, 2**32)
        for r in (0, 1025):
            with self.assertRaises(OutsideDomain):
                Association(1, 1, 1, 1, r)
        for r in (1, 1024):
            self.assertEqual(Association(1, 1, 1, 1, r).reach(), r)
        self.assertEqual(five(Association(M, M, M, M, 1024)), (M, M, M, M, 1024))
        self.assertEqual(five(Association(0, M, 1, M, 1)), (0, M, 1, M, 1))
        a = Association(2, 1, 2, 12, 4)
        for t in (I32_MIN, I32_MIN + 1, -129, -128, -127, 127, 128, 129, I32_MAX - 1, I32_MAX):
            self.assertEqual(a.exceeds(t), ref.exceeds((2, 1, 2, 12, 4), t), t)
        for t in (I32_MIN - 1, I32_MAX + 1, 2**32, 2**64, I128_MIN, I128_MAX, 2**127):
            with self.assertRaises(Overflow, msg=t):
                a.exceeds(t)
        for t in (1.5, True, "1"):
            with self.assertRaises(OutsideDomain, msg=t):
                a.exceeds(t)

    def test_the_largest_counts(self):
        tops = [0, 1, 2, 2**32, 2**63 - 1, 2**63, 2**63 + 1, M - 1, M]
        for n in (M, M - 1, 2**63):
            for a, b in itertools.product([x for x in tops if 1 <= x <= n], repeat=2):
                for r in (1, 2, 1024):
                    for c in sorted({0, 1, min(a, b), M, min(M, r * min(a, b))}):
                        v = (c, a, b, n, r)
                        if ref.refusal(*v) is not None:
                            with self.assertRaises(OutsideDomain):
                                Association(*v)
                            continue
                        self.check(v)

    def check(self, v):
        a = Association(*v)
        q = ref.ratio(v)
        if max(q.numerator, q.denominator) > I128_MAX:
            with self.assertRaises(Overflow) as caught:
                a.ratio()
            self.assertEqual(caught.exception.operation, OP)
        else:
            self.assertEqual(F(*_nd(a.ratio())), q)
        for t in (-200, -129, -128, -127, -64, -1, 0, 1, 63, 64, 127, 128, 200, I32_MIN, I32_MAX):
            self.assertEqual(a.exceeds(t), ref.exceeds(v, t), (v, t))
        self.assertEqual(Association.read(a.bytes()), a)
        self.assertEqual(a.bytes(), ref.encode(v))
        if v[0] == 0:
            return
        for adjusted in (False, True):
            got = units(a.adjusted() if adjusted else a.information())
            self.assertEqual(got, ref.enclosure(log2, v, adjusted), v)
            self.assertTrue(ref.holds(v, adjusted, *got), v)
            self.assertLessEqual(got[1] - got[0], 20 if adjusted else 16)
            self.assertTrue(check_enclosure(a, adjusted, fraction(got[0]), fraction(got[1])), v)

    def test_the_overflow_of_the_ratio(self):
        v = (M, 2**63, 2**63, M, 1024)
        a = Association(*v)
        with self.assertRaises(Overflow) as caught:
            a.ratio()
        self.assertEqual(caught.exception.operation, OP)
        self.assertEqual(ref.ratio(v).numerator, 340282366920938463426481119284349108225)
        self.assertEqual(order(a, Association(1, 1, 1, 2, 1024)), ref.order(v, (1, 1, 1, 2, 1024)))
        self.assertEqual(order(Association(1, 1, 1, 2, 1024), a), ref.order((1, 1, 1, 2, 1024), v))


class Drawn(unittest.TestCase):
    """Associations of counts up to 2^64 - 1 and reaches up to 1,024, drawn by a seed, against the reference."""

    def test_drawn_by_seed(self):
        rng = random.Random(20261225)
        before = (1, 1, 1, 1, 1)
        for _ in range(3000):
            n = rng.choice([rng.randrange(1, M + 1), rng.randrange(1, 2**40), rng.randrange(1, 1000)])
            a, b = rng.randrange(1, n + 1), rng.randrange(1, n + 1)
            r = rng.choice([1, 2, 3, 4, rng.randrange(1, 1025), 1024])
            top = min(M, r * min(a, b))
            c = rng.choice([0, 1, top, rng.randrange(0, top + 1)])
            v = (c, a, b, n, r)
            assoc = Association(*v)
            q = ref.ratio(v)
            if max(q.numerator, q.denominator) > I128_MAX:
                with self.assertRaises(Overflow):
                    assoc.ratio()
            else:
                self.assertEqual(F(*_nd(assoc.ratio())), q)
            for t in (rng.randrange(-200, 201), rng.randrange(I32_MIN, I32_MAX + 1), -1, 0, 1):
                self.assertEqual(assoc.exceeds(t), ref.exceeds(v, t), (v, t))
            self.assertEqual(order(assoc, Association(*before)), ref.order(v, before), (v, before))
            self.assertEqual(Association.read(assoc.bytes()), assoc)
            self.assertEqual(assoc.digest(), ref.digest(v))
            before = v
            if c == 0:
                continue
            for adjusted in (False, True):
                low, high = units(assoc.adjusted() if adjusted else assoc.information())
                self.assertEqual((low, high), ref.enclosure(log2, v, adjusted), v)
                self.assertTrue(ref.holds(v, adjusted, low, high), v)
                self.assertTrue(check_enclosure(assoc, adjusted, fraction(low), fraction(high)))
                for lo, hi in ((low + 1, high), (low, high - 1), (low + 4, high), (low, high - 4),
                               (low + 8, high - 8), (high, high), (low, low)):
                    if lo <= hi and check_enclosure(assoc, adjusted, fraction(lo), fraction(hi)):
                        self.assertTrue(ref.holds(v, adjusted, lo, hi), (v, adjusted, lo, hi))
            for m in ref.reduce(v, True)[0] + ref.reduce(v, True)[1]:
                if ref.power(m) is None:
                    self.assertIn(ref.floor_units(F(m)) - log2(m, 48), (0, 1), m)


class Forged(unittest.TestCase):
    """Forged bytes and forged ends, each refused exactly where the reference refuses it."""

    def test_every_byte_of_two_forms(self):
        for v in ((2, 1, 2, 12, 4), (M, M, M, M, 1024), (0, 1, 1, 1, 1), (1, 1, 1, 12146769, 1)):
            data = Association(*v).bytes()
            forms = set()
            for i in range(len(data)):
                for ch in range(256):
                    forms.add(data[:i] + bytes([ch]) + data[i + 1:])
                forms.add(data[:i] + data[i + 1:])
                forms.add(data[:i] + data[i:i + 1] + data[i:])
            for extra in (b"", b"\n", b"x 0\n\n", b"record 17\ntally-association\n"):
                forms.add(data + extra)
                forms.add(extra + data)
            for x in forms:
                want = ref.decode(x)
                if want is None:
                    with self.assertRaises(OutsideDomain, msg=x) as caught:
                        Association.read(x)
                    self.assertEqual(caught.exception.operation, OP)
                else:
                    got = Association.read(x)
                    self.assertEqual(five(got), want)
                    self.assertEqual(got.bytes(), x)

    def test_fields_changed_in_turn(self):
        v = (2, 1, 2, 12, 4)
        names = ["reach", "pair", "first", "second", "tokens"]
        values = dict(zip(names, (4, 2, 1, 2, 12)))

        def build(fields):
            return ref.field("record", b"tally-association") + b"".join(ref.field(k, x) for k, x in fields)

        cases = []
        for name in names:
            for x in (b"0", b"00", b"01", b"-1", b"+1", b" 1", b"1 ", b"", b"1025", b"4294967296",
                      b"18446744073709551615", b"18446744073709551616", b"99999999999999999999999"):
                cases.append([(k, x if k == name else str(values[k]).encode()) for k in names])
        for i in range(len(names)):
            cases.append([(k, str(values[k]).encode()) for j, k in enumerate(names) if j != i])
            moved = [(k, str(values[k]).encode()) for k in names]
            moved[i], moved[(i + 1) % 5] = moved[(i + 1) % 5], moved[i]
            cases.append(moved)
        cases.append([(k, str(values[k]).encode()) for k in names] + [("tokens", b"12")])
        for fields in cases:
            x = build(fields)
            want = ref.decode(x)
            if want is None:
                with self.assertRaises(OutsideDomain, msg=x):
                    Association.read(x)
            else:
                self.assertEqual(five(Association.read(x)), want)
        self.assertEqual(ref.decode(build([(k, str(values[k]).encode()) for k in names])), v)
        with self.assertRaises(OutsideDomain):
            Association.read(b"record 11\ntally-pairs\nreach 1\n4\n")
        with self.assertRaises(OutsideDomain):
            Association.read(b"")

    def test_ends_moved_exchanged_split_and_far(self):
        v1 = Association(2, 1, 2, 12, 4)
        self.assertTrue(check_enclosure(v1, False, F(-(2**100)), F(2**100)))
        self.assertFalse(check_enclosure(v1, False, F(2**100), F(2**101)))
        self.assertFalse(check_enclosure(v1, False, F(-(2**101)), F(-(2**100))))
        self.assertTrue(check_enclosure(v1, True, F(-(2**100)), F(2**100)))
        self.assertTrue(check_enclosure(v1, False, F(I128_MIN), F(I128_MAX)))
        self.assertTrue(check_enclosure(v1, False, F(I128_MIN, UNIT), F(I128_MAX, UNIT)))
        self.assertTrue(check_enclosure(v1, False, F(-(2**79)), F(4)))
        self.assertFalse(check_enclosure(v1, False, F(4), F(2**79)))
        self.assertTrue(check_enclosure(v1, False, F(3), F(2**79)))
        self.assertTrue(check_enclosure(v1, False, F(3), F(4)))
        self.assertFalse(check_enclosure(v1, False, F(4), F(3)))
        self.assertFalse(check_enclosure(v1, False, F(1, 3), F(4)))
        self.assertFalse(check_enclosure(v1, False, F(3), F(4) + F(1, 2**49)))
        self.assertFalse(check_enclosure(v1, False, F(3, 2**49), F(4)))
        self.assertTrue(check_enclosure(v1, False, F(3, 2**47), F(4)))
        zero = Association(0, 1, 1, 2, 1)
        self.assertFalse(check_enclosure(zero, False, F(-(2**100)), F(2**100)))
        for v in ref.domain(8, 4)[::29] + [(1, 1, 1, M, 1), (1, M, M, M, 1024), (M, 2**63, 2**63, M, 1024),
                                          (1, 1, 1, 12146769, 1), (2**50 - 1, 2**50, 2**50, 2**62, 1)]:
            if v[0] == 0:
                continue
            a = Association(*v)
            for adjusted in (False, True):
                low, high = ref.enclosure(log2, v, adjusted)
                self.assertTrue(check_enclosure(a, adjusted, fraction(low), fraction(high)))
                self.assertTrue(check_enclosure(a, adjusted, fraction(low - 1), fraction(high + 1)))
                for d in (32, -32):
                    self.assertFalse(check_enclosure(a, adjusted, fraction(low + d), fraction(high + d)))
                if low != high:
                    self.assertFalse(check_enclosure(a, adjusted, fraction(high), fraction(low)))
                self.assertFalse(check_enclosure(a, adjusted, fraction(low) - F(1, 2**49), fraction(high)))
                self.assertFalse(check_enclosure(a, adjusted, fraction(low), fraction(high) + F(1, 2**49)))
                # Soundness on ends close to the value: a true answer always means the ends hold it.
                for dl in range(-3, 22):
                    for dh in range(-22, 4):
                        lo, hi = low + dl, high + dh
                        if lo > hi:
                            continue
                        if check_enclosure(a, adjusted, fraction(lo), fraction(hi)):
                            self.assertTrue(ref.holds(v, adjusted, lo, hi), (v, adjusted, lo, hi))
            if v[4] > 1 and not (ref.adjusted_ratio(v) == ref.ratio(v)):
                low, high = units(a.information())
                self.assertFalse(check_enclosure(a, True, fraction(low), fraction(high)))


if __name__ == "__main__":
    unittest.main()
