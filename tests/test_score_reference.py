"""The share of pairs in order (SCORE-PAIRS-IN-ORDER) against a plain reference written apart
(tests/reference/score.py, standard library only, beside the part for the confusion table), on the built package:
every pair of short lists of scores with every number, the share, the bytes and the digest; the answer under any
order within a side, with the sides swapped and under a rising map; the fold of every short stream at every cut and
merged in every order; every limit at its value and one past it; every refusal in its order and its words; and the
check passing exactly the claims the reference passes, with claims forged one way at a time, each refused beside the
true one that passes."""

import hashlib
import importlib.util
import itertools
import unittest
from fractions import Fraction
from pathlib import Path

from fastwsp import BudgetSpent, InexactRefused, OutsideDomain, Overflow
from fastwsp.measure.score import PairsFold, PairsInOrder, check_pairs, pairs_in_order

_spec = importlib.util.spec_from_file_location("reference_score", Path(__file__).parent / "reference" / "score.py")
reference = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(reference)

U64 = 2**64 - 1
U128 = 2**128 - 1
U32 = 2**32 - 1
I128_MIN, I128_MAX = -(2**127), 2**127 - 1
MAX_SCORES = reference.MAX_SCORES
PAIRS, PAIRS_READ = reference.PAIRS, reference.PAIRS_READ
KINDS = {"OutsideDomain": OutsideDomain, "Overflow": Overflow, "InexactRefused": InexactRefused,
         "BudgetSpent": BudgetSpent}


def lists(values, longest):
    for n in range(longest + 1):
        yield from (list(x) for x in itertools.product(values, repeat=n))


def five(p):
    return (p.greater, p.tied, p.less, p.high, p.low)


def outcome(call):
    """("value", what the call gave), or (the refusal's name, its operation or budget)."""
    try:
        return ("value", call())
    except (OutsideDomain, Overflow, InexactRefused) as e:
        return (type(e).__name__, e.operation)
    except BudgetSpent as e:
        return ("BudgetSpent", str(e.budget))


def expected(call):
    try:
        return ("value", call())
    except reference.Refusal as e:
        return (e.kind, str(e).split(": ", 1)[1] if ": " in str(e) else "")


def fold_of(events):
    fold = PairsFold()
    for side, s in events:
        (fold.add_high if side == "high" else fold.add_low)(s)
    return fold


def reference_fold(events):
    fold = reference.Fold()
    for side, s in events:
        fold.add(side, s)
    return fold


def fold_state(fold):
    return (fold.high, fold.low, fold.scores, five(fold.result()))


def reference_state(fold):
    return (fold.high(), fold.low(), fold.scores(), fold.result())


SMALL = list(lists([0, 1, 2], 4))  # 121 lists
WIDE = list(lists([I128_MIN, -1, Fraction(1, 2), 1, I128_MAX], 3))  # 156 lists, the ends of i128 and a fraction


class EveryPairOfShortLists(unittest.TestCase):
    def assert_as_reference(self, high, low):
        want = reference.pairs(high, low)
        got = pairs_in_order(high, low)
        self.assertEqual(five(got), want, (high, low))
        self.assertEqual(got.twice, reference.twice(want), (high, low))
        self.assertEqual(got.share, reference.share(want), (high, low))
        data = reference.pairs_bytes(want)
        self.assertEqual(got.bytes(), data, (high, low))
        self.assertEqual(got.digest(), hashlib.sha256(data).hexdigest(), (high, low))
        self.assertEqual(PairsInOrder.read(data), got, (high, low))
        self.assertEqual(PairsInOrder(*want), got, (high, low))
        return got

    def test_every_pair_of_the_121_lists_of_up_to_four_scores_from_0_to_2(self):
        for high in SMALL:
            for low in SMALL:
                got = self.assert_as_reference(high, low)
                n = len(high) * len(low)
                self.assertIs(check_pairs(high, low, got, n), True)
                if n:
                    with self.assertRaises(BudgetSpent) as caught:
                        check_pairs(high, low, got, n - 1)
                    self.assertEqual(caught.exception.budget, n - 1)

    def test_every_pair_of_the_156_lists_of_up_to_three_scores_at_the_ends_of_i128_and_a_fraction(self):
        for high in WIDE:
            for low in WIDE:
                got = self.assert_as_reference(high, low)
                self.assertIs(check_pairs(high, low, got, U32), True)

    def test_lists_of_up_to_five_scores_from_0_to_2_against_lists_of_up_to_three(self):
        for high in lists([0, 1, 2], 5):
            for low in lists([0, 1, 2], 3):
                self.assert_as_reference(high, low)

    def test_a_score_is_a_number_whatever_form_it_is_given_in(self):
        from fastwsp.ground.num import Rational

        forms = [1, Fraction(2, 2), Rational(3, 3), Fraction(1, 1)]
        got = pairs_in_order(forms, [1, Fraction(1, 2), Rational(3, 2)])
        self.assertEqual(five(got), reference.pairs([1, 1, 1, 1], [1, Fraction(1, 2), Fraction(3, 2)]))

    def test_the_examples_of_the_definitions(self):
        # (high, low, greater, tied, less, share)
        for high, low, want, share in [
            ([3, 5, 5, 9], [1, 5, 7], (6, 2, 4, 4, 3), Fraction(7, 12)),
            ([2, 3], [1, 1, 0], (6, 0, 0, 2, 3), Fraction(1)),
            ([0], [1, 2], (0, 0, 2, 1, 2), Fraction(0)),
            ([4, 4], [4, 4, 4], (0, 6, 0, 2, 3), Fraction(1, 2)),
            ([], [1, 2], (0, 0, 0, 0, 2), None),
            ([], [], (0, 0, 0, 0, 0), None),
            ([1, 2], [], (0, 0, 0, 2, 0), None),
            ([I128_MAX, I128_MIN], [I128_MIN, I128_MAX, 0], (2, 2, 2, 2, 3), Fraction(1, 2)),
            ([Fraction(1, 2)], [Fraction(1, 3), Fraction(1, 2), Fraction(2, 3)], (1, 1, 1, 1, 3), Fraction(1, 2)),
            ([1, 2, 3, 4], [1, 2, 3, 4], (6, 4, 6, 4, 4), Fraction(1, 2)),
        ]:
            self.assertEqual(reference.pairs(high, low), want, (high, low))
            self.assertEqual(reference.share(want), share, (high, low))
            self.assertEqual(five(self.assert_as_reference(high, low)), want)


class MannAndWhitney1947(unittest.TestCase):
    """U, "the number of times a y precedes an x" (p. 51), is `greater` with the x's the high side."""

    @staticmethod
    def statistics(n, m):
        """U of every arrangement of n x's and m y's at the places 0 to n + m - 1, by the reference's count."""
        out = []
        for xs in itertools.combinations(range(n + m), n):
            ys = [p for p in range(n + m) if p not in xs]
            out.append(reference.pairs(list(xs), ys)[0])
        return out

    def test_the_example_of_page_60(self):
        # "x1x2x3x4x5y1x6y2y3y4y5y6": one y precedes one x, so U = 1; with every x first, U = 0.
        for xs, ys, u in [([1, 2, 3, 4, 5, 7], [6, 8, 9, 10, 11, 12], 1), ([1, 2, 3, 4, 5, 6], range(7, 13), 0)]:
            self.assertEqual(reference.pairs(xs, list(ys))[0], u)
            self.assertEqual(pairs_in_order(xs, list(ys)).greater, u)
        # "P(U <= 1) = .002" for six of each: 2 of the 924 arrangements.
        us = self.statistics(6, 6)
        self.assertEqual((len(us), sum(u <= 1 for u in us)), (924, 2))

    def test_table_1_where_the_two_samples_are_of_one_size_each_figure_rounded(self):
        # Pages 52 to 54, the probability of a U not larger than that tabulated, n = m from 3 to 8, read off the
        # page. Each is the exact share rounded to three places: at n = m = 8, U = 3, 7/12870 is printed .001.
        printed = {3: [50, 100, 200, 350, 500, 650], 4: [14, 29, 57, 100, 171, 243, 343, 443, 557],
                   5: [4, 8, 16, 28, 48, 75, 111, 155, 210, 274, 345, 421, 500, 579],
                   6: [1, 2, 4, 8, 13, 21, 32, 47, 66, 90, 120, 155, 197, 242, 294, 350, 409, 469, 531],
                   7: [0, 1, 1, 2, 3, 6, 9, 13, 19, 27, 36, 49, 64, 82, 104, 130, 159, 191, 228, 267, 310, 355, 402,
                       451, 500, 549],
                   8: [0, 0, 0, 1, 1, 1, 2, 3, 5, 7, 10, 14, 19, 25, 32, 41, 52, 65, 80, 97, 117, 139, 164, 191, 221,
                       253, 287, 323, 360, 399, 439, 480, 520]}
        for n, column in printed.items():
            us = self.statistics(n, n)
            self.assertEqual(len(column), (n * n + 1) // 2 + 1)  # U from 0 to nm/2, rounded up
            for u, figure in enumerate(column):
                share = Fraction(sum(x <= u for x in us), len(us))
                self.assertLessEqual(abs(share - Fraction(figure, 1000)), Fraction(1, 2000), (n, u))
        self.assertEqual(Fraction(sum(x <= 3 for x in self.statistics(8, 8)), 12870), Fraction(7, 12870))

    def test_table_1_prints_one_figure_cut_where_rounding_gives_the_next(self):
        # n = 4, m = 3 (p. 52): .028 .057 .114 .200 .314 .429 .571; at U = 0 the share is 1/35, which rounds to .029.
        us = self.statistics(4, 3)
        shares = [Fraction(sum(x <= u for x in us), len(us)) for u in range(7)]
        self.assertEqual(shares[0], Fraction(1, 35))
        for share, figure in zip(shares, [28, 57, 114, 200, 314, 429, 571]):
            rounded = abs(share - Fraction(figure, 1000)) <= Fraction(1, 2000)
            self.assertEqual(rounded, share != Fraction(1, 35), share)
        self.assertTrue(Fraction(28, 1000) <= shares[0] < Fraction(29, 1000))

    def test_u_is_mn_and_a_half_m_m_plus_1_less_the_ranks_of_the_ys_and_its_mean_and_variance(self):
        # Page 51, U = mn + m(m + 1)/2 - T; equations (2) and (5): E(U) = nm/2, E((U - nm/2)^2) = nm(n + m + 1)/12.
        for n in range(1, 6):
            for m in range(1, 6):
                us = []
                for xs in itertools.combinations(range(1, n + m + 1), n):
                    ys = [r for r in range(1, n + m + 1) if r not in xs]
                    u = pairs_in_order(list(xs), ys).greater
                    self.assertEqual(u, m * n + m * (m + 1) // 2 - sum(ys))
                    us.append(u)
                mean = Fraction(sum(us), len(us))
                self.assertEqual(mean, Fraction(n * m, 2))
                self.assertEqual(Fraction(sum((u - mean) ** 2 for u in us), len(us)), Fraction(n * m * (n + m + 1), 12))


class WhatTheOrderAndTheSidesGive(unittest.TestCase):
    def test_any_order_of_the_scores_within_a_side_gives_the_same_bytes(self):
        for high in lists([0, 1, 2], 4):
            for low in lists([0, 1, 2], 3):
                want = pairs_in_order(high, low).bytes()
                for h in set(itertools.permutations(high)):
                    self.assertEqual(pairs_in_order(list(h), low).bytes(), want, (h, low))
                for l in set(itertools.permutations(low)):
                    self.assertEqual(pairs_in_order(high, list(l)).bytes(), want, (high, l))

    def test_swapping_the_sides_swaps_greater_and_less_and_the_shares_sum_to_one(self):
        for high in SMALL:
            for low in SMALL:
                one, other = pairs_in_order(high, low), pairs_in_order(low, high)
                self.assertEqual(five(other), (one.less, one.tied, one.greater, one.low, one.high), (high, low))
                if one.share is None:
                    self.assertIsNone(other.share)
                else:
                    self.assertEqual(one.share + other.share, 1, (high, low))

    def test_a_strictly_rising_map_changes_nothing_and_negating_swaps_greater_and_less(self):
        maps = [lambda s: s + 7, lambda s: 2 * s, lambda s: Fraction(s, 3) - 5, lambda s: s**3 + s]
        for high in SMALL:
            for low in SMALL:
                one = five(pairs_in_order(high, low))
                for f in maps:
                    self.assertEqual(five(pairs_in_order([f(s) for s in high], [f(s) for s in low])), one)
                g, t, l, h, w = one
                self.assertEqual(five(pairs_in_order([-s for s in high], [-s for s in low])), (l, t, g, h, w))

    def test_all_equal_all_above_and_all_below(self):
        for h in range(5):
            for l in range(5):
                if h * l == 0:
                    continue
                self.assertEqual(pairs_in_order([3] * h, [3] * l).share, Fraction(1, 2))
                self.assertEqual(pairs_in_order([4] * h, [3] * l).share, 1)
                self.assertEqual(pairs_in_order([2] * h, [3] * l).share, 0)


EVENTS = [(side, s) for side in ("high", "low") for s in (0, 1, 2)]


class TheFold(unittest.TestCase):
    def test_every_stream_of_up_to_four_events_folds_as_the_reference_at_every_cut_in_either_order(self):
        for n in range(5):
            for events in itertools.product(EVENTS, repeat=n):
                whole = fold_of(events)
                want = reference_state(reference_fold(events))
                self.assertEqual(fold_state(whole), want, events)
                highs = [s for side, s in events if side == "high"]
                lows = [s for side, s in events if side == "low"]
                self.assertEqual(five(whole.result()), five(pairs_in_order(highs, lows)), events)
                for cut in range(n + 1):
                    a, b = fold_of(events[:cut]), fold_of(events[cut:])
                    ab, ba = fold_of(events[:cut]), fold_of(events[cut:])
                    ab.merge(b)
                    ba.merge(a)
                    self.assertEqual(fold_state(ab), want, (events, cut))
                    self.assertEqual(fold_state(ba), want, (events, cut))
                    self.assertEqual(ab, whole)
                    self.assertEqual(ba, whole)

    def test_three_parts_merge_in_every_order_and_every_grouping_to_the_whole(self):
        for events in itertools.product(EVENTS, repeat=3):
            whole = fold_state(fold_of(events))
            parts = [[e] for e in events]
            for order in itertools.permutations(range(3)):
                left = fold_of(parts[order[0]])
                left.merge(fold_of(parts[order[1]]))
                left.merge(fold_of(parts[order[2]]))
                right = fold_of(parts[order[1]])
                right.merge(fold_of(parts[order[2]]))
                first = fold_of(parts[order[0]])
                first.merge(right)
                self.assertEqual(fold_state(left), whole, (events, order))
                self.assertEqual(fold_state(first), whole, (events, order))

    def test_a_count_is_that_many_single_adds_and_a_count_of_0_adds_no_score(self):
        for s in (0, Fraction(-1, 3), I128_MAX):
            for n in range(5):
                by_count, by_one = PairsFold(), PairsFold()
                by_count.add_high_count(s, n)
                by_count.add_low_count(s + 1 if s != I128_MAX else 0, n)
                for _ in range(n):
                    by_one.add_high(s)
                    by_one.add_low(s + 1 if s != I128_MAX else 0)
                self.assertEqual(by_count, by_one)
                self.assertEqual(by_count.scores, 2 if n else 0)
        fold = fold_of([("high", 1), ("low", 0)])
        before = fold_state(fold)
        fold.add_high_count(5, 0)
        fold.add_low_count(6, 0)
        self.assertEqual(fold_state(fold), before)

    def test_an_empty_fold_has_no_share(self):
        p = PairsFold().result()
        self.assertEqual((five(p), p.twice, p.share), ((0, 0, 0, 0, 0), 0, None))


def full_fold():
    fold = PairsFold()
    for s in range(MAX_SCORES):
        fold.add_high(s)
    return fold


class EveryLimitAndOnePast(unittest.TestCase):
    def test_the_most_distinct_scores_and_one_more_over_the_two_sides(self):
        everything = list(range(MAX_SCORES))
        for high, low in [(everything, []), ([], everything)]:
            self.assertEqual(outcome(lambda: five(pairs_in_order(high, low))),
                             expected(lambda: reference.pairs(high, low)))
        # Too many pairs to count one by one here: the counts by their sums. Of 0 to 39,999 against 30,000 to
        # 65,535, the 10,000 shared scores tie once each and the high h above 30,000 is above h - 30,000 lows.
        self.assertEqual(five(pairs_in_order(everything[:40000], everything[30000:])),
                         (49_995_000, 10_000, 40_000 * 35_536 - 49_995_000 - 10_000, 40_000, 35_536))
        half = MAX_SCORES * (MAX_SCORES - 1) // 2
        self.assertEqual(five(pairs_in_order(everything, everything)),
                         (half, MAX_SCORES, half, MAX_SCORES, MAX_SCORES))
        more = list(range(MAX_SCORES + 1))
        for high, low in [(more, []), ([], more), (more[:40000], more[30000:]), (more[:1], more[1:])]:
            self.assertEqual(outcome(lambda: pairs_in_order(high, low)), ("OutsideDomain", PAIRS))
            self.assertEqual(expected(lambda: reference.pairs(high, low)), ("OutsideDomain", PAIRS))  # before a pair

    def test_a_score_past_the_most_is_refused_by_the_fold_and_changes_nothing(self):
        fold = full_fold()
        self.assertEqual(fold.scores, MAX_SCORES)
        for add in (lambda: fold.add_high(MAX_SCORES), lambda: fold.add_low(-1),
                    lambda: fold.add_high_count(Fraction(1, 2), 3), lambda: fold.add_low_count(MAX_SCORES, 1)):
            self.assertEqual(outcome(add), ("OutsideDomain", PAIRS))
            self.assertEqual((fold.high, fold.low, fold.scores), (MAX_SCORES, 0, MAX_SCORES))
        fold.add_low(7)  # a score held already
        fold.add_low_count(MAX_SCORES, 0)  # a count of 0 adds no score, so none past the most
        self.assertEqual((fold.high, fold.low, fold.scores), (MAX_SCORES, 1, MAX_SCORES))
        one = PairsFold()
        one.add_low(MAX_SCORES)
        before_one = (one.high, one.low, one.scores)
        self.assertEqual(outcome(lambda: fold.merge(one)), ("OutsideDomain", PAIRS))
        self.assertEqual(outcome(lambda: one.merge(fold)), ("OutsideDomain", PAIRS))
        self.assertEqual((fold.high, fold.low, fold.scores), (MAX_SCORES, 1, MAX_SCORES))
        self.assertEqual((one.high, one.low, one.scores), before_one)

    def test_a_side_past_2_to_the_64_less_1_items_is_refused_and_changes_nothing(self):
        fold = PairsFold()
        fold.add_high_count(1, U64)
        fold.add_low_count(1, U64)
        before = (fold.high, fold.low, fold.scores)
        for add in (lambda: fold.add_high(1), lambda: fold.add_high(2), lambda: fold.add_low_count(0, 1),
                    lambda: fold.add_high_count(3, U64)):
            self.assertEqual(outcome(add), ("Overflow", PAIRS))
            self.assertEqual((fold.high, fold.low, fold.scores), before)
        ref = reference.Fold()
        ref.add("high", 1, U64)
        self.assertEqual(expected(lambda: ref.add("high", 2)), ("Overflow", PAIRS))
        other = PairsFold()
        other.add_low(5)
        self.assertEqual(outcome(lambda: fold.merge(other)), ("Overflow", PAIRS))
        self.assertEqual(outcome(lambda: other.merge(fold)), ("Overflow", PAIRS))
        self.assertEqual((fold.high, fold.low, fold.scores), before)
        self.assertEqual((other.high, other.low, other.scores), (0, 1, 1))

    def test_pairs_below_2_to_the_126_are_counted_and_at_it_refused(self):
        for high, low in [(2**63 - 1, 2**63), (2**63, 2**63 - 1), (U64, 2**62 - 1), (1, U64)]:
            fold = PairsFold()
            fold.add_high_count(1, high)
            fold.add_low_count(0, low)
            got = fold.result()
            ref = reference.Fold()
            ref.add("high", 1, high)
            ref.add("low", 0, low)
            self.assertEqual(five(got), ref.result())
            self.assertEqual((got.twice, got.share), (2 * high * low, 1))
            self.assertEqual(PairsInOrder.read(got.bytes()), got)
        for high, low in [(2**63, 2**63), (U64, U64), (2**62, 2**64 - 1)]:
            if high * low < 2**126:
                continue
            fold = PairsFold()
            fold.add_high_count(1, high)
            fold.add_low_count(1, low)
            self.assertEqual(outcome(fold.result), ("Overflow", PAIRS))
            self.assertEqual(outcome(lambda: PairsInOrder(0, high * low, 0, high, low)), ("Overflow", PAIRS))
            self.assertEqual(expected(lambda: reference.pairs_value(0, high * low, 0, high, low)), ("Overflow", PAIRS))

    def test_a_tied_pair_is_one_half_at_the_widest(self):
        fold = PairsFold()
        fold.add_high_count(1, 2**63 - 1)
        fold.add_low_count(1, 2**63)
        got = fold.result()
        self.assertEqual((got.tied, got.twice, got.share), ((2**63 - 1) * 2**63, (2**63 - 1) * 2**63, Fraction(1, 2)))
        fold.add_low_count(0, 0)
        fold.add_high_count(2, 0)
        self.assertEqual(fold.result(), got)

    def test_the_budget_of_the_check_at_its_value_and_one_short(self):
        p = pairs_in_order([1, 2], [1, 2])
        self.assertIs(check_pairs([1, 2], [1, 2], p, 4), True)
        self.assertEqual(outcome(lambda: check_pairs([1, 2], [1, 2], p, 3)), ("BudgetSpent", "3"))
        # The budget is refused before any of the claim is read, so a false claim is refused the same.
        false = PairsInOrder(4, 0, 0, 2, 2)
        self.assertEqual(outcome(lambda: check_pairs([1, 2], [1, 2], false, 3)), ("BudgetSpent", "3"))
        wrong_sizes = PairsInOrder(0, 0, 0, 0, 0)
        self.assertEqual(outcome(lambda: check_pairs([1, 2], [1, 2], wrong_sizes, 0)), ("BudgetSpent", "0"))
        self.assertIs(check_pairs([], [], wrong_sizes, 0), True)
        self.assertIs(check_pairs([], [1, 2, 3], PairsInOrder(0, 0, 0, 0, 3), 0), True)
        self.assertIs(check_pairs([1], [1], PairsInOrder(0, 1, 0, 1, 1), U32), True)

    def test_the_greatest_budget_and_one_past_it(self):
        high, low = list(range(65_536)), list(range(65_536))
        claim = PairsInOrder(0, 0, 0, 0, 0)
        self.assertEqual(outcome(lambda: check_pairs(high, low, claim, U32)), ("BudgetSpent", str(U32)))
        self.assertEqual(expected(lambda: reference.pairs_check(high, low, (0, 0, 0, 0, 0), U32)),
                         ("BudgetSpent", str(U32)))
        self.assertEqual(outcome(lambda: check_pairs([1], [1], claim, U32 + 1))[0], "Overflow")


class EveryRefusalInItsOrderAndItsWords(unittest.TestCase):
    def test_a_float_for_a_score_is_inexact_wherever_a_score_is_read(self):
        fold = PairsFold()
        p = pairs_in_order([1], [0])
        for bad in (0.5, 1.0, float("inf")):
            for call in (lambda: pairs_in_order([1, bad], [0]), lambda: pairs_in_order([1], [bad]),
                         lambda: check_pairs([bad], [0], p, 1), lambda: check_pairs([1], [bad], p, 1),
                         lambda: fold.add_high(bad), lambda: fold.add_low(bad),
                         lambda: fold.add_high_count(bad, 1), lambda: fold.add_low_count(bad, 1)):
                self.assertEqual(outcome(call)[0], "InexactRefused")
                self.assertEqual((fold.high, fold.low, fold.scores), (0, 0, 0))
            self.assertEqual(expected(lambda: reference.pairs([bad], [])), ("InexactRefused",
                                                                         "a float where a score is expected"))
        # A float is refused even where the budget would refuse the call.
        self.assertEqual(outcome(lambda: check_pairs([1, 0.5], [0], p, 0))[0], "InexactRefused")

    def test_what_is_not_a_count_is_refused_as_the_reader_of_a_whole_number_refuses_it(self):
        fold = PairsFold()
        for bad, kind in [(1.0, "OutsideDomain"), (True, "OutsideDomain"), (-1, "OutsideDomain"),
                          (2**64, "Overflow"), (2**127 - 1, "Overflow"), (-(2**127), "OutsideDomain")]:
            self.assertEqual(outcome(lambda: fold.add_high_count(1, bad))[0], kind, bad)
            self.assertEqual(outcome(lambda: fold.add_low_count(1, bad))[0], kind, bad)
            self.assertEqual(outcome(lambda: check_pairs([1], [1], pairs_in_order([1], [1]), bad))[0],
                             kind if bad != 2**64 else "Overflow", bad)
            self.assertEqual((fold.high, fold.low, fold.scores), (0, 0, 0))

    def test_five_numbers_that_are_no_value(self):
        cases = [
            ((1, 0, 0, 1, 2), ("OutsideDomain", PAIRS)),
            ((0, 0, 0, 1, 1), ("OutsideDomain", PAIRS)),
            ((1, 1, 0, 1, 1), ("OutsideDomain", PAIRS)),
            ((U128, 1, 0, 1, 1), ("OutsideDomain", PAIRS)),
            ((U128, U128, U128, U64, U64), ("Overflow", PAIRS)),
            ((0, 0, 0, 2**63, 2**63), ("Overflow", PAIRS)),
            ((2**126, 0, 0, 2**63, 2**63), ("Overflow", PAIRS)),
            ((0, 0, 0, 0, U64), ("value", (0, 0, 0, 0, U64))),
            (((2**63 - 1) * 2**63, 0, 0, 2**63 - 1, 2**63), ("value", ((2**63 - 1) * 2**63, 0, 0, 2**63 - 1, 2**63))),
        ]
        for numbers, want in cases:
            self.assertEqual(expected(lambda: reference.pairs_value(*numbers)), want, numbers)
            got = outcome(lambda: PairsInOrder(*numbers))
            self.assertEqual(got if got[0] != "value" else ("value", five(got[1])), want, numbers)
        for numbers in [(U128 + 1, 0, 0, 1, 1), (0, 0, 0, U64 + 1, 0), (0, 0, 0, 0, U64 + 1)]:
            self.assertEqual(outcome(lambda: PairsInOrder(*numbers))[0], "Overflow", numbers)
        for numbers in [(-1, 0, 0, 0, 0), (0, 0, 0, -1, 0), (0.0, 0, 0, 0, 0), (False, 0, 0, 0, 0)]:
            self.assertEqual(outcome(lambda: PairsInOrder(*numbers))[0], "OutsideDomain", numbers)


def form(names_values):
    return b"".join(reference.field(n, v) for n, v in names_values)


VALUES = [(6, 2, 4, 4, 3), (0, 0, 0, 0, 0), (0, 0, 0, 0, U64), ((2**63 - 1) * 2**63, 0, 0, 2**63 - 1, 2**63),
          (1, 1, 1, 1, 3), (0, 6, 0, 2, 3)]


class TheByteForm(unittest.TestCase):
    def test_bytes_that_are_no_value_are_refused_as_the_reference_refuses_them(self):
        good = [("record", "score-pairs-in-order"), ("high", "4"), ("low", "3"), ("greater", "6"), ("tied", "2"),
                ("less", "4")]
        forms = {
            "empty": b"",
            "another record": form([("record", "score-confusion")] + good[1:]),
            "a leading zero": form(good[:1] + [("high", "04")] + good[2:]),
            "a sign": form(good[:1] + [("high", "+4")] + good[2:]),
            "the counts out of order": form(good[:3] + [good[4], good[3], good[5]]),
            "a field missing": form(good[:-1]),
            "a field more": form(good + [("less", "4")]),
            "counts that do not sum": form(good[:3] + [("greater", "7")] + good[4:]),
            "pairs at 2^126": form(good[:1] + [("high", str(2**63)), ("low", str(2**63)), ("greater", str(2**126)),
                                               ("tied", "0"), ("less", "0")]),
            "a side past 64 bits": form(good[:1] + [("high", str(2**64)), ("low", "0"), ("greater", "0"),
                                                    ("tied", "0"), ("less", "0")]),
            "a count past 128 bits": form(good[:1] + [("high", "1"), ("low", "1"), ("greater", str(2**128)),
                                                      ("tied", "0"), ("less", "0")]),
            "a byte more": form(good) + b"\n",
            "a width too long": form(good).replace(b"high 1\n", b"high 2\n", 1),
        }
        for what, data in forms.items():
            self.assertEqual(expected(lambda: reference.pairs_read(data)), ("OutsideDomain", PAIRS_READ), what)
            self.assertEqual(outcome(lambda: PairsInOrder.read(data)), ("OutsideDomain", PAIRS_READ), what)

    def test_every_byte_of_a_value_changed_reads_as_the_reference_reads_it(self):
        for value in VALUES:
            data = reference.pairs_bytes(value)
            for at in range(len(data)):
                for b in b"0159 \n-+aeh":
                    if data[at] == b:
                        continue
                    changed = data[:at] + bytes([b]) + data[at + 1:]
                    want = expected(lambda: reference.pairs_read(changed))
                    got = outcome(lambda: PairsInOrder.read(changed))
                    self.assertEqual(got if got[0] != "value" else ("value", five(got[1])), want, changed)


class TheCheck(unittest.TestCase):
    def verdict(self, high, low, numbers, budget):
        """The package's verdict on a claim of five numbers, built by `PairsInOrder`; None where it is no value."""
        try:
            claim = PairsInOrder(*numbers)
        except (OutsideDomain, Overflow):
            return None
        return outcome(lambda: check_pairs(high, low, claim, budget))

    def test_on_every_pair_of_lists_of_up_to_two_scores_every_claim_of_up_to_three_a_side_as_the_reference(self):
        claims = [(g, t, h * w - g - t, h, w) for h in range(4) for w in range(4)
                  for g in range(h * w + 1) for t in range(h * w + 1 - g)]
        passed = 0
        for high in lists([0, 1, 2], 2):
            for low in lists([0, 1, 2], 2):
                for numbers in claims:
                    want = expected(lambda: reference.pairs_check(high, low, numbers, 9))
                    self.assertEqual(self.verdict(high, low, numbers, 9), want, (high, low, numbers))
                    passed += want == ("value", True)
        self.assertEqual(passed, 13 * 13)  # exactly the one true claim of each pair of lists

    def test_on_every_pair_of_lists_of_up_to_three_scores_every_claim_of_their_sizes_as_the_reference(self):
        for high in lists([0, 1, 2], 3):
            for low in lists([0, 1, 2], 3):
                h, w = len(high), len(low)
                for g in range(h * w + 1):
                    for t in range(h * w + 1 - g):
                        numbers = (g, t, h * w - g - t, h, w)
                        want = expected(lambda: reference.pairs_check(high, low, numbers, h * w))
                        self.assertEqual(self.verdict(high, low, numbers, h * w), want, (high, low, numbers))

    def test_forged_claims_each_refused_beside_the_true_one(self):
        for high in SMALL:
            for low in SMALL:
                true = pairs_in_order(high, low)
                g, t, l, h, w = five(true)
                n = h * w
                self.assertIs(check_pairs(high, low, true, n), True)
                # A count moved by one between in order, tied and out of order.
                moved = [(g + 1, t - 1, l), (g - 1, t + 1, l), (g + 1, t, l - 1), (g - 1, t, l + 1),
                         (g, t + 1, l - 1), (g, t - 1, l + 1)]
                for counts in moved:
                    if min(counts) < 0:
                        continue
                    numbers = counts + (h, w)
                    self.assertEqual(self.verdict(high, low, numbers, n), ("value", False), (high, low, numbers))
                    self.assertEqual(reference.pairs_check(high, low, numbers, n), False)
                # Sides of other sizes, the counts made to add up to them.
                for hh, ww in [(h + 1, w), (h, w + 1), (w, h)]:
                    if (hh, ww) == (h, w):
                        continue
                    numbers = (g + hh * ww - n, t, l, hh, ww) if g + hh * ww - n >= 0 else (0, hh * ww, 0, hh, ww)
                    self.assertEqual(self.verdict(high, low, numbers, n), ("value", False), (high, low, numbers))
                # The greater and the less swapped, true only where they are equal.
                swapped = (l, t, g, h, w)
                self.assertEqual(self.verdict(high, low, swapped, n), ("value", g == l), (high, low))
                # A budget one short.
                if n:
                    self.assertEqual(self.verdict(high, low, (g, t, l, h, w), n - 1), ("BudgetSpent", str(n - 1)))

    def test_the_claim_of_other_lists_of_the_same_sizes_passes_exactly_where_their_counts_are_equal(self):
        for high in lists([0, 1, 2], 3):
            for low in lists([0, 1, 2], 2):
                mine = five(pairs_in_order(high, low))
                for other_high in lists([0, 1, 2], len(high)):
                    if len(other_high) != len(high):
                        continue
                    theirs = pairs_in_order(other_high, low)
                    self.assertIs(check_pairs(high, low, theirs, 9), five(theirs) == mine, (high, low, other_high))

    def test_totals_that_do_not_add_up_are_no_claim(self):
        # The check is never handed them: neither the constructor nor the reader makes them.
        for numbers in [(6, 2, 5, 4, 3), (6, 2, 3, 4, 3), (0, 0, 0, 4, 3), (12, 0, 1, 4, 3)]:
            self.assertEqual(outcome(lambda: PairsInOrder(*numbers)), ("OutsideDomain", PAIRS))
            g, t, l, h, w = numbers
            data = form([("record", "score-pairs-in-order"), ("high", str(h)), ("low", str(w)), ("greater", str(g)),
                         ("tied", str(t)), ("less", str(l))])
            self.assertEqual(outcome(lambda: PairsInOrder.read(data)), ("OutsideDomain", PAIRS_READ))
            self.assertIs(reference.pairs_check([3, 5, 5, 9], [1, 5, 7], numbers, 12), False)

    def test_the_lines_the_javascript_test_holds(self):
        # tests/test_js_score_reference.mjs holds these claims of high [3, 5, 5, 9], low [1, 5, 7] with these verdicts.
        high, low = [3, 5, 5, 9], [1, 5, 7]
        for numbers, budget, want in [
            ((6, 2, 4, 4, 3), 12, ("value", True)),
            ((7, 1, 4, 4, 3), 12, ("value", False)),
            ((5, 3, 4, 4, 3), 12, ("value", False)),
            ((6, 1, 5, 4, 3), 12, ("value", False)),
            ((6, 3, 3, 4, 3), 12, ("value", False)),
            ((7, 2, 3, 4, 3), 12, ("value", False)),
            ((5, 2, 5, 4, 3), 12, ("value", False)),
            ((4, 2, 6, 4, 3), 12, ("value", False)),
            ((10, 2, 4, 4, 4), 12, ("value", False)),
            ((3, 2, 4, 3, 3), 12, ("value", False)),
            ((6, 2, 4, 4, 3), 11, ("BudgetSpent", "11")),
            ((6, 2, 4, 4, 3), U32, ("value", True)),
        ]:
            self.assertEqual(expected(lambda: reference.pairs_check(high, low, numbers, budget)), want, numbers)
            self.assertEqual(self.verdict(high, low, numbers, budget), want, numbers)


if __name__ == "__main__":
    unittest.main()
