"""Each count that exists in list form has a fold beside it: the caller adds items one at a time, as lists or as blocks,
merges folds, reads the result at any point, and writes the fold's state as ledger fields to resume it. With every item
kept the result is the list form's, exactly; what a fold discards is counted; and the report part never teaches."""

import hashlib
import random
import unittest
from collections import Counter
from fractions import Fraction

from fastwsp import OutsideDomain, Overflow
from fastwsp.ground.block import Block
from fastwsp.ground.text import parse
from fastwsp.law.table import AgreementFold, SupportFold, agreement, support
from fastwsp.make.data import Lookup, NaiveBayesFold, ObservedFold, from_points, from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.rank import Collection
from fastwsp.measure.stat import (InterCoderFold, Reply, Selective, SelectiveFold, SelectiveLeanFold,
                                  SelectivePairedFold, TwoWayFold, selective, selective_lean, selective_paired)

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


def fields(data):
    """The (name, value) pairs of bytes written field by field."""
    out, at = [], 0
    while at < len(data):
        space = data.index(b" ", at)
        lf = data.index(b"\n", space)
        n = int(data[space + 1:lf])
        out.append((data[at:space].decode(), data[lf + 1:lf + 1 + n].decode()))
        at = lf + 2 + n
    return out


def written(pairs):
    return b"".join(f"{n} {len(v.encode())}\n".encode() + v.encode() + b"\n" for n, v in pairs)


def counters(fold):
    """The (input, class) counts a fold keeping the k commonest holds, and its drops, read from its bytes."""
    held, drops = {}, 0
    for name, value in fields(fold.bytes()):
        if name == "count":
            *x, y, n = map(int, value.split(" "))
            held[(tuple(x), y)] = n
        elif name == "drops":
            drops = int(value)
    return held, drops


class Agreement(unittest.TestCase):
    def test_a_fold_is_agreement_over_the_points_it_keeps(self):
        t, broken = d5()
        for mode in ("exact", "float", None):
            one = AgreementFold(broken, mode, None)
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

    def test_its_bytes_read_back_with_values_at_the_ends_of_i128(self):
        least, most = -2**127, 2**127 - 1
        f = ObservedFold([[least, 0, most]], ["n", "y"])
        f.add_all([([least], 1), ([most], 0), ([0], 1)], "aim")
        self.assertIn(str(least).encode(), f.bytes())
        self.assertEqual(ObservedFold.read(f.bytes()).bytes(), f.bytes())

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

    def test_the_k_commonest_merge_as_the_book_merges_them(self):
        """Agarwal, Cormode, Huang, Phillips, Wei & Yi (2012), section 2, Theorem 1: k = 2, the counts {a: 5, b: 3}
        and {a: 2, c: 4} add to {a: 7, b: 3, c: 4}; the third largest, 3, comes off every count, and drops grows by
        it. While nothing is dropped, a merge is one pass over both streams."""
        domain, classes = [[0, 1, 2]], ["n", "y"]
        a, b, c = ([0], 0), ([1], 0), ([2], 1)

        def of(points):
            f = ObservedFold(domain, classes, keep="commonest 2")
            f.add_all(points, "aim")
            return f

        left = of([a] * 5 + [b] * 3)
        left.merge(of([a] * 2 + [c] * 4))
        self.assertEqual(counters(left), ({((0,), 0): 4, ((2,), 1): 1}, 3))
        self.assertEqual((left.seen, left.kept), (14, 5))
        r = left.result()
        self.assertEqual((r.default, r.ceiling, r.slack), (0, Fraction(5, 14), Fraction(9, 14)))
        self.assertEqual(ObservedFold.read(left.bytes()).bytes(), left.bytes())
        same = of([a] * 2 + [b])
        same.merge(of([b] * 2))
        self.assertEqual(same.bytes(), of([a] * 2 + [b] * 3).bytes())

    def test_the_k_commonest_merged_in_any_order_keep_their_bounds(self):
        """Over random streams cut into parts and merged in random order, every fold keeps one pass's bounds: a count
        at most drops under its true count, an item seen more than seen / (k + 1) times held, at most k held, and
        (k + 1) * drops <= seen - kept."""
        rng = random.Random(SEED)
        domain, classes = [[0, 1, 2, 3]] * 2, ["a", "b", "c"]
        merges = 0
        for _ in range(150):
            k = rng.randint(1, 8)
            draws = [min(rng.randrange(48) for _ in range(rng.randint(1, 4))) for _ in range(rng.randint(1, 120))]
            stream = [([i % 4, i // 4 % 4], i // 16) for i in draws]
            ends = sorted([0, len(stream)] + [rng.randint(0, len(stream)) for _ in range(rng.randint(0, 5))])
            parts = []
            for lo, hi in zip(ends, ends[1:]):
                f = ObservedFold(domain, classes, keep=f"commonest {k}")
                f.add_all(stream[lo:hi], "aim")
                parts.append((f, Counter((tuple(x), y) for x, y in stream[lo:hi])))
            while len(parts) > 1:
                f, t = parts.pop(rng.randrange(len(parts)))
                g, u = parts[rng.randrange(len(parts))]
                g.merge(f)
                u.update(t)
                merges += 1
                self.keeps_its_bounds(g, u, k)
            self.keeps_its_bounds(*parts[0], k)
        self.assertGreater(merges, 150)

    def keeps_its_bounds(self, f, truth, k):
        held, drops = counters(f)
        seen = sum(truth.values())
        self.assertEqual((f.seen, f.kept), (seen, sum(held.values())))
        self.assertLessEqual(len(held), k)
        self.assertLessEqual((k + 1) * drops, seen - f.kept)
        for item, n in truth.items():
            got = held.get(item, 0)
            self.assertTrue(0 <= n - got <= drops, (item, n, got, drops))
            if n * (k + 1) > seen:
                self.assertGreater(got, 0, (item, n, seen))
        self.assertEqual(ObservedFold.read(f.bytes()).bytes(), f.bytes())

    def test_a_merge_past_the_largest_count_is_refused_and_changes_nothing(self):
        top = 2**64 - 1
        big = ObservedFold.read(written([("record", "observed-fold"), ("keep", "commonest 1"), ("values", "0 1"),
                                         ("class", "n"), ("class", "y"), ("totals", f"{top} 0"),
                                         ("drops", str(top // 2)), ("seen", str(top))]))
        one = ObservedFold([[0, 1]], ["n", "y"], keep="commonest 1")
        one.add([1], 1, "aim")
        was = big.bytes()
        with self.assertRaisesRegex(Overflow, "an observed fold"):
            big.merge(one)
        self.assertEqual((big.bytes(), big.seen), (was, top))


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


class FoldLaw(unittest.TestCase):
    """The fold law over every fold and every policy it keeps by, as lib/rust/tests/folds.rs holds it in Rust. For a
    stream cut in three, a, b and c its pieces folded, e the empty fold and one the fold of the whole stream: e·a = a =
    a·e, and by what the fold keeps, every item or only what a filter matches: (a·b)·c = a·(b·c), a·b = b·a and a·b·c =
    one; the last w: the same in order, and a cut where the order changes the fold; the k commonest: a·b = b·a, and a
    cut where a·b·c is not one pass. Equality is of the state: the bytes where a fold writes them, == where it does
    not."""

    COMMUTES, IN_ORDER, BOUNDED = "commutes", "in order", "bounded"
    N = 24

    def law(self, name, form, step, empty, add):
        n = self.N

        def of(lo, hi):
            f = empty()
            for i in range(lo, hi):
                add(f, i)
            return f

        def joined(f, *others):
            for g in others:
                f.merge(g)
            return f

        def same(f, g):
            return f.bytes() == g.bytes() if hasattr(f, "bytes") else f == g

        one = of(0, n)
        places = sorted(set(range(0, n + 1, step)) | {n})
        order_matters = not_one = False
        for k, i in enumerate(places):
            for j in places[k:]:
                at = f"{name}, cut at {i} and {j}"
                self.assertTrue(same(joined(empty(), of(0, i)), of(0, i)), f"{at}: e·a = a")
                self.assertTrue(same(joined(of(0, i), empty()), of(0, i)), f"{at}: a·e = a")
                ab, ba = joined(of(0, i), of(i, j)), joined(of(i, j), of(0, i))
                commutes = same(ab, ba)
                left = joined(ab, of(j, n))
                if form == self.BOUNDED:
                    self.assertTrue(commutes, f"{at}: a·b = b·a")
                    not_one |= not same(left, one)
                    continue
                self.assertTrue(same(left, joined(of(0, i), joined(of(i, j), of(j, n)))), f"{at}: (a·b)·c = a·(b·c)")
                self.assertTrue(same(left, one), f"{at}: a·b·c = one pass")
                if form == self.COMMUTES:
                    self.assertTrue(commutes, f"{at}: a·b = b·a")
                order_matters |= not commutes
        if form == self.IN_ORDER:
            self.assertTrue(order_matters, f"{name}: no cut where the order matters")
        if form == self.BOUNDED:
            self.assertTrue(not_one, f"{name}: no cut where a merge is not one pass")

    def draws(self, seed, length, below):
        rng = random.Random(seed)
        return [rng.randrange(below) for _ in range(length)]

    def test_an_agreement_fold_is_a_commutative_monoid_under_each_policy_it_takes(self):
        net = parse("arch 2-2 linear\nL1.W[:, :] = [1, -1, -1, 1]\nL1.b[:] = [0, 0]")
        d = self.draws(11, 3 * self.N, 5)
        for mode in ("exact", "float"):
            for keep in ("all", "only class 1", "only outcome right", "only outcome wrong class 0"):
                self.law(f"agreement {mode} {keep}", self.COMMUTES, 3, lambda: AgreementFold(net, mode, keep),
                         lambda f, i: f.add(d[3 * i:3 * i + 2], d[3 * i + 2] % 2))

    def test_a_support_fold_commutes_over_all_and_keeps_its_order_over_the_last_w(self):
        net = parse("arch 2-3 linear\nL1.W[:, :] = [1, 0, 0, 1, 1, 1]")
        d = self.draws(13, 3 * self.N, 3)
        for keep, form in (("all", self.COMMUTES), ("last 1", self.IN_ORDER), ("last 5", self.IN_ORDER)):
            self.law(f"support {keep}", form, 3, lambda: SupportFold(net, [[0, 1, 2]] * 2, 2, keep),
                     lambda f, i: f.add(d[3 * i:3 * i + 2], d[3 * i + 2] % 2))

    def test_an_observed_fold_keeps_the_law_its_policy_names(self):
        domain, classes = [[0, 1, 2]] * 2, ["a", "b", "c"]
        pairs = self.draws(17, 2 * self.N, 9)
        d = [min(pairs[2 * i], pairs[2 * i + 1]) for i in range(self.N)]  # skewed, so the commonest have some to drop
        roles = ["aim", "select"]  # the report part never teaches
        role = self.draws(19, self.N, 2)
        for keep, form in (("all", self.COMMUTES), ("only role aim", self.COMMUTES), ("only class 1", self.COMMUTES),
                           ("only role select class 0", self.COMMUTES), ("last 1", self.IN_ORDER),
                           ("last 7", self.IN_ORDER), ("commonest 1", self.BOUNDED), ("commonest 3", self.BOUNDED)):
            self.law(f"observed {keep}", form, 2, lambda: ObservedFold(domain, classes, keep),
                     lambda f, i: f.add([d[i] % 3, d[i] // 3 % 3], d[i] // 3 % 3, roles[role[i]]))

    def test_the_selective_folds_are_commutative_monoids_under_each_policy_they_take(self):
        d = self.draws(23, 3 * self.N, 6)

        def answer(v):
            return v % 3 if v < 4 else None

        for keep in ("all", "only form ask", "only outcome right", "only class 2",
                     "only form answer outcome wrong class 1"):
            self.law(f"selective {keep}", self.COMMUTES, 3, lambda: SelectiveFold(keep),
                     lambda f, i: f.add(answer(d[3 * i]), d[3 * i + 1] % 3))
        for keep in ("all", "only class 0"):
            self.law(f"paired {keep}", self.COMMUTES, 3, lambda: SelectivePairedFold(keep),
                     lambda f, i: f.add(answer(d[3 * i]), answer(d[3 * i + 1]), d[3 * i + 2] % 3))

        def reply(v, w):
            if v < 3:
                return Reply("answer", w % 3)
            return Reply("ask", w % 3, tie=w % 2 == 0) if v == 3 else Reply("ask") if v == 4 else Reply("nothing")

        for keep in ("all", "only form ask", "only form nothing", "only outcome wrong", "only class 1"):
            self.law(f"lean {keep}", self.COMMUTES, 3, lambda: SelectiveLeanFold(keep),
                     lambda f, i: f.add(reply(d[3 * i], d[3 * i + 1]), d[3 * i + 2] % 3))

    def test_the_count_folds_with_no_policy_are_commutative_monoids(self):
        d = self.draws(29, 6 * self.N, 7)

        def doc(i):
            return [v % 6 for v in d[6 * i + 1:6 * i + 1 + d[6 * i] % 4]]

        self.law("naive Bayes", self.COMMUTES, 2, lambda: NaiveBayesFold(6, 3),
                 lambda f, i: f.add(doc(i), d[6 * i + 5] % 3))
        self.law("collection", self.COMMUTES, 2, Collection, lambda f, i: f.add(doc(i)))
        self.law("two-way", self.COMMUTES, 2, lambda: TwoWayFold(3),
                 lambda f, i: f.add_row([Fraction(d[6 * i + j] - 3, 1 + d[6 * i + 3 + j]) for j in range(3)]))
        self.law("inter-coder", self.COMMUTES, 2, lambda: InterCoderFold(4),
                 lambda f, i: f.add(d[6 * i] % 4, d[6 * i + 1] % 4))


if __name__ == "__main__":
    unittest.main()
