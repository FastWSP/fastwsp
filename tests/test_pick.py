"""fastwsp.ground.pick: a decision that can say nothing, or these tie, and whole seats shared out by claims, a tie
given as the set of fair answers; each value checked against its input alone, and every refusal by its name."""
import importlib.util
import itertools
import random
import unittest
from fractions import Fraction as F
from pathlib import Path

import fastwsp
from fastwsp.ground.pick import Decision, Rule, Shares, apportion, decide, verify_decision, verify_shares

TOP, LOW = 2**127 - 1, -2**127
METHODS = ("hamilton", "jefferson", "webster", "adams", "dean", "huntington")
# What is not a count, with the refusal the reader of a whole number gives it.
NOT_COUNTS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
              (2**64, fastwsp.Overflow), (TOP, fastwsp.Overflow), (LOW, fastwsp.OutsideDomain))


def decided(scores, rule):
    d = decide(scores, rule)
    assert verify_decision(scores, d) == [], (scores, d.text())
    return d


def shared(claims, seats, method):
    s = apportion(claims, seats, method)
    assert verify_shares(claims, s) == [], (claims, s.text())
    assert (s.method, s.seats) == (method, seats)
    return s.sure, s.tied, s.open


class Decide(unittest.TestCase):
    def test_a_rule_holds_its_floors_and_margin_and_refuses_a_negative_margin(self):
        rule = Rule(F(1, 2), above=0)
        self.assertEqual((rule.margin, rule.above, rule.at_least), (F(1, 2), 0, None))
        self.assertIsInstance(rule.margin, F)
        self.assertEqual(rule.text(), "pick-rule\nabove 0\nat-least none\nmargin 1/2\n")
        self.assertEqual((rule.bytes(), len(rule.bytes())), (rule.text().encode(), 43))
        self.assertEqual(rule.digest(), "e218b33b72963faa783f7a060f52058e807459a2e48a2cb8ec9b9f08165525a8")
        self.assertEqual((Rule().margin, Rule().above, Rule(at_least=F(1, 3)).at_least), (0, None, F(1, 3)))
        self.assertEqual(Rule(0), Rule())
        self.assertNotEqual(Rule(1), Rule())
        self.assertIn("e218b33b", repr(rule))
        for margin in (-1, F(-1, 3), LOW):
            with self.assertRaises(fastwsp.OutsideDomain):
                Rule(margin)
        for bad in ((0.5, None, None), (0, 0.5, None), (0, None, 0.5)):
            with self.assertRaises(fastwsp.InexactRefused):
                Rule(*bad)

    def test_the_best_options_tie_and_the_text_is_canonical(self):
        d = decided([3, 5, 5, 1], Rule())
        self.assertEqual((d.options, d.best, d.tied, d.gap, d.verdict, d.choice), (4, 5, (1, 2), 2, "tied", None))
        text = "pick-decision\nabove none\nat-least none\nmargin 0\noptions 4\nbest 5\nverdict tied\ntied 1 2\ngap 2\n"
        self.assertEqual((d.text(), d.bytes(), len(d.bytes())), (text, text.encode(), 93))
        self.assertEqual(d.digest(), "2e7166319c7cb5a9a310ba17eefe7c9ca49e7093092d0eea1140dbb7a04a3b8f")
        self.assertEqual(d, Decision(Rule(), 4, 5, [1, 2], 2))
        self.assertEqual(d.rule, Rule())
        self.assertIn("2e716631", repr(d))

    def test_one_leader_is_chosen_and_a_failed_floor_says_nothing(self):
        d = decided([F(1, 2), F(1, 3)], Rule())
        self.assertEqual((d.best, d.tied, d.gap, d.verdict, d.choice), (F(1, 2), (0,), F(1, 6), "chosen", 0))
        d = decided([0, 0], Rule(above=0))
        self.assertEqual((d.best, d.tied, d.gap, d.verdict, d.choice), (0, (), None, "nothing", None))
        d = decided([], Rule())
        self.assertEqual((d.options, d.best, d.tied, d.gap, d.verdict), (0, None, (), None, "nothing"))
        d = decided([5, 2], Rule(at_least=5))
        self.assertEqual((d.tied, d.gap, d.choice), ((0,), 3, 0))
        self.assertEqual(decided([5, 2], Rule(above=5)).verdict, "nothing")
        self.assertEqual(decided([7], Rule()).choice, 0)

    def test_a_margin_ties_what_it_reaches_and_raising_it_removes_nothing(self):
        scores = [10, 9, 7]
        d = decided(scores, Rule(1))
        self.assertEqual((d.best, d.tied, d.gap, d.verdict), (10, (0, 1), 3, "tied"))
        last = ()
        for margin in (0, F(1, 2), 1, 2, 3, 100):
            d = decided(scores, Rule(margin))
            self.assertTrue(set(last) <= set(d.tied))
            self.assertTrue(d.gap is None or d.gap > margin)
            if d.choice is not None:
                self.assertTrue(all(scores[d.choice] - s > margin for i, s in enumerate(scores) if i != d.choice))
            last = d.tied
        self.assertEqual(last, (0, 1, 2))

    def test_a_decision_follows_its_options_and_a_shift_moves_the_best_alone(self):
        rule = Rule(above=3, at_least=9)
        d, moved = decided([4, 9, 9, 2], rule), decided([9, 2, 4, 9], rule)
        self.assertEqual((d.tied, moved.tied, d.best, d.gap), ((1, 2), (0, 3), moved.best, moved.gap))
        shifted = decided([11, 16, 16, 9], Rule(above=10, at_least=16))
        self.assertEqual((shifted.tied, shifted.gap, shifted.best), (d.tied, d.gap, 16))

    def test_the_extreme_integers_decide_or_are_refused(self):
        d = decided([TOP, TOP - 1], Rule())
        self.assertEqual((d.choice, d.gap), (0, 1))
        d = decided([LOW, LOW], Rule())
        self.assertEqual((d.tied, d.gap), ((0, 1), None))
        for scores, margin in (([TOP, LOW], 0), ([LOW], 1), ([LOW + 1, LOW], 0)):
            with self.assertRaises(fastwsp.Overflow):
                decide(scores, Rule(margin))
        self.assertEqual(decided([TOP], Rule(1)).tied, (0,))
        self.assertEqual(decided([TOP, 0], Rule(1)).choice, 0)
        with self.assertRaises(fastwsp.Overflow):
            decide([TOP + 1], Rule())
        for call in (lambda: decide([0.5], Rule()), lambda: verify_decision([0.5], decide([1], Rule()))):
            with self.assertRaises(fastwsp.InexactRefused):
                call()

    def test_more_options_than_the_limit_are_refused_and_the_limit_is_read(self):
        scores = [1] * (2**20 + 1)
        with self.assertRaises(fastwsp.OutsideDomain):
            decide(scores, Rule())
        d = decide(scores[:-1], Rule())
        self.assertEqual((len(d.tied), d.gap), (2**20, None))
        with self.assertRaises(fastwsp.OutsideDomain):
            verify_decision(scores, d)
        self.assertEqual(verify_decision(scores[:-1], d), [])

    def test_a_decision_is_refused_where_its_parts_cannot_stand(self):
        for parts in ((2**20 + 1, 1, [], None), (3, 1, [1, 1], None), (3, 1, [2, 1], None), (3, 1, [3], None),
                      (0, 1, [], None), (2, None, [], None), (2, 1, [], 1)):
            with self.assertRaises(fastwsp.OutsideDomain, msg=parts):
                Decision(Rule(), *parts)
        self.assertEqual(Decision(Rule(), 0, None, [], None).verdict, "nothing")
        self.assertEqual(Decision(Rule(), 2**20, 1, (2**20 - 1,), None).choice, 2**20 - 1)
        for bad, refusal in NOT_COUNTS:
            with self.assertRaises(refusal, msg=bad):
                Decision(Rule(), bad, 1, [], None)
            with self.assertRaises(refusal, msg=bad):
                Decision(Rule(), 3, 1, [bad], None)
        for parts in ((2, 0.5, [0], None), (2, 1, [0], 0.5)):
            with self.assertRaises(fastwsp.InexactRefused):
                Decision(Rule(), *parts)

    def test_a_forged_decision_is_found_in_each_of_its_parts(self):
        scores, rule = [10, 9, 7], Rule(1)
        true = decided(scores, rule)
        for parts in ((4, 10, [0, 1], 3), (2, 10, [0, 1], 3), (3, 11, [0, 1], 3), (3, 9, [0, 1], 3), (3, 10, [0], 3),
                      (3, 10, [0, 1, 2], None), (3, 10, [0, 2], 3), (3, 10, [], None), (3, 10, [0, 1], 2),
                      (3, 10, [0, 1], None)):
            forged = Decision(rule, *parts)
            self.assertNotEqual(forged, true)
            reasons = verify_decision(scores, forged)
            self.assertTrue(reasons and all(isinstance(r, str) for r in reasons), parts)
        self.assertTrue(verify_decision(scores, Decision(Rule(above=10), 3, 10, [0], None)))
        self.assertTrue(verify_decision([4, 4], Decision(Rule(), 2, 4, [0, 1], 1)))

    def test_every_small_decision_is_the_one_its_laws_state(self):
        values = (F(-1), F(-1, 2), F(0), F(1, 2), F(1), F(2))
        for n in range(4):
            for scores in itertools.product(values, repeat=n):
                for above, at_least, margin in itertools.product((None, 0, 1), (None, F(1, 2)), (0, F(1, 2), 1)):
                    d = decided(list(scores), Rule(margin, above=above, at_least=at_least))
                    best = max(scores, default=None)
                    passes = (best is not None and (above is None or best > above)
                              and (at_least is None or best >= at_least))
                    tied = tuple(i for i, s in enumerate(scores) if best - s <= margin) if passes else ()
                    rest = [s for i, s in enumerate(scores) if i not in tied]
                    gap = best - max(rest) if passes and rest else None
                    self.assertEqual((d.options, d.best, d.tied, d.gap), (n, best, tied, gap))
                    self.assertTrue(gap is None or gap > margin)
                    self.assertEqual(d.choice, tied[0] if len(tied) == 1 else None)


class Apportion(unittest.TestCase):
    def test_largest_remainders_can_take_a_seat_away_when_one_is_added(self):
        claims = [1500, 1500, 900, 500, 500, 200]
        self.assertEqual(shared(claims, 25, "hamilton"), ((7, 7, 4, 3, 3, 1), (), 0))
        self.assertEqual(shared(claims, 26, "hamilton"), ((8, 8, 5, 2, 2, 1), (), 0))
        s = apportion(claims, 26, "hamilton")
        text = "pick-shares\nmethod hamilton\nseats 26\nsure 8 8 5 2 2 1\ntied none\nopen 0\n"
        self.assertEqual((s.text(), s.bytes(), len(s.bytes())), (text, text.encode(), 71))
        self.assertEqual(s.digest(), "008d33182af5fcf95dc808bbc1d3581586ae36fb60ee851917d3a86878c65dd7")
        self.assertEqual((s.only, s.open, s.tied), ((8, 8, 5, 2, 2, 1), 0, ()))
        self.assertIn("008d3318", repr(s))
        claims = [47000, 16000, 15800, 12000, 6100, 3100]
        self.assertEqual(shared(claims, 11, "hamilton")[0], (5, 2, 2, 1, 1, 0))
        self.assertEqual(shared(claims, 10, "hamilton")[0], (5, 2, 1, 1, 1, 0))
        self.assertEqual(shared([6, 6, 2], 10, "hamilton")[0], (4, 4, 2))
        self.assertEqual(shared([6, 6, 2], 11, "hamilton")[0], (5, 5, 1))

    def test_the_methods_give_the_tables_of_the_records_read_and_round_as_they_say(self):
        claims = [46000, 25100, 12210, 8350, 8340]
        self.assertEqual(shared(claims, 21, "jefferson"), ((11, 6, 2, 1, 1), (), 0))
        self.assertEqual(shared(claims, 21, "webster"), ((9, 5, 3, 2, 2), (), 0))
        self.assertEqual(shared(claims, 21, "hamilton"), ((10, 5, 2, 2, 2), (), 0))
        self.assertEqual(apportion(claims, 21, "webster").digest(),
                         "6b539a08a8c2a3a3918f12db7c970360c7a6b028ea4fd4a7215c021e1f340d91")
        # Quotients 3.99 and 3.01 round down to three each; 3.51 and 3.49 round at one half to four and three.
        self.assertEqual(shared([399, 301], 6, "jefferson")[0], (3, 3))
        self.assertEqual(shared([351, 349], 7, "webster")[0], (4, 3))
        # Huntington (1928): Example 9 under his five methods (p. 101), a tie of equal proportions (p. 99), and the
        # divisor of no seats, 0 for the last three, the larger claim first.
        five = dict(zip(("adams", "dean", "huntington", "webster", "jefferson"),
                        ((7, 5, 4), (7, 6, 3), (7, 6, 3), (7, 6, 3), (8, 5, 3))))
        for m, seats in five.items():
            self.assertEqual(shared([726, 539, 335], 16, m), (seats, (), 0), m)
        self.assertEqual(apportion([726, 539, 335], 16, "huntington").digest(),
                         "9b739ed85e8119e3a8fe0ce34b40d79f189fc5b8df7c4b81530b7520e7465eca")
        self.assertEqual(shared([10, 1], 27, "huntington"), ((24, 2), (0, 1), 1))
        for m in ("adams", "dean", "huntington"):
            self.assertEqual(shared([5, 3, 3, 1], 2, m), ((1, 0, 0, 0), (1, 2), 1), m)
            self.assertEqual(shared([2**100 - 1, 1], 2**20, m), ((2**20 - 1, 1), (), 0), m)
        for m in METHODS[1:]:
            self.assertEqual(shared([2**99, 2**99 - 1], 2**20, m), ((2**19, 2**19), (), 0), m)

    def test_a_tie_is_given_whole(self):
        for m in METHODS:
            self.assertEqual(shared([1, 1], 1, m), ((0, 0), (0, 1), 1))
            self.assertEqual(shared([1, 1, 1], 2**20, m), ((349525,) * 3, (0, 1, 2), 1))
            self.assertEqual(shared([0, 5], 3, m), ((0, 3), (), 0))
            self.assertEqual(shared([5, 3, 2], 0, m), ((0, 0, 0), (), 0))
            self.assertEqual(shared([], 0, m), ((), (), 0))
            self.assertEqual(shared([F(1, 2), F(1, 3), F(1, 6)], 6, m), ((3, 2, 1), (), 0))
        self.assertEqual(shared([2, 1], 2, "hamilton"), ((1, 1), (), 0))
        self.assertEqual(shared([2, 1], 2, "jefferson"), ((1, 0), (0, 1), 1))
        self.assertEqual(shared([2, 1], 2, "webster"), ((1, 1), (), 0))
        self.assertEqual(apportion([2, 1], 2, "jefferson").digest(),
                         "0ed18af63c1fec8d9f775f07b5496376e237275dfa47e19ff51c28cb6822ba83")
        self.assertEqual(shared([3, 1], 2, "hamilton"), ((1, 0), (0, 1), 1))
        self.assertEqual(shared([3, 1], 2, "jefferson"), ((2, 0), (), 0))
        self.assertEqual(shared([3, 1], 2, "webster"), ((1, 0), (0, 1), 1))
        sixths = [F(1, 2), F(1, 3), F(1, 6)]
        self.assertEqual(shared(sixths, 5, "hamilton"), ((2, 2, 1), (), 0))
        self.assertEqual(shared(sixths, 5, "webster"), ((2, 2, 1), (), 0))
        self.assertEqual(shared(sixths, 5, "jefferson"), ((2, 1, 0), (0, 1, 2), 2))

    def test_an_answer_takes_the_open_seats_and_no_others(self):
        s = apportion([F(1, 2), F(1, 3), F(1, 6)], 5, "jefferson")
        self.assertIsNone(s.only)
        self.assertEqual((s.answer([0, 2]), s.answer((1, 2))), ((3, 1, 1), (2, 2, 1)))
        for chosen in ([], [0], [0, 1, 2], [1, 0], [0, 0], [0, 3]):
            with self.assertRaises(fastwsp.OutsideDomain, msg=chosen):
                s.answer(chosen)
        self.assertTrue(all(s.contains(a) for a in ([3, 2, 0], (3, 1, 1), [2, 2, 1])))
        self.assertFalse(any(s.contains(a) for a in ([2, 1, 0], [3, 2, 1], [4, 1, 0], [2, 1, 2], [3, 2], [])))
        one = apportion([3, 1], 2, "jefferson")
        self.assertEqual((one.only, one.answer([])), ((2, 0), (2, 0)))
        with self.assertRaises(fastwsp.OutsideDomain):
            one.answer([0])
        for bad, refusal in NOT_COUNTS:
            with self.assertRaises(refusal, msg=bad):
                s.answer([bad, 1])
            with self.assertRaises(refusal, msg=bad):
                s.contains([bad, 1, 0])

    def test_the_largest_sizes_are_shared_and_the_next_are_refused(self):
        top = 2**100
        self.assertEqual(shared([top], 2**20, "hamilton"), ((2**20,), (), 0))
        self.assertEqual(shared([top - 1, 1], 2**20, "webster"), ((2**20, 0), (), 0))
        self.assertEqual(shared([F(1, top)], 3, "jefferson"), ((3,), (), 0))
        many = [1] * (2**16 + 1)
        for m in METHODS:
            sure, tied, open_ = shared(many[:-1], 1, m)
            self.assertEqual((len(sure), len(tied), open_), (2**16, 2**16, 1))
            for claims, seats in ((many, 1), ([1], 2**20 + 1), ([1, -1], 1), ([LOW], 0), ([0, 0], 1), ([], 1),
                                  ([TOP, -1], 1)):
                with self.assertRaises(fastwsp.OutsideDomain, msg=(m, seats)):
                    apportion(claims, seats, m)
            for claims, seats in (([TOP], 1), ([top + 1], 0), ([top, 1], 1), ([F(1, top + 1)], 1),
                                  ([F(1, TOP), F(1, TOP - 1)], 1)):
                with self.assertRaises(fastwsp.Overflow, msg=(m, claims)):
                    apportion(claims, seats, m)
            s = Shares(m, 1, [1], [], 0)
            for claims in (many, [-1], [0], []):
                with self.assertRaises(fastwsp.OutsideDomain, msg=(m, len(claims))):
                    verify_shares(claims, s)
            for claims in ([TOP], [F(1, top + 1)], [top, 1]):
                with self.assertRaises(fastwsp.Overflow):
                    verify_shares(claims, s)
            with self.assertRaises(fastwsp.InexactRefused):
                apportion([0.5], 1, m)
            with self.assertRaises(fastwsp.InexactRefused):
                verify_shares([0.5], s)
            for bad, refusal in NOT_COUNTS:
                with self.assertRaises(refusal, msg=bad):
                    apportion([1], bad, m)
        for word in ("dhondt", "", "Hamilton", "huntington_hill"):
            with self.assertRaisesRegex(fastwsp.OutsideDomain, "webster, adams, dean or huntington$"):
                apportion([1], 1, word)
            with self.assertRaises(fastwsp.OutsideDomain):
                Shares(word, 1, [1], [], 0)

    def test_shares_are_refused_where_their_parts_cannot_stand(self):
        for parts in ((1, [0] * (2**16 + 1), [], 0), (2**20 + 1, [1], [], 0), (1, [2, 0], [], 0),
                      (2, [1, 1], [1, 0], 1), (2, [1, 1], [0, 0], 1), (2, [1, 1], [0, 2], 1), (2, [1, 1], [0, 1], 2),
                      (2, [1, 1], [0, 1], 0), (2, [1, 1], [], 1), (2, [1, 1], [0], 1)):
            with self.assertRaises(fastwsp.OutsideDomain, msg=parts[2:]):
                Shares("hamilton", *parts)
        top = Shares("hamilton", 2**20, [2**20, 0], [0, 1], 1)
        self.assertEqual(top.answer([0]), (2**20 + 1, 0))
        self.assertEqual(top, Shares("hamilton", 2**20, (2**20, 0), (0, 1), 1))
        self.assertNotEqual(top, Shares("webster", 2**20, [2**20, 0], [0, 1], 1))
        with self.assertRaises(fastwsp.Overflow):
            Shares("hamilton", 1, [2**64 - 1 + 1], [], 0)
        with self.assertRaises(fastwsp.OutsideDomain):
            Shares("hamilton", 1, [2**64 - 1], [], 0)
        for bad, refusal in NOT_COUNTS:
            for parts in ((bad, [1], [], 0), (1, [bad], [], 0), (2, [1, 1], [bad, 1], 1), (2, [1, 1], [0, 1], bad)):
                with self.assertRaises(refusal, msg=(bad, parts)):
                    Shares("hamilton", *parts)

    def test_forged_shares_are_found_in_each_of_their_parts(self):
        claims = [2, 1]
        for m in METHODS:
            true = apportion(claims, 2, m)
            forgeries = [Shares(m, 2, *parts) for parts in (
                ([1, 1], [], 0), ([2, 0], [], 0), ([0, 2], [], 0), ([1, 0], [0, 1], 1), ([0, 1], [0, 1], 1),
                ([1, 0], [], 0), ([1, 1, 0], [], 0), ([2], [], 0), ([0, 0], [0, 1], 1))]
            self.assertEqual(sum(f == true for f in forgeries), 1)
            for f in forgeries:
                self.assertEqual(verify_shares(claims, f) == [], f == true, (m, f.text()))
            self.assertTrue(verify_shares(claims, Shares(m, 3, true.sure, true.tied, true.open)))
            self.assertTrue(verify_shares([0, 5], Shares(m, 3, [1, 2], [], 0)))
            self.assertEqual(verify_shares([0, 0], Shares(m, 0, [0, 0], [], 0)), [])
            self.assertTrue(verify_shares([0, 0], Shares(m, 0, [0], [], 0)))

    def test_the_value_is_exactly_the_set_of_fair_answers_on_every_small_case(self):
        def fair(claims, seats, a, m):
            total = sum(claims)
            if sum(a) != seats:
                return False
            if seats == 0:
                return True
            if m == "hamilton":
                quotas = [divmod(c * seats, total) for c in claims]
                if any(x not in (f, f + 1) for x, (f, _) in zip(a, quotas)):
                    return False
                down = [r for x, (f, r) in zip(a, quotas) if x == f]
                up = [r for x, (f, r) in zip(a, quotas) if x == f + 1]
                return not down or not up or max(down) <= min(up)
            if m in ("jefferson", "webster"):
                d = (lambda k: 2 * k + 1) if m == "webster" else (lambda k: 2 * k + 2)
                return all(F(ci, d(ai)) <= F(cj, d(aj - 1)) for ci, ai in zip(claims, a) for cj, aj in zip(claims, a) if aj)

            # Balinski and Young's d(k) = k, 2k(k + 1)/(2k + 1) and sqrt(k(k + 1)), the last by its square, as
            # (p/0 or not, c/d(k)), with p/0 > q/0 for p > q, and a claim of 0 at 0.
            def rank(c, k):
                if c == 0:
                    return 0, F(0)
                if k == 0:
                    return 1, c
                return 0, {"adams": F(c, k), "dean": F(c * (2 * k + 1), 2 * k * (k + 1))}.get(m, F(c * c, k * (k + 1)))
            return all(rank(ci, ai) <= rank(cj, aj - 1) for ci, ai in zip(claims, a) for cj, aj in zip(claims, a) if aj)

        def vectors(n, total):
            if n == 0:
                return [()] if total == 0 else []
            return [(first,) + rest for first in range(total + 1) for rest in vectors(n - 1, total - first)]

        cases = 0
        for n in (1, 2, 3):
            for claims in itertools.product(range(4), repeat=n):
                if not any(claims):
                    continue
                for seats in range(6):
                    for m in METHODS:
                        s = apportion(list(claims), seats, m)
                        self.assertEqual(verify_shares(list(claims), s), [])
                        for a in vectors(n, seats):
                            self.assertEqual(s.contains(a), fair(claims, seats, a, m), (claims, seats, m, a))
                        self.assertEqual(apportion([F(7 * c, 3) for c in claims], seats, m), s)
                        self.assertEqual(sum(s.sure) + s.open, seats)
                        self.assertTrue(all(c > 0 or x == 0 for c, x in zip(claims, s.sure)))
                        later = apportion(list(claims), seats + 1, m)
                        if m != "hamilton" and s.only is not None and later.only is not None:
                            self.assertTrue(all(x <= y for x, y in zip(s.only, later.only)))
                        cases += 1
        self.assertEqual(cases, (3 + 15 + 63) * 6 * 6)



def load_reference():
    """The reference, loaded by its path: it is no part of any package."""
    spec = importlib.util.spec_from_file_location("reference_pick", Path(__file__).resolve().parent / "reference" / "pick.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


reference = load_reference()


def outcome(call):
    """What a call gives, or the name of its refusal."""
    try:
        return call()
    except fastwsp.Overflow:
        return "Overflow"
    except fastwsp.OutsideDomain:
        return "OutsideDomain"


def expected(call):
    try:
        return call()
    except reference.Refusal as refusal:
        return str(refusal)


def parts(d):
    return d.options, d.best, tuple(d.tied), d.gap


def value(s):
    return tuple(s.sure), tuple(s.tied), s.open


def neighbours(truth, seats):
    """Values near a true one, each a different value: a seat moved, a tie made, widened, narrowed or broken."""
    sure, tied, left = truth
    n, out = len(sure), []

    def less(i, by=1):
        return tuple(s - by * (k == i) for k, s in enumerate(sure))

    for i in range(n):
        for j in range(n):
            if i != j and sure[i] >= 1:
                out.append((tuple(s - (k == i) + (k == j) for k, s in enumerate(sure)), tied, left))
                if not tied:
                    out.append((less(i), tuple(sorted((i, j))), 1))
    if tied:
        out.append((tuple(s + (k in tied[:left]) for k, s in enumerate(sure)), (), 0))
        out.append((tuple(s + (k in tied[-left:]) for k, s in enumerate(sure)), (), 0))
        for t in tied:
            out.append((sure, tuple(x for x in tied if x != t), left))
            out.append((less(t, -1), tuple(x for x in tied if x != t), left - 1))
        for i in range(n):
            if i not in tied:
                out.append((sure, tuple(sorted(tied + (i,))), left))
                if sure[i] >= 1:
                    out.append((less(i), tuple(sorted(tied + (i,))), left + 1))
    return [v for v in out if v != truth and all(0 <= s <= seats for s in v[0])]


class AgainstAPlainReference(unittest.TestCase):
    """The built package held to tests/reference/pick.py, written apart from the laws alone."""

    def test_every_small_decision_is_the_one_the_definition_gives(self):
        values, cases = (-1, F(-1, 2), 0, F(1, 2), 1, 2), 0
        rules = list(itertools.product((None, 0, 1), (None, F(1, 2)), (0, F(1, 2), 1)))
        for n in range(5):
            for scores in itertools.product(values, repeat=n):
                for above, at_least, margin in rules:
                    d = decide(scores, Rule(margin, above=above, at_least=at_least))
                    want = reference.decide(scores, above, at_least, margin)
                    self.assertEqual(parts(d), want, (scores, above, at_least, margin))
                    self.assertEqual(d.text(), reference.text_decision(above, at_least, margin, *want))
                    self.assertEqual(d.choice, want[2][0] if len(want[2]) == 1 else None)
                    self.assertEqual(verify_decision(scores, d), [])
                    cases += 1
        self.assertEqual(cases, (1 + 6 + 36 + 216 + 1296) * 18)

    def test_a_forged_decision_is_refused_and_the_true_one_passes(self):
        values, forged = (0, F(1, 2), 1), 0
        for n in range(4):
            for scores in itertools.product(values, repeat=n):
                for above, margin in itertools.product((None, 0), (0, F(1, 2), 1)):
                    rule = Rule(margin, above=above)
                    truth, seen = reference.decide(scores, above, None, margin), 0
                    for options in sorted({max(n - 1, 0), n, n + 1}):
                        for best, size, gap in itertools.product((None, 0, F(1, 2), 1, 2), range(options + 1),
                                                                 (None, F(1, 2), 1, F(3, 2))):
                            for tied in itertools.combinations(range(options), size):
                                try:
                                    d = Decision(rule, options, best, list(tied), gap)
                                except fastwsp.OutsideDomain:
                                    continue
                                same = (options, best, tied, gap) == truth
                                self.assertEqual(verify_decision(scores, d) == [], same, (scores, above, margin, d.text()))
                                seen, forged = seen + same, forged + (not same)
                    self.assertEqual(seen, 1, (scores, above, margin))
        self.assertGreater(forged, 50_000)

    def test_a_decision_at_the_ends_of_the_whole_numbers_is_given_or_refused_as_the_laws_say(self):
        top, low = reference.TOP, reference.LOW
        values = (low, low + 1, -1, 0, 1, top - 1, top, F(1, top), F(top, 2), F(low + 1, 3))
        lists = [(a,) for a in values] + list(itertools.product(values, repeat=2))
        refused = 0
        for scores in lists:
            for margin, above in itertools.product((0, 1, top, F(1, top), F(1, 3)), (None, 0)):
                want = expected(lambda: reference.decide(scores, above, None, margin))
                rule = Rule(margin, above=above)
                got = outcome(lambda: parts(decide(scores, rule)))
                self.assertEqual(got, want, (scores, margin, above))
                refused += want == "Overflow"
                if want != "Overflow":
                    self.assertEqual(verify_decision(scores, decide(scores, rule)), [], (scores, margin, above))
        self.assertGreater(refused, 100)

    def test_every_small_value_of_shares_is_the_whole_set_of_fair_answers(self):
        cases, kept = 0, 0
        lists = [c for n in (1, 2, 3) for c in itertools.product(range(5), repeat=n)]
        lists += list(itertools.product(range(3), repeat=4))
        for claims in lists:
            if not any(claims):
                continue
            last = {}
            for seats, m in itertools.product(range(6), METHODS):
                s = apportion(claims, seats, m)
                before = last.get(m)
                if m != "hamilton" and before is not None and not before[1] and not s.tied:
                    # One seat more, both answers single: no claim loses a seat under a divisor method.
                    self.assertTrue(all(now >= was for now, was in zip(s.sure, before[0])), (claims, seats, m))
                    kept += 1
                last[m] = value(s)
                fair = reference.answers(claims, seats, m)
                self.assertEqual(reference.stands_for(*value(s)), fair, (claims, seats, m, s.text()))
                self.assertEqual(value(s), reference.shares(claims, seats, m), (claims, seats, m))
                self.assertEqual(s.text(), reference.text_shares(m, seats, *value(s)))
                self.assertEqual(s.digest(), reference.digest(s.text()))
                self.assertEqual(verify_shares(claims, s), [])
                self.assertEqual(value(apportion([c * F(7, 3) for c in claims], seats, m)), value(s))
                for v in reference.vectors(len(claims), seats):
                    self.assertEqual(s.contains(list(v)), v in fair, (claims, seats, m, v))
                self.assertEqual(s.only is None, len(fair) != 1)
                for chosen in itertools.combinations(s.tied, s.open):
                    self.assertIn(tuple(s.answer(list(chosen))), fair)
                cases += 1
        self.assertEqual(cases, (4 + 24 + 124 + 80) * 6 * 6)
        self.assertGreater(kept, 500)

    def test_a_forged_value_of_shares_is_refused_and_the_true_one_passes(self):
        forged = 0
        for n in (1, 2, 3):
            for claims in itertools.product(range(4), repeat=n):
                if not any(claims):
                    continue
                for seats, m in itertools.product(range(4), METHODS):
                    truth, seen = reference.shares(claims, seats, m), 0
                    for sure in itertools.product(range(seats + 1), repeat=n):
                        for size in (0, 2, 3):
                            for tied in itertools.combinations(range(n), size):
                                for left in range(1, size) if size else (0,):
                                    s = Shares(m, seats, list(sure), list(tied), left)
                                    same = (sure, tied, left) == truth
                                    self.assertEqual(verify_shares(claims, s) == [], same, (claims, s.text()))
                                    seen, forged = seen + same, forged + (not same)
                    self.assertEqual(seen, 1, (claims, seats, m))
        self.assertGreater(forged, 50_000)

    def test_on_larger_claims_the_value_is_the_reference_s_and_every_value_near_it_is_refused(self):
        rng, forged, ties = random.Random(20261224), 0, 0
        for _ in range(200):
            n = rng.randint(2, 6)
            high = rng.choice((3, 12, 60, 1000))
            claims = [rng.randint(0, high) for _ in range(n)]
            if rng.random() < 0.4:
                claims[rng.randrange(n)] = claims[rng.randrange(n)]
            if not any(claims):
                claims[0] = 1
            seats = rng.randint(0, 40)
            for m in METHODS:
                truth = reference.shares(claims, seats, m)
                s = apportion(claims, seats, m)
                self.assertEqual(value(s), truth, (claims, seats, m))
                self.assertEqual(verify_shares(claims, s), [], (claims, seats, m))
                ties += bool(truth[1])
                for sure, tied, left in neighbours(truth, seats):
                    try:
                        near = Shares(m, seats, list(sure), list(tied), left)
                    except fastwsp.OutsideDomain:
                        continue
                    self.assertNotEqual(verify_shares(claims, near), [], (claims, seats, m, near.text()))
                    forged += 1
        self.assertGreater(forged, 5_000)
        self.assertGreater(ties, 20)

    def test_claims_at_the_stated_sizes_are_shared_or_refused_in_the_stated_order(self):
        big = 2**100
        values = (0, 1, big - 1, big, big + 1, reference.TOP, F(1, big), F(1, big + 1), F(1, 3), -1, reference.LOW)
        lists = [(a,) for a in values] + list(itertools.product(values, repeat=2)) + [()]
        kinds = {"Overflow": 0, "OutsideDomain": 0}
        for claims in lists:
            for seats, m in itertools.product((0, 1, 3), METHODS):
                want = expected(lambda: reference.shares(claims, seats, m))
                got = outcome(lambda: value(apportion(list(claims), seats, m)))
                self.assertEqual(got, want, (claims, seats, m))
                blank = Shares(m, seats, [0] * len(claims), [], 0)
                if isinstance(want, str):
                    kinds[want] += 1
                    self.assertEqual(outcome(lambda: verify_shares(list(claims), blank)), want, (claims, seats, m))
                else:
                    self.assertEqual(verify_shares(list(claims), apportion(list(claims), seats, m)), [])
        self.assertGreater(min(kinds.values()), 50)


if __name__ == "__main__":
    unittest.main()
