"""Each count that exists in list form has a fold beside it: the caller adds items one at a time, as lists or as blocks,
merges folds, reads the result at any point, and writes the fold's state as ledger fields to resume it. With every item
kept the result is the list form's, exactly; what a fold discards is counted; and the report part never teaches."""

import hashlib
import unittest
from fractions import Fraction

from fastwsp import OutsideDomain
from fastwsp.ground.block import Block
from fastwsp.law.table import AgreementFold, SupportFold, agreement, support
from fastwsp.make.data import Lookup, ObservedFold, from_points, from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.stat import (Reply, Selective, SelectiveFold, SelectiveLeanFold, SelectivePairedFold, selective,
                                  selective_lean, selective_paired)

SEED = 20261204


def sha(data):
    return hashlib.sha256(data).hexdigest()


def d5():
    t = from_rule("D5")
    return t, plant(t.reference, "output_bias", row=0)


def blocks(points):
    """Labelled points as two blocks: the inputs, of shape [n, inputs], and the classes, of shape [n]."""
    xs = Block.from_rationals([len(points), len(points[0][0])], [v for x, _ in points for v in x])
    return xs, Block.from_i32([len(points)], [y for _, y in points])


def labelled(n):
    """Points on two inputs of 0..3 and three classes, with conflicts."""
    return [([i % 4, i // 4 % 4], (i % 4 + i // 4 % 4 + (i % 7 == 0)) % 3) for i in range(n)]


class Agreement(unittest.TestCase):
    def test_a_fold_is_agreement_over_the_points_it_keeps(self):
        t, broken = d5()
        for mode in ("exact", "float"):
            one = AgreementFold(broken, mode)
            for x, y in t.points:
                one.add(x, y)
            self.assertEqual(one.result(), agreement(broken, t.points, mode))
            self.assertEqual((one.seen, one.kept, one.keep), (512, 512, "all"))
            block = AgreementFold(broken, mode)
            block.add_all(t.points)
            self.assertEqual(block.bytes(), one.bytes())
            stacked = AgreementFold(broken, mode)
            stacked.add_block(*blocks(t.points))
            self.assertEqual(stacked.bytes(), one.bytes())
            left, right = AgreementFold(broken, mode), AgreementFold(broken, mode)
            left.add_all(t.points[:200])
            right.add_all(t.points[200:])
            left.merge(right)
            self.assertEqual(left.digest(), one.digest())
            resumed = AgreementFold.read(one.bytes())
            resumed.add_all(t.points[:50])
            one.add_all(t.points[:50])
            self.assertEqual(resumed.bytes(), one.bytes())
            self.assertEqual(one.digest(), sha(one.bytes()))

    def test_a_filter_keeps_one_class_and_counts_the_rest(self):
        t, broken = d5()
        f = AgreementFold(broken, keep="only class 2")
        f.add_all(t.points)
        twos = [p for p in t.points if p[1] == 2]
        self.assertEqual(f.result(), agreement(broken, twos))
        self.assertEqual((f.seen, f.kept), (512, len(twos)))
        self.assertEqual(f.digest(), "cad38f28759d2788f988b03df7c2e73a2cdabd38612e6612f379318286a10029")

    def test_what_it_refuses(self):
        t, _ = d5()
        with self.assertRaisesRegex(OutsideDomain, "it keeps all or only what matches, not commonest 2"):
            AgreementFold(t.reference, keep="commonest 2")
        with self.assertRaisesRegex(OutsideDomain, "its items carry no role"):
            AgreementFold(t.reference, keep="only role aim")
        with self.assertRaisesRegex(OutsideDomain, "the criteria are written once each"):
            AgreementFold(t.reference, keep="only class 1 outcome right")
        f = AgreementFold(t.reference)
        with self.assertRaisesRegex(OutsideDomain, "there are no points"):
            f.result()
        xs, ys = blocks(t.points[:3])
        with self.assertRaisesRegex(OutsideDomain, "the points are a block of shape 3x3 and the class list one of shape 2"):
            f.add_block(xs, Block.from_i32([2], [0, 1]))
        with self.assertRaisesRegex(OutsideDomain, "class 1 is -1; it is a whole number from 0"):
            f.add_block(xs, Block.from_i32([3], [0, -1, 2]))
        self.assertEqual(f.seen, 0)


class Support(unittest.TestCase):
    def test_a_fold_is_support_over_the_parts_given(self):
        t, _ = d5()
        s = split(t, SEED)
        parts = [s.aim, s.select, s.report]
        f = SupportFold(t.reference, t.domain, 3)
        for p, part in enumerate(parts):
            f.add_all(part, p)
        self.assertEqual(f.result(), support(t.reference, t.domain, parts))
        self.assertEqual((f.seen, f.kept), (512, 512))
        self.assertEqual(SupportFold.read(f.bytes()).bytes(), f.bytes())

    def test_the_last_w_points(self):
        t, _ = d5()
        f = SupportFold(t.reference, t.domain, 1, keep="last 10")
        for x, _ in t.points:
            f.add(x, 0)
        self.assertEqual(f.result(), support(t.reference, t.domain, [t.points[-10:]]))
        self.assertEqual((f.seen, f.kept, f.keep), (512, 10, "last 10"))
        with self.assertRaisesRegex(OutsideDomain, "it keeps all or the last w, not commonest 3"):
            SupportFold(t.reference, t.domain, 1, keep="commonest 3")


class Teaching(unittest.TestCase):
    def test_counting_then_compiling_gives_the_observed_lookup(self):
        domain, classes, points = [[0, 1, 2, 3]] * 2, ["a", "b", "c"], labelled(100)
        want = from_points(domain, classes, points)
        f = ObservedFold(domain, classes)
        f.add_all(points[:60], "aim")
        for x, y in points[60:]:
            f.add(x, y, "select")
        stacked = ObservedFold(domain, classes)
        stacked.add_block(*blocks(points[:60]), "aim")
        stacked.add_block(*blocks(points[60:]), "select")
        self.assertEqual(stacked.bytes(), f.bytes())
        with self.assertRaisesRegex(OutsideDomain, "class 0 is 3; it is a whole number from 0 to 2"):
            stacked.add_block(blocks(points[:1])[0], Block.from_i32([1], [3]), "aim")
        with self.assertRaisesRegex(OutsideDomain, "the report part never teaches"):
            stacked.add_block(*blocks(points[:1]), "report")
        self.assertEqual(stacked.seen, 100)
        got = f.result()
        self.assertIsInstance(got, Lookup)
        self.assertEqual((got.rules, got.default, got.reference, got.ceiling, got.conflicts),
                         (want.table.rules, want.table.default, want.table.reference, want.ceiling, want.conflicts))
        self.assertEqual(got.slack, 0)
        back = ObservedFold.read(f.bytes())
        self.assertEqual(back.result().ceiling, want.ceiling)
        self.assertEqual(f.digest(), sha(f.bytes()))

    def test_the_report_part_never_teaches(self):
        f = ObservedFold([[0, 1]], ["no", "yes"])
        with self.assertRaisesRegex(OutsideDomain, "the report part never teaches"):
            f.add([0], 1, "report")
        with self.assertRaisesRegex(OutsideDomain, "the report part never teaches"):
            ObservedFold([[0, 1]], ["no", "yes"], keep="only role report")
        with self.assertRaisesRegex(OutsideDomain, "is no role"):
            f.add([0], 1, "teacher")
        self.assertEqual(f.seen, 0)

    def test_the_k_commonest_say_how_far_they_may_be_off(self):
        domain, classes, points = [[0, 1, 2, 3]] * 2, ["a", "b", "c"], labelled(200)
        truth = from_points(domain, classes, points).ceiling
        f = ObservedFold(domain, classes, keep="commonest 5")
        f.add_all(points, "aim")
        r = f.result()
        self.assertEqual(r.slack, Fraction(f.seen - f.kept, f.seen))
        self.assertLessEqual(r.ceiling, truth)
        self.assertLessEqual(truth, r.ceiling + r.slack)
        self.assertLessEqual(len(r.rules), 5)
        with self.assertRaisesRegex(OutsideDomain, "do not merge"):
            f.merge(f)


class Counts(unittest.TestCase):
    answers = [None if i % 4 == 0 else (i // 2 % 3 if i % 4 < 3 else (i // 2 + 1) % 3) for i in range(60)]
    others = [None if i % 5 == 0 else (i // 2 % 3 if i % 5 < 3 else (i // 2 + 2) % 3) for i in range(60)]
    key = [i // 2 % 3 for i in range(60)]

    def test_a_selective_fold_is_selective(self):
        f = SelectiveFold()
        f.add_all(self.answers, self.key)
        want = selective(self.answers, self.key)
        got = f.result()
        self.assertIsInstance(got, Selective)
        self.assertEqual((got.right, got.wrong, got.asked, got.coverage, got.risk),
                         (want.right, want.wrong, want.asked, want.coverage, want.risk))
        asks = SelectiveFold(keep="only form ask")
        for a, k in zip(self.answers, self.key):
            asks.add(a, k)
        self.assertEqual((asks.result().asked, asks.kept, asks.seen), (15, 15, 60))
        self.assertEqual(SelectiveFold.read(asks.bytes()).bytes(), asks.bytes())

    def test_a_paired_fold_is_selective_paired(self):
        f = SelectivePairedFold()
        f.add_all(self.answers, self.others, self.key)
        self.assertEqual(f.result(), selective_paired(self.answers, self.others, self.key))
        g = SelectivePairedFold()
        for a, b, k in zip(self.answers, self.others, self.key):
            g.add(a, b, k)
        self.assertEqual(g.digest(), f.digest())

    def test_a_lean_fold_keeps_its_policy_and_its_bytes(self):
        replies = [Reply("answer", 0), Reply("ask", 2), Reply("ask", 0, tie=True), Reply("nothing"),
                   Reply("ask"), Reply("answer", 1)]
        key = [0, 2, 1, 1, 0, 0]
        f = SelectiveLeanFold()
        f.add_all(replies, key)
        self.assertEqual(f.result().top_right, selective_lean(replies, key).top_right)
        self.assertEqual((f.items, f.seen, f.kept, f.keep), (6, 6, 6, "all"))
        asks = SelectiveLeanFold("only form ask")
        asks.add_all(replies, key)
        self.assertEqual((asks.seen, asks.kept, asks.result().asked), (6, 3, 3))
        self.assertEqual(repr(asks), 'SelectiveLeanFold(seen=6, kept=3, keep="only form ask")')
        back = SelectiveLeanFold.read(asks.bytes())
        self.assertEqual(back.bytes(), asks.bytes())
        with self.assertRaisesRegex(OutsideDomain, "the folds are declared differently"):
            f.merge(asks)


if __name__ == "__main__":
    unittest.main()
