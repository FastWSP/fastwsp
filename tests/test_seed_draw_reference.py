"""A fraction rounded onto a grid by chance and an option drawn by its weight, against a plain reference written apart
(`tests/reference/seed_draw.py`, standard library only).

Each on the built package as a black box. The reference's stream, ported from the design, held to the design's
vectors and to `Seed.draw`. The design's worked values, which the reference reproduces to the digest, and the
package beside them. Every fraction `p/d` with `p` from -24 to 24 and `d` from 1 to 8 on six grids, at positions 0 to
7 and at the last position of four streams, and every list of one to three weights from {0, 1/2, 1, 2, 3}, and of
one to three gaps from {0, 1/2, 1, 3/2, 5/2} under exp, at positions 0 to 63 of four streams, each held to the
reference field by field and by digest, with the laws of a translated and a scaled grid, of scaled and shifted
weights and of a larger budget. The extremes: weights 0, 1, 2^64 - 1 and past it and at both ends of `i128`,
`MAX_CHOICES` weights and one more, seeds and positions 0 and 2^64 - 1 and past them, budgets 0 and 2^32 - 1 and
past them, every refusal in its order and its words. And forged records: every field of a true rounding and a true
choice changed in turn, to a neighbour and to an extreme, each refused by its constructor or found by
`verify_rounded` and `verify_choice` exactly where the reference finds it false, beside the true records and the
controls the laws allow, which pass.
"""
import importlib.util
import itertools
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import BudgetSpent, InexactRefused, OutsideDomain, Overflow, Refused
from fastwsp.ground.seed import Choice, Rounded, Seed, choose, round_onto, verify_choice, verify_rounded

_spec = importlib.util.spec_from_file_location("seed_draw_reference", Path(__file__).parent / "reference" / "seed_draw.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

M = 2**64 - 1
I128_MIN, I128_MAX = -(2**127), 2**127 - 1
STREAMS = [(7, "round"), (0, "choice"), (M, "data.split"), (20261204, "")]
KINDS = {"OutsideDomain": OutsideDomain, "Overflow": Overflow, "BudgetSpent": BudgetSpent}
ROUNDED_FIELDS = ("x", "grid", "low", "high", "chance", "at", "used", "up")
CHOICE_FIELDS = ("scale", "options", "index", "at", "used", "draws", "refused")


def rounded(r):
    return {f: getattr(r, f) for f in ROUNDED_FIELDS}


def chosen(c):
    return {f: getattr(c, f) for f in CHOICE_FIELDS}


def built_round(x, grid, seed, name, at):
    try:
        return rounded(round_onto(x, grid, seed, name, at))
    except Refused as e:
        return (type(e).__name__, getattr(e, "operation", None))


def built_choose(weights, scale, seed, name, at, budget):
    try:
        return chosen(choose(weights, scale, seed, name, at, budget))
    except BudgetSpent as e:
        return ("BudgetSpent", e.budget)
    except Refused as e:
        return (type(e).__name__, getattr(e, "operation", None))


def make_rounded(v):
    return Rounded(*(v[f] for f in ROUNDED_FIELDS))


def make_choice(v):
    return Choice(*(v[f] for f in CHOICE_FIELDS))


class Stream(unittest.TestCase):
    def test_the_port_is_the_designs_stream_and_the_packages(self):
        self.assertEqual(ref.key(20261204, "data.D1.threshold"), 0x5297749bed14b61d)
        self.assertEqual(ref.word(20261204, "data.D1.threshold", 0), 0xefce3f2eccc6cf7a)
        self.assertEqual(ref.key(7, "round"), 0xad41875a0a2bd0aa)
        self.assertEqual([ref.word(7, "round", k) for k in range(3)],
                         [0x586dd735ed0cede4, 0x3fdc2ad92df7f6b0, 0xf3d743532e6a3c99])
        self.assertEqual(ref.key(7, "choice"), 0xe476a18723f499f7)
        self.assertEqual([ref.word(7, "choice", k) for k in range(3)],
                         [0x204c21ffc93d39b3, 0xa53df1849fbb70ef, 0xd83fbf3145a37091])
        for seed, name in STREAMS + [(1, "net.random")]:
            for k in list(range(70)) + [10**6, M - 1, M]:
                self.assertEqual(Seed(seed).draw(name, k), ref.word(seed, name, k), (seed, name, k))
        self.assertEqual(ref.below(7, "round", 0, 10), (ref.word(7, "round", 0) % 10, 1))


class Worked(unittest.TestCase):
    def test_the_designs_roundings(self):
        h = F(1, 2)
        cases = [  # x, grid, seed, at, low, high, chance, used, up
            (F(7, 3), h, 7, 0, 2, F(5, 2), F(2, 3), 1, True), (F(7, 3), h, 7, 1, 2, F(5, 2), F(2, 3), 1, False),
            (F(7, 3), h, 7, 2, 2, F(5, 2), F(2, 3), 1, True), (F(7, 3), h, 7, M, 2, F(5, 2), F(2, 3), 1, False),
            (F(7, 3), h, 8, 0, 2, F(5, 2), F(2, 3), 1, False), (F(-1, 4), 1, 7, 0, -1, 0, F(3, 4), 1, True),
            (F(5), 1, 7, 0, 5, 5, 0, 0, False), (F(0), F(1, 3), 7, 0, 0, 0, 0, 0, False),
            (F(1, 3), F(1, 1000), 7, 0, F(333, 1000), F(167, 500), F(1, 3), 1, True),
            (F(15432, 125), F(1, 100), 7, 0, F(2469, 20), F(6173, 50), F(3, 5), 1, False),
            (F(23, 6), h, 7, 0, F(7, 2), 4, F(2, 3), 1, True), (F(5, 3), F(5, 14), 7, 0, F(10, 7), F(25, 14), F(2, 3), 1, True),
            (F(I128_MIN + 1), 2, 7, 0, I128_MIN, I128_MIN + 2, h, 1, True),
            (F(1, M), 1, 7, 0, 0, 1, F(1, M), 1, False), (F(1, 2**63 + 1), 1, 7, 2, 0, 1, F(1, 2**63 + 1), 4, False),
            (F(11, 10), 1, 7, 0, 1, 2, F(1, 10), 1, False), (F(1, 4), 1, 7, 0, 0, 1, F(1, 4), 1, True),
        ]
        for x, grid, seed, at, low, high, chance, used, up in cases:
            want = {"x": x, "grid": F(grid), "low": F(low), "high": F(high), "chance": F(chance), "at": at,
                    "used": used, "up": up}
            self.assertEqual(ref.round_onto(x, grid, seed, "round", at), want, (x, grid, seed, at))
            r = round_onto(x, grid, seed, "round", at)
            self.assertEqual(rounded(r), want)
            self.assertEqual(r.result, high if up else low)
            self.assertEqual(r.bytes(), ref.rounded_bytes(want))
        r = round_onto(F(19, 8), F(1, 4), 20261204, "data.split", 0)
        self.assertEqual((r.low, r.high, r.chance, r.up), (F(9, 4), F(5, 2), h, False))
        self.assertEqual(round_onto(F(7, 3), h, 7, "round", 0).digest(),
                         "4e7d34456166371adc1d6d55e16ec4f5c173f58a9109b8ebcc62a8d35326b6e1")
        r = round_onto(F(1, 2**63 + 1), 1, 7, "round", 2)
        self.assertTrue(r.text().endswith("at 2\nused 4\nup no\n"))
        self.assertEqual((len(r.bytes()), r.digest()),
                         (104, "1a26719be9b433017d207c3b8add96afbdf01059c4c6c9abcaf098a54b4ce37f"))
        for x, grid in ((I128_MAX, 1), (I128_MIN, 1), (I128_MIN, 2), (I128_MAX - 1, 2), (1, F(1, I128_MAX))):
            r = round_onto(x, grid, 7, "round", 0)
            self.assertEqual((r.result, r.used, r.up), (F(x), 0, False))
        pos, ups = 0, []
        for _ in range(12):
            r = round_onto(F(1, 3), 1, 7, "round", pos)
            ups.append(int(r.up))
            pos += r.used
        self.assertEqual((ups, pos), ([1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0], 12))
        self.assertEqual(sum(round_onto(F(7, 3), h, s, "round", 0).up for s in range(3000)), 1997)
        self.assertEqual(sum(round_onto(F(7, 3), h, 7, "round", a).up for a in range(3000)), 2018)

    def test_the_designs_choices(self):
        third, half = F(1, 3), F(1, 2)
        cases = [  # weights, scale, seed, at, budget, index, used, draws, refused
            ([1, 2, 3], "plain", 7, 0, 64, 0, 2, 2, 0), ([1, 2, 3], "plain", 0, 0, 64, 1, 2, 2, 0),
            ([1, 2, 3], "plain", 1, 0, 64, 2, 1, 1, 0), ([1, 2, 3], "plain", 2, 0, 64, 0, 2, 2, 0),
            ([1, 2, 3], "plain", 3, 0, 64, 1, 2, 2, 0), ([1, 2, 3], "plain", 7, 2, 64, 0, 2, 2, 0),
            ([half, third, F(1, 6)], "plain", 7, 0, 64, 0, 1, 1, 0), ([5], "plain", 7, 0, 64, 0, 1, 1, 0),
            ([0, 0, 4], "plain", 7, 0, 64, 2, 6, 6, 5), ([F(7, 3), F(14, 3), 7], "plain", 7, 0, 64, 0, 2, 2, 0),
            ([0, -1, -half], "exp", 7, 0, 64, 0, 1, 1, 0), ([0, -1, -half], "exp", 3, 0, 64, 1, 3, 3, 0),
            ([0, -1, -half], "exp", 0, 0, 64, 0, 3, 3, 1), ([0, -1, -half], "exp", 1, 0, 64, 2, 2, 2, 0),
            ([0, -1, -half], "exp", 2, 0, 64, 0, 1, 1, 0), ([100, 99, F(199, 2)], "exp", 7, 0, 64, 0, 1, 1, 0),
            ([0, -F(5, 2)], "exp", 7, 0, 64, 0, 25, 25, 7), ([0, -F(5, 2)], "exp", 3, 0, 64, 0, 1, 1, 0),
            ([3], "exp", 7, 0, 64, 0, 1, 1, 0), ([0, -10**30], "exp", 7, 0, 64, 0, 25, 25, 7),
            ([I128_MAX, I128_MAX], "exp", 7, 0, 64, 1, 1, 1, 0), ([I128_MIN, I128_MIN], "exp", 7, 0, 64, 1, 1, 1, 0),
            ([1, 2, 3], "plain", 3, 0, 2, 1, 2, 2, 0), ([0, -1, -half], "exp", 2, 0, 1, 0, 1, 1, 0),
            ([1, F(1, M)], "plain", 7, 0, 64, 0, 17, 17, 8), ([0, -F(1, M)], "exp", 7, 0, 64, 1, 2, 2, 0),
            ([1, 2, 3], "plain", 7, M, 64, 0, 2, 2, 0), ([0, -(2**64 + half)], "exp", 7, 0, 64, 0, 25, 25, 7),
        ]
        for weights, scale, seed, at, budget, index, used, draws, refused in cases:
            want = {"scale": scale, "options": len(weights), "index": index, "at": at, "used": used, "draws": draws,
                    "refused": refused}
            self.assertEqual(ref.choose(weights, scale, seed, "choice", at, budget), want, (weights, seed, at))
            c = choose(weights, scale, seed, "choice", at, budget)
            self.assertEqual(chosen(c), want, (weights, seed, at))
            self.assertEqual(c.bytes(), ref.choice_bytes(want))
            self.assertEqual(verify_choice(weights, seed, "choice", c), [])
        digests = {(0, "plain", 0): "998e4eca15fd6271b4dd9ce7e076390fcb101cfc82bfe46e1fa80b1d5df5f717",
                   (0, "exp", 0): "bfcc84d7b99c88b690260a90c4fdcb2ced23472e6f70f7b0cf7a0ecec2772d25",
                   (0, "plain", M): "9e527447b29790b75181f3a3a18b272267abb31228ea3995900542a8ef383e6c"}
        for (_, scale, at), dig in digests.items():
            weights = [1, 2, 3] if scale == "plain" else [0, -1, -half]
            self.assertEqual(choose(weights, scale, 7, "choice", at, 64).digest(), dig)
            self.assertEqual(ref.digest(ref.choice_bytes(ref.choose(weights, scale, 7, "choice", at, 64))), dig)
        for weights, scale, seed, budget, spent in (([1, 2, 3], "plain", 3, 0, 0), ([1, 2, 3], "plain", 3, 1, 1),
                                                    ([0, -1, -half], "exp", 2, 0, 0)):
            self.assertEqual(ref.choose(weights, scale, seed, "choice", 0, budget), ("BudgetSpent", spent))
            self.assertEqual(built_choose(weights, scale, seed, "choice", 0, budget), ("BudgetSpent", spent))

    def test_the_designs_counts_over_six_thousand_seeds(self):
        cases = {("plain", (1, 2, 3)): ([1017, 1991, 2992], 14798, 2895, 16),
                 ("exp", (0, -1, -F(1, 2))): ([2960, 1107, 1933], 20595, 3146, 28),
                 ("plain", (F(1, 2), F(1, 3), F(1, 6))): ([2978, 1995, 1027], None, None, None)}
        for (scale, weights), (counts, draws, refused, most) in cases.items():
            got, total, refusals, top = [0, 0, 0], 0, 0, 0
            for s in range(6000):
                c = choose(list(weights), scale, s, "choice", 0, 2**20)
                got[c.index] += 1
                total, refusals, top = total + c.draws, refusals + c.refused, max(top, c.draws)
                if s % 25 == 0:
                    self.assertEqual(chosen(c), ref.choose(list(weights), scale, s, "choice", 0, 2**20))
            self.assertEqual(got, counts)
            if draws is not None:
                self.assertEqual((total, refusals, top), (draws, refused, most))


class Exhaustive(unittest.TestCase):
    def test_every_small_fraction_on_every_small_grid(self):
        grids = [F(1), F(1, 2), F(1, 3), F(2, 3), F(3), F(1, 10)]
        xs = sorted({F(p, d) for p in range(-24, 25) for d in range(1, 9)})
        count = 0
        for seed, name in STREAMS:
            for grid in grids:
                for x in xs:
                    for at in list(range(8)) + [M]:
                        want = ref.round_onto(x, grid, seed, name, at)
                        r = round_onto(x, grid, seed, name, at)
                        self.assertEqual(rounded(r), want, (x, grid, seed, name, at))
                        self.assertEqual(r.bytes(), ref.rounded_bytes(want))
                        self.assertEqual(verify_rounded(seed, name, r), [])
                        self.assertEqual(r.low + r.chance * grid, x)
                        count += 1
                    if seed == 7:
                        base = round_onto(x, grid, seed, name, 3)
                        for k in (-5, 1, 4):
                            moved = round_onto(x + k * grid, grid, seed, name, 3)
                            self.assertEqual((moved.chance, moved.used, moved.up, moved.low, moved.high),
                                             (base.chance, base.used, base.up, base.low + k * grid,
                                              base.high + k * grid))
                        for c in (F(1, 3), F(7, 2), F(5)):
                            scaled = round_onto(c * x, c * grid, seed, name, 3)
                            self.assertEqual((scaled.chance, scaled.used, scaled.up, scaled.low, scaled.high),
                                             (base.chance, base.used, base.up, c * base.low, c * base.high))
        self.assertEqual(count, 4 * 6 * len(xs) * 9)

    def test_every_small_list_of_weights_and_of_gaps(self):
        plain = [w for n in range(1, 4) for w in itertools.product([F(0), F(1, 2), F(1), F(2), F(3)], repeat=n)
                 if any(w)]
        gaps = [g for n in range(1, 4) for g in itertools.product([F(0), F(1, 2), F(1), F(3, 2), F(5, 2)], repeat=n)]
        self.assertEqual((len(plain), len(gaps)), (152, 155))
        count = 0
        for scale, lists in (("plain", plain), ("exp", [tuple(-g for g in gs) for gs in gaps])):
            for weights in lists:
                weights = list(weights)
                for seed, name in STREAMS:
                    for at in list(range(64)) + [M]:
                        want = ref.choose(weights, scale, seed, name, at, 2**20)
                        c = choose(weights, scale, seed, name, at, 2**20)
                        self.assertEqual(c.digest(), ref.digest(ref.choice_bytes(want)), (weights, seed, name, at))
                        self.assertEqual(chosen(c), want)
                        self.assertEqual(verify_choice(weights, seed, name, c), [])
                        count += 1
                        if at < 4:
                            self.assertEqual(built_choose(weights, scale, seed, name, at, c.draws), want)
                            self.assertEqual(built_choose(weights, scale, seed, name, at, c.draws - 1),
                                             ("BudgetSpent", c.draws - 1))
                            self.assertEqual(built_choose(weights, scale, seed, name, at, 2**32 - 1), want)
                            other = [w * F(7, 3) for w in weights] if scale == "plain" else [w + 100 for w in weights]
                            self.assertEqual(chosen(choose(other, scale, seed, name, at, 2**20)), want)
                            self.assertEqual(verify_choice(other, seed, name, c), [])
        self.assertEqual(count, (152 + 155) * 4 * 65)

    def test_weights_at_the_extremes(self):
        values = [F(0), F(1), F(M), F(2**64), F(I128_MAX), F(I128_MIN), F(1, M), F(1, 2**64), F(-1), F(1, I128_MAX),
                  F(I128_MAX, M), F(-1, 2**64), F(I128_MIN, I128_MAX)]
        for scale in ("plain", "exp"):
            for n in (1, 2):
                for weights in itertools.product(values, repeat=n):
                    weights = list(weights)
                    for seed, at in ((7, 0), (M, M)):
                        want = ref.choose(weights, scale, seed, "choice", at, 2**16)
                        self.assertEqual(built_choose(weights, scale, seed, "choice", at, 2**16), want,
                                         (weights, scale, seed))
                        if isinstance(want, dict):
                            self.assertEqual(verify_choice(weights, seed, "choice", make_choice(want)), [])

    def test_the_most_options_and_one_more(self):
        ones = [1] * (1 << 20)
        c = choose(ones, "plain", 7, "choice", 0, 64)
        self.assertEqual((c.index, c.draws, c.used, c.options), (866739, 1, 1, 1 << 20))
        self.assertEqual(c.index, ref.word(7, "choice", 0) % (1 << 20))
        self.assertEqual(verify_choice(ones, 7, "choice", c), [])
        self.assertEqual(chosen(choose(ones, "exp", 7, "choice", 0, 64)), dict(chosen(c), scale="exp"))
        ones.append(1)
        for scale in ("plain", "exp"):
            with self.assertRaises(OutsideDomain) as caught:
                choose(ones, scale, 7, "choice", 0, 64)
            self.assertEqual(caught.exception.operation, ref.DRAW)
            with self.assertRaises(OutsideDomain):
                verify_choice(ones, 7, "choice", c)


class Refusals(unittest.TestCase):
    def test_every_refusal_of_a_rounding_in_its_order_and_its_words(self):
        cases = [(F(1, 2), 0), (F(1, 2), -1), (F(1, 2), F(-1, I128_MAX)), (F(1, 2), I128_MAX), (2, F(1, I128_MAX)),
                 (I128_MAX, 2), (F(1, 2**64), 1), (F(I128_MAX, 3), F(1, 2)), (F(1, 2**64), 0), (I128_MAX, F(2, 3)),
                 (F(I128_MIN), F(I128_MAX)), (F(I128_MIN, I128_MAX), F(1, I128_MAX)), (F(1, M), 1), (F(1, M), 2),
                 (F(1, 2**64 - 2), F(1, 2))]
        for x, grid in cases:
            want = ref.round_onto(x, grid, 7, "round", 0)
            self.assertEqual(built_round(x, grid, 7, "round", 0), want if isinstance(want, tuple) else rounded(
                round_onto(x, grid, 7, "round", 0)), (x, grid))
            if isinstance(want, tuple) and F(grid) <= 0:
                with self.assertRaises(OutsideDomain):
                    Rounded(x, grid, F(0), F(0), F(0), 0, 0, False)
            elif isinstance(want, tuple):
                with self.assertRaises(KINDS[want[0]]) as caught:
                    verify_rounded(7, "round", Rounded(x, grid, F(0), F(0), F(0), 0, 0, False))
                self.assertEqual(caught.exception.operation, want[1])
        for odd in (-1, 2**64, 1.0, True):
            for call in (lambda v: round_onto(F(1, 3), 1, v, "round", 0), lambda v: round_onto(F(1, 3), 1, 7, "round", v),
                         lambda v: choose([1, 2], "plain", v, "choice", 0, 9),
                         lambda v: choose([1, 2], "plain", 7, "choice", v, 9),
                         lambda v: verify_rounded(v, "round", round_onto(F(1, 3), 1, 7, "round", 0))):
                with self.assertRaises(Refused) as caught:
                    call(odd)
                self.assertIs(type(caught.exception), Overflow if odd == 2**64 else OutsideDomain, repr(odd))
        for inexact in (0.5, 1e300):
            for call in (lambda v: round_onto(v, 1, 7, "round", 0), lambda v: round_onto(1, v, 7, "round", 0),
                         lambda v: choose([1, v], "plain", 7, "choice", 0, 9),
                         lambda v: Rounded(v, F(1), F(0), F(1), F(1, 2), 0, 1, False)):
                with self.assertRaises(InexactRefused):
                    call(inexact)

    def test_every_refusal_of_a_draw_in_its_order_and_its_words(self):
        cases = [([], "plain"), ([], "exp"), ([1, -1], "plain"), ([0, 0], "plain"), ([I128_MIN], "plain"),
                 ([-1, 0, 0], "plain"), ([1, F(1, 2**64)], "plain"), ([0, F(-1, 2**64)], "exp"),
                 ([I128_MAX, I128_MIN], "exp"), ([-1, I128_MIN], "exp"), ([I128_MIN, -1], "exp"),
                 ([F(1, 2**64), -1], "plain"), ([F(1, 2**64), 0, 0], "plain"), ([I128_MAX, F(1, 2**64)], "exp"),
                 ([0, 0], "exp"), ([-1, -1], "exp"), ([I128_MIN, I128_MIN, I128_MAX], "exp"),
                 ([F(1, I128_MAX), I128_MAX], "plain"), ([F(I128_MAX, 2), F(1, 2)], "plain")]
        for weights, scale in cases:
            # Every refusal of an input comes before any word is read, so before a budget of none is spent.
            for budget in (0, 64):
                want = ref.choose(weights, scale, 7, "choice", 0, budget)
                self.assertEqual(built_choose(weights, scale, 7, "choice", 0, budget), want, (weights, scale))
            if isinstance(want, tuple) and want[0] != "BudgetSpent":
                c = Choice(scale, max(len(weights), 1), 0, 0, 1, 1, 0)
                with self.assertRaises(KINDS[want[0]]) as caught:
                    verify_choice(weights, 7, "choice", c)
                self.assertEqual(caught.exception.operation, want[1])
        with self.assertRaises(BudgetSpent) as caught:
            choose([1, 2, 3], "plain", 3, "choice", 0, 1)
        self.assertEqual(caught.exception.budget, 1)
        for word in ("softmax", "Plain", "", "exp "):
            with self.assertRaises(OutsideDomain):
                choose([1], word, 7, "choice", 0, 9)
            with self.assertRaises(OutsideDomain):
                Choice(word, 1, 0, 0, 1, 1, 0)
        with self.assertRaises(Overflow):
            choose([1], "plain", 7, "choice", 0, 2**32)
        self.assertEqual(choose([1], "plain", 7, "choice", 0, 2**32 - 1).index, 0)


class Forged(unittest.TestCase):
    def seeded_roundings(self):
        out = []
        for k in range(200):
            x = F((k * 37) % 401 - 200, (k % 9) + 1)
            grid = [F(1), F(1, 2), F(2, 3), F(1, 10), F(5, 7)][k % 5]
            seed, name = STREAMS[k % 4]
            out.append((seed, name, ref.round_onto(x, grid, seed, name, [0, 1, 5, M][k % 4])))
        for x, grid, at in ((F(7, 3), F(1, 2), 0), (F(1, 2**63 + 1), F(1), 2), (F(5), F(1), 0), (F(1, M), F(1), M)):
            out.append((7, "round", ref.round_onto(x, grid, 7, "round", at)))
        return out

    def check_rounded(self, seed, name, record):
        if ref.rounded_refused(*(record[f] for f in ROUNDED_FIELDS)):
            with self.assertRaises(OutsideDomain, msg=record):
                make_rounded(record)
            return "refused"
        want = ref.verify_rounded(seed, name, record)
        if isinstance(want, tuple):
            with self.assertRaises(KINDS[want[0]]):
                verify_rounded(seed, name, make_rounded(record))
            return "error"
        got = verify_rounded(seed, name, make_rounded(record))
        self.assertTrue(all(isinstance(reason, str) and reason for reason in got))
        self.assertEqual(got == [], want, (seed, name, record, got))
        return "passes" if want else "found"

    def test_every_field_of_a_rounding_changed(self):
        tally = {}
        for seed, name, true in self.seeded_roundings():
            self.assertEqual(self.check_rounded(seed, name, true), "passes")
            rebuilt = make_rounded(rounded(make_rounded(true)))
            self.assertEqual(verify_rounded(seed, name, rebuilt), [])
            grid = true["grid"]
            forgeries = []
            for f in ("low", "high"):
                for v in (true[f] + grid, true[f] - grid, true[f] + grid / 2, F(I128_MAX), F(I128_MIN), F(0),
                          true["x"], true["low"] if f == "high" else true["high"]):
                    forgeries.append(dict(true, **{f: v}))
            for v in (F(0), F(1, 2), F(1, 3), true["chance"] + F(1, 10**6), F(M - 1, M), 1 - true["chance"]):
                if 0 <= v < 1:
                    forgeries.append(dict(true, chance=v))
            for v in (0, 1, 2, true["used"] + 1, max(true["used"] - 1, 0), M):
                forgeries.append(dict(true, used=v))
            forgeries.append(dict(true, up=not true["up"]))
            for v in (true["at"] + 1 & M, true["at"] - 1 & M, 0, M):
                forgeries.append(dict(true, at=v))
            forgeries.append(dict(true, chance=F(0), used=0, up=False))
            for forged in forgeries:
                outcome = self.check_rounded(seed, name, forged)
                tally[outcome] = tally.get(outcome, 0) + 1
                if outcome == "passes":
                    self.assertEqual(ref.round_onto(forged["x"], grid, seed, name, forged["at"]), forged)
        self.assertGreater(tally["found"], 3000)
        self.assertGreater(tally["refused"], 100)
        lone = Rounded(F(7, 3), F(1, 2), F(2), F(5, 2), F(0), 0, 0, False)
        self.assertNotEqual(verify_rounded(7, "round", lone), [])

    def check_choice(self, weights, seed, name, record):
        if ref.choice_refused(*(record[f] for f in CHOICE_FIELDS)):
            with self.assertRaises(OutsideDomain, msg=record):
                make_choice(record)
            return "refused"
        want = ref.verify_choice(weights, seed, name, record)
        if isinstance(want, tuple):
            with self.assertRaises(KINDS[want[0]]):
                verify_choice(weights, seed, name, make_choice(record))
            return "error"
        got = verify_choice(weights, seed, name, make_choice(record))
        self.assertTrue(all(isinstance(reason, str) and reason for reason in got))
        self.assertEqual(got == [], want, (weights, seed, name, record, got))
        return "passes" if want else "found"

    def seeded_choices(self):
        out = []
        pool = [F(0), F(1, 2), F(1), F(2), F(3), F(5, 3)]
        for k in range(200):
            scale = "plain" if k % 2 == 0 else "exp"
            n = k % 4 + 1
            weights = [pool[(k * 7 + 3 * j) % 6] for j in range(n)]
            if scale == "plain" and not any(weights):
                weights[0] = F(1)
            if scale == "exp":
                weights = [-w for w in weights]
            seed, name = STREAMS[k % 4]
            out.append((weights, seed, name, ref.choose(weights, scale, seed, name, [0, 3, 17, M][k % 4], 2**20)))
        for weights, scale, at in (([1, 2, 3], "plain", 0), ([0, -1, -F(1, 2)], "exp", 0), ([5], "plain", 0),
                                   ([0, 0, 4], "plain", 0), ([0, -F(5, 2)], "exp", 0), ([1, 2, 3], "plain", M),
                                   ([I128_MIN, I128_MIN], "exp", 0), ([I128_MAX, I128_MAX], "exp", 0)):
            out.append((weights, 7, "choice", ref.choose(weights, scale, 7, "choice", at, 64)))
        return out

    def test_every_field_of_a_choice_changed(self):
        tally = {}
        for weights, seed, name, true in self.seeded_choices():
            self.assertEqual(self.check_choice(weights, seed, name, true), "passes")
            forgeries = []
            for f, extreme in (("index", (1 << 20) - 1), ("used", M), ("draws", 2**32 - 1), ("refused", 2**32 - 1),
                               ("options", 1 << 20)):
                for v in (true[f] + 1, true[f] - 1, 0, 1, extreme):
                    if v >= 0:
                        forgeries.append(dict(true, **{f: v}))
            forgeries.append(dict(true, used=true["used"] + 1, draws=true["draws"] + 1))
            forgeries.append(dict(true, draws=true["draws"] + 1, refused=true["refused"] + 1))
            for v in (true["at"] + 1 & M, true["at"] - 1 & M, 0, M):
                forgeries.append(dict(true, at=v))
            forgeries.append(dict(true, scale="exp" if true["scale"] == "plain" else "plain"))
            for forged in forgeries:
                outcome = self.check_choice(weights, seed, name, forged)
                tally[outcome] = tally.get(outcome, 0) + 1
                if outcome == "passes":
                    self.assertEqual(ref.choose(weights, forged["scale"], seed, name, forged["at"], 2**20), forged)
        self.assertGreater(tally["found"], 2000)
        self.assertGreater(tally["refused"], 200)
        five = ref.choose([5], "plain", 7, "choice", 0, 64)
        self.assertEqual(verify_choice([5], 7, "choice", make_choice(dict(five, scale="exp"))), [])
        low = ref.choose([I128_MIN, I128_MIN], "exp", 7, "choice", 0, 64)
        with self.assertRaises(OutsideDomain):
            verify_choice([I128_MIN, I128_MIN], 7, "choice", make_choice(dict(low, scale="plain")))
        for weights, other in (([1, 2, 3], [F(7, 3), F(14, 3), 7]),):
            self.assertEqual(verify_choice(other, 7, "choice", choose(weights, "plain", 7, "choice", 0, 64)), [])
        self.assertEqual(verify_choice([100, 99, F(199, 2)], 7, "choice", choose([0, -1, -F(1, 2)], "exp", 7, "choice", 0, 64)), [])
        self.assertNotEqual(verify_choice([1, 2], 7, "choice", choose([1, 2, 3], "plain", 7, "choice", 0, 64)), [])


if __name__ == "__main__":
    unittest.main()
