"""The measure stratum from Python: the aim a programmer is handed, the exact re-score, and the statistics of a
comparison: standard errors, the false gain of choosing the best, width against depth, the gains of a run, BM25,
Fisher's two-way analysis of variance, the permutation test, Cohen's kappa and Scott's pi, and information gain.

Each closed form is checked against its formula computed here with `Fraction`, and each value is the one the npm
package's tests pin, so the three languages are held to the same answers. The vectors are D5's reference, its hot unit
(unit 3) and its output bias (row 0), on the split drawn with seed 20261204. The two-way analysis is held to Fisher's
own Table 45 from his Table 44, which tests/stat-fisher-1925-table-44.txt holds for all three languages.
"""
import itertools
import math
import random
import time
import unittest
from pathlib import Path
from decimal import Decimal, localcontext
from fractions import Fraction as F

import fastwsp
from fastwsp import InexactRefused, OutsideDomain
from fastwsp.ground.num import log2_fixed
from fastwsp.make.data import from_rule, split
from fastwsp.make.fault import plant
from fastwsp.measure.oracle import Aim, Budget, Host, rescore_exact
from fastwsp.ground.graph import Rows
from fastwsp.measure.rank import (AveragePrecision, Collection, PageRank, average_precision, cumulated_gain,
                                  discounted_cumulated_gain, normalized_cumulated_gain,
                                  normalized_discounted_cumulated_gain, pagerank, precision_at_k)
from fastwsp.measure.stat import Choice, ChoiceFold, InformationGain, choose, information_gain, split_gain
from fastwsp.measure.stat import McNemar, SelectivePairedFold, mcnemar, selective_paired
from fastwsp.measure.stat import (Gains, InterCoder, InterCoderFold, Permutations, PValue, SegmentProbes, TwoWay,
                                  TwoWayFold, depth, gains, inter_coder, offer, random_pick, random_pick_cases, se,
                                  se_paired, se_paired_variance, se_variance, segment_probes, selection_gain, two_way,
                                  width)
from fastwsp.search.arm import no_edit, reference

SEED = 20261204
HERE = Path(__file__).parent
PERMUTATION_PIN = [4, 10, 0, 1, 11, 7, 3, 9, 2, 8, 6, 5]  # arrangement 0 of seed 1925, "stat.fisher": the first hour
TABLE_44 = [[int(v) for v in line.split()]
            for line in (HERE / "stat-fisher-1925-table-44.txt").read_text(encoding="utf-8").splitlines()
            if line.strip() and not line.startswith("#")]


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

    def test_rank_orders_bm25s_scores_highest_first_a_tie_to_the_lower_index(self):
        rng = random.Random(20261218)
        ties = 0
        for _ in range(80):
            terms = rng.randint(1, 6)
            docs = [[rng.randrange(terms) for _ in range(rng.randrange(8))] for _ in range(rng.randint(1, 10))]
            c = self.collection(docs)
            if not c.length:
                continue
            query = [rng.randrange(terms + 1) for _ in range(rng.randint(1, 4))]
            k1, b, f = F(rng.randint(0, 25), 10), F(rng.randint(0, 4), 4), rng.choice([0, 8, 16])
            scores = [c.bm25(query, d, k1, b, f) for d in docs]
            want = sorted(enumerate(scores), key=lambda p: (-p[1], p[0]))
            ties += len(set(scores)) < len(scores)
            self.assertEqual(c.rank(query, docs, k1, b, f), want)
            for top in range(len(docs) + 2):
                self.assertEqual(c.rank(query, docs, k1, b, f, top), want[:top])
        self.assertGreater(ties, 20)

    def test_rank_pins_and_refusals(self):
        c = self.collection(self.DOCS)
        self.assertEqual(c.rank([0, 4, 6], self.DOCS, F(6, 5), F(3, 4), 16),
                         [(4, 58519), (2, 33449), (0, 19280), (1, 15518), (3, 0)])
        self.assertEqual(c.rank([0, 4, 6], self.DOCS, F(6, 5), F(3, 4), 16, 2), [(4, 58519), (2, 33449)])
        self.assertEqual(c.rank([0, 4, 6], [], F(6, 5), F(3, 4), 16), [])
        # The parameters are checked even with no documents, and a document bm25 refuses is refused whatever top is.
        for args in [(F(-1, 2), F(3, 4), 16), (1, F(5, 4), 16), (1, -1, 16), (1, 0, 49)]:
            with self.assertRaises(OutsideDomain):
                c.rank([0], [], *args)
        with self.assertRaises(OutsideDomain):
            Collection().rank([0], [], 1, 0, 16)
        blank = self.collection([[], []])
        for top in (None, 0, 1):
            with self.assertRaises(OutsideDomain):
                blank.rank([0], [[1], [0]], 1, F(1, 2), 16, top)
        with self.assertRaises(InexactRefused):
            c.rank([0], [], 1.2, F(3, 4), 16)



def anova(table):
    """Fisher's partition from the means, with Fraction: rows, columns, remainder and total."""
    r, c = len(table), len(table[0])
    grand = sum(F(v) for row in table for v in row) / (r * c)
    rows = c * sum((sum(F(v) for v in row) / c - grand) ** 2 for row in table)
    cols = r * sum((sum(F(row[j]) for row in table) / r - grand) ** 2 for j in range(c))
    total = sum((F(v) - grand) ** 2 for row in table for v in row)
    return rows, cols, total - rows - cols, total


class TwoWayAnalysis(unittest.TestCase):
    """STAT-TWO-WAY-ANOVA: Fisher (1925, §42)."""

    def test_fisher_table_45(self):
        t = two_way(TABLE_44)
        self.assertIsInstance(t, TwoWay)
        self.assertEqual((t.rows, t.columns), (24, 12))
        self.assertEqual((t.df_columns, t.df_rows, t.df_remainder, t.df_total), (11, 23, 253, 287))
        # As Fisher prints them: 6,568.58, 1,539.33, 3,819.58, 11,927.50; 597.144, 66.928, 15.097.
        self.assertEqual([round(float(v), 2) for v in (t.ss_columns, t.ss_rows, t.ss_remainder, t.ss_total)],
                         [6568.58, 1539.33, 3819.58, 11927.50])
        self.assertEqual([round(float(v), 3) for v in (t.ms_columns, t.ms_rows, t.ms_remainder)],
                         [597.144, 66.928, 15.097])
        self.assertEqual((t.ss_columns, t.ss_rows, t.ss_remainder, t.ss_total),
                         (F(78823, 12), F(4618, 3), F(45835, 12), F(23855, 2)))
        self.assertEqual((t.f_columns, t.f_rows), (F(1812929, 45835), F(203192, 45835)))

    def test_every_table_against_the_means(self):
        rng = random.Random(20261217)
        for _ in range(200):
            r, c = rng.randint(2, 7), rng.randint(2, 7)
            table = [[F(rng.randint(-30, 30), rng.randint(1, 4)) for _ in range(c)] for _ in range(r)]
            t = two_way(table)
            rows, cols, rem, total = anova(table)
            self.assertEqual((t.ss_rows, t.ss_columns, t.ss_remainder, t.ss_total), (rows, cols, rem, total))
            self.assertEqual((t.df_rows, t.df_columns, t.df_remainder, t.df_total), (r - 1, c - 1, (r - 1) * (c - 1), r * c - 1))
            self.assertEqual((t.ms_rows, t.ms_columns, t.ms_remainder), (rows / (r - 1), cols / (c - 1), rem / ((r - 1) * (c - 1))))
            want = (None, None) if rem == 0 else (t.ms_rows / t.ms_remainder, t.ms_columns / t.ms_remainder)
            self.assertEqual((t.f_rows, t.f_columns), want)
            # The fold: rows in any order, split anywhere and merged, gives the same table.
            cut = rng.randint(0, r)
            a, b = TwoWayFold(c), TwoWayFold(c)
            for row in table[:cut]:
                a.add_row(row)
            for row in reversed(table[cut:]):
                b.add_row(row)
            b.merge(a)
            self.assertEqual(b.result(), t)
            self.assertEqual(b.column_sums, [sum(row[j] for row in table) for j in range(c)])
        additive = two_way([[1, 2, 3], [11, 12, 13]])
        self.assertEqual((additive.ss_remainder, additive.f_rows, additive.f_columns), (0, None, None))

    def test_refusals(self):
        for table in ([], [[1, 2]], [[1], [2]], [[1, 2], [3]]):
            with self.assertRaises(OutsideDomain):
                two_way(table)
        with self.assertRaises(OutsideDomain):
            TwoWayFold(0)
        f = TwoWayFold(2)
        f.add_row([1, 2])
        before = TwoWayFold(2)
        before.add_row([1, 2])
        with self.assertRaises(OutsideDomain):
            f.add_row([1, 2, 3])
        with self.assertRaises(OutsideDomain):
            f.merge(TwoWayFold(3))
        with self.assertRaises(fastwsp.Overflow):
            f.add_row([2 ** 126, 2 ** 126])
        self.assertEqual(f, before)
        self.assertEqual((f.rows, f.columns), (1, 2))
        with self.assertRaises(OutsideDomain):
            f.result()


def kappa_pi(first, second, k):
    """Cohen's kappa and Scott's pi as Artstein & Poesio (2008, §2.4) define them, with Fraction."""
    n = len(first)
    ao = F(sum(a == b for a, b in zip(first, second)), n)
    ae_k = sum(F(first.count(c), n) * F(second.count(c), n) for c in range(k))
    ae_p = sum(F(first.count(c) + second.count(c), 2 * n) ** 2 for c in range(k))
    return ao, ae_k, (ao - ae_k) / (1 - ae_k), ae_p, (ao - ae_p) / (1 - ae_p)


class InterCoderAgreement(unittest.TestCase):
    """STAT-COHEN-KAPPA and STAT-SCOTT-PI: Cohen (1960) and Scott (1955), as Artstein & Poesio (2008) give them."""

    # Artstein & Poesio (2008), Table 4: rows are coder B's category, columns coder A's.
    TABLE_4 = [[46, 6, 0], [0, 32, 0], [0, 6, 10]]

    def test_artstein_and_poesio_table_4(self):
        f = InterCoderFold(3)
        for b, row in enumerate(self.TABLE_4):
            for a, n in enumerate(row):
                f.add_count(a, b, n)
        self.assertEqual((f.items, f.agreed, f.categories), (100, 88, 3))
        self.assertEqual((f.first_counts, f.second_counts), ([46, 44, 10], [52, 32, 16]))
        t = f.result()
        self.assertIsInstance(t, InterCoder)
        self.assertEqual((t.items, t.agreed, t.observed), (100, 88, F(22, 25)))
        # As the paper prints them: 0.396 and 0.8013 for kappa, 0.4014 and 0.7995 for pi.
        self.assertEqual((t.cohen_expected, t.cohen_kappa), (F(99, 250), F(121, 151)))
        self.assertEqual((t.scott_expected, t.scott_pi), (F(2007, 5000), F(2393, 2993)))
        self.assertEqual((round(float(t.cohen_kappa), 4), round(float(t.scott_pi), 4)), (0.8013, 0.7995))
        first = [a for row in self.TABLE_4 for a, n in enumerate(row) for _ in range(n)]
        second = [b for b, row in enumerate(self.TABLE_4) for n in row for _ in range(n)]
        self.assertEqual(inter_coder(first, second, 3), t)

    def test_every_table_against_the_definitions(self):
        rng = random.Random(20261219)
        checked = 0
        for _ in range(400):
            k, n = rng.randint(1, 5), rng.randint(1, 25)
            first = [rng.randrange(k) for _ in range(n)]
            second = [rng.randrange(k) for _ in range(n)]
            if len(set(first + second)) == 1:
                with self.assertRaises(OutsideDomain) as e:
                    inter_coder(first, second, k)
                self.assertEqual(e.exception.operation, "the agreement of two coders beyond chance")
                continue
            checked += 1
            t = inter_coder(first, second, k)
            self.assertEqual((t.observed, t.cohen_expected, t.cohen_kappa, t.scott_expected, t.scott_pi),
                             kappa_pi(first, second, k))
            self.assertLessEqual(t.scott_pi, t.cohen_kappa)
            # Folded in two parts and merged, it is the one pass.
            cut = rng.randint(0, n)
            a, b = InterCoderFold(k), InterCoderFold(k)
            a.add_all(first[:cut], second[:cut])
            for x, y in zip(first[cut:], second[cut:]):
                b.add(x, y)
            b.merge(a)
            self.assertEqual(b.result(), t)
        self.assertGreater(checked, 250)

    def test_refusals(self):
        op = "the agreement of two coders beyond chance"
        with self.assertRaises(OutsideDomain):
            InterCoderFold(0)
        for first, second, k in (([], [], 2), ([1, 1, 1], [1, 1, 1], 2), ([0], [0], 1), ([0, 1], [0], 2), ([0, 2], [0, 1], 2)):
            with self.assertRaises(OutsideDomain) as e:
                inter_coder(first, second, k)
            self.assertEqual(e.exception.operation, op)
        f = InterCoderFold(2)
        f.add(0, 1)
        before = InterCoderFold(2)
        before.add(0, 1)
        for call in (lambda: f.add(2, 0), lambda: f.add_count(0, 2, 5), lambda: f.add_all([0, 1], [0]),
                     lambda: f.add_all([0, 1, 0], [0, 1, 2]), lambda: f.merge(InterCoderFold(3))):
            with self.assertRaises(OutsideDomain):
                call()
        self.assertEqual(f, before)
        with self.assertRaises(OutsideDomain):
            f.add(-1, 0)

    def test_the_refusals_count_their_categories_in_plain_words(self):
        one, two = InterCoderFold(1), InterCoderFold(2)
        for call, words in ((lambda: one.add(1, 0), "the label 1 is past the 1 category"),
                            (lambda: two.add(0, 2), "the label 2 is past the 2 categories"),
                            (lambda: two.merge(InterCoderFold(3)), "a fold of 3 categories merged into one of 2 categories"),
                            (lambda: two.merge(one), "a fold of 1 category merged into one of 2 categories")):
            with self.assertRaises(OutsideDomain) as e:
                call()
            self.assertEqual(e.exception.reason, words)

    def test_the_extreme_counts(self):
        def fold(cells):
            f = InterCoderFold(2)
            for a, b, n in cells:
                f.add_count(a, b, n)
            return f
        t = fold([(0, 0, 2 ** 61), (1, 1, 2 ** 61)]).result()
        self.assertEqual((t.items, t.cohen_kappa, t.scott_pi, t.cohen_expected), (2 ** 62, 1, 1, F(1, 2)))
        cells = [(0, 0, 2 ** 62 - 1), (1, 1, 2 ** 61 + 5), (0, 1, 2 ** 60 + 3), (1, 0, 7)]
        t = fold(cells).result()
        r = [sum(n for a, _, n in cells if a == c) for c in (0, 1)]
        c = [sum(n for _, b, n in cells if b == x) for x in (0, 1)]
        n, d = sum(r), sum(x for a, b, x in cells if a == b)
        m, q = sum(x * y for x, y in zip(r, c)), sum((x + y) ** 2 for x, y in zip(r, c))
        self.assertEqual((t.items, t.agreed), (n, d))
        self.assertEqual(t.cohen_kappa, F(n * d - m, n * n - m))
        self.assertEqual(t.scott_pi, F(4 * n * d - q, 4 * n * n - q))
        with self.assertRaises(fastwsp.Overflow) as e:
            fold([(0, 0, 2 ** 62), (1, 1, 2 ** 62 - 1), (0, 1, 1)]).result()
        self.assertEqual(e.exception.operation, "the agreement of two coders beyond chance")
        f = fold([(0, 0, 2 ** 63), (1, 1, 2 ** 63 - 1)])
        self.assertEqual(f.items, M64 - 1)
        with self.assertRaises(fastwsp.Overflow):
            f.result()
        with self.assertRaises(fastwsp.Overflow):
            f.add(1, 1)
        with self.assertRaises(fastwsp.Overflow):
            f.add_count(0, 0, M64)
        self.assertEqual(f.items, M64 - 1)



def probed(units, reference, hypothesis, k):
    """Pk and WindowDiff by their definitions (Pevzner & Hearst 2002, §1.2 and §3): each probe's boundaries counted."""
    pk = wd = 0
    for i in range(units - k):
        r = sum(1 for g in reference if i <= g < i + k)
        h = sum(1 for g in hypothesis if i <= g < i + k)
        pk += (r == 0) != (h == 0)
        wd += r != h
    return units - k, pk, wd


class SegmentationAgreement(unittest.TestCase):
    """STAT-PK and STAT-WINDOWDIFF: a segmentation against a reference, by a probe of k units."""

    def test_their_cases_by_hand(self):
        p = segment_probes(10, [4], [3, 5], 4)
        self.assertIsInstance(p, SegmentProbes)
        self.assertEqual((p.probes, p.pk_penalties, p.window_diff_penalties), (6, 2, 4))
        self.assertEqual((p.pk, p.window_diff), (F(1, 3), F(2, 3)))
        self.assertEqual(repr(p), "SegmentProbes(probes=6, pk=1/3, window_diff=2/3)")
        missed = segment_probes(10, [4], [], 2)
        self.assertEqual((missed.pk, missed.window_diff), (F(1, 4), F(1, 4)))
        self.assertEqual(segment_probes(10, [4], [4], 2), segment_probes(10, [], [], 2))

    def test_against_the_definitions(self):
        rng = random.Random(20261221)
        for _ in range(600):
            units = rng.randint(2, 30)
            k = rng.randint(1, units - 1)
            density = rng.random()
            reference = [g for g in range(units - 1) if rng.random() < density]
            hypothesis = [g for g in range(units - 1) if rng.random() < density]
            p = segment_probes(units, reference, hypothesis, k)
            n, pk, wd = probed(units, reference, hypothesis, k)
            self.assertEqual((p.probes, p.pk_penalties, p.window_diff_penalties), (n, pk, wd))
            self.assertEqual((p.pk, p.window_diff), (F(pk, n), F(wd, n)))
            self.assertEqual(segment_probes(units, hypothesis, reference, k), p)

    def test_a_text_of_2_to_the_60_units(self):
        n = 2 ** 60
        p = segment_probes(n, [10, n - 2], [], 7)
        self.assertEqual((p.probes, p.pk_penalties, p.window_diff_penalties), (n - 7, 8, 8))
        self.assertEqual(p.pk, F(8, n - 7))

    def test_refusals(self):
        for args in [(10, [], [], 0), (10, [], [], 10), (1, [], [], 1), (10, [9], [], 2), (10, [3, 3], [], 2),
                     (10, [], [5, 4], 2), (10, [], [M64 - 1], 2)]:
            with self.subTest(args=args), self.assertRaises(OutsideDomain) as e:
                segment_probes(*args)
            self.assertEqual(e.exception.operation, "comparing two segmentations")
        for args in [(-1, [], [], 1), (10, [-1], [], 2), (10, [], [], M64)]:
            with self.subTest(args=args), self.assertRaises((OutsideDomain, fastwsp.Overflow)):
                segment_probes(*args)


M64 = 2 ** 64


def mix(z):
    z = ((z ^ (z >> 30)) * 0xbf58476d1ce4e5b9) % M64
    z = ((z ^ (z >> 27)) * 0x94d049bb133111eb) % M64
    return z ^ (z >> 31)


def stream(seed, name):
    """SEED-STREAMS as its doc states it: the key, then mix(key + (k + 1)γ) for draw k."""
    h = 0xcbf29ce484222325
    for b in name.encode():
        h = ((h ^ b) * 0x100000001b3) % M64
    key = mix(seed ^ h)
    k = 0
    while True:
        k += 1
        yield mix((key + 0x9e3779b97f4a7c15 * k) % M64)


def dealt(blocks, seed, name, k):
    """Arrangement k as the doc deals it: Fisher–Yates from the top within each block, on the stream `name` of
    the seed `seed.draw(name, k)`."""
    draws = stream(seed, name)
    for _ in range(k):
        next(draws)
    s = stream(next(draws), name)

    def below(n):
        limit = M64 // n * n
        while True:
            x = next(s)
            if x < limit:
                return x % n

    order, start = list(range(sum(blocks))), 0
    for n in blocks:
        for top in range(n - 1, 0, -1):
            j = below(top + 1)
            order[start + top], order[start + j] = order[start + j], order[start + top]
        start += n
    return order


def _pagerank(edges, n, restart, d):
    """π = (1 − d)·v·(I − dP)⁻¹, solved exactly in Fractions: (I − dP)ᵀ·πᵀ = (1 − d)·vᵀ."""
    rows = {}
    for a, b, w in edges:
        rows.setdefault(a, {}).setdefault(b, 0)
        rows[a][b] += w
    m = [[F(int(i == j)) for j in range(n)] + [F(0)] for i in range(n)]
    for a, row in rows.items():
        total = sum(row.values())
        for b, w in row.items():
            if total:
                m[b][a] -= d * F(w, total)
    for u, w in restart:
        m[u][n] += (1 - d) * F(w)
    for c in range(n):
        p = next(r for r in range(c, n) if m[r][c] != 0)
        m[c], m[p] = m[p], m[c]
        m[c] = [x / m[c][c] for x in m[c]]
        for r in range(n):
            if r != c and m[r][c] != 0:
                f = m[r][c]
                m[r] = [x - f * y for x, y in zip(m[r], m[c])]
    return [m[i][n] for i in range(n)]


class PersonalisedPageRank(unittest.TestCase):
    """PageRank's top k, its order proved by a radius that holds for the exact shares, against the exact solution in
    Fractions. The cases are the crate's, so the three languages are held to the same answers."""

    EXAMPLE = [(0, 1, 1), (0, 2, 1), (1, 0, 1), (1, 3, 1), (2, 0, 1)]

    def check(self, pr, exact, k):
        for v, pi in enumerate(exact):
            self.assertLessEqual(abs(F(pr.estimate(v)) - pi), F(pr.radius), v)
        groups = pr.groups
        for i, g in enumerate(groups):
            for later in groups[i + 1:]:
                self.assertTrue(all(exact[a] > exact[b] for a in g for b in later), groups)
        flat = [v for g in groups for v in g]
        self.assertGreaterEqual(len(flat), min(k, len(exact)))
        if groups:
            rest = [exact[u] for u in range(len(exact)) if u not in flat]
            self.assertTrue(all(exact[a] >= r for a in groups[-1] for r in rest))
        for w in zip(groups, groups[1:]):
            self.assertGreater(pr.estimate(w[0][-1]) - pr.estimate(w[1][0]), 2 * pr.radius)

    def test_the_example_proves_its_order_and_keeps_the_twins_together(self):
        rows = Rows(4, self.EXAMPLE)
        pr = pagerank(rows, [(0, 1)], F(17, 20), 4, 1000)
        self.assertIsInstance(pr, PageRank)
        self.assertEqual((pr.groups, pr.decided), ([[0], [1, 2], [3]], False))
        self.assertEqual(pr.estimate(1), pr.estimate(2))
        # The values JavaScript pins, bit for bit.
        self.assertEqual((pr.steps, pr.radius), (121, 5.319818659662212e-15))
        self.assertEqual(pr.estimates, [0.32742155525238736, 0.13915416098226469, 0.13915416098226469,
                                        0.05914051841746246])
        self.check(pr, _pagerank(self.EXAMPLE, 4, [(0, 1)], F(17, 20)), 4)
        one = pagerank(rows, [(0, 1)], F(17, 20), 1, 1000)
        self.assertEqual((one.groups, one.decided), ([[0]], True))
        self.assertLess(one.steps, pr.steps)
        self.assertEqual(len(pr.estimates), 4)

    def test_over_random_graphs_the_radius_holds_and_the_groups_are_in_order(self):
        rng = random.Random(1998)
        for _ in range(120):
            n = rng.randint(1, 7)
            edges = [(rng.randrange(n), rng.randrange(n), rng.choice([1, 2, 3, 5, (1 << 60) + 7]))
                     for _ in range(rng.randint(0, 14))]
            rows = Rows(n, edges)
            d = rng.choice([F(17, 20), F(1, 2), F(99, 100), F(1, 7)])
            a = rng.randrange(n)
            restart = [(a, 1)] if rng.random() < 0.5 else [(a, F(1, 3)), (rng.randrange(n), F(2, 3))]
            k = rng.randint(0, n)
            pr = pagerank(rows, restart, d, k, rng.choice([0, 1, 5, 1000]))
            self.check(pr, _pagerank(edges, n, restart, d), k)

    def test_the_radius_is_the_residual_over_one_minus_d(self):
        pr = pagerank(Rows(2, [(0, 1, 1)]), [(0, 1)], F(1, 2), 1, 0)
        self.assertTrue(2 <= pr.radius < 2 + 1e-14, pr.radius)
        self.assertEqual((pr.steps, pr.groups, pr.estimates), (0, [[0, 1]], [1.0, 0.0]))

    def test_unreached_nodes_tie_at_zero_and_a_row_of_no_weight_leaks(self):
        rows = Rows(5, [(0, 1, 1), (0, 2, 1), (1, 0, 1), (2, 0, 1), (3, 4, 1)])
        pr = pagerank(rows, [(0, 1)], F(17, 20), 4, 10_000)
        self.assertEqual(pr.groups, [[0], [1, 2], [3, 4]])
        self.assertLess(pr.steps, 10_000)
        self.assertEqual((pr.estimate(3), pr.estimate(9)), (0.0, 0.0))
        self.assertLess(sum(pagerank(Rows(2, [(0, 1, 1)]), [(0, 1)], F(1, 2), 2, 1000).estimates), 0.76)

    def test_what_pagerank_refuses(self):
        rows = Rows(2, [(0, 1, 1)])
        for d in (0, 1, F(3, 2), F(-1, 2)):
            with self.assertRaises(OutsideDomain):
                pagerank(rows, [(0, 1)], d, 1, 10)
        for restart in ([(5, 1)], [(0, F(1, 2))], [(0, F(3, 2)), (1, F(-1, 2))]):
            with self.assertRaises(OutsideDomain):
                pagerank(rows, restart, F(1, 2), 1, 10)
        with self.assertRaises(InexactRefused):
            pagerank(rows, [(0, 1)], 0.85, 1, 10)


# The bits of four ranking measures, which Rust gives on every platform and JavaScript pins too.
PINNED = {
    "ap": ("0x1.b60b60b60b60bp-2", "0x1.b60b60b60b60cp-2"),
    "dcg": ("0x1.335d1fe081738p+3", "0x1.335d1fe081741p+3"),
    "dcg10": ("0x1.0000000000000p+4", "0x1.0000000000000p+4"),
    "ndcg": ("0x1.9f9235884f3f3p-1", "0x1.9f9235884f40bp-1"),
}


class RankingMeasures(unittest.TestCase):
    """A ranking measured by its gains: each value held to its definition here, in Fractions for the exact ones and to
    60 digits for the logarithms, so every interval is seen to hold the real value."""

    G = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0]  # Järvelin & Kekäläinen's G', and their topic's ideal I'
    IDEAL = [3, 3, 3, 2, 2, 2, 1, 1, 1, 1]

    @staticmethod
    def ap(gains, recall_base=None):
        """Average precision as a Fraction: the precision after each relevant document, over the recall base."""
        found, total = 0, F(0)
        for i, g in enumerate(gains, 1):
            if g > 0:
                found += 1
                total += F(found, i)
        return total / (recall_base or found)

    @staticmethod
    def dcg(gains, base):
        """DCG at every rank to 60 digits, by the 2002 rule: ranks below the base undiscounted."""
        with localcontext() as ctx:
            ctx.prec = 60
            out, s, b = [], Decimal(0), Decimal(base).ln()
            for i, g in enumerate(gains, 1):
                s += Decimal(g) if i < base else Decimal(g) * b / Decimal(i).ln()
                out.append(s)
            return out

    def holds(self, interval, value):
        """The interval holds the value: its ends, read exactly, on either side."""
        lo, hi = F(interval.lo), F(interval.hi)
        value = F(value) if isinstance(value, Decimal) else value
        margin = F(1, 10 ** 50) if isinstance(value, F) and value.denominator > 10 ** 40 else 0
        self.assertLessEqual(lo - margin, value, (interval, value))
        self.assertLessEqual(value, hi + margin, (interval, value))

    def test_precision_at_k_counts_the_places_past_the_ranking(self):
        self.assertEqual([precision_at_k(self.G, k) for k in (1, 5, 10, 20)], [1, F(3, 5), F(7, 10), F(7, 20)])
        self.assertIsInstance(precision_at_k(self.G, 5), F)
        self.assertEqual(precision_at_k([], 3), 0)
        self.assertEqual(precision_at_k([2 ** 64 - 1, 0, 1], 2 ** 64 - 1), F(2, 2 ** 64 - 1))
        with self.assertRaises(OutsideDomain):
            precision_at_k(self.G, 0)
        for wrong in ([-1], [2 ** 64]):
            with self.assertRaises((OutsideDomain, fastwsp.Overflow)):
                precision_at_k(wrong, 1)

    def test_average_precision_is_the_appendix_example_over_either_denominator(self):
        g = [1, 1, 0, 1, 0, 0, 1]
        ap = average_precision(g, 4)
        self.assertIsInstance(ap, AveragePrecision)
        self.assertEqual((ap.exact, ap.relevant_retrieved, ap.over), (F(93, 112), 4, 4))
        self.holds(ap.bounds, F(93, 112))
        self.assertEqual(average_precision(g), ap)
        self.assertEqual(average_precision(g, 5).exact, F(93, 140))
        self.assertEqual(average_precision([0, 0], 3).exact, 0)
        thin = average_precision([1], 2 ** 64 - 1)
        self.assertEqual(thin.exact, F(1, 2 ** 64 - 1))
        self.holds(thin.bounds, F(1, 2 ** 64 - 1))
        for gains, recall_base in (([0, 0], None), ([], None), ([1], 0), ([1, 1], 1)):
            with self.subTest(gains=gains, recall_base=recall_base), self.assertRaises(OutsideDomain):
                average_precision(gains, recall_base)

    def test_average_precision_holds_the_fraction_past_128_bits(self):
        rng = random.Random(20261222)
        fits = past = 0
        for n, density in [(10, 50), (100, 30), (1000, 2), (1000, 10), (5000, 5)] * 8:
            g = [rng.randint(1, 3) if rng.randrange(100) < density else 0 for _ in range(n)]
            if not any(g):
                continue
            r = sum(1 for x in g if x) + rng.randrange(3)
            ap, want = average_precision(g, r), self.ap(g, r)
            self.holds(ap.bounds, want)
            self.assertLessEqual(ap.bounds.hi - ap.bounds.lo, 4 * math.ulp(ap.bounds.lo))
            if ap.exact is None:
                past += 1
            else:
                fits += 1
                self.assertEqual(ap.exact, want)
        self.assertTrue(fits > 10 and past > 10, (fits, past))

    def test_a_small_average_precision_is_as_narrow_and_a_short_one_can_pass_128_bits(self):
        # The second scoring's inputs (0.8.14).
        ulps = lambda i: (i.hi - i.lo) / math.ulp(i.lo)
        ap = average_precision([0] * 999_999 + [1])
        self.assertEqual(ap.exact, F(1, 10 ** 6))
        self.holds(ap.bounds, F(1, 10 ** 6))
        self.assertLessEqual(ulps(ap.bounds), 2)
        ranks = [11, 13, 17, 19, 23, 25, 29, 31, 37, 41, 43, 47, 49, 53, 59, 61, 64, 67, 71, 73, 79, 81, 83, 89]
        g = [1 if i in ranks else 0 for i in range(1, 90)]
        ap, want = average_precision(g), self.ap(g)
        self.assertGreater(want.denominator, 2 ** 127)
        self.assertIsNone(ap.exact)
        self.holds(ap.bounds, want)
        self.assertLessEqual(ulps(ap.bounds), 2)

    def test_huge_late_gains_leave_the_early_dcg_narrow(self):
        g = [1, 1, 1] + [2 ** 64 - 1] * (1 << 12)
        d = discounted_cumulated_gain(g, 2)
        self.assertEqual([(i.lo, i.hi) for i in d[:2]], [(1.0, 1.0), (2.0, 2.0)])
        self.assertLessEqual(d[2].hi - d[2].lo, 2 ** -46 * d[2].hi)
        for i, want in zip(d, self.dcg(g, 2)):
            self.holds(i, want)
            self.assertLessEqual(i.hi - i.lo, 2 ** -45 * i.hi)

    def test_their_cumulated_gains(self):
        self.assertEqual(cumulated_gain(self.G), [3, 5, 8, 8, 8, 9, 11, 13, 16, 16])
        self.assertEqual(cumulated_gain([2 ** 64 - 1]), [2 ** 64 - 1])
        with self.assertRaises(fastwsp.Overflow):
            cumulated_gain([2 ** 64 - 1, 1])
        printed = [3, 5, 6.89, 6.89, 6.89, 7.28, 7.99, 8.66, 9.61, 9.61]
        dcg = discounted_cumulated_gain(self.G, 2)
        self.assertEqual([round(i.lo, 2) for i in dcg], printed)
        self.assertEqual([round(i.hi, 2) for i in dcg], printed)
        self.assertEqual((dcg[0].lo, dcg[0].hi), (3.0, 3.0))
        ideal = discounted_cumulated_gain(self.IDEAL, 2)
        self.assertEqual([round(ideal[i].lo, 2) for i in (5, 7)], [10.53, 11.22])

    def test_every_dcg_interval_holds_the_real_value(self):
        rng = random.Random(7)
        cases = [(self.G, b) for b in (2, 3, 10, 16)]
        cases += [([rng.randint(0, 3) for _ in range(n)], b) for n in (300, 10000) for b in (2, 3, 7, 1000)]
        cases += [([2 ** 64 - 1] * 5, 2), ([0, 0, 2 ** 64 - 1], 2), ([1] * 10, 2 ** 64 - 1)]
        for gains, base in cases:
            with self.subTest(n=len(gains), base=base):
                for i, want in zip(discounted_cumulated_gain(gains, base), self.dcg(gains, base)):
                    self.holds(i, want)
                    # Widened only by the logarithms, about 2^-46 of the value, however long the ranking.
                    self.assertLessEqual(i.hi - i.lo, 2 ** -45 * i.hi)
        # A term at a power of the base is exact: G at rank 9 over log3 9 = 2.
        nine = discounted_cumulated_gain([0] * 8 + [3], 3)
        self.assertEqual((nine[8].lo, nine[8].hi), (1.5, 1.5))
        self.assertEqual(discounted_cumulated_gain([], 2), [])
        for base in (0, 1):
            with self.assertRaises(OutsideDomain):
                discounted_cumulated_gain(self.G, base)

    def test_the_normalized_gains_are_over_the_ideal_from_the_recall_base(self):
        recall_base = [1, 2, 3, 0, 1, 2, 3, 1, 2, 3, 1, 0]
        n = normalized_cumulated_gain(self.G, recall_base)
        self.assertEqual(n, [F(1), F(5, 6), F(8, 9), F(8, 11), F(8, 13), F(3, 5), F(11, 16), F(13, 17), F(8, 9),
                             F(16, 19)])
        self.assertTrue(all(isinstance(x, F) for x in n))
        nd = normalized_discounted_cumulated_gain(self.G, recall_base, 2)
        real, ideal = self.dcg(self.G, 2), self.dcg(self.IDEAL, 2)
        self.assertEqual((nd[0].lo, nd[0].hi), (1.0, 1.0))
        for i, a, b in zip(nd, real, ideal):
            self.holds(i, a / b)
        self.assertEqual(normalized_cumulated_gain([0, 0, 0, 2], [2]), [0, 0, 0, 1])
        self.assertEqual(normalized_cumulated_gain([5], [1]), [5])
        for empty in ([], [0, 0]):
            with self.assertRaises(OutsideDomain):
                normalized_cumulated_gain(self.G, empty)
            with self.assertRaises(OutsideDomain):
                normalized_discounted_cumulated_gain(self.G, empty, 2)
        with self.assertRaises(fastwsp.Overflow):
            normalized_cumulated_gain([2 ** 64 - 1, 1], [1])

    def test_the_intervals_are_pinned_to_the_last_bit(self):
        # The bits JavaScript pins, and Rust gives on every platform.
        hexes = lambda i: (i.lo.hex(), i.hi.hex())
        self.assertEqual(hexes(average_precision([1, 0, 1, 0, 0, 1, 0, 0, 0, 1], 6).bounds), PINNED["ap"])
        self.assertEqual(hexes(discounted_cumulated_gain(self.G, 2)[9]), PINNED["dcg"])
        self.assertEqual(hexes(discounted_cumulated_gain(self.G, 10)[9]), PINNED["dcg10"])
        self.assertEqual(hexes(normalized_discounted_cumulated_gain(self.G, self.IDEAL, 2)[9]), PINNED["ndcg"])


class InformationGains(unittest.TestCase):
    """Quinlan's (1986) gain over any number of classes: each value held to its definition computed here to 60
    digits, each order to Python's whole numbers, and each choice to the orders."""

    @staticmethod
    def ratio(table):
        """N * gain = log2 R, R = N^N * prod c_ij^c_ij / (prod c_j^c_j * prod n_i^n_i), as a Fraction."""
        pw = lambda k: k ** k
        n = sum(map(sum, table))
        num, den = pw(n), 1
        for row in table:
            den *= pw(sum(row))
            for c in row:
                num *= pw(c)
        for j in range(len(table[0])):
            den *= pw(sum(r[j] for r in table))
        return F(num, den), n

    def exact_gain(self, table):
        r, n = self.ratio(table)
        with localcontext() as ctx:
            ctx.prec = 60
            if r == 1:
                return Decimal(0)
            return (Decimal(r.numerator).ln() - Decimal(r.denominator).ln()) / Decimal(2).ln() / n

    def holds(self, interval, value):
        self.assertLessEqual(Decimal(interval.lo), value)
        self.assertLessEqual(value, Decimal(interval.hi))

    def test_quinlan_table_1(self):
        tables = [[[2, 3], [4, 0], [3, 2]], [[2, 2], [4, 2], [3, 1]], [[3, 4], [6, 1]], [[6, 2], [3, 3]]]
        gains = [information_gain(t) for t in tables]
        for t, g, printed in zip(tables, gains, [0.246, 0.029, 0.151, 0.048]):
            self.assertIsInstance(g, InformationGain)
            self.assertEqual((g.items, g.is_zero), (14, False))
            self.holds(g.gain, self.exact_gain(t))
            self.assertTrue(0 <= g.gain.lo - printed < 0.001)  # his three places, truncated
            self.assertLess(abs(g.prior.lo - 0.940), 0.001)
        c = choose(gains)
        self.assertIsInstance(c, Choice)
        self.assertEqual((c.best, c.multiplied), ([0], 0))
        self.assertEqual([gains[2].order(gains[3]), gains[3].order(gains[1]), gains[1].order(gains[0])], [1, 1, -1])

    def test_orders_against_whole_numbers(self):
        rng = random.Random(20261222)
        for _ in range(300):
            def table():
                rows, classes = rng.randint(1, 4), rng.randint(1, 4)
                t = [[0] * classes for _ in range(rows)]
                for _ in range(rng.randint(1, 40)):
                    t[rng.randrange(rows)][rng.randrange(classes)] += 1
                return t
            ta, tb = table(), table()
            (ra, na), (rb, nb) = self.ratio(ta), self.ratio(tb)
            a, b = information_gain(ta), information_gain(tb)
            # gain_a ? gain_b  iff  R_a^n_b ? R_b^n_a
            x, y = ra ** nb, rb ** na
            want = (x > y) - (x < y)
            self.assertEqual(a.order(b), want, (ta, tb))
            self.assertEqual(b.order(a), -want)
            self.assertEqual(a.is_zero, ra == 1)
            self.holds(a.gain, self.exact_gain(ta))
            c = choose([a, b])
            if a.is_zero and b.is_zero:
                self.assertIsNone(c)
            else:
                best = [i for i, g in enumerate([a, b]) if not g.is_zero and all(g.order(h) >= 0 for h in [a, b])]
                self.assertEqual(c.best, best)
            fold = ChoiceFold()
            for g in [a, b]:
                fold.add(g)
            self.assertEqual((fold.choice, fold.seen), (c, 2))

    def test_ties_zero_and_splits(self):
        # 4^4 * 3^3 = 3^3 * 2^2 * 2^2 * 2^2 * 2^2 = 6,912: an exact tie, given whole.
        a, b = split_gain([4, 3, 1, 1, 1, 1]), split_gain([3, 2, 2, 2, 2])
        self.assertEqual(4 ** 4 * 3 ** 3, 3 ** 3 * (2 ** 2) ** 4)
        self.assertEqual((a.order(b), choose([split_gain([5, 6]), a, b]).best), (0, [1, 2]))
        self.assertTrue(information_gain([[2, 4], [1, 2]]).is_zero)
        self.assertEqual((information_gain([[2, 4], [1, 2]]).gain.lo, information_gain([[2, 4], [1, 2]]).gain.hi), (0, 0))
        self.assertIsNone(choose([split_gain([4]), split_gain([0, 9])]))
        self.assertIsNone(choose([]))
        # A split is the table with a class for each item.
        parts = [3, 1, 2]
        table = [[0] * 6 for _ in parts]
        item = 0
        for i, n in enumerate(parts):
            for _ in range(n):
                table[i][item] = 1
                item += 1
        self.assertEqual(split_gain(parts).order(information_gain(table)), 0)
        self.assertEqual(split_gain(parts).gain, information_gain(table).gain)

    def test_refusals_and_extreme_counts(self):
        for bad in [[], [[]], [[1, 2], [3]], [[0, 0], [0, 0]]]:
            with self.assertRaises(OutsideDomain):
                information_gain(bad)
        with self.assertRaises(OutsideDomain):
            split_gain([0, 0])
        top = (1 << 64) - 1
        with self.assertRaises(fastwsp.Overflow):
            information_gain([[top, 1]])
        with self.assertRaises(fastwsp.Overflow):
            split_gain([1 << 64])
        with self.assertRaises(OutsideDomain):
            split_gain([-1])
        half = 1 << 63
        g = information_gain([[half, 0], [0, half - 1]])
        self.assertEqual((g.items, g.posterior.lo, g.posterior.hi), (top, 0, 0))
        # One bit less about 2^-128: the whole numbers are past any arithmetic, so the ends are checked against 1.
        self.assertTrue(g.gain.lo <= 1.0 and g.gain.hi >= 1.0 - 1e-12 and g.gain.hi - g.gain.lo < 1e-9)
        self.assertEqual(g.prior, g.gain)
        # Two items apart near 2^64 the fixed point cannot settle it and the whole numbers pass 2^20 bits: refused.
        with self.assertRaises(fastwsp.Overflow):
            split_gain([top - 1, 1]).order(split_gain([top - 2, 2]))
        fold = ChoiceFold()
        fold.add(split_gain([top - 1, 1]))
        with self.assertRaises(fastwsp.Overflow):
            fold.add(split_gain([top - 2, 2]))
        self.assertEqual((fold.seen, fold.choice.best), (1, [0]))  # unchanged by the refusal
        self.assertEqual(split_gain([(1 << 40) - 1, 1]).order(split_gain([(1 << 40) - 2, 2])), -1)

    def test_the_intervals_in_bits_are_pinned_to_the_last_bit(self):
        """Each gain's prior, posterior and gain, every end a double written in hex, at few counts, many counts and
        the largest: a count's logarithm shared by the three intervals, and the ends enclosed in integers, give these
        bits."""
        top, half = (1 << 64) - 1, 1 << 63
        pinned = [
            (split_gain([1, 2, 3, 4, 5]), "0x1.f414fdb498220p+1 0x1.f414fdb498230p+1", "0x1.c1f4615f992d5p+0",
             "0x1.c1f4615f992e7p+0", "0x1.131acd04cb8acp+1 0x1.131acd04cb8c6p+1"),
            (information_gain([[2, 3], [4, 0], [3, 2]]), "0x1.e16d2942c1b46p-1 0x1.e16d2942c1bc7p-1",
             "0x1.63172b364e764p-1", "0x1.63172b364e7aep-1", "0x1.f957f831cce64p-3 0x1.f957f831cd18ap-3"),
            (split_gain([top - 1, 1]), "0x1.fffffffffffffp+5 0x1.0000000000001p+6", "0x1.fffffffffffffp+5",
             "0x1.0000000000001p+6", "0x0.0p+0 0x1.0020000000000p-47"),
            (split_gain([half, half - 1]), "0x1.fffffffffffffp+5 0x1.0000000000001p+6", "0x1.f7fffffffffffp+5",
             "0x1.f800000000001p+5", "0x1.fffffffffffd0p-1 0x1.0000000000018p+0"),
            (information_gain([[half, 0], [0, half - 1]]), "0x1.fffffffffffd0p-1 0x1.0000000000018p+0", "0x0.0p+0",
             "0x0.0p+0", "0x1.fffffffffffd0p-1 0x1.0000000000018p+0"),
            (split_gain([7]), "0x1.675767f540428p+1 0x1.675767f540438p+1", "0x1.675767f540428p+1",
             "0x1.675767f540438p+1", "0x0.0p+0 0x0.0p+0"),
            (split_gain([1, 1]), "0x1.0000000000000p+0 0x1.0000000000000p+0", "0x0.0p+0", "0x0.0p+0",
             "0x1.0000000000000p+0 0x1.0000000000000p+0"),
            (split_gain(list(range(1, 200))), "0x1.c8f9b2e46f22cp+3 0x1.c8f9b2e46f230p+3", "0x1.bacfcfed2e526p+2",
             "0x1.bacfcfed2e52ep+2", "0x1.d72395dbaff2ap+2 0x1.d72395dbaff3ap+2"),
        ]
        for g, *ends in pinned:
            got = [g.prior.lo, g.prior.hi, g.posterior.lo, g.posterior.hi, g.gain.lo, g.gain.hi]
            self.assertEqual(" ".join(x.hex() for x in got), " ".join(ends))

    def test_gains_apart_in_bits_are_ordered_whatever_their_counts(self):
        # About one bit over 2^64 - 1 items against about 2^-59 bits over 2^64 - 2: their common count would pass i128,
        # but the intervals in bits are apart.
        half, top = 1 << 63, (1 << 64) - 1
        one, none = split_gain([half, half - 1]), split_gain([1, top - 2])
        self.assertGreater(one.gain.lo, none.gain.hi)
        self.assertEqual((one.order(none), none.order(one)), (1, -1))
        self.assertEqual((choose([none, one]).best, choose([none, one]).multiplied), ([1], 0))
        # One bit exactly, twice: intervals that only touch are no order, and the tie is given whole.
        a, b = split_gain([1, 1]), split_gain([2, 2])
        self.assertEqual((a.gain.lo, a.gain.hi, b.gain.lo, b.gain.hi), (1, 1, 1, 1))
        self.assertEqual((a.order(b), choose([a, b]).best), (0, [0, 1]))
        # Near in bits over those counts: the intervals meet and the common count's coefficients pass i128.
        with self.assertRaises(fastwsp.Overflow):
            one.order(split_gain([half, half - 2]))


class PermutationTest(unittest.TestCase):
    """STAT-PERMUTATION-TEST: Phipson & Smyth (2010)."""

    def test_every_arrangement_but_the_identity_in_order(self):
        for blocks in ([3], [2, 2], [1, 3, 2], [4], [2, 1, 2]):
            n = sum(blocks)
            starts = [sum(blocks[:b]) for b in range(len(blocks))]
            every = [sum((list(p) for p in combo), []) for combo in
                     itertools.product(*(itertools.permutations(range(s, s + k)) for s, k in zip(starts, blocks)))]
            p = Permutations(blocks, len(every) - 1, 1, "perm")
            self.assertTrue(p.exhaustive)
            self.assertEqual((p.count, p.total, p.units), (len(every) - 1, len(every), n))
            self.assertEqual([p.arrangement(k) for k in range(p.count)], every[1:])
            drawn = Permutations(blocks, len(every) - 2, 1, "perm") if len(every) > 2 else None
            if drawn is not None:
                self.assertFalse(drawn.exhaustive)
                self.assertEqual(drawn.count, len(every) - 2)

    def test_drawn_arrangements_replay_and_stay_in_their_blocks(self):
        p = Permutations([5, 5], 50, 7, "perm")
        self.assertEqual((p.count, p.exhaustive, p.total), (50, False, 14400))
        got = [p.arrangement(k) for k in range(50)]
        for a in got:
            self.assertEqual((sorted(a[:5]), sorted(a[5:])), (list(range(5)), list(range(5, 10))))
        self.assertEqual(got, [dealt([5, 5], 7, "perm", k) for k in range(50)])
        self.assertEqual(Permutations([12] * 24, 99, 1925, "stat.fisher").arrangement(0)[:12],
                         dealt([12] * 24, 1925, "stat.fisher", 0)[:12])
        again = Permutations([5, 5], 50, 7, "perm")
        self.assertEqual([again.arrangement(k) for k in reversed(range(50))], got[::-1])
        self.assertEqual(Permutations([40], 3, 7, "perm").total, None)

    def test_the_exhaustive_p_value_is_exact(self):
        rng = random.Random(5)
        y = [F(rng.randint(-9, 9), rng.randint(1, 3)) for _ in range(6)]
        w = [rng.randint(-3, 3) for _ in range(6)]
        p = Permutations([3, 3], 100, 1, "perm")
        every = [list(range(6))] + [p.arrangement(k) for k in range(p.count)]

        def stat(order):
            return sum(wi * y[u] for wi, u in zip(w, order))

        for sigma in every:
            observed = stat(sigma)
            ts = [stat([sigma[u] for u in p.arrangement(k)]) for k in range(p.count)]
            v = p.p_value(observed, ts)
            self.assertIsInstance(v, PValue)
            self.assertEqual(v.p, F(sum(stat(pi) >= observed for pi in every), len(every)))
            self.assertTrue(v.exact)

    def test_ties_count_and_a_drawn_p_value_is_never_zero(self):
        p = Permutations([6], 9, 5, "perm")
        v = p.p_value(3, [1, 2, 3, 3, 3, 4, 0, -1, 5])
        self.assertEqual((v.extreme, v.arrangements, v.p, v.exact), (5, 9, F(6, 10), False))
        self.assertEqual(p.p_value(100, [0] * 9).p, F(1, 10))

    def test_fishers_months_within_hours(self):
        observed = two_way(TABLE_44).ss_columns
        p = Permutations([12] * 24, 99, 1925, "stat.fisher")
        flat = [v for row in TABLE_44 for v in row]
        ts = []
        for k in range(99):
            order = p.arrangement(k)
            ts.append(two_way([[flat[u] for u in order[i:i + 12]] for i in range(0, 288, 12)]).ss_columns)
        v = p.p_value(observed, ts)
        self.assertEqual((v.extreme, v.p), (0, F(1, 100)))
        self.assertEqual(p.arrangement(0)[:12], PERMUTATION_PIN)

    def test_refusals(self):
        for args in (([], 5), ([3, 0], 5), ([3], 0)):
            with self.assertRaises(OutsideDomain):
                Permutations(*args, 1, "p")
        p = Permutations([3], 5, 1, "p")
        with self.assertRaises(OutsideDomain):
            p.arrangement(5)
        with self.assertRaises(OutsideDomain):
            p.p_value(0, [1, 2])


class McNemarTests(unittest.TestCase):
    """The exact McNemar test and its mid-p (Fagerland, Lydersen & Laake 2013, eq. 3 to 6): each value against its
    definition computed here with Fraction, exactly where the binding gives it and inside its bounds always."""

    @staticmethod
    def definition(w, l):
        n, m = w + l, min(w, l)
        point = F(math.comb(n, w), 2 ** n)
        if w == l:
            return F(1), 1 - point / 2
        p = F(2 * sum(math.comb(n, x) for x in range(m + 1)), 2 ** n)
        return p, p - point

    def holds(self, interval, value):
        self.assertLessEqual(F(interval.lo), value, (interval, value))
        self.assertLessEqual(value, F(interval.hi), (interval, value))

    def test_the_sources_two_tables(self):
        for (w, l), p, mid in (((1, 7), F(9, 128), F(5, 128)), ((6, 16), F(13757, 262144), F(145499, 4194304))):
            t = mcnemar(w, l)
            self.assertIsInstance(t, McNemar)
            self.assertEqual((t.wins, t.losses, t.exact, t.mid_exact), (w, l, p, mid))
            self.holds(t.bounds, p)
            self.holds(t.mid_bounds, mid)
            self.assertEqual(mcnemar(l, w).exact, p)
        self.assertEqual((mcnemar(0, 0).exact, mcnemar(0, 0).mid_exact), (1, F(1, 2)))

    def test_against_the_definition_to_two_thousand_items(self):
        rng = random.Random(20261222)
        exact = enclosed = 0
        for _ in range(300):
            n = rng.choice([rng.randrange(130), rng.randrange(2001)])
            w = rng.choice([rng.randrange(n + 1), n // 2, (n + 1) // 2, 0])
            p, mid = self.definition(w, n - w)
            t = mcnemar(w, n - w)
            for got, bounds, want in ((t.exact, t.bounds, p), (t.mid_exact, t.mid_bounds, mid)):
                self.holds(bounds, want)
                if got is None:
                    enclosed += 1
                    self.assertGreater(n, 126)
                else:
                    exact += 1
                    self.assertEqual(got, want)
        self.assertTrue(exact > 100 and enclosed > 100, (exact, enclosed))

    def test_the_paired_comparison_feeds_it(self):
        key = [0, 1] * 5
        a = [0, 1, 0, 1, 0, 1, 0, 1, None, 0]
        b = [1, 0, 1, 0, 1, 0, 1, 1, None, 1]
        fold = SelectivePairedFold()
        fold.add_all(a, b, key)
        self.assertEqual(fold.result(), selective_paired(a, b, key))
        self.assertEqual(mcnemar(*fold.result()), mcnemar(*selective_paired(a, b, key)))
        self.assertEqual(mcnemar(*fold.result()).exact, F(9, 128))

    def test_extreme_counts_and_the_walks_limit(self):
        top = (1 << 64) - 1
        with self.assertRaises(fastwsp.Overflow):
            mcnemar(top, 1)
        for bad in ((-1, 0), (0, 1 << 64)):
            with self.assertRaises((OutsideDomain, fastwsp.Overflow)):
                mcnemar(*bad)
        t = mcnemar(top - 1, 1)
        self.assertEqual((t.exact, t.bounds.lo, t.bounds.hi), (None, 0.0, 5e-324))
        steps = 1 << 28
        with self.assertRaises(OutsideDomain):
            mcnemar(steps + 1, steps + 1)
        # The largest walk the release build allows: an odd split as even as it can be, so the p is 1 and the mid-p
        # 1 less C(n, m) / 2^n, which is sqrt(2 / (pi n)) to within 1e-13 at this n.
        start = time.perf_counter()
        t = mcnemar(steps, steps + 1)
        took = time.perf_counter() - start
        self.assertLess(took, 5.0)
        self.assertEqual(t.bounds.hi, 1.0)
        self.assertLess(1.0 - t.bounds.lo, 1e-6)
        near = 1 - math.sqrt(2 / (math.pi * (2 * steps + 1)))
        self.assertTrue(t.mid_bounds.lo - 1e-12 <= near <= t.mid_bounds.hi + 1e-12, (t.mid_bounds, near))
        self.assertLess(t.mid_bounds.hi - t.mid_bounds.lo, 1e-6)


if __name__ == "__main__":
    unittest.main()
