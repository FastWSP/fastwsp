"""The measure stratum from Python: the aim a programmer is handed, the exact re-score, and the statistics of a
comparison: standard errors, the false gain of choosing the best, width against depth, the gains of a run, and BM25.

Each closed form is checked against its formula computed here with `Fraction`, and each value is the one the npm
package's tests pin, so the three languages are held to the same answers. The vectors are D5's reference, its hot unit
(unit 3) and its output bias (row 0), on the split drawn with seed 20261204.
"""
import math
import random
import unittest
from decimal import Decimal, localcontext
from fractions import Fraction as F

import fastwsp
from fastwsp import InexactRefused, OutsideDomain
from fastwsp.ground.num import log2_fixed
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.oracle import Aim, Budget, Host, rescore_exact
from fastwsp.measure.rank import Collection
from fastwsp.measure.stat import (Gains, depth, gains, offer, random_pick, random_pick_cases, se, se_paired,
                                  se_paired_variance, se_variance, selection_gain, width)
from fastwsp.search.arm import no_edit, reference

SEED = 20261204


class Oracle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.parts = split(cls.table, SEED, 16)
        cls.ref = cls.table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def test_the_aim_shares_the_host_s_budget(self):
        host = Host(self.table, self.parts, Budget(2))
        aim = host.aim
        self.assertIsInstance(aim, Aim)
        self.assertEqual(aim.evaluate(self.ref), (F(1), []))
        self.assertEqual(aim.evaluate(self.hot), (F(109, 255), []))
        self.assertEqual((host.calls, host.remaining, aim.calls, aim.remaining), (2, 0, 2, 0))
        with self.assertRaises(fastwsp.BudgetSpent):
            aim.evaluate(self.ref)

    def test_the_exact_re_score_is_the_share_decided_right(self):
        self.assertEqual(rescore_exact(self.ref, self.table.points), 1)
        self.assertEqual(rescore_exact(self.hot, self.table.points), F(7, 16))
        self.assertEqual(rescore_exact(plant(self.ref, "output_bias", row=0), self.table.points), F(11, 32))


class Statistics(unittest.TestCase):
    def test_the_standard_error_and_its_square(self):
        p, m = F(1, 2), 100
        self.assertEqual(se_variance(p, m), p * (1 - p) / m)
        self.assertEqual(se(p, m), 0.05)
        self.assertEqual(se_variance(F(3, 4), 12), F(1, 64))
        with self.assertRaises(fastwsp.InexactRefused):
            se(0.5, 100)

    def test_the_paired_standard_error_and_its_square(self):
        for w, l, m in [(3, 1, 10), (7, 2, 128)]:
            want = (w + l - F((w - l) ** 2, m)) / m**2
            self.assertEqual(se_paired_variance(w, l, m), want)
            self.assertAlmostEqual(se_paired(w, l, m), math.sqrt(want), places=15)
        # NB §8.1: 7 won and 2 lost on one batch of 128 items.
        self.assertEqual(se_paired_variance(7, 2, 128), F(1127, 2097152))

    def test_the_false_gain_of_choosing_the_best_of_k(self):
        gain, bound = selection_gain(4, F(1, 2), 20, 10, 1)
        self.assertEqual((gain, bound), (F(4, 25), 0.1861648705529517))
        self.assertAlmostEqual(bound, math.sqrt(2 * math.log(4)) * se(F(1, 2), 20), places=15)
        self.assertEqual(selection_gain(4, F(1, 2), 20, 10, 1), (gain, bound))

    def test_width_is_the_offer_and_depth_revises_one_candidate(self):
        q, rho = F(1, 2), F(1, 4)
        for k in range(1, 6):
            self.assertEqual(offer(q, k), 1 - (1 - q) ** k)
            self.assertEqual(width(q, k), offer(q, k))
            self.assertEqual(depth(q, rho, k), 1 - (1 - q) * (1 - rho) ** (k - 1))
        self.assertEqual((width(q, 3), depth(q, rho, 3), depth(q, 0, 3)), (F(7, 8), F(23, 32), q))

    def test_a_pick_at_random_scores_the_share_right(self):
        self.assertEqual(random_pick(F(1, 3), 5), F(1, 3))
        self.assertEqual(random_pick_cases([(1, 2), (0, 3)]), F(1, 4))
        self.assertEqual(random_pick_cases([(2, 3)]), F(2, 3))
        with self.assertRaises(fastwsp.OutsideDomain):
            random_pick_cases([(3, 2)])


class Gained(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        table = from_rule("D5", SEED)
        cls.parts = split(table, SEED, 16)
        cls.table, cls.ref = table, table.reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def host(self, calls):
        return Host(self.table, self.parts, Budget(calls))

    def test_the_gains_of_one_run_and_of_several(self):
        fields = lambda g: (g.seen, g.true, g.held_out, g.in_place, g.recovery, g.full, g.runs)
        ran = reference(self.host(8), self.hot, self.ref)
        g = gains(ran)
        self.assertIsInstance(g, Gains)
        self.assertEqual(fields(g), (None, F(146, 255), F(69, 130), F(69, 130), F(1), 1, 1))
        both = gains([no_edit(self.host(8), self.hot), ran])
        self.assertEqual(fields(both), (None, F(73, 255), F(69, 260), F(69, 260), F(1, 2), 1, 2))
        with self.assertRaises(fastwsp.OutsideDomain):
            gains([])


class BM25(unittest.TestCase):
    """RANK-BM25, Robertson & Zaragoza (2009) eq. 3.15 with the weight of eq. 3.3: the collection a fold of its counts,
    each score the floor of every term's weight at 2^f with log2_fixed's logarithm, checked against that definition
    with Fraction and against the real score, its logarithm to sixty digits."""

    DOCS = [[0, 1, 2, 0], [1, 3, 4], [0, 4, 4, 4, 2], [5], [1, 2, 3, 6, 6]]

    @staticmethod
    def collection(docs):
        c = Collection()
        for d in docs:
            c.add(d)
        return c

    def test_a_collection_is_a_fold_of_its_counts(self):
        rng = random.Random(20261219)
        for _ in range(100):
            docs = [[rng.randrange(9) for _ in range(rng.randrange(12))] for _ in range(rng.randrange(12))]
            c = self.collection(docs)
            self.assertEqual((c.documents, c.length), (len(docs), sum(map(len, docs))))
            self.assertEqual([c.containing(t) for t in range(10)], [sum(t in d for d in docs) for t in range(10)])
            self.assertEqual(c.terms, len({t for d in docs for t in d}))
            # Any order of the same documents, split anywhere and merged, is the same collection.
            shuffled = docs[:]
            rng.shuffle(shuffled)
            cut = rng.randrange(len(docs) + 1)
            left, right = self.collection(shuffled[:cut]), self.collection(shuffled[cut:])
            left.merge(right)
            self.assertEqual(left, c)
            empty = Collection()
            empty.merge(c)
            self.assertEqual(empty, c)

    def test_bm25_is_the_floor_of_each_terms_weight_and_within_three_units_a_term_of_the_real_score(self):
        rng = random.Random(20261220)
        for _ in range(150):
            terms = rng.randint(1, 10)
            docs = [[rng.randrange(terms) for _ in range(rng.randrange(25))] for _ in range(rng.randint(1, 15))]
            c = self.collection(docs)
            if not c.length:
                continue
            query = [rng.randrange(terms + 2) for _ in range(rng.randint(1, 6))]
            k1, b, f = F(rng.randint(0, 25), 10), F(rng.randint(0, 4), 4), rng.choice([0, 8, 16, 24])
            n_docs, total = c.documents, c.length
            for d in docs:
                got = c.bm25(query, d, k1, b, f)
                want, real = 0, Decimal(0)
                for t in query:
                    tf = d.count(t)
                    if not tf:
                        continue
                    n = c.containing(t)
                    ratio = F(2 * (n_docs - n) + 1, 2 * n + 1)
                    part = F(tf * total) / (k1 * (1 - b) * total + k1 * b * len(d) * n_docs + tf * total)
                    want += math.floor(log2_fixed(ratio, f) * part)
                    with localcontext() as ctx:
                        ctx.prec = 60
                        log2 = (Decimal(ratio.numerator).ln() - Decimal(ratio.denominator).ln()) / Decimal(2).ln()
                        real += log2 * (2 ** f) * Decimal(part.numerator) / Decimal(part.denominator)
                self.assertEqual(got, want)
                with localcontext() as ctx:
                    ctx.prec = 60
                    self.assertTrue(real - 3 * len(query) < got <= real + Decimal("1e-40"), (got, real))

    def test_bm25_pins_and_refusals(self):
        c = self.collection(self.DOCS)
        self.assertEqual((c.documents, c.length, c.terms), (5, 18, 7))
        self.assertEqual([c.bm25([0, 4, 6], d, F(6, 5), F(3, 4), 16) for d in self.DOCS],
                         [19280, 15518, 33449, 0, 58519])
        self.assertEqual([c.bm25([0, 4, 6], d, 2, F(1, 2), 24) for d in self.DOCS],
                         [3961999, 2874391, 6937014, 0, 12117535])
        # k1 = 0 weighs each present term by its logarithm alone; terms in more than half the collection weigh below
        # 0; a document outside the collection is scored by the collection's counts.
        self.assertEqual(c.bm25([1, 1, 2], self.DOCS[4], 0, 1, 16), -95439)
        self.assertEqual(c.bm25([0, 4, 6], [0, 4, 6, 9], F(6, 5), F(3, 4), 16), 72823)
        self.assertEqual(c.bm25([], self.DOCS[0], 1, 0, 16), 0)
        for args in [(F(-1, 2), F(3, 4), 16), (1, F(5, 4), 16), (1, -1, 16), (1, 0, 49)]:
            with self.assertRaises(OutsideDomain):
                c.bm25([0], [0], *args)
        with self.assertRaises(OutsideDomain):
            Collection().bm25([0], [0], 1, 0, 16)
        # A collection of no terms has average length 0: B is defined only where b = 0, and k1 = 0 needs no B.
        blank = self.collection([[], []])
        self.assertEqual(blank.bm25([0], [], 1, F(1, 2), 16), 0)
        with self.assertRaises(OutsideDomain):
            blank.bm25([0], [0], 1, F(1, 2), 16)
        r = log2_fixed(5, 16)
        self.assertEqual((blank.bm25([0], [0], 0, F(1, 2), 16), blank.bm25([0], [0], 1, 0, 16)), (r, r // 2))
        with self.assertRaises(InexactRefused):
            c.bm25([0], [0], 1.2, F(3, 4), 16)
        self.assertEqual(repr(c), "Collection(documents=5, length=18, terms=7)")


if __name__ == "__main__":
    unittest.main()
