"""fastwsp.measure.score: the table of true against given classes, a fold that merges, with precision, recall and F1
of each class as exact fractions and none where a denominator is 0, the mean over the classes both ways, one byte form
with its digest, and a checker that takes every item out of the claimed cells; every refusal by its name.

A last class holds the package to a plain reference written apart (tests/reference/score.py): every pair of label
lists of up to five labels over two classes and up to four over three is counted, shared, averaged and written as
the reference does it; every table of two classes with cells 0 to 5 and of three with cells 0 to 2 keeps the laws
of the shares, of the transposed table, of the relabelled table and of the two macro numbers; every small claim is
judged as the reference judges it; forged tables are refused beside a true one that passes; and each changed byte
of a table's bytes reads as the reference reads it.

Pairs in order: the worked pairs with their bytes and digest, Mann & Whitney's example of page 60, their Table I for
n = m from 3 to 8 and their equations (2) and (5), counted as pairs in order over every arrangement; the laws on every
pair of lists of up to three scores over three values; a fold cut anywhere; the counts of a side at 2^64 - 1 and of
the pairs at 2^126; every refusal by its name, a float score refused as inexact in every call that takes one.
"""
import hashlib
import importlib.util
import itertools
import unittest
from fractions import Fraction as F
from pathlib import Path

import fastwsp
from fastwsp.measure.score import (ClassCounts, ClassMean, Confusion, PairsFold, PairsInOrder, check_confusion,
                                   check_pairs, confusion, pairs_in_order)
from fastwsp.measure.stat import inter_coder

TOP = 2**64 - 1
TABLE, READ, MEAN, COUNTS = ("a confusion table", "a confusion table read from bytes", "a mean over classes",
                             "class counts")
# What is not a count, with the refusal the reader of a whole number gives it.
NOT_COUNTS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
              ("1", fastwsp.OutsideDomain), (None, fastwsp.OutsideDomain), (2**64, fastwsp.Overflow),
              (2**127 - 1, fastwsp.Overflow), (-2**127, fastwsp.OutsideDomain))


def table(classes, cells):
    """The table of `classes` classes with each `(truth, given, count)` added."""
    t = Confusion(classes)
    for truth, given, count in cells:
        t.add_count(truth, given, count)
    return t


def printed(m):
    """A table printed with the given class down and the true class across: `m[given][truth]`."""
    return table(len(m), [(j, i, n) for i, row in enumerate(m) for j, n in enumerate(row)])


def share(n, d):
    return None if d == 0 else F(n, d)


def by_hand(truth, given, classes):
    """The three counts of each class, counted from the two lists alone."""
    out = []
    for c in range(classes):
        both = sum(1 for t, g in zip(truth, given) if t == c and g == c)
        out.append((both, sum(1 for g in given if g == c) - both, sum(1 for t in truth if t == c) - both))
    return out


def shares(c):
    return c.precision, c.recall, c.f1


def mean(m):
    return m.sum, m.defined, m.classes, m.over_defined, m.over_all


def mean_by_hand(values):
    defined = [v for v in values if v is not None]
    total = sum(defined, F(0))
    return total, len(defined), len(values), (total / len(defined) if defined else None), total / len(values)


def field(name, value):
    return f"{name} {len(value.encode())}\n{value}\n".encode()


def form(classes, items, cells):
    """The bytes of a table, written field by field as the design gives them."""
    head = field("record", "score-confusion") + field("classes", str(classes)) + field("items", str(items))
    return head + b"".join(field("cell", f"{t} {g} {n}") for t, g, n in cells)


def small_inputs():
    """Every pair of lists of classes of length 0 to 4 over 2 classes and 0 to 3 over 3."""
    for classes, longest in ((2, 4), (3, 3)):
        for n in range(longest + 1):
            for truth in itertools.product(range(classes), repeat=n):
                for given in itertools.product(range(classes), repeat=n):
                    yield list(truth), list(given), classes


class Vectors(unittest.TestCase):
    def test_the_first_printed_table_of_opitz_and_burst(self):
        t = printed([[5, 10], [5, 10]])
        self.assertEqual((t.classes, t.items, t.agreed, t.pooled), (2, 30, 15, F(1, 2)))
        zero, one = t.class_(0), t.class_(1)
        self.assertEqual((zero.both, zero.given_only, zero.true_only), (5, 10, 5))
        self.assertEqual(shares(zero), (F(1, 3), F(1, 2), F(2, 5)))
        self.assertEqual((one.both, one.given_only, one.true_only), (10, 5, 10))
        self.assertEqual(shares(one), (F(2, 3), F(1, 2), F(4, 7)))
        p, r, f = t.mean_precision().over_all, t.mean_recall().over_all, t.mean_f1().over_all
        self.assertEqual((p, r, f), (F(1, 2), F(1, 2), F(17, 35)))
        # The paper prints the mean of the per-class F1 as 0.49 and the F1 of the two means as 0.5.
        self.assertEqual((round(float(f), 2), 2 * p * r / (p + r)), (0.49, F(1, 2)))
        for value in (*shares(zero), t.pooled, p, t.mean_f1().sum, t.mean_f1().over_defined):
            self.assertIsInstance(value, F)

    def test_the_second_printed_table(self):
        t = printed([[1, 1], [9, 19]])
        zero, one = t.class_(0), t.class_(1)
        self.assertEqual(zero, ClassCounts(1, 1, 9))
        self.assertEqual(shares(zero), (F(1, 2), F(1, 10), F(1, 6)))
        self.assertEqual(one, ClassCounts(19, 9, 1))
        self.assertEqual(shares(one), (F(19, 28), F(19, 20), F(19, 24)))
        p, r, f = t.mean_precision().over_all, t.mean_recall().over_all, t.mean_f1().over_all
        self.assertEqual((p, r, f, t.pooled), (F(33, 56), F(21, 40), F(23, 48), F(2, 3)))
        of_means = 2 * p * r / (p + r)
        self.assertEqual(of_means, F(231, 416))
        # Printed as 0.48 and 0.55: the second is the first two decimals of 0.5553, not its rounding.
        self.assertEqual(round(float(f), 2), 0.48)
        self.assertTrue(F(55, 100) <= of_means < F(56, 100))
        self.assertGreaterEqual(of_means, f)

    def test_the_third_and_fourth_printed_tables(self):
        t = printed([[100, 10000], [0, 100]])
        self.assertEqual(t.class_(0), ClassCounts(100, 10000, 0))
        self.assertEqual(shares(t.class_(0)), (F(1, 101), 1, F(1, 51)))
        self.assertEqual(t.class_(1), ClassCounts(100, 0, 10000))
        self.assertEqual(shares(t.class_(1)), (1, F(1, 101), F(1, 51)))
        p, r, f = t.mean_precision().over_all, t.mean_recall().over_all, t.mean_f1().over_all
        self.assertEqual((p, r, f, t.pooled), (F(51, 101), F(51, 101), F(1, 51), F(1, 51)))
        # Printed as 0.0196 and 0.505.
        self.assertEqual((round(float(f), 4), round(float(2 * p * r / (p + r)), 3)), (0.0196, 0.505))
        t = printed([[100, 5000], [5000, 100]])
        for c in (0, 1):
            self.assertEqual(shares(t.class_(c)), (F(1, 51),) * 3)
        for m in (t.mean_precision(), t.mean_recall(), t.mean_f1()):
            self.assertEqual(mean(m), (F(2, 51), 2, 2, F(1, 51), F(1, 51)))
        self.assertEqual(round(float(t.mean_f1().over_all), 4), 0.0196)

    def test_three_classes_one_of_them_never_given(self):
        t = table(3, [(0, 0, 2), (0, 1, 1), (1, 1, 3), (2, 0, 1), (2, 1, 1)])
        self.assertEqual(t, confusion([0, 0, 0, 1, 1, 1, 2, 2], [0, 0, 1, 1, 1, 1, 0, 1], 3))
        self.assertEqual(t.counts, [2, 1, 0, 0, 3, 0, 1, 1, 0])
        self.assertEqual([t.count(a, b) for a in range(3) for b in range(3)], t.counts)
        self.assertEqual([shares(t.class_(c)) for c in range(3)],
                         [(F(2, 3), F(2, 3), F(2, 3)), (F(3, 5), 1, F(3, 4)), (None, 0, 0)])
        self.assertEqual(t.class_(2), ClassCounts(0, 0, 2))
        self.assertEqual(mean(t.mean_precision()), (F(19, 15), 2, 3, F(19, 30), F(19, 45)))
        self.assertEqual(mean(t.mean_recall()), (F(5, 3), 3, 3, F(5, 9), F(5, 9)))
        self.assertEqual(mean(t.mean_f1()), (F(17, 12), 3, 3, F(17, 36), F(17, 36)))
        self.assertEqual((t.items, t.agreed, t.pooled), (8, 5, F(5, 8)))
        self.assertIsInstance(t.mean_f1(), ClassMean)
        self.assertEqual(repr(t), "Confusion(classes=3, items=8, agreed=5)")
        self.assertEqual(repr(t.class_(1)), "ClassCounts(both=3, given_only=2, true_only=0)")
        self.assertEqual(repr(t.mean_f1()), "ClassMean(sum=17/12, defined=3, classes=3)")

    def test_the_largest_count_and_the_empty_table(self):
        t = table(2, [(0, 0, TOP)])
        self.assertEqual((t.items, t.agreed, t.pooled), (TOP, TOP, 1))
        self.assertEqual((t.class_(0), shares(t.class_(0))), (ClassCounts(TOP, 0, 0), (1, 1, 1)))
        self.assertEqual(shares(t.class_(1)), (None, None, None))
        for m in (t.mean_precision(), t.mean_recall(), t.mean_f1()):
            self.assertEqual(mean(m), (1, 1, 2, 1, F(1, 2)))
        before = t.bytes()
        for again in (lambda: t.add(0, 0), lambda: t.add_count(1, 1, 1), lambda: t.add_all([1], [0]),
                      lambda: t.merge(confusion([0], [1], 2))):
            with self.assertRaises(fastwsp.Overflow) as refused:
                again()
            self.assertEqual(refused.exception.operation, TABLE)
            self.assertEqual((t.bytes(), t.items), (before, TOP))
        self.assertEqual(Confusion.read(before), t)
        off = table(2, [(0, 1, TOP)])
        self.assertEqual((off.class_(0), off.class_(1)), (ClassCounts(0, 0, TOP), ClassCounts(0, TOP, 0)))
        self.assertEqual((shares(off.class_(0)), shares(off.class_(1))), ((None, 0, 0), (0, None, 0)))
        self.assertEqual((mean(off.mean_f1()), off.pooled, off.agreed), ((0, 2, 2, 0, 0), 0, 0))
        empty = Confusion(1)
        self.assertEqual((empty.items, empty.agreed, empty.pooled, empty.counts), (0, 0, None, [0]))
        self.assertEqual(shares(empty.class_(0)), (None, None, None))
        for m in (empty.mean_precision(), empty.mean_recall(), empty.mean_f1()):
            self.assertEqual(mean(m), (0, 0, 1, None, 0))
        self.assertEqual(empty.bytes(), b"record 15\nscore-confusion\nclasses 1\n1\nitems 1\n0\n")
        widest = Confusion(1024)
        widest.add(1023, 1023)
        self.assertEqual((widest.classes, len(widest.counts), widest.count(1023, 1023), widest.agreed),
                         (1024, 1024 * 1024, 1, 1))
        self.assertEqual(mean(widest.mean_f1()), (1, 1, 1024, 1, F(1, 1024)))


class Laws(unittest.TestCase):
    def test_the_laws_on_every_small_input(self):
        seen = compared = 0
        for truth, given, k in small_inputs():
            seen += 1
            t = confusion(truth, given, k)
            n = len(truth)
            hand = by_hand(truth, given, k)
            classes = [t.class_(c) for c in range(k)]
            # The totals.
            self.assertEqual((t.items, sum(t.counts), t.classes), (n, n, k))
            self.assertEqual(t.agreed, sum(1 for a, b in zip(truth, given) if a == b))
            self.assertEqual([(c.both, c.given_only, c.true_only) for c in classes], hand)
            self.assertEqual(sum(c.both for c in classes), t.agreed)
            self.assertEqual(sum(c.given_only for c in classes), n - t.agreed)
            self.assertEqual(sum(c.true_only for c in classes), n - t.agreed)
            for c, counts in enumerate(classes):
                self.assertEqual(counts.both + counts.true_only, sum(t.count(c, g) for g in range(k)))
                self.assertEqual(counts.both + counts.given_only, sum(t.count(a, c) for a in range(k)))
            # The shares, each one division, in [0, 1], and none exactly where the denominator is 0.
            for (both, given_only, true_only), counts in zip(hand, classes):
                p, r, f = shares(counts)
                self.assertEqual((p, r, f), (share(both, both + given_only), share(both, both + true_only),
                                             share(2 * both, 2 * both + given_only + true_only)))
                for value in (p, r, f):
                    self.assertTrue(value is None or 0 <= value <= 1)
                if p is not None and r is not None and p + r > 0:
                    self.assertEqual(f, 2 * p * r / (p + r))
                if f is not None:
                    self.assertEqual(f, 1 - F(given_only + true_only, 2 * both + given_only + true_only))
                self.assertEqual(counts, ClassCounts(both, given_only, true_only))
            # Cut anywhere, merged in either order, with the empty table as identity; any order of the items.
            for cut in range(n + 1):
                left, right = confusion(truth[:cut], given[:cut], k), confusion(truth[cut:], given[cut:], k)
                other = confusion(truth[cut:], given[cut:], k)
                other.merge(left)
                left.merge(right)
                self.assertEqual((left, other), (t, t))
                self.assertEqual((left.bytes(), other.digest()), (t.bytes(), t.digest()))
            turned = confusion(truth[::-1], given[::-1], k)
            turned.merge(Confusion(k))
            self.assertEqual((turned, turned.bytes(), turned.digest()), (t, t.bytes(), t.digest()))
            # One form.
            self.assertEqual(Confusion.read(t.bytes()), t)
            self.assertEqual(t.digest(), hashlib.sha256(t.bytes()).hexdigest())
            self.assertEqual(t.bytes(), form(k, n, [(a, b, t.count(a, b)) for a in range(k) for b in range(k)
                                                    if t.count(a, b)]))
            by_count = Confusion(k)
            for a in range(k):
                for b in range(k):
                    by_count.add_count(a, b, t.count(a, b))
            self.assertEqual(by_count, t)
            # Transposed: precision and recall change places, F1, agreed and pooled stay.
            swapped = confusion(given, truth, k)
            for c in range(k):
                p, r, f = shares(classes[c])
                self.assertEqual(shares(swapped.class_(c)), (r, p, f))
            self.assertEqual((swapped.agreed, swapped.pooled), (t.agreed, t.pooled))
            self.assertEqual(mean(swapped.mean_recall()), mean(t.mean_precision()))
            # The means, both ways.
            means = []
            for got, column in ((t.mean_precision(), 0), (t.mean_recall(), 1), (t.mean_f1(), 2)):
                want = mean_by_hand([shares(c)[column] for c in classes])
                self.assertEqual(mean(got), want)
                self.assertEqual(got.over_all * got.classes, got.sum)
                if got.over_defined is not None:
                    self.assertEqual(got.over_defined * got.defined, got.sum)
                    self.assertLessEqual(got.over_all, got.over_defined)
                self.assertEqual(got.over_defined is None, got.defined == 0)
                if got.defined == got.classes:
                    self.assertEqual(got.over_all, got.over_defined)
                means.append(got.over_all)
            # Relabelled by any permutation, every mean and the pooled share stay.
            for order in itertools.permutations(range(k)):
                moved = confusion([order[a] for a in truth], [order[b] for b in given], k)
                self.assertEqual((mean(moved.mean_precision()), mean(moved.mean_recall()), mean(moved.mean_f1()),
                                  moved.pooled), (mean(t.mean_precision()), mean(t.mean_recall()), mean(t.mean_f1()),
                                                  t.pooled))
            # Pooled: the share agreed, the precision of the pooled counts, and the observed agreement of two coders.
            self.assertEqual(t.pooled, share(t.agreed, n))
            self.assertEqual(t.pooled, ClassCounts(t.agreed, n - t.agreed, 0).precision)
            try:
                observed = inter_coder(truth, given, k).observed
            except fastwsp.Refused:
                observed = None
            if observed is not None:
                compared += 1
                self.assertEqual(t.pooled, observed)
            # The F1 of the two means is never below the mean of the per-class F1.
            p, r, f = means
            if n and p + r > 0:
                self.assertGreaterEqual(2 * p * r / (p + r), f)
            # The checker: the table of the lists at every number of classes above every label, and no other.
            self.assertIs(check_confusion(truth, given, t), True)
            self.assertIs(check_confusion(truth, given, confusion(truth, given, k + 1)), True)
            if swapped != t:
                self.assertIs(check_confusion(truth, given, swapped), False)
            more = confusion(truth + [0], given + [0], k)
            self.assertIs(check_confusion(truth, given, more), False)
            self.assertIs(check_confusion(truth + [0], given + [0], t), False)
            if n and max(truth + given) > 0:
                self.assertIs(check_confusion(truth, given, Confusion(max(truth + given))), False)
        self.assertEqual(seen, 1 + 4 + 16 + 64 + 256 + 1 + 9 + 81 + 729)
        self.assertGreater(compared, 900)

    def test_a_count_is_that_many_adds_and_a_count_of_none_changes_nothing(self):
        one, many = Confusion(3), Confusion(3)
        for _ in range(7):
            one.add(2, 1)
        many.add_count(2, 1, 7)
        self.assertEqual((one, one.bytes(), one.count(2, 1)), (many, many.bytes(), 7))
        before = many.bytes()
        for a in range(3):
            for b in range(3):
                many.add_count(a, b, 0)
        many.add_all([], [])
        many.merge(Confusion(3))
        self.assertEqual((many.bytes(), many.items), (before, 7))
        self.assertNotEqual(many, Confusion(3))
        self.assertNotEqual(many, table(3, [(1, 2, 7)]))
        self.assertNotEqual(many, 7)
        merged = Confusion(3)
        merged.merge(many)
        merged.merge(merged)
        self.assertEqual((merged.count(2, 1), merged.items), (14, 14))

    def test_a_refused_call_leaves_the_table_as_it_was(self):
        t = confusion([0, 1, 1], [0, 0, 1], 2)
        before = (t.bytes(), t.counts, t.items)
        for refused in (lambda: t.add_all([0, 1, 2], [0, 0, 0]), lambda: t.add_all([0, 1], [0, 2]),
                        lambda: t.add_all([0, 1], [0]), lambda: t.merge(Confusion(3)), lambda: t.add(0, 2),
                        lambda: t.add_count(2, 0, 5), lambda: t.add_all([0, TOP], [0, 0])):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                refused()
            self.assertEqual(e.exception.operation, TABLE)
            self.assertEqual((t.bytes(), t.counts, t.items), before)
        with self.assertRaises(fastwsp.OutsideDomain):
            t.add_all([0, 1, 1.0], [0, 0, 0])
        self.assertEqual((t.bytes(), t.counts, t.items), before)


class Refusals(unittest.TestCase):
    def test_a_table_has_one_to_1024_classes_and_a_class_is_below_that_number(self):
        for classes in (0, 1025, TOP):
            for call in (lambda: Confusion(classes), lambda: confusion([], [], classes)):
                with self.assertRaises(fastwsp.OutsideDomain) as e:
                    call()
                self.assertEqual(e.exception.operation, TABLE)
        t = Confusion(2)
        for label in (2, 1024, TOP):
            for call in (lambda: t.add(label, 0), lambda: t.add(0, label), lambda: t.add_count(label, 0, 1),
                         lambda: t.add_count(0, label, 0), lambda: t.add_all([label], [0]),
                         lambda: t.add_all([0], [label]), lambda: t.count(label, 0), lambda: t.count(0, label),
                         lambda: t.class_(label), lambda: confusion([label], [0], 2),
                         lambda: confusion([0], [label], 2)):
                with self.assertRaises(fastwsp.OutsideDomain) as e:
                    call()
                self.assertEqual(e.exception.operation, TABLE)
        self.assertEqual((t.items, t.counts), (0, [0, 0, 0, 0]))
        self.assertIs(check_confusion([TOP], [0], t), False)

    def test_lists_of_different_lengths_and_tables_of_different_classes_are_refused(self):
        t = Confusion(2)
        for call in (lambda: t.add_all([0], []), lambda: confusion([0], [], 2), lambda: confusion([], [1], 2),
                     lambda: check_confusion([0], [], t), lambda: check_confusion([], [0, 1], t),
                     lambda: t.merge(Confusion(3)), lambda: Confusion(3).merge(t)):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, TABLE)

    def test_class_counts_that_do_not_sum_within_64_bits_are_refused(self):
        for counts in ((TOP, 1, 0), (TOP, 0, 1), (1, TOP, 0), (2**63, 2**63, 0), (TOP, TOP, TOP)):
            with self.assertRaises(fastwsp.Overflow) as e:
                ClassCounts(*counts)
            self.assertEqual(e.exception.operation, COUNTS)
        most = ClassCounts(2**63, 2**63 - 1, 0)
        self.assertEqual((most.precision, most.recall, most.f1), (F(2**63, TOP), 1, F(2**64, 2**64 + 2**63 - 1)))
        self.assertEqual(shares(ClassCounts(0, 0, 0)), (None, None, None))
        self.assertEqual(shares(ClassCounts(0, TOP, 0)), (0, None, 0))
        self.assertNotEqual(ClassCounts(1, 2, 3), ClassCounts(1, 3, 2))
        with self.assertRaises(TypeError):
            ClassMean()

    def test_what_is_not_a_count_is_refused_as_the_reader_of_a_whole_number_refuses_it(self):
        t = confusion([0, 1], [0, 0], 2)
        for value, error in NOT_COUNTS:
            for call in (lambda: Confusion(value), lambda: t.add(value, 0), lambda: t.add(0, value),
                         lambda: t.add_count(value, 0, 1), lambda: t.add_count(0, value, 1),
                         lambda: t.add_count(0, 0, value), lambda: t.add_all([value], [0]),
                         lambda: t.add_all([0], [value]), lambda: t.count(value, 0), lambda: t.count(0, value),
                         lambda: t.class_(value), lambda: confusion([value], [0], 2),
                         lambda: confusion([0], [value], 2), lambda: confusion([0], [0], value),
                         lambda: check_confusion([value], [0], t), lambda: check_confusion([0], [value], t),
                         lambda: ClassCounts(value, 0, 0), lambda: ClassCounts(0, value, 0),
                         lambda: ClassCounts(0, 0, value)):
                with self.assertRaises(error) as e:
                    call()
                self.assertEqual(e.exception.operation, "a count")
        self.assertEqual(t, confusion([0, 1], [0, 0], 2))

    def test_a_mean_that_does_not_fit_an_exact_fraction_is_refused(self):
        a, b, c = 2**62 - 57, 2**62 - 87, 2**62 - 117
        cells = [(0, 0, 1), (1, 0, a - 1), (1, 1, 1), (2, 1, b - 1), (2, 2, 1), (0, 2, c - 1)]
        t = table(3, cells)
        self.assertEqual((t.items, [t.class_(i).precision for i in range(3)]),
                         (13835058055282163451, [F(1, a), F(1, b), F(1, c)]))
        with self.assertRaises(fastwsp.Overflow) as e:
            t.mean_precision()
        self.assertEqual(e.exception.operation, MEAN)
        turned = table(3, [(g, tr, n) for tr, g, n in cells])
        with self.assertRaises(fastwsp.Overflow) as e:
            turned.mean_recall()
        self.assertEqual(e.exception.operation, MEAN)
        # Each row of the table sums to one of the three numbers too, so its recalls do not sum either.
        with self.assertRaises(fastwsp.Overflow) as e:
            t.mean_recall()
        self.assertEqual(e.exception.operation, MEAN)
        # The sum fits and so does the mean over the two defined classes; the mean over all three does not.
        x, y = 9223372036854775807, 9223372036854775803
        t = table(3, [(0, 0, 1), (1, 0, x - 1), (1, 1, 1), (2, 1, y - 1)])
        self.assertEqual((t.items, [t.class_(i).precision for i in range(3)]),
                         (18446744073709551610, [F(1, x), F(1, y), None]))
        with self.assertRaises(fastwsp.Overflow) as e:
            t.mean_precision()
        self.assertEqual(e.exception.operation, MEAN)


class Bytes(unittest.TestCase):
    def test_a_table_reads_back_from_its_bytes_and_its_digest_names_them(self):
        t = confusion([0, 1], [0, 0], 2)
        text = b"record 15\nscore-confusion\nclasses 1\n2\nitems 1\n2\ncell 5\n0 0 1\ncell 5\n1 0 1\n"
        self.assertEqual((t.bytes(), form(2, 2, [(0, 0, 1), (1, 0, 1)])), (text, text))
        self.assertIsInstance(t.bytes(), bytes)
        self.assertEqual(t.digest(), hashlib.sha256(text).hexdigest())
        self.assertEqual((Confusion.read(text), Confusion.read(text).digest()), (t, t.digest()))
        self.assertEqual(Confusion.read(form(1, TOP, [(0, 0, TOP)])).items, TOP)
        self.assertEqual(Confusion.read(form(1024, 3, [(1023, 1023, 3)])).count(1023, 1023), 3)

    def test_what_does_not_read_back_is_refused(self):
        good = form(2, 2, [(0, 0, 1), (1, 0, 1)])
        bad = {
            "nothing": b"",
            "a cell of none": form(2, 0, [(0, 0, 0)]),
            "cells out of order": form(2, 2, [(1, 0, 1), (0, 0, 1)]),
            "a cell twice": form(2, 2, [(0, 0, 1), (0, 0, 1)]),
            "cells that do not sum to the items": form(2, 3, [(0, 0, 1), (1, 0, 1)]),
            "no class": form(0, 0, []),
            "too many classes": form(1025, 0, []),
            "a true class that is not the table's": form(2, 1, [(2, 0, 1)]),
            "a given class that is not the table's": form(2, 1, [(0, 2, 1)]),
            "a cell of two numbers": field("record", "score-confusion") + field("classes", "2") + field("items", "1")
            + field("cell", "0 1"),
            "a cell of four numbers": field("record", "score-confusion") + field("classes", "2") + field("items", "1")
            + field("cell", "0 0 1 1"),
            "a count with a zero before it": form(2, 1, [(0, 0, "01")]),
            "a count with a sign": form(2, 1, [(0, 0, "+1")]),
            "items past 64 bits": form(1, TOP + 1, [(0, 0, TOP + 1)]),
            "cells that sum past 64 bits": form(2, 0, [(0, 0, TOP), (0, 1, 1)]),
            "another record": good.replace(b"score-confusion", b"score-confusiom"),
            "bytes after the end": good + b"\n",
            "a field after the cells": good + field("items", "2"),
            "half of it": good[: len(good) // 2],
            "the fields in another order": field("record", "score-confusion") + field("items", "0")
            + field("classes", "2"),
        }
        for name, data in bad.items():
            with self.subTest(name=name):
                with self.assertRaises(fastwsp.OutsideDomain) as e:
                    Confusion.read(data)
                self.assertEqual(e.exception.operation, READ)


class Checker(unittest.TestCase):
    def test_every_forged_table_is_refused_and_the_true_one_passes(self):
        truth, given = [0, 0, 0, 1, 1, 1, 2, 2], [0, 0, 1, 1, 1, 1, 0, 1]
        true = confusion(truth, given, 3)
        self.assertIs(check_confusion(truth, given, true), True)
        self.assertIs(check_confusion(truth, given, Confusion.read(true.bytes())), True)
        # A table of more classes with the same cells is the table of the same lists.
        wider = table(4, [(0, 0, 2), (0, 1, 1), (1, 1, 3), (2, 0, 1), (2, 1, 1)])
        self.assertIs(check_confusion(truth, given, wider), True)
        forged = {
            "one cell higher and another lower": table(3, [(0, 0, 3), (1, 1, 3), (2, 0, 1), (2, 1, 1)]),
            "the transposed input": confusion(given, truth, 3),
            "one item more": table(3, [(0, 0, 2), (0, 1, 1), (1, 1, 4), (2, 0, 1), (2, 1, 1)]),
            "one item fewer": table(3, [(0, 0, 2), (0, 1, 1), (1, 1, 2), (2, 0, 1), (2, 1, 1)]),
            "another input of the same size": confusion([0] * 8, [0] * 8, 3),
            "the empty table": Confusion(3),
            "classes not above every label": table(2, [(0, 0, 3), (0, 1, 1), (1, 1, 3), (1, 0, 1)]),
        }
        for name, claim in forged.items():
            with self.subTest(name=name):
                self.assertIs(check_confusion(truth, given, claim), False)
        self.assertIs(check_confusion([], [], Confusion(1)), True)
        self.assertIs(check_confusion([], [], true), False)
        most = table(2, [(0, 0, TOP)])
        self.assertIs(check_confusion([0], [0], most), False)
        self.assertEqual(most.items, TOP)


PAIRS, PAIRS_READ = "pairs in order", "pairs in order read from bytes"


def pairs_field(name, value):
    return field(name, str(value))


def pairs_form(high, low, greater, tied, less):
    """The bytes of pairs in order, written field by field as the design gives them."""
    return (field("record", "score-pairs-in-order") + pairs_field("high", high) + pairs_field("low", low)
            + pairs_field("greater", greater) + pairs_field("tied", tied) + pairs_field("less", less))


def by_pairs(high, low):
    """The three counts by comparing every pair."""
    return (sum(1 for h in high for x in low if h > x), sum(1 for h in high for x in low if h == x),
            sum(1 for h in high for x in low if h < x))


def counted(p):
    return p.greater, p.tied, p.less, p.high, p.low


def arrangements(n, m):
    """Mann and Whitney's U over every arrangement of n x's and m y's at the places 0 to n + m - 1, counted as pairs
    in order with the x's the high side."""
    out = []
    for xs in itertools.combinations(range(n + m), n):
        ys = [p for p in range(n + m) if p not in xs]
        out.append(pairs_in_order(list(xs), ys).greater)
    return out


class PairsVectors(unittest.TestCase):
    def test_the_worked_pairs(self):
        cases = [([3, 5, 5, 9], [1, 5, 7], (6, 2, 4), F(7, 12)), ([2, 3], [1, 1, 0], (6, 0, 0), F(1)),
                 ([0], [1, 2], (0, 0, 2), F(0)), ([4, 4], [4, 4, 4], (0, 6, 0), F(1, 2)),
                 ([], [1, 2], (0, 0, 0), None), ([], [], (0, 0, 0), None),
                 ([1, 2, 3, 4], [1, 2, 3, 4], (6, 4, 6), F(1, 2)),
                 ([2**127 - 1, -2**127], [-2**127, 2**127 - 1, 0], (2, 2, 2), F(1, 2)),
                 ([F(1, 2)], [F(1, 3), F(1, 2), F(2, 3)], (1, 1, 1), F(1, 2))]
        for high, low, (g, t, less), share in cases:
            with self.subTest(high=high, low=low):
                p = pairs_in_order(high, low)
                self.assertEqual(counted(p), (g, t, less, len(high), len(low)))
                self.assertEqual((p.twice, p.share), (2 * g + t, share))
                self.assertEqual(p.bytes(), pairs_form(len(high), len(low), g, t, less))
                self.assertEqual(p.digest(), hashlib.sha256(p.bytes()).hexdigest())
                self.assertEqual(PairsInOrder.read(p.bytes()), p)
                self.assertIs(check_pairs(high, low, p, len(high) * len(low)), True)
        p = PairsInOrder(6, 2, 4, 4, 3)
        self.assertEqual(p.digest(), "28dabb998986d3577a03733f5544503b688add22a78e7eb8bfd243a23ed27b97")
        self.assertEqual(repr(p), "PairsInOrder(greater=6, tied=2, less=4, high=4, low=3)")

    def test_the_most_pairs_a_value_holds(self):
        fold = PairsFold()
        fold.add_high_count(1, 2**63 - 1)
        fold.add_low_count(F(0), 2**63)
        p = fold.result()
        self.assertEqual(counted(p), (2**126 - 2**63, 0, 0, 2**63 - 1, 2**63))
        self.assertEqual((p.twice, p.share), (2**127 - 2**64, F(1)))
        self.assertEqual(PairsInOrder.read(p.bytes()), p)
        fold.add_high(1)
        with self.assertRaises(fastwsp.Overflow) as e:
            fold.result()
        self.assertEqual(e.exception.operation, PAIRS)
        side = PairsFold()
        side.add_low_count(-1, TOP)
        self.assertEqual((side.low, side.high, side.scores), (TOP, 0, 1))
        self.assertEqual(counted(side.result()), (0, 0, 0, 0, TOP))
        self.assertIsNone(side.result().share)

    def test_mann_and_whitney_1947(self):
        # Page 60: x1x2x3x4x5y1x6y2y3y4y5y6 has one y before an x, U = 1, and P(U <= 1) = .002 for six of each.
        p = pairs_in_order([1, 2, 3, 4, 5, 7], [6, 8, 9, 10, 11, 12])
        self.assertEqual((p.greater, p.tied, p.share), (1, 0, F(1, 36)))
        self.assertEqual(pairs_in_order([1, 2, 3, 4, 5, 6], [7, 8, 9, 10, 11, 12]).greater, 0)
        # Page 51: U = mn + m(m + 1)/2 - T, with T the sum of the ranks of the y's.
        self.assertEqual(36 + 21 - sum([6, 8, 9, 10, 11, 12]), 1)
        for n in range(0, 6):
            for m in range(0, 6):
                for xs in itertools.combinations(range(1, n + m + 1), n):
                    ys = [r for r in range(1, n + m + 1) if r not in xs]
                    self.assertEqual(pairs_in_order(list(xs), ys).greater, m * n + m * (m + 1) // 2 - sum(ys))
        # Table I, pages 52 to 54, for n = m: each printed figure is the exact share of U not larger than that
        # tabulated, rounded to three places; at n = m = 8, U = 3, 7/12870 is printed .001.
        printed = {3: [50, 100, 200, 350, 500, 650], 4: [14, 29, 57, 100, 171, 243, 343, 443, 557],
                   5: [4, 8, 16, 28, 48, 75, 111, 155, 210, 274, 345, 421, 500, 579],
                   6: [1, 2, 4, 8, 13, 21, 32, 47, 66, 90, 120, 155, 197, 242, 294, 350, 409, 469, 531],
                   7: [0, 1, 1, 2, 3, 6, 9, 13, 19, 27, 36, 49, 64, 82, 104, 130, 159, 191, 228, 267, 310, 355, 402,
                       451, 500, 549],
                   8: [0, 0, 0, 1, 1, 1, 2, 3, 5, 7, 10, 14, 19, 25, 32, 41, 52, 65, 80, 97, 117, 139, 164, 191, 221,
                       253, 287, 323, 360, 399, 439, 480, 520]}
        for n, column in printed.items():
            us = arrangements(n, n)
            for u, figure in enumerate(column):
                share = F(sum(1 for x in us if x <= u), len(us))
                self.assertTrue(abs(share - F(figure, 1000)) <= F(1, 2000), (n, u))
        # Equations (2) and (5): the mean of U is nm/2 and the mean of (U - nm/2)^2 is nm(n + m + 1)/12.
        for n in range(1, 6):
            for m in range(1, 6):
                us = arrangements(n, m)
                self.assertEqual(F(sum(us), len(us)), F(n * m, 2))
                self.assertEqual(F(sum((u - F(n * m, 2)) ** 2 for u in us), len(us)), F(n * m * (n + m + 1), 12))


class PairsLaws(unittest.TestCase):
    def test_the_laws_on_every_small_input(self):
        lists = [list(t) for n in range(4) for t in itertools.product(range(3), repeat=n)]
        self.assertEqual(len(lists), 40)
        for high in lists:
            for low in lists:
                p = pairs_in_order(high, low)
                g, t, less = by_pairs(high, low)
                h, w = len(high), len(low)
                self.assertEqual(counted(p), (g, t, less, h, w))
                self.assertEqual(g + t + less, h * w)
                self.assertEqual(p.twice, 2 * g + t)
                if h * w:
                    self.assertEqual(p.share * 2 * h * w, p.twice)
                    self.assertTrue(0 <= p.share <= 1)
                else:
                    self.assertIsNone(p.share)
                back = pairs_in_order(low, high)
                self.assertEqual(counted(back), (less, t, g, w, h))
                if h * w:
                    self.assertEqual(p.share + back.share, 1)
                shift = [x + F(-7, 3) for x in high], [x + F(-7, 3) for x in low]
                self.assertEqual(pairs_in_order(*shift), p)
                self.assertEqual(pairs_in_order([2 * x for x in high], [2 * x for x in low]), p)
                self.assertEqual(counted(pairs_in_order([-x for x in high], [-x for x in low])), (less, t, g, h, w))
                self.assertEqual(PairsInOrder.read(p.bytes()), p)
                self.assertEqual(PairsInOrder(g, t, less, h, w), p)
                self.assertIs(check_pairs(high, low, p, h * w), True)
                for forged in ((g + 1, t, less - 1), (g - 1, t + 1, less), (g, t + 1, less - 1), (less, t, g)):
                    if min(forged) < 0:
                        continue
                    claim = PairsInOrder(*forged, h, w)
                    self.assertIs(check_pairs(high, low, claim, h * w), claim == p)
                self.assertIs(check_pairs(high, low, PairsInOrder(0, 0, (h + 1) * w, h + 1, w), 2**32 - 1), False)
            if high:
                self.assertEqual(pairs_in_order(high, [x + 3 for x in high]).share, 0)
                self.assertEqual(pairs_in_order([x + 3 for x in high], high).share, 1)
                self.assertEqual(pairs_in_order([1] * len(high), [1, 1]).share, F(1, 2))

    def test_a_fold_cut_anywhere_merges_to_the_same_pairs(self):
        stream = [(True, 3), (False, 1), (True, 5), (False, 5), (True, 5), (False, 7), (True, 9), (False, F(5))]

        def fold_of(items):
            f = PairsFold()
            for high, score in items:
                (f.add_high if high else f.add_low)(score)
            return f

        whole = fold_of(stream)
        for cut in range(len(stream) + 1):
            left, right = fold_of(stream[:cut]), fold_of(stream[cut:])
            other = fold_of(stream[cut:])
            left.merge(right)
            other.merge(fold_of(stream[:cut]))
            self.assertEqual(left, whole)
            self.assertEqual(other, whole)
        self.assertEqual(fold_of(stream[::-1]), whole)
        self.assertEqual(counted(whole.result()), (7, 4, 5, 4, 4))
        self.assertEqual(repr(whole), "PairsFold(high=4, low=4, scores=5)")
        by_one, by_count = PairsFold(), PairsFold()
        for _ in range(5):
            by_one.add_high(F(2, 3))
            by_one.add_low(F(1, 3))
        by_count.add_high_count(F(2, 3), 5)
        by_count.add_low_count(F(1, 3), 5)
        by_count.add_high_count(9, 0)
        by_count.add_low_count(-9, 0)
        self.assertEqual(by_one, by_count)
        self.assertEqual(by_count.scores, 2)


class PairsRefusals(unittest.TestCase):
    def test_the_most_distinct_scores_and_one_more(self):
        full = PairsFold()
        for i in range(65536):
            full.add_high(i)
        self.assertEqual(full.scores, 65536)
        for call in (lambda: full.add_high(65536), lambda: full.add_low(65536),
                     lambda: full.add_high_count(65536, TOP), lambda: full.add_low_count(F(1, 2), 1)):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.operation, PAIRS)
        other = PairsFold()
        other.add_low(-1)
        with self.assertRaises(fastwsp.OutsideDomain):
            full.merge(other)
        self.assertEqual((full.scores, full.high, full.low), (65536, 65536, 0))
        full.add_low(0)
        full.add_low_count(65536, 0)
        self.assertEqual((full.scores, full.low), (65536, 1))
        self.assertEqual(pairs_in_order(list(range(65536)), [0]).tied, 1)
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            pairs_in_order(list(range(65536)), [65536])
        self.assertEqual(str(e.exception), "pairs in order is not defined here: a fold holds at most 65536 distinct "
                                           "scores, and 65536 would be one more")

    def test_a_side_past_64_bits_and_pairs_at_2_to_the_126(self):
        fold = PairsFold()
        fold.add_high_count(1, TOP)
        fold.add_low_count(1, TOP)
        for call in (lambda: fold.add_high(1), lambda: fold.add_low(2), lambda: fold.add_high_count(3, 1),
                     lambda: fold.merge(fold), lambda: fold.result()):
            with self.assertRaises(fastwsp.Overflow) as e:
                call()
            self.assertEqual(e.exception.operation, PAIRS)
        self.assertEqual((fold.high, fold.low, fold.scores), (TOP, TOP, 1))
        with self.assertRaises(fastwsp.Overflow):
            PairsInOrder(0, 0, 0, 2**63, 2**63)
        self.assertEqual(PairsInOrder(2**126 - 2**63, 0, 0, 2**63 - 1, 2**63).greater, 2**126 - 2**63)
        for counts in ((1, 0, 0, 1, 2), (0, 0, 3, 1, 2), (2**128 - 1, 2, 0, 1, 1)):
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                PairsInOrder(*counts)
            self.assertEqual(e.exception.operation, PAIRS)

    def test_the_checker_s_budget_is_refused_before_any_pair_is_compared(self):
        claim = pairs_in_order([1, 2], [1, 2])
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            check_pairs([1, 2], [1, 2], claim, 3)
        self.assertEqual(e.exception.budget, 3)
        self.assertIs(check_pairs([1, 2], [1, 2], claim, 4), True)
        self.assertIs(check_pairs([], [], pairs_in_order([], []), 0), True)
        self.assertIs(check_pairs([2, 1], [1, 2], claim, 2**32 - 1), True)
        self.assertIs(check_pairs([1, 2], [1, 2], PairsInOrder(2, 1, 1, 2, 2), 4), False)

    def test_bytes_that_do_not_read_back_are_refused(self):
        good = pairs_form(1, 2, 1, 0, 1)
        self.assertEqual(PairsInOrder.read(good), PairsInOrder(1, 0, 1, 1, 2))
        bad = {"empty": b"", "not fields": b"not fields", "another record": field("record", "score-confusion"),
               "a field missing": good[:-len(pairs_field("less", 1))],
               "counts that do not sum": pairs_form(1, 2, 1, 0, 0),
               "a leading zero": pairs_form("01", 2, 1, 0, 1), "a sign": pairs_form("+1", 2, 1, 0, 1),
               "a side past 64 bits": pairs_form(2**64, 0, 0, 0, 0),
               "pairs at 2^126": pairs_form(2**63, 2**63, 0, 0, 0), "a field more": good + field("more", "1"),
               "a byte short": good[:-1]}
        for name, data in bad.items():
            with self.subTest(name), self.assertRaises(fastwsp.OutsideDomain) as e:
                PairsInOrder.read(data)
            self.assertEqual(e.exception.operation, PAIRS_READ)

    def test_a_float_score_is_inexact_and_what_is_not_a_count_is_refused_as_a_count_is(self):
        fold = PairsFold()
        claim = pairs_in_order([], [])
        for call in (lambda: fold.add_high(0.5), lambda: fold.add_low(0.5), lambda: fold.add_high_count(0.5, 1),
                     lambda: fold.add_low_count(0.5, 1), lambda: pairs_in_order([0.5], []),
                     lambda: pairs_in_order([], [1.0]), lambda: check_pairs([0.5], [], claim, 0),
                     lambda: check_pairs([], [0.5], claim, 0)):
            with self.assertRaises(fastwsp.InexactRefused):
                call()
        for value, error in NOT_COUNTS:
            for call in (lambda: fold.add_high_count(1, value), lambda: fold.add_low_count(1, value),
                         lambda: PairsInOrder(0, 0, 0, value, 0), lambda: PairsInOrder(0, 0, 0, 0, value)):
                with self.assertRaises(error) as e:
                    call()
                self.assertEqual(e.exception.operation, "a count")
        wide = [(v, err) for v, err in NOT_COUNTS if v != 2**64 and v != 2**127 - 1] + [(2**128, fastwsp.Overflow)]
        for value, error in wide:
            for call in (lambda: PairsInOrder(value, 0, 0, 0, 0), lambda: PairsInOrder(0, value, 0, 0, 0),
                         lambda: PairsInOrder(0, 0, value, 0, 0), lambda: check_pairs([], [], claim, value)):
                with self.assertRaises(error):
                    call()
        with self.assertRaises(fastwsp.Overflow):
            check_pairs([], [], claim, 2**32)
        self.assertEqual((fold.high, fold.low, fold.scores), (0, 0, 0))


# --- held to a plain reference written apart (tests/reference/score.py) ---------------------------------------


def _reference():
    spec = importlib.util.spec_from_file_location(
        "reference_score", Path(__file__).resolve().parent / "reference" / "score.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


REF = _reference()
REF_SHARES = (("mean_precision", REF.precision), ("mean_recall", REF.recall), ("mean_f1", REF.f1))


def cells_of(t):
    """A table of the package as the reference holds one: the cells above 0 by `(truth, given)`."""
    k = t.classes
    return {(i // k, i % k): n for i, n in enumerate(t.counts) if n}


def of_cells(classes, cells):
    t = Confusion(classes)
    for (truth, given), n in cells.items():
        t.add_count(truth, given, n)
    return t


def kind_of(call):
    """The name of the refusal a call ends in, or its value."""
    try:
        return "value", call()
    except fastwsp.Refused as refusal:
        return type(refusal).__name__, None


def reference_kind(call):
    try:
        return "value", call()
    except REF.Refusal as refusal:
        return refusal.kind, None


class AgainstThePlainReference(unittest.TestCase):
    """The built package against tests/reference/score.py, on every small input and on answers forged."""

    def held(self, t, cells, k):
        """Every reading of a table is the reference's: counts, shares, means, bytes, digest."""
        self.assertEqual(cells_of(t), cells)
        self.assertEqual((t.classes, t.items, t.agreed), (k, REF.items(cells), REF.agreed(cells)))
        self.assertEqual(t.pooled, REF.pooled(cells))
        for c in range(k):
            counts = REF.class_counts(cells, k, c)
            got = t.class_(c)
            self.assertEqual((got.both, got.given_only, got.true_only), counts)
            self.assertEqual(
                (got.precision, got.recall, got.f1), (REF.precision(*counts), REF.recall(*counts), REF.f1(*counts))
            )
            self.assertEqual(t.count(c, c), counts[0])
        for name, share in REF_SHARES:
            m = getattr(t, name)()
            self.assertEqual((m.sum, m.defined, m.classes, m.over_defined, m.over_all), REF.mean(cells, k, share))
        data = t.bytes()
        self.assertEqual(data, REF.table_bytes(cells, k))
        self.assertEqual(t.digest(), REF.table_digest(cells, k))
        self.assertEqual(Confusion.read(data), t)

    def test_every_pair_of_short_label_lists_is_counted_as_the_reference_counts_it(self):
        seen = 0
        for k, longest in ((2, 5), (3, 4)):
            for n in range(longest + 1):
                lists = [list(labels) for labels in itertools.product(range(k), repeat=n)]
                for truth in lists:
                    for given in lists:
                        t = confusion(truth, given, k)
                        self.held(t, REF.table(truth, given, k), k)
                        self.assertIs(check_confusion(truth, given, t), True)
                        seen += 1
        self.assertEqual(seen, 1365 + 7381)

    def test_every_small_table_reads_as_the_reference_reads_it_and_keeps_the_laws(self):
        seen = 0
        for k, top in ((2, 5), (3, 2)):
            places = [(t, g) for t in range(k) for g in range(k)]
            orders = list(itertools.permutations(range(k)))
            for counts in itertools.product(range(top + 1), repeat=k * k):
                cells = {place: n for place, n in zip(places, counts) if n}
                t = of_cells(k, cells)
                self.held(t, cells, k)
                seen += 1
                # Transposed, precision and recall change places and F1, agreed and pooled stay (law 6).
                flipped = of_cells(k, REF.transpose(cells))
                for c in range(k):
                    a, b = t.class_(c), flipped.class_(c)
                    self.assertEqual((a.precision, a.recall, a.f1), (b.recall, b.precision, b.f1))
                self.assertEqual((flipped.agreed, flipped.pooled), (t.agreed, t.pooled))
                # Relabelled by any permutation, every mean and pooled stay (law 7).
                means = [REF.mean(cells, k, share) for _, share in REF_SHARES]
                for order in orders[1:]:
                    moved = REF.relabel(cells, order)
                    self.assertEqual([REF.mean(moved, k, share) for _, share in REF_SHARES], means)
                    self.assertEqual(REF.pooled(moved), REF.pooled(cells))
                turned = of_cells(k, REF.relabel(cells, orders[-1]))
                for (name, _), mean_ in zip(REF_SHARES, means):
                    m = getattr(turned, name)()
                    self.assertEqual((m.sum, m.defined, m.classes, m.over_defined, m.over_all), mean_)
                # Each mean both ways (law 7), and the two macro numbers (law 9).
                for total, defined, classes, over_defined, over_all in means:
                    self.assertEqual(over_all * classes, total)
                    if over_defined is not None:
                        self.assertEqual(over_defined * defined, total)
                        self.assertLessEqual(over_all, over_defined)
                    else:
                        self.assertEqual((total, defined), (0, 0))
                p, r, f = means[0][4], means[1][4], means[2][4]
                if p + r > 0:
                    self.assertGreaterEqual(2 * p * r / (p + r), f)
        self.assertEqual(seen, 1296 + 19683)

    def test_every_small_claim_is_judged_as_the_reference_judges_it(self):
        """Every pair of lists of up to three labels over two classes, against every table with cells 0 to 3."""
        places = [(t, g) for t in range(2) for g in range(2)]
        claims = []
        for counts in itertools.product(range(4), repeat=4):
            cells = {place: n for place, n in zip(places, counts) if n}
            claims.append((cells, of_cells(2, cells), of_cells(3, cells), of_cells(1, {(0, 0): counts[0]})))
        judged = accepted = 0
        for n in range(4):
            lists = [list(labels) for labels in itertools.product(range(2), repeat=n)]
            for truth in lists:
                for given in lists:
                    for cells, two, three, one in claims:
                        want = REF.check(truth, given, 2, cells)
                        self.assertIs(check_confusion(truth, given, two), want)
                        # The same cells among three classes are the table of the same lists there.
                        self.assertIs(check_confusion(truth, given, three), REF.check(truth, given, 3, cells))
                        self.assertIs(check_confusion(truth, given, three), want)
                        # A claim of one class is right only where every label is 0.
                        self.assertIs(
                            check_confusion(truth, given, one), REF.check(truth, given, 1, cells_of(one))
                        )
                        judged += 1
                        accepted += want
        self.assertEqual((judged, accepted), (85 * 256, 85))

    def test_a_forged_table_is_refused_and_the_true_one_passes(self):
        truth, given = [0, 0, 1, 2, 2, 1, 0], [0, 1, 1, 2, 0, 1, 0]
        true = confusion(truth, given, 3)
        cells = REF.table(truth, given, 3)
        self.assertIs(check_confusion(truth, given, true), True)  # the control
        self.assertIs(REF.check(truth, given, 3, cells), True)
        # The same cells among more classes: the table of the same lists there, accepted.
        self.assertIs(check_confusion(truth, given, of_cells(4, cells)), True)
        self.assertIs(check_confusion(truth, given, of_cells(1024, cells)), True)
        places = [(t, g) for t in range(3) for g in range(3)]
        forged = 0
        # One cell one higher and another one lower, the totals kept: every such pair of cells.
        for up in places:
            for down in places:
                if up != down and cells.get(down, 0) > 0:
                    moved = dict(cells)
                    moved[up] = moved.get(up, 0) + 1
                    moved[down] -= 1
                    self.assertIs(REF.check(truth, given, 3, moved), False)
                    self.assertIs(check_confusion(truth, given, of_cells(3, moved)), False)
                    forged += 1
        # Another number of items: one cell one higher, one cell one lower.
        for place in places:
            more = dict(cells)
            more[place] = more.get(place, 0) + 1
            self.assertIs(check_confusion(truth, given, of_cells(3, more)), False)
            forged += 1
            if cells.get(place, 0):
                fewer = dict(cells)
                fewer[place] -= 1
                self.assertIs(check_confusion(truth, given, of_cells(3, fewer)), False)
                forged += 1
        self.assertEqual(forged, 5 * 8 + 9 + 5)
        # The table of the transposed input, of another input of the same size, of a part and of the lists twice.
        self.assertIs(check_confusion(truth, given, confusion(given, truth, 3)), False)
        self.assertIs(check_confusion(truth, given, confusion(truth, truth, 3)), False)
        self.assertIs(check_confusion(truth, given, confusion(truth[:-1], given[:-1], 3)), False)
        self.assertIs(check_confusion(truth, given, confusion(truth + truth, given + given, 3)), False)
        self.assertIs(check_confusion(truth, given, Confusion(3)), False)
        # A table whose classes are not above every label, whatever its cells.
        self.assertIs(check_confusion(truth, given, of_cells(2, {(0, 0): 7})), False)
        self.assertIs(check_confusion([0, 2], [0, 0], of_cells(2, {(0, 0): 2})), False)
        self.assertIs(check_confusion([0, 0], [0, 2], of_cells(2, {(0, 0): 2})), False)
        # A claim of the largest counts is judged, never trusted and never a panic.
        top = of_cells(2, {(0, 0): TOP})
        self.assertIs(check_confusion([0], [0], top), False)
        self.assertIs(check_confusion([], [], top), False)
        self.assertIs(check_confusion([], [], Confusion(1)), True)
        # Lists of two lengths are refused before anything is judged.
        for a, b in (([0], []), ([], [0]), ([0, 1], [0])):
            with self.assertRaises(fastwsp.OutsideDomain):
                check_confusion(a, b, true)
            self.assertEqual(reference_kind(lambda a=a, b=b: REF.check(a, b, 3, cells))[0], "OutsideDomain")

    def test_every_changed_byte_reads_as_the_reference_reads_it(self):
        tables = (
            (3, {(0, 0): 2, (0, 1): 1, (1, 1): 3, (2, 0): 1, (2, 1): 1}),
            (1, {}),
            (2, {(0, 0): TOP}),
            (12, {(10, 11): 10, (11, 0): 9}),
        )
        letters = b"0123456789 \n-+a"
        read = refused = 0
        for k, cells in tables:
            data = REF.table_bytes(cells, k)
            self.assertEqual(of_cells(k, cells).bytes(), data)
            forged = {data[:cut] for cut in range(len(data))} | {data + bytes([b]) for b in letters}
            for at in range(len(data)):
                forged |= {data[:at] + bytes([b]) + data[at + 1 :] for b in letters}
                forged |= {data[:at] + bytes([b]) + data[at:] for b in b"0 \n"}
                forged.add(data[:at] + data[at + 1 :])
            forged.discard(data)
            for bad in sorted(forged):
                want = reference_kind(lambda bad=bad: REF.table_read(bad))
                got = kind_of(lambda bad=bad: Confusion.read(bad))
                self.assertEqual(got[0], want[0], bad)
                if want[0] == "value":
                    self.assertEqual((cells_of(got[1]), got[1].classes), want[1], bad)
                    self.assertEqual(got[1].bytes(), bad)
                    read += 1
                else:
                    refused += 1
        self.assertGreater(read, 0)
        self.assertGreater(refused, 1000)

    def test_bytes_the_reference_refuses_by_name(self):
        f = REF.field
        head = f("record", "score-confusion")
        refused = (
            b"",
            head,
            head + f("classes", "2"),
            head + f("classes", "0") + f("items", "0"),
            head + f("classes", "1025") + f("items", "0"),
            head + f("classes", "2") + f("items", "0") + f("cell", "0 0 0"),
            head + f("classes", "2") + f("items", "2") + f("cell", "0 1 1") + f("cell", "0 0 1"),
            head + f("classes", "2") + f("items", "2") + f("cell", "0 0 1") + f("cell", "0 0 1"),
            head + f("classes", "2") + f("items", "3") + f("cell", "0 0 1") + f("cell", "0 1 1"),
            head + f("classes", "2") + f("items", "1") + f("cell", "0 2 1"),
            head + f("classes", "2") + f("items", "1") + f("cell", "2 0 1"),
            head + f("classes", "02") + f("items", "0"),
            head + f("classes", "2") + f("items", "00"),
            head + f("classes", "2") + f("items", "1") + f("cell", "0 0 01"),
            head + f("classes", "2") + f("items", "1") + f("cell", "0 0 1") + b"\n",
            head + f("classes", "2") + f("items", str(TOP + 1)) + f("cell", "0 0 " + str(TOP + 1)),
            head + f("classes", "2") + f("items", str(TOP + 1)) + f("cell", "0 0 " + str(TOP)) + f("cell", "0 1 1"),
            f("record", "score-pairs-in-order") + f("classes", "2") + f("items", "0"),
            head + f("items", "0") + f("classes", "2"),
        )
        for bad in refused:
            self.assertEqual(reference_kind(lambda bad=bad: REF.table_read(bad))[0], "OutsideDomain", bad)
            with self.assertRaises(fastwsp.OutsideDomain, msg=bad):
                Confusion.read(bad)

    def test_the_largest_counts_and_the_sums_that_do_not_fit_are_the_reference_s(self):
        a, b, c = 2**62 - 57, 2**62 - 87, 2**62 - 117
        x, y = 2**63 - 1, 2**63 - 5
        tables = (
            (2, {(0, 0): TOP}),
            (2, {(0, 1): TOP}),
            (2, {(1, 0): TOP - 1, (1, 1): 1}),
            (3, {(0, 0): 1, (1, 0): a - 1, (1, 1): 1, (2, 1): b - 1, (2, 2): 1, (0, 2): c - 1}),
            (3, {(0, 0): 1, (1, 0): x - 1, (1, 1): 1, (2, 1): y - 1}),
            (4, {(0, 0): 1, (1, 0): x - 1, (1, 1): 1, (2, 1): y - 1}),
            (2, {(0, 0): 1, (1, 0): x - 1, (1, 1): 1, (0, 1): y - 1}),
            (3, {(0, 0): 2**61 - 1, (1, 1): 2**62 - 1, (2, 2): 2**63 - 1, (0, 1): 1, (1, 2): 1, (2, 0): 1}),
        )
        overflowed = 0
        for k, cells in tables:
            for cells in (cells, REF.transpose(cells)):
                t = of_cells(k, cells)
                self.assertEqual(cells_of(t), cells)
                self.assertEqual((t.items, t.agreed, t.pooled), (REF.items(cells), REF.agreed(cells), REF.pooled(cells)))
                for c_ in range(k):
                    counts = REF.class_counts(cells, k, c_)
                    got = t.class_(c_)
                    self.assertEqual((got.both, got.given_only, got.true_only), counts)
                    self.assertEqual(
                        (got.precision, got.recall, got.f1),
                        (REF.precision(*counts), REF.recall(*counts), REF.f1(*counts)),
                    )
                for name, share in REF_SHARES:
                    want = reference_kind(lambda: REF.mean(cells, k, share))
                    got = kind_of(lambda: getattr(t, name)())
                    self.assertEqual(got[0], want[0], (k, cells, name))
                    if want[0] == "value":
                        m = got[1]
                        self.assertEqual((m.sum, m.defined, m.classes, m.over_defined, m.over_all), want[1])
                    else:
                        overflowed += 1
                self.assertEqual(t.bytes(), REF.table_bytes(cells, k))
                self.assertEqual(Confusion.read(t.bytes()), t)
        self.assertGreater(overflowed, 3)

    def test_renaming_the_classes_can_turn_a_mean_into_a_refusal_and_never_into_another_value(self):
        # Precisions 3/7, 1/a, 1/b and 4/7 in the order of the classes: they sum to 1 + 1/a + 1/b, which fits, but
        # the first three are brought to the denominator 7ab, which is past 127 bits.
        a, b = 2**62 - 57, 2**63 - 25
        cells = {(0, 0): 3, (1, 0): 4, (1, 1): 1, (2, 1): a - 1, (2, 2): 1, (0, 2): b - 1, (3, 3): 4, (0, 3): 3}
        t = of_cells(4, cells)
        self.assertEqual([t.class_(c).precision for c in range(4)], [F(3, 7), F(1, a), F(1, b), F(4, 7)])
        with self.assertRaises(fastwsp.Overflow) as e:
            t.mean_precision()
        self.assertEqual(e.exception.operation, MEAN)
        total = 1 + F(1, a) + F(1, b)
        self.assertLess(7 * a * b, 2**128)
        self.assertGreater(7 * a * b, 2**127)
        self.assertLess(4 * a * b, 2**127)
        given = 0
        for order in itertools.permutations(range(4)):
            moved = REF.relabel(cells, order)
            want = reference_kind(lambda: REF.mean(moved, 4, REF.precision))
            got = kind_of(lambda: of_cells(4, moved).mean_precision())
            self.assertEqual(got[0], want[0], order)
            if got[0] == "value":
                m = got[1]
                self.assertEqual(
                    (m.sum, m.defined, m.classes, m.over_defined, m.over_all), (total, 4, 4, total / 4, total / 4)
                )
                given += 1
        self.assertTrue(0 < given < 24, given)

    def test_a_step_is_refused_over_its_common_multiple_where_the_reduced_sum_would_fit(self):
        # Precisions 1/(p q0), 1/(p q1) and u/(p q2), p a prime below 2^20 and each q a prime below 2^41, u chosen so
        # that p divides the numerator of the three summed. The exact sum is N/(q0 q1 q2), 123 bits below, and the
        # reference, which reduces every step, gives it; the package takes the last step over p q0 q1 q2, 143 bits,
        # before it is reduced, and refuses in every order of the classes. A refusal, never another value.
        p, qs, us = 1048573, (2199023255531, 2199023255521, 2199023255497), (1, 1, 672147)
        cells = {}
        for c in range(3):
            cells[(c, c)] = us[c]
            cells[((c + 1) % 3, c)] = p * qs[c] - us[c]
        shares = [F(us[c], p * qs[c]) for c in range(3)]
        total = sum(shares)
        self.assertEqual(total.denominator, qs[0] * qs[1] * qs[2])
        self.assertLess(total.denominator.bit_length(), 128)
        self.assertGreater(p * qs[0] * qs[1] * qs[2], 2**127)
        for order in itertools.permutations(range(3)):
            moved = REF.relabel(cells, order)
            t = of_cells(3, moved)
            self.assertEqual(sorted(t.class_(c).precision for c in range(3)), sorted(shares))
            self.assertEqual(REF.mean(moved, 3, REF.precision)[0], total)
            with self.assertRaises(fastwsp.Overflow) as e:
                t.mean_precision()
            self.assertEqual(e.exception.operation, MEAN)


if __name__ == "__main__":
    unittest.main()
