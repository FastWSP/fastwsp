"""fastwsp.ground.seed: a fraction rounded onto a grid by chance (SEED-ROUND) and one option drawn in proportion to its
weight, or to exp of it, with no float (SEED-CHOICE), held against the worked draws of their design to the byte and the
digest, replayed from the seed and the stream's name by Seed.draw, at the ends of the integers and the widest draw,
and against forged records."""

import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.seed import Choice, Rounded, Seed, choose, round_onto, verify_choice, verify_rounded

U64 = (1 << 64) - 1
I128 = (1 << 127) - 1
MAX_CHOICES = 1 << 20


class Words:
    """The words of the stream `name` of `seed` from `at`, read one at a time by Seed.draw."""

    def __init__(self, seed, name, at):
        self.seed, self.name, self.at, self.used, self.draws = Seed(seed), name, at, 0, 0

    def below(self, m):
        self.draws += 1
        limit = (1 << 64) // m * m
        while True:
            w = self.seed.draw(self.name, (self.at + self.used) % (1 << 64))
            self.used += 1
            if w < limit:
                return w % m


def replay_round(x, grid, seed, name, at):
    """(low, high, chance, used, up) of the rounding, from the definition and the words."""
    t = F(x) / F(grid)
    q, a, b = t.numerator // t.denominator, t.numerator % t.denominator, t.denominator
    if a == 0:
        return (F(x), F(x), F(0), 0, False)
    w = Words(seed, name, at)
    up = w.below(b) < a
    return (q * F(grid), (q + 1) * F(grid), F(a, b), w.used, up)


def replay_choice(weights, scale, seed, name, at):
    """(index, used, draws, refused) of the draw, from the definition and the words."""
    ws = [F(x) for x in weights]
    top, w, refused = max(ws), Words(seed, name, at), 0

    def bernoulli(g):  # exp(-g) for 0 < g <= 1
        k = 1
        while (g.numerator == g.denominator or w.below(g.denominator) < g.numerator) and (k == 1 or w.below(k) == 0):
            k += 1
        return k % 2 == 1

    while True:
        i = w.below(len(ws))
        if scale == "plain":
            r = ws[i] / top
            held = r == 1 or (r > 0 and w.below(r.denominator) < r.numerator)
        else:
            g = top - ws[i]
            held, whole = True, g.numerator // g.denominator
            for _ in range(whole):
                if not bernoulli(F(1)):
                    held = False
                    break
            if held and g - whole:
                held = bernoulli(g - whole)
        if held:
            return (i, w.used, w.draws, refused)
        refused += 1


def summary(c):
    return (c.index, c.used, c.draws, c.refused)


class Rounding(unittest.TestCase):
    def test_the_worked_rounding_to_the_byte(self):
        r = round_onto(F(7, 3), F(1, 2), 7, "round", 0)
        self.assertEqual((r.x, r.grid, r.low, r.high, r.chance), (F(7, 3), F(1, 2), 2, F(5, 2), F(2, 3)))
        self.assertEqual((r.at, r.used, r.up, r.result), (0, 1, True, F(5, 2)))
        self.assertEqual(r.text(), "seed-rounded\nx 7/3\ngrid 1/2\nlow 2\nhigh 5/2\nchance 2/3\nat 0\nused 1\nup yes\n")
        self.assertEqual((len(r.bytes()), r.bytes()), (73, r.text().encode()))
        self.assertEqual(r.digest(), "4e7d34456166371adc1d6d55e16ec4f5c173f58a9109b8ebcc62a8d35326b6e1")
        self.assertEqual(verify_rounded(7, "round", r), [])
        self.assertEqual(Rounded(r.x, r.grid, r.low, r.high, r.chance, r.at, r.used, r.up), r)
        self.assertEqual([round_onto(F(7, 3), F(1, 2), 7, "round", at).up for at in (1, 2, U64)], [False, True, False])
        self.assertFalse(round_onto(F(7, 3), F(1, 2), 8, "round", 0).up)

    def test_the_other_worked_roundings(self):
        cases = [
            ((F(-1, 4), 1, 7, "round", 0), (-1, 0, F(3, 4), 1, True)),
            ((5, 1, 7, "round", 0), (5, 5, 0, 0, False)),
            ((0, F(1, 3), 7, "round", 0), (0, 0, 0, 0, False)),
            ((F(1, 3), F(1, 1000), 7, "round", 0), (F(333, 1000), F(167, 500), F(1, 3), 1, True)),
            ((F(15432, 125), F(1, 100), 7, "round", 0), (F(2469, 20), F(6173, 50), F(3, 5), 1, False)),
            ((F(19, 8), F(1, 4), 20261204, "data.split", 0), (F(9, 4), F(5, 2), F(1, 2), 1, False)),
            ((F(23, 6), F(1, 2), 7, "round", 0), (F(7, 2), 4, F(2, 3), 1, True)),
            ((F(5, 3), F(5, 14), 7, "round", 0), (F(10, 7), F(25, 14), F(2, 3), 1, True)),
            ((F(11, 10), 1, 7, "round", 0), (1, 2, F(1, 10), 1, False)),
            ((F(1, 4), 1, 7, "round", 0), (0, 1, F(1, 4), 1, True)),
            ((F(1, U64), 1, 7, "round", 0), (0, 1, F(1, U64), 1, False)),
            ((F(1, 2 ** 63 + 1), 1, 7, "round", 2), (0, 1, F(1, 2 ** 63 + 1), 4, False)),
            ((-I128, 2, 7, "round", 0), (-I128 - 1, -I128 + 1, F(1, 2), 1, True)),
        ]
        for args, want in cases:
            with self.subTest(args=args):
                r = round_onto(*args)
                self.assertEqual((r.low, r.high, r.chance, r.used, r.up), want)
                self.assertEqual(want, replay_round(*args))
                self.assertEqual(verify_rounded(args[2], args[3], r), [])
        r = round_onto(F(1, 2 ** 63 + 1), 1, 7, "round", 2)
        self.assertTrue(r.text().endswith("at 2\nused 4\nup no\n"))
        self.assertEqual(r.digest(), "1a26719be9b433017d207c3b8add96afbdf01059c4c6c9abcaf098a54b4ce37f")
        at, ups = 0, []
        for _ in range(12):
            r = round_onto(F(1, 3), 1, 7, "round", at)
            ups.append(int(r.up))
            at += r.used
        self.assertEqual((ups, at), ([1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0], 12))
        self.assertEqual(sum(round_onto(F(7, 3), F(1, 2), k, "round", 0).up for k in range(3000)), 1997)

    def test_on_the_grid_at_the_ends_of_the_integers(self):
        for x, grid in [(I128, 1), (-I128 - 1, 1), (-I128 - 1, 2), (I128 - 1, 2), (1, F(1, I128))]:
            r = round_onto(x, grid, 7, "round", 0)
            self.assertEqual((r.result, r.used, r.chance), (x, 0, 0))

    def test_every_refusal_by_its_name_in_order(self):
        for args, variant in [
            ((F(1, 2), 0), fastwsp.OutsideDomain),
            ((F(1, 2), -1), fastwsp.OutsideDomain),
            ((F(1, 2), I128), fastwsp.Overflow),
            ((2, F(1, I128)), fastwsp.Overflow),
            ((I128, 2), fastwsp.Overflow),
            ((F(1, 2 ** 64), 1), fastwsp.Overflow),
        ]:
            with self.subTest(args=args), self.assertRaises(variant):
                round_onto(*args, 7, "round", 0)
        for bad, variant in [(-1, fastwsp.OutsideDomain), (2 ** 64, fastwsp.Overflow), (1.0, fastwsp.OutsideDomain),
                             (True, fastwsp.OutsideDomain)]:
            with self.subTest(bad=bad):
                with self.assertRaises(variant):
                    round_onto(F(1, 3), 1, bad, "round", 0)
                with self.assertRaises(variant):
                    round_onto(F(1, 3), 1, 7, "round", bad)
                with self.assertRaises(variant):
                    verify_rounded(bad, "round", round_onto(F(1, 3), 1, 7, "round", 0))
        with self.assertRaises(fastwsp.InexactRefused):
            round_onto(0.5, 1, 7, "round", 0)
        for chance, used, up in [(1, 1, False), (0, 1, False), (0, 0, True), (F(-1, 2), 1, False), (F(1, 2), 0, False)]:
            with self.assertRaises(fastwsp.OutsideDomain):
                Rounded(1, 1, 1, 1, chance, 0, used, up)
        with self.assertRaises(fastwsp.OutsideDomain):
            Rounded(1, 0, 1, 1, 0, 0, 0, False)

    def test_the_mean_the_moves_and_the_replay(self):
        for seed, name in [(0, "round"), (U64, "x")]:
            for d in range(1, 7):
                for p in range(-12, 13):
                    for grid in (1, F(1, 2), F(2, 3), 3, F(1, 10)):
                        for at in (0, 5, U64):
                            r = round_onto(F(p, d), grid, seed, name, at)
                            self.assertEqual(r.low + r.chance * grid, F(p, d))
                            self.assertEqual((r.low, r.high, r.chance, r.used, r.up), replay_round(F(p, d), grid, seed, name, at))
                            moved = round_onto(F(p, d) + 3 * grid, grid, seed, name, at)
                            self.assertEqual((moved.chance, moved.used, moved.up, moved.low), (r.chance, r.used, r.up, r.low + 3 * grid))

    def test_each_field_forged(self):
        for seed in range(60):
            x = F(seed * 37 % 201 - 100, seed % 7 + 1)
            r = round_onto(x, F(1, seed % 5 + 1), seed, "forge", seed)
            self.assertEqual(verify_rounded(seed, "forge", r), [])
            fields = dict(x=r.x, grid=r.grid, low=r.low, high=r.high, chance=r.chance, at=r.at, used=r.used, up=r.up)
            self.assertEqual(verify_rounded(seed, "forge", Rounded(**fields)), [])
            for name, value in [("low", r.low + F(1, 7)), ("low", -I128 - 1), ("high", r.high - F(1, 7)), ("high", I128),
                                ("chance", F(1, 2) if r.chance == 0 else 0), ("used", r.used + 1), ("used", U64),
                                ("up", not r.up)]:
                try:
                    forged = Rounded(**{**fields, name: value})
                except fastwsp.OutsideDomain:
                    continue
                self.assertNotEqual(verify_rounded(seed, "forge", forged), [], (seed, name, value))
        forged = Rounded(F(7, 3), F(1, 2), 2, F(5, 2), 0, 0, 0, False)
        self.assertNotEqual(verify_rounded(7, "round", forged), [])


class Draw(unittest.TestCase):
    def test_the_worked_draws_to_the_byte(self):
        c = choose([1, 2, 3], "plain", 7, "choice", 0, 64)
        self.assertEqual((c.scale, c.options) + summary(c), ("plain", 3, 0, 2, 2, 0))
        self.assertEqual(c.text(), "seed-choice\nscale plain\noptions 3\nat 0\nused 2\ndraws 2\nrefused 0\nindex 0\n")
        self.assertEqual(c.digest(), "998e4eca15fd6271b4dd9ce7e076390fcb101cfc82bfe46e1fa80b1d5df5f717")
        self.assertEqual(Choice(c.scale, c.options, c.index, c.at, c.used, c.draws, c.refused), c)
        e = choose([0, -1, F(-1, 2)], "exp", 7, "choice", 0, 64)
        self.assertEqual(e.text(), "seed-choice\nscale exp\noptions 3\nat 0\nused 1\ndraws 1\nrefused 0\nindex 0\n")
        self.assertEqual(e.digest(), "bfcc84d7b99c88b690260a90c4fdcb2ced23472e6f70f7b0cf7a0ecec2772d25")
        w = choose([1, 2, 3], "plain", 7, "choice", U64, 64)
        self.assertEqual((w.at,) + summary(w), (U64, 0, 2, 2, 0))
        self.assertEqual(w.digest(), "9e527447b29790b75181f3a3a18b272267abb31228ea3995900542a8ef383e6c")

    def test_the_other_worked_draws(self):
        cases = [
            (([1, 2, 3], "plain", 0, "choice", 0), (1, 2)),
            (([1, 2, 3], "plain", 1, "choice", 0), (2, 1)),
            (([1, 2, 3], "plain", 3, "choice", 0), (1, 2)),
            (([0, 0, 4], "plain", 7, "choice", 0), (2, 6)),
            (([0, -1, F(-1, 2)], "exp", 3, "choice", 0), (1, 3)),
            (([0, -1, F(-1, 2)], "exp", 0, "choice", 0), (0, 3)),
            (([0, -1, F(-1, 2)], "exp", 1, "choice", 0), (2, 2)),
            (([0, F(-5, 2)], "exp", 7, "choice", 0), (0, 25)),
            (([0, -10 ** 30], "exp", 7, "choice", 0), (0, 25)),
            (([0, -(2 ** 64 + F(1, 2))], "exp", 7, "choice", 0), (0, 25)),
            (([I128, I128], "exp", 7, "choice", 0), (1, 1)),
            (([-I128 - 1, -I128 - 1], "exp", 7, "choice", 0), (1, 1)),
            (([1, F(1, U64)], "plain", 7, "choice", 0), (0, 17)),
            (([0, F(-1, U64)], "exp", 7, "choice", 0), (1, 2)),
        ]
        for args, want in cases:
            with self.subTest(args=args):
                c = choose(*args, 64)
                self.assertEqual((c.index, c.draws), want)
                self.assertEqual(summary(c), replay_choice(*args))
                self.assertEqual(verify_choice(args[0], args[2], args[3], c), [])
        self.assertEqual(choose([1, 2, 3], "plain", 3, "choice", 0, 2).index, 1)
        self.assertEqual(choose([0, -1, F(-1, 2)], "exp", 2, "choice", 0, 1).index, 0)
        self.assertEqual(choose([1] * MAX_CHOICES, "plain", 7, "choice", 0, 64).index, 866739)

    def test_every_refusal_by_its_name_in_order(self):
        record = Choice("plain", 2, 0, 0, 1, 1, 0)
        for weights, scale, variant in [
            ([], "plain", fastwsp.OutsideDomain),
            ([1] * (MAX_CHOICES + 1), "plain", fastwsp.OutsideDomain),
            ([1, -1], "plain", fastwsp.OutsideDomain),
            ([0, 0], "plain", fastwsp.OutsideDomain),
            ([-I128 - 1], "plain", fastwsp.OutsideDomain),
            ([F(1, 2 ** 64), 1, -1], "plain", fastwsp.OutsideDomain),
            ([1, F(1, 2 ** 64)], "plain", fastwsp.Overflow),
            ([0, F(-1, 2 ** 64)], "exp", fastwsp.Overflow),
            ([I128, -I128 - 1], "exp", fastwsp.Overflow),
            ([-1, -I128 - 1], "exp", fastwsp.Overflow),
        ]:
            with self.subTest(weights=weights[:3], scale=scale):
                with self.assertRaises(variant):
                    choose(weights, scale, 7, "choice", 0, 0)
                with self.assertRaises(variant):
                    verify_choice(weights, 7, "choice", Choice(scale, 2, 0, 0, 1, 1, 0))
        for budget in (0, 1):
            with self.assertRaises(fastwsp.BudgetSpent) as caught:
                choose([1, 2, 3], "plain", 3, "choice", 0, budget)
            self.assertEqual(caught.exception.budget, budget)
        with self.assertRaises(fastwsp.OutsideDomain):
            choose([1], "softmax", 7, "choice", 0, 64)
        with self.assertRaises(fastwsp.InexactRefused):
            choose([1, 0.5], "plain", 7, "choice", 0, 64)
        for bad, variant in [(-1, fastwsp.OutsideDomain), (2 ** 64, fastwsp.Overflow), (1.0, fastwsp.OutsideDomain),
                             (True, fastwsp.OutsideDomain)]:
            with self.subTest(bad=bad):
                for args in [([1], "plain", bad, "choice", 0, 64), ([1], "plain", 7, "choice", bad, 64)]:
                    with self.assertRaises(variant):
                        choose(*args)
                with self.assertRaises(variant):
                    verify_choice([1], bad, "choice", record)
        with self.assertRaises(fastwsp.Overflow):
            choose([1], "plain", 7, "choice", 0, 2 ** 32)
        self.assertEqual(choose([1], "plain", 7, "choice", 0, 2 ** 32 - 1), choose([1], "plain", 7, "choice", 0, 1))
        for args in [("plain", 0, 0, 0, 1, 1, 0), ("plain", MAX_CHOICES + 1, 0, 0, 1, 1, 0), ("plain", 3, 3, 0, 1, 1, 0),
                     ("plain", 3, 0, 0, 1, 0, 0), ("plain", 3, 0, 0, 1, 2, 0), ("plain", 3, 0, 0, 4, 2, 2),
                     ("exp", 3, 0, 0, 1, 1, 2 ** 32 - 1), ("softmax", 3, 0, 0, 1, 1, 0)]:
            with self.subTest(args=args), self.assertRaises(fastwsp.OutsideDomain):
                Choice(*args)

    def test_the_laws_and_the_replay_on_many_seeds(self):
        lists = [([1, 2, 3], "plain"), ([F(1, 2), F(1, 3), F(1, 6)], "plain"), ([0, 1, 0, 2], "plain"),
                 ([0, -1, F(-1, 2)], "exp"), ([0, F(-5, 2), -3], "exp")]
        for seed in range(150):
            for weights, scale in lists:
                c = choose(weights, scale, seed, "laws", seed, 1 << 16)
                self.assertEqual(summary(c), replay_choice(weights, scale, seed, "laws", seed))
                if scale == "plain":
                    self.assertNotEqual(F(weights[c.index]), 0)
                self.assertTrue(c.used >= c.draws > c.refused)
                moved = [F(x) * F(7, 3) for x in weights] if scale == "plain" else [F(x) + 100 for x in weights]
                self.assertEqual(choose(moved, scale, seed, "laws", seed, 1 << 16), c)
                self.assertEqual(choose(weights, scale, seed, "laws", seed, c.draws), c)
                with self.assertRaises(fastwsp.BudgetSpent):
                    choose(weights, scale, seed, "laws", seed, c.draws - 1)

    def test_each_field_forged(self):
        for seed in range(100):
            for weights, scale in [([1, 2, 3], "plain"), ([0, -1, F(-1, 2)], "exp")]:
                c = choose(weights, scale, seed, "forge", seed, 64)
                self.assertEqual(verify_choice(weights, seed, "forge", c), [])
                fields = dict(scale=c.scale, options=c.options, index=c.index, at=c.at, used=c.used, draws=c.draws,
                              refused=c.refused)
                self.assertEqual(verify_choice(weights, seed, "forge", Choice(**fields)), [])
                for name, value in [("index", (c.index + 1) % 3), ("used", c.used + 1), ("used", U64),
                                    ("draws", c.draws + 1), ("draws", 2 ** 32 - 1), ("refused", c.refused + 1),
                                    ("options", 4), ("options", MAX_CHOICES), ("used", c.used - 1),
                                    ("draws", c.draws - 1), ("refused", c.refused - 1)]:
                    try:
                        forged = Choice(**{**fields, name: value})
                    except (fastwsp.OutsideDomain, fastwsp.Overflow):
                        continue
                    self.assertNotEqual(verify_choice(weights, seed, "forge", forged), [], (seed, name, value))
        five = choose([5], "plain", 7, "choice", 0, 64)
        self.assertEqual(verify_choice([5], 7, "choice", Choice("exp", 1, 0, 0, five.used, five.draws, 0)), [])
        low = choose([-I128 - 1, -I128 - 1], "exp", 7, "choice", 0, 64)
        with self.assertRaises(fastwsp.OutsideDomain):
            verify_choice([-I128 - 1, -I128 - 1], 7, "choice", Choice("plain", 2, low.index, 0, low.used, low.draws, 0))


if __name__ == "__main__":
    unittest.main()
