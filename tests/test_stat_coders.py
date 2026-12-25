"""fastwsp.measure.stat: how far many coders agree beyond chance, one distribution for all (STAT-FLEISS), held
against the worked numbers of its design, against inter_coder for two coders, against its own laws on every small
table, and against forged values."""

import itertools
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.measure.stat import ManyCoders, ManyCodersFold, inter_coder, many_coders, verify_many_coders

U64 = (1 << 64) - 1
CAP = 1 << 20


def rows(coders, categories):
    """Every row of `categories` counts that sum to `coders`."""
    return [r for r in itertools.product(range(coders + 1), repeat=categories) if sum(r) == coders]


def tables(most_items=3):
    """Every table of 1 to `most_items` items, 2 to 4 coders and 1 to 3 categories, with its coders."""
    for c in (2, 3, 4):
        for k in (1, 2, 3):
            for i in range(1, most_items + 1):
                for t in itertools.product(rows(c, k), repeat=i):
                    yield [list(r) for r in t], c


def defined(table, coders):
    """The value of M1 from its definitions: pairs of judgements counted one by one; None where it is 0/0."""
    k, i = len(table[0]), len(table)
    pairs = sum(n * (n - 1) for row in table for n in row)
    observed = F(pairs, i * coders * (coders - 1))
    totals = [sum(row[j] for row in table) for j in range(k)]
    expected = sum(F(n, i * coders) ** 2 for n in totals)
    if expected == 1:
        return None
    return totals, pairs, observed, expected, (observed - expected) / (1 - expected)


def fields(v):
    return (v.coders, v.items, v.counts, v.agreeing, v.observed, v.expected, v.pi)


class WorkedNumbers(unittest.TestCase):
    def check(self, table, coders, counts, agreeing, observed, expected, pi):
        v = many_coders(table, coders)
        self.assertEqual(fields(v), (coders, len(table), counts, agreeing, observed, expected, pi))
        self.assertEqual(verify_many_coders(table, coders, v), [])
        return v

    def test_f1_one_utterance_of_the_survey(self):
        v = self.check([[2, 1]], 3, (2, 1), 2, F(1, 3), F(5, 9), F(-1, 2))
        said = (b"record 11\nmany-coders\ncoders 1\n3\nitems 1\n1\ncounts 3\n2 1\nagreeing 1\n2\n"
                b"observed 3\n1/3\nexpected 3\n5/9\npi 4\n-1/2\n")
        self.assertEqual((v.bytes(), len(v.bytes())), (said, 109))
        self.assertEqual(v.digest(), "aa222e17fb7a5c131ea4cc5d87c68cd2b74a9de8b4e7ed2a8c2fbf8b433c1593")
        self.assertIsInstance(v.counts, tuple)
        self.assertIsInstance(v.pi, F)

    def test_f2_the_totals_of_table_3(self):
        t = [[3, 0]] * 10 + [[2, 1]] * 20 + [[1, 2]] * 20 + [[0, 3]] * 50
        v = self.check(t, 3, (90, 210), 440, F(11, 15), F(29, 50), F(23, 63))
        self.assertEqual(len(v.bytes()), 121)
        self.assertEqual(v.digest(), "c0c7d290a1ee40f80d7cff000d9124202af79719e81bcef8bdd045b7d9bc6821")
        other = [[3, 0]] * 20 + [[2, 1]] * 5 + [[1, 2]] * 20 + [[0, 3]] * 55
        self.check(other, 3, (90, 210), 500, F(5, 6), F(29, 50), F(38, 63))

    def test_f3_and_the_scott_pi_of_two_coders(self):
        v = self.check([[2, 0], [1, 1], [0, 2], [0, 2]], 2, (3, 5), 6, F(3, 4), F(17, 32), F(7, 15))
        self.assertEqual(len(v.bytes()), 111)
        self.assertEqual(v.digest(), "9b2068511cf191daab83883cfa751cc02b10e4692bae43fa79ad16409adf658b")
        r = inter_coder([0, 0, 1, 1], [0, 1, 1, 1], 2)
        self.assertEqual((r.observed, r.scott_expected, r.scott_pi), (v.observed, v.expected, v.pi))

    def test_f5_to_f8(self):
        self.check([[4, 0], [0, 4], [0, 4]], 4, (4, 8), 36, F(1), F(5, 9), F(1))
        v = self.check([[4, 0, 0], [2, 2, 0], [1, 1, 2], [0, 3, 1], [0, 0, 4]], 4, (7, 6, 7), 36, F(3, 5),
                       F(67, 200), F(53, 133))
        self.assertEqual(v.digest(), "6ad83e6f6735dddfe3b910985241c0495e93e9527be19d3e3c283a5fa5c9efc4")
        self.check([[1, 1]] * 3, 2, (3, 3), 0, F(0), F(1, 2), F(-1))
        self.check([[2, 1, 1]] * 2, 4, (4, 2, 2), 4, F(1, 6), F(3, 8), F(-1, 3))

    def test_f13_the_stata_manual_example_6(self):
        t = [[1, 4, 0], [2, 0, 3], [0, 0, 5], [4, 0, 1], [3, 0, 2], [1, 4, 0], [5, 0, 0], [0, 4, 1], [1, 0, 4],
             [3, 0, 2]]
        v = self.check(t, 5, (20, 12, 18), 124, F(31, 50), F(217, 625), F(341, 816))
        self.assertEqual(round(float(v.pi), 4), 0.4179)
        self.assertEqual(len(v.bytes()), 126)
        self.assertEqual(v.digest(), "7b90e9156ecac2fda98ade289a892e4a48aea4b867a2ee7797b2b09633029d8b")

    def test_f4_one_category_is_zero_over_zero(self):
        for t, c in ([[3, 0], [3, 0]], 3), ([[2]], 2), ([[0, 5]], 5):
            with self.assertRaises(fastwsp.OutsideDomain):
                many_coders(t, c)


class TheExtremes(unittest.TestCase):
    def test_f9_the_most_items_for_two_coders(self):
        f = ManyCodersFold(2, 2)
        f.add_count([2, 0], 1 << 62)
        f.add_count([0, 2], (1 << 62) - 1)
        v = f.result()
        self.assertEqual(v.agreeing, 18446744073709551614)
        self.assertEqual((v.observed, v.pi), (1, 1))
        self.assertEqual(v.expected, F(42535295865117307923698453892116250625, 85070591730234615847396907784232501249))
        before = f.items
        with self.assertRaises(fastwsp.Overflow):
            f.add([2, 0])
        self.assertEqual(f.items, before)

    def test_f10_one_disagreement_among_the_most(self):
        f = ManyCodersFold(2, 2)
        f.add_count([2, 0], (1 << 63) - 2)
        f.add([1, 1])
        v = f.result()
        self.assertEqual(v.observed, F(9223372036854775806, 9223372036854775807))
        self.assertEqual(v.expected, F(170141183460469231676347071494755450885,
                                       170141183460469231694793815568465002498))
        self.assertEqual(v.pi, F(-1, 18446744073709551613))

    def test_f11_two_to_the_32_coders(self):
        c = 1 << 32
        v = many_coders([[c - 1, 1]], c)
        self.assertEqual(v.agreeing, 18446744060824649730)
        self.assertEqual((v.observed, v.expected, v.pi),
                         (F(2147483647, 2147483648), F(9223372032559808513, 9223372036854775808), F(-1, 4294967295)))
        with self.assertRaises(fastwsp.Overflow):
            many_coders([[c - 1, 1], [c, 0]], c)
        for coders in (c + 1, U64):
            with self.assertRaises(fastwsp.Overflow):
                ManyCodersFold(2, coders)

    def test_f12_the_most_items_for_three_coders(self):
        n = 1537228672809129301
        f = ManyCodersFold(2, 3)
        f.add_count([3, 0], n)
        f.add_count([0, 3], n)
        v = f.result()
        self.assertEqual((v.items, v.observed, v.expected, v.pi), (2 * n, 1, F(1, 2), 1))
        with self.assertRaises(fastwsp.Overflow):
            f.add([3, 0])

    def test_counts_that_are_no_count(self):
        """A count that is no whole number or is negative is OutsideDomain; one past 64 bits is Overflow."""
        for bad, variant in [(1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain),
                             (-1, fastwsp.OutsideDomain), (1 << 64, fastwsp.Overflow),
                             ((1 << 127) - 1, fastwsp.Overflow), (-(1 << 127), fastwsp.OutsideDomain),
                             ("3", fastwsp.OutsideDomain), (None, fastwsp.OutsideDomain)]:
            with self.subTest(bad=bad):
                for call in (lambda: ManyCodersFold(2, bad), lambda: ManyCodersFold(bad, 3),
                             lambda: many_coders([[bad, 1]], 2), lambda: many_coders([[2, 0]], bad),
                             lambda: ManyCodersFold(2, 2).add([bad, 0]),
                             lambda: ManyCodersFold(2, 2).add_count([2, 0], bad),
                             lambda: ManyCoders(bad, 1, [2, 1], 2, F(1, 3), F(5, 9), F(-1, 2)),
                             lambda: ManyCoders(3, 1, [bad, 1], 2, F(1, 3), F(5, 9), F(-1, 2))):
                    with self.assertRaises(variant):
                        call()

    def test_a_float_for_a_fraction_is_refused(self):
        for i in range(4, 7):
            args = [3, 1, [2, 1], 2, F(1, 3), F(5, 9), F(-1, 2)]
            args[i] = 0.5
            with self.assertRaises(fastwsp.InexactRefused):
                ManyCoders(*args)


class TheLaws(unittest.TestCase):
    def test_m1_and_m7_on_every_small_table(self):
        seen = zero = 0
        for t, c in tables():
            d = defined(t, c)
            if d is None:
                with self.assertRaises(fastwsp.OutsideDomain):
                    many_coders(t, c)
                zero += 1
                continue
            v = many_coders(t, c)
            self.assertEqual((v.counts, v.agreeing, v.observed, v.expected, v.pi), (tuple(d[0]),) + d[1:])
            self.assertEqual(verify_many_coders(t, c, v), [])
            seen += 1
        self.assertGreater(seen, 1000)
        self.assertGreater(zero, 0)

    def test_m2_two_coders_are_scott_pi(self):
        for k in (1, 2, 3):
            for n in (1, 2, 3):
                for first in itertools.product(range(k), repeat=n):
                    for second in itertools.product(range(k), repeat=n):
                        table = [[(a == j) + (b == j) for j in range(k)] for a, b in zip(first, second)]
                        try:
                            r = inter_coder(list(first), list(second), k)
                        except fastwsp.OutsideDomain:
                            with self.assertRaises(fastwsp.OutsideDomain):
                                many_coders(table, 2)
                            continue
                        v = many_coders(table, 2)
                        self.assertEqual((v.observed, v.expected, v.pi), (r.observed, r.scott_expected, r.scott_pi))

    def test_m3_observed_is_the_mean_over_pairs_of_coders(self):
        for c in (2, 3, 4):
            for k in (1, 2, 3):
                for labels in itertools.product(itertools.product(range(k), repeat=c), repeat=2):
                    table = [[item.count(j) for j in range(k)] for item in labels]
                    d = defined(table, c)
                    if d is None:
                        continue
                    shares = []
                    for a, b in itertools.combinations(range(c), 2):
                        first, second = [item[a] for item in labels], [item[b] for item in labels]
                        try:
                            shares.append(inter_coder(first, second, k).observed)
                        except fastwsp.OutsideDomain:
                            shares.append(F(1))
                    self.assertEqual(many_coders(table, c).observed, sum(shares, F(0)) / len(shares))
        v = many_coders([[3, 0], [2, 1]], 3)
        self.assertEqual((v.observed, v.pi), (F(2, 3), F(-1, 5)))

    def test_m4_the_least_and_the_most(self):
        least = most = 0
        for t, c in tables():
            if defined(t, c) is None:
                continue
            pi = many_coders(t, c).pi
            self.assertTrue(F(-1, c - 1) <= pi <= 1)
            unanimous = all(max(row) == c for row in t)
            self.assertEqual(pi == 1, unanimous)
            self.assertEqual(pi == F(-1, c - 1), all(row == t[0] for row in t))
            least += pi == F(-1, c - 1)
            most += unanimous
        self.assertGreater(least, 0)
        self.assertGreater(most, 0)

    def test_m5_order_repetition_and_an_unused_category(self):
        for t, c in tables(2):
            if defined(t, c) is None:
                continue
            v = fields(many_coders(t, c))[4:]
            for order in itertools.permutations(t):
                self.assertEqual(fields(many_coders(list(order), c))[4:], v)
            for perm in itertools.permutations(range(len(t[0]))):
                self.assertEqual(fields(many_coders([[row[j] for j in perm] for row in t], c))[4:], v)
            self.assertEqual(fields(many_coders([row + [0] for row in t], c))[4:], v)
            self.assertEqual(fields(many_coders(t * 3, c))[4:], v)

    def test_m6_the_fold(self):
        for t, c in tables(3):
            if defined(t, c) is None:
                continue
            k = len(t[0])
            whole = ManyCodersFold(k, c)
            for row in t:
                whole.add(row)
            self.assertEqual(whole.result(), many_coders(t, c))
            for cut in range(len(t) + 1):
                a, b = ManyCodersFold(k, c), ManyCodersFold(k, c)
                for row in t[:cut]:
                    a.add(row)
                for row in reversed(t[cut:]):
                    b.add(row)
                b.merge(a)
                self.assertEqual(b, whole)
            labelled = ManyCodersFold(k, c)
            for row in t:
                labels = [j for j in range(k) for _ in range(row[j])]
                labelled.add_labels(labels[::-1])
            self.assertEqual(labelled, whole)
        f, g = ManyCodersFold(2, 3), ManyCodersFold(2, 3)
        f.add_count([2, 1], 4)
        for _ in range(4):
            g.add([2, 1])
        self.assertEqual(f, g)
        f.add_count([2, 1], 0)
        self.assertEqual(f, g)
        self.assertEqual((f.categories, f.coders, f.items, f.counts, f.agreeing), (2, 3, 4, (8, 4), 8))

    def test_a_refused_call_leaves_the_fold_as_it_was(self):
        f, g = ManyCodersFold(2, 3), ManyCodersFold(2, 3)
        f.add([2, 1])
        g.add([2, 1])
        for call in (lambda: f.add([2, 0]), lambda: f.add([2, 1, 0]), lambda: f.add_count([3, 1], 2),
                     lambda: f.add_labels([0, 1]), lambda: f.add_labels([0, 1, 2]), lambda: f.add([U64, 1]),
                     lambda: f.merge(ManyCodersFold(3, 3)), lambda: f.merge(ManyCodersFold(2, 4))):
            with self.assertRaises(fastwsp.OutsideDomain):
                call()
            self.assertEqual(f, g)


class TheRefusals(unittest.TestCase):
    def assertRefused(self, variant, call, *words):
        with self.assertRaises(variant) as caught:
            call()
        for w in words:
            self.assertIn(w, str(caught.exception))

    def test_in_their_order(self):
        od, of = fastwsp.OutsideDomain, fastwsp.Overflow
        self.assertRefused(od, lambda: ManyCodersFold(0, 3), "no categories")
        self.assertRefused(od, lambda: ManyCodersFold(CAP + 1, 3), "1048577 categories")
        self.assertRefused(od, lambda: ManyCodersFold(2, 1), "1 coder; at least two")
        self.assertRefused(od, lambda: ManyCodersFold(2, 0), "0 coders; at least two")
        self.assertRefused(of, lambda: ManyCodersFold(2, (1 << 32) + 1))
        ManyCodersFold(CAP, 1 << 32)
        three = ManyCodersFold(2, 3)
        self.assertRefused(od, lambda: three.add([2, 0]), "judged 2 times by 3 coders")
        self.assertRefused(od, lambda: three.add([U64, 1]), "past 2^64")
        self.assertRefused(od, lambda: three.add([3]), "a row of 1 for 2 categories")
        self.assertRefused(od, lambda: ManyCodersFold(1, 3).add([2, 1]), "a row of 2 for 1 category")
        self.assertRefused(od, lambda: three.add_labels([0, 0]), "2 labels")
        self.assertRefused(od, lambda: three.add_labels([0, 0, 2]), "the label 2 is past the 2 categories")
        two = ManyCodersFold(2, 2)
        two.add_count([2, 0], (1 << 63) - 1)
        self.assertRefused(of, lambda: two.add_count([2, 0], 1))
        self.assertRefused(of, lambda: two.add_labels([0, 1]))
        self.assertRefused(of, lambda: two.merge(two))
        self.assertRefused(od, lambda: three.merge(ManyCodersFold(2, 4)), "merged into one of 2 categories and 3")
        wide = ManyCodersFold(2, 1 << 32)
        wide.add([1 << 32, 0])
        small = ManyCodersFold(2, 3)
        small.add([3, 0])
        self.assertRefused(od, lambda: small.merge(wide))
        self.assertRefused(od, lambda: ManyCodersFold(2, 3).result(), "no items")
        self.assertRefused(od, lambda: many_coders([], 3), "no items")
        self.assertRefused(od, lambda: many_coders([[2, 1], [3]], 3), "a row of 1 for 2 categories")
        self.assertRefused(od, lambda: many_coders([[3, 0], [3, 0]], 3), "every judgement is in category 0")
        self.assertRefused(od, lambda: ManyCoders(1, 1, [2], 1, F(1), F(1), F(1)), "coder")
        self.assertRefused(od, lambda: ManyCoders(3, 0, [3], 1, F(1), F(1), F(1)), "no items")
        self.assertRefused(od, lambda: ManyCoders(3, 1, [], 1, F(1), F(1), F(1)), "categor")
        ManyCoders(3, 1, [1] * CAP, 1, F(1), F(1), F(1))
        self.assertRefused(od, lambda: ManyCoders(3, 1, [1] * (CAP + 1), 1, F(1), F(1), F(1)), "categor")

    def test_the_checker_refuses_as_the_method_refuses(self):
        any_value = many_coders([[2, 1]], 3)
        for t, c in [([], 3), ([[]], 3), ([[3, 0]], 1), ([[3, 0], [1, 1, 1]], 3), ([[3, 0], [2, 0]], 3),
                     ([[3, 0], [3, 0]], 3), ([[2, 0]], U64), ([[2, 0]] * 2, 1 << 33), ([[1, 0]] * 2, 1 << 32)]:
            with self.subTest(table=t, coders=c):
                with self.assertRaises(fastwsp.Refused) as m:
                    many_coders(t, c)
                with self.assertRaises(fastwsp.Refused) as v:
                    verify_many_coders(t, c, any_value)
                self.assertIs(type(m.exception), type(v.exception))
                self.assertEqual(str(m.exception), str(v.exception))


class TheValue(unittest.TestCase):
    def test_built_by_its_constructor(self):
        v = many_coders([[2, 1]], 3)
        self.assertEqual(ManyCoders(*fields(v)), v)
        self.assertEqual(ManyCoders(3, 1, (2, 1), 2, F(1, 3), F(5, 9), F(-1, 2)).digest(), v.digest())
        self.assertEqual(repr(v), "ManyCoders(coders=3, items=1, pi=-1/2)")
        self.assertNotEqual(ManyCoders(3, 1, [2, 1], 2, F(1, 3), F(5, 9), F(1, 2)), v)

    def test_m7_every_forgery_is_found(self):
        cases = [([[2, 1]], 3), ([[4, 0, 0], [2, 2, 0], [1, 1, 2], [0, 3, 1], [0, 0, 4]], 4),
                 ([[2, 0], [1, 1], [0, 2], [0, 2]], 2)]
        for t, c in cases:
            true = fields(many_coders(t, c))
            for i, field in enumerate(true):
                if i == 2:
                    changes = [tuple(x + 1 for x in field), tuple(reversed(field)) if field != field[::-1] else None]
                elif i < 4:
                    changes = [field + 1] + ([field - 1] if field > 2 else [])
                else:
                    changes = [field + F(1, 7), -field if field else F(1)]
                for change in changes:
                    if change is None or change == field:
                        continue
                    forged = list(true)
                    forged[i] = change
                    try:
                        value = ManyCoders(*forged)
                    except fastwsp.OutsideDomain:
                        continue
                    self.assertNotEqual(verify_many_coders(t, c, value), [], (t, i, change))
        f6 = fields(many_coders(cases[1][0], 4))
        exchanged = ManyCoders(f6[0], f6[1], (6, 7, 7), *f6[3:])
        self.assertNotEqual(verify_many_coders(cases[1][0], 4, exchanged), [])
        other = many_coders([[3, 0], [2, 1]], 3)
        self.assertNotEqual(verify_many_coders([[2, 1], [1, 2]], 3, other), [])
        self.assertTrue(all(isinstance(r, str) for r in verify_many_coders([[2, 1], [1, 2]], 3, other)))

    def test_a_value_of_another_kind_is_a_type_error(self):
        with self.assertRaises(TypeError):
            verify_many_coders([[2, 1]], 3, ManyCodersFold(2, 3))


if __name__ == "__main__":
    unittest.main()
