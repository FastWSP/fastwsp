"""fastwsp.measure.stat: a weighted sum judged against its arrangements within blocks (STAT-PERMUTATION-BLOCK), held
against the worked numbers of its design, against Permutations and a direct count of every arrangement on small
inputs, and against forged values."""

import itertools
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.measure.stat import BlockTest, Permutations, block_test, verify_block_test

U64 = (1 << 64) - 1
I128 = (1 << 127) - 1
B1 = ([5, 3, 4, 1, 6, 2], [1, -1, 1, -1, 1, -1], [2, 2, 2])
D1 = ([3, 1, 2, 5, 4], [1, 0, -1, 1, -1], [3, 2])
D2 = ([5, 3, 4, 1, 6, 2, 9, 8], [1, -1] * 4, [2, 2, 2, 2])
DATA_B1 = "916889151bde91a85c6977a8a2a6570e7631d59b163a9619aedee27a1d96454b"


def statistic(values, weights, order):
    return sum((F(w) * F(values[u]) for w, u in zip(weights, order)), F(0))


def every(blocks):
    """Every arrangement within the blocks, the identity first."""
    starts = [sum(blocks[:j]) for j in range(len(blocks))]
    parts = [list(itertools.permutations(range(s, s + b))) for s, b in zip(starts, blocks)]
    for choice in itertools.product(*parts):
        yield [u for part in choice for u in part]


def in_tail(tail, x, t):
    return x >= t if tail == "upper" else x <= t if tail == "lower" else abs(x) >= abs(t)


def direct(values, weights, blocks, tail):
    """(observed, extreme, arrangements, p) of the exact test, counted one arrangement at a time."""
    t = statistic(values, weights, range(len(values)))
    all_ = list(every(blocks))
    b = sum(in_tail(tail, statistic(values, weights, o), t) for o in all_) - 1
    return t, b, len(all_) - 1, F(b + 1, len(all_))


def cuts(n):
    """Every cut of n units into blocks, in order."""
    if n == 0:
        yield []
        return
    for first in range(1, n + 1):
        for rest in cuts(n - first):
            yield [first] + rest


def answer(t):
    return t.observed, t.extreme, t.arrangements, t.p


class WorkedNumbers(unittest.TestCase):
    def test_b1_three_pairs(self):
        expected = {"upper": (9, 0, 7, F(1, 8), "25eda16d29af240f277ebf6687ca5e332024f12b78b3fbc8f651e25dad1ae60c"),
                    "lower": (9, 7, 7, F(1), "778646f7c3481aa09057d6499a0921260783a06af37628765124857e103a6db2"),
                    "both": (9, 1, 7, F(1, 4), "f6bcf99dd962d01b0db9f3cd6be47b88cc9e22e94c9b1ef0183737527e461b05")}
        for tail, (*numbers, digest) in expected.items():
            t = block_test(*B1, tail, 100, 1, "example")
            self.assertEqual(answer(t), tuple(numbers))
            self.assertEqual((t.tail, t.exact, t.data, t.digest()), (tail, True, DATA_B1, digest))
            self.assertEqual(verify_block_test(B1[0], B1[1], t), [])
        t = block_test(*B1, "upper", 100, 1, "example")
        said = (b"record 10\nblock-test\nblocks 5\n2 2 2\ntail 5\nupper\ndraws 3\n100\nseed 1\n1\nstream 7\nexample\n"
                b"data 64\n" + DATA_B1.encode() + b"\nobserved 1\n9\nextreme 1\n0\narrangements 1\n7\nexact 3\nyes\n"
                b"p 3\n1/8\n")
        self.assertEqual((t.bytes(), len(t.bytes())), (said, 222))
        self.assertEqual((t.blocks, t.units, t.draws, t.seed, t.name), ((2, 2, 2), 6, 100, 1, "example"))
        self.assertIsInstance(t.blocks, tuple)
        self.assertIsInstance(t.p, F)
        self.assertEqual(repr(t), "BlockTest(tail=upper, extreme=0, arrangements=7, p=1/8)")

    def test_b2_to_b4(self):
        for tail, numbers in [("upper", (-5, 23, 23, F(1))), ("lower", (-5, 3, 23, F(1, 6))),
                              ("both", (-5, 7, 23, F(1, 3)))]:
            self.assertEqual(answer(block_test([1, 2, 3, 5], [1, 1, -1, -1], [4], tail, 23, 0, "t")), numbers)
        self.assertEqual(answer(block_test([7, -2, 9], [1, 1, 1], [1, 1, 1], "upper", 1, 5, "x")), (14, 0, 0, 1))
        values = [F(1, 2), F(1, 3), F(1, 6)]
        for tail, numbers in [("upper", (F(1, 3), 0, 5, F(1, 6))), ("lower", (F(1, 3), 5, 5, F(1))),
                              ("both", (F(1, 3), 1, 5, F(1, 3)))]:
            t = block_test(values, [1, 0, -1], [3], tail, 5, 9, "fractions")
            self.assertEqual(answer(t), numbers)
            self.assertTrue(t.exact)
            self.assertEqual(verify_block_test(values, [1, 0, -1], t), [])

    def test_b5_the_papers_two_groups_of_five(self):
        weights = [1] * 5 + [-1] * 5
        t = block_test([6, 7, 8, 9, 10, 1, 2, 3, 4, 5], weights, [10], "upper", 3628799, 0, "two.groups")
        self.assertEqual(answer(t), (25, 14399, 3628799, F(1, 252)))
        self.assertTrue(t.exact)
        self.assertEqual(len(t.bytes()), 240)
        self.assertEqual(t.digest(), "4a493b2682f8c06e196507883555848b1d2041482e137dae19b7d325a593ff47")
        other = block_test([10, 9, 8, 7, 5, 6, 4, 3, 2, 1], weights, [10], "upper", 3628799, 0, "two.groups")
        self.assertEqual(answer(other), (23, 28799, 3628799, F(1, 126)))

    def test_d1_drawn(self):
        values, weights, blocks = D1
        p = Permutations(blocks, 5, 7, "block.test")
        dealt = [p.arrangement(k) for k in range(5)]
        self.assertEqual(dealt, [[1, 2, 0, 3, 4], [1, 0, 2, 4, 3], [2, 0, 1, 3, 4], [1, 0, 2, 3, 4], [1, 0, 2, 4, 3]])
        stats = [statistic(values, weights, o) for o in dealt]
        self.assertEqual(stats, [-1, -2, 2, 0, -2])
        released = p.p_value(2, stats)
        for tail, numbers in [("upper", (2, 1, 5, F(1, 3))), ("lower", (2, 5, 5, F(1))), ("both", (2, 3, 5, F(2, 3)))]:
            t = block_test(values, weights, blocks, tail, 5, 7, "block.test")
            self.assertEqual(answer(t), numbers)
            self.assertFalse(t.exact)
            self.assertEqual(verify_block_test(values, weights, t), [])
        t = block_test(values, weights, blocks, "upper", 5, 7, "block.test")
        self.assertEqual((t.extreme, t.arrangements, t.p, t.exact),
                         (released.extreme, released.arrangements, released.p, released.exact))
        said = (b"record 10\nblock-test\nblocks 3\n3 2\ntail 5\nupper\ndraws 1\n5\nseed 1\n7\nstream 10\nblock.test\n"
                b"data 64\n3eb9e3c531cdd1275494546e5c071fd8768520f93e46ca3cdcf6499e1be26900\nobserved 1\n2\n"
                b"extreme 1\n1\narrangements 1\n5\nexact 2\nno\np 3\n1/3\n")
        self.assertEqual((t.bytes(), len(t.bytes())), (said, 221))
        self.assertEqual(t.digest(), "670edd4c6022e50371db8698ed6a2785b585b7f19f93560e2c3cd73c03b66438")

    def test_d2_the_largest_seed(self):
        values, weights, blocks = D2
        p = Permutations(blocks, 6, U64, "pairs")
        stats = [statistic(values, weights, p.arrangement(k)) for k in range(6)]
        self.assertEqual(stats, [2, 6, -2, 4, -4, -10])
        for tail, numbers in [("upper", (10, 0, 6, F(1, 7))), ("lower", (10, 6, 6, F(1))), ("both", (10, 1, 6, F(2, 7)))]:
            t = block_test(values, weights, blocks, tail, 6, U64, "pairs")
            self.assertEqual(answer(t), numbers)
            self.assertEqual(verify_block_test(values, weights, t), [])
        upper = block_test(values, weights, blocks, "upper", 6, U64, "pairs")
        self.assertEqual(upper.digest(), "535d2e477187bc5c94a13865aa740aaf5fb7e2ce5fe78b17ad2d9b4145228ab4")


class TheLaws(unittest.TestCase):
    def test_b1_b3_b4_and_b7_on_every_small_input(self):
        runs = 0
        for n in range(1, 4):
            for blocks in cuts(n):
                for values in itertools.product((-1, 0, 2), repeat=n):
                    for weights in itertools.product((-1, 1), repeat=n):
                        got = {}
                        for tail in ("upper", "lower", "both"):
                            t = block_test(list(values), list(weights), blocks, tail, 100, 3, "laws")
                            self.assertEqual(answer(t), direct(values, weights, blocks, tail))
                            self.assertTrue(t.exact)
                            self.assertEqual(verify_block_test(list(values), list(weights), t), [])
                            got[tail] = t
                            runs += 1
                        mirrored = block_test(list(values), [-w for w in weights], blocks, "upper", 100, 3, "laws")
                        self.assertEqual(got["lower"].extreme, mirrored.extreme)
                        t, m = got["upper"].observed, got["upper"].arrangements
                        ties = sum(statistic(values, weights, o) == t for o in every(blocks)) - 1
                        self.assertEqual(got["upper"].extreme + got["lower"].extreme - m, ties)
                        if t >= 0:
                            self.assertGreaterEqual(got["both"].extreme, got["upper"].extreme)
                        if t <= 0:
                            self.assertGreaterEqual(got["both"].extreme, got["lower"].extreme)
        self.assertGreater(runs, 500)

    def test_b5_scaling_and_shifting(self):
        for blocks in cuts(4):
            for values in itertools.product((0, 1, 3), repeat=4):
                weights = [1, -1, 2, 0]
                base = block_test(list(values), weights, blocks, "upper", 100, 1, "b5")
                scaled = block_test(list(values), [F(3, 2) * w for w in weights], blocks, "upper", 100, 1, "b5")
                self.assertEqual(scaled.observed, F(3, 2) * base.observed)
                self.assertEqual(answer(scaled)[1:], answer(base)[1:])
                shifted = list(values)
                for u in range(blocks[0]):
                    shifted[u] += 7
                for tail in ("upper", "lower"):
                    a = block_test(list(values), weights, blocks, tail, 100, 1, "b5")
                    b = block_test(shifted, weights, blocks, tail, 100, 1, "b5")
                    self.assertEqual(answer(a)[1:], answer(b)[1:])

    def test_b6_an_exact_test_does_not_depend_on_its_key(self):
        first = block_test(*B1, "both", 7, 0, "a")
        for draws, seed, name in [(8, 1, "b"), (U64, U64, ""), (100, 5, "example")]:
            t = block_test(*B1, "both", draws, seed, name)
            self.assertEqual(answer(t), answer(first))
            self.assertTrue(t.exact)
        self.assertEqual(block_test([1, 2, 3, 4], [1, 1, 2, 2], [2, 2], "upper", U64, 1, "x").arrangements, 3)

    def test_the_drawn_form_is_the_released_permutations(self):
        for blocks in ([3], [2, 2], [3, 1], [1, 3]):
            n = sum(blocks)
            values, weights = list(range(n)), [(-1) ** u * (u + 1) for u in range(n)]
            for draws in (1, 2):
                for seed in (0, 1, U64):
                    t = block_test(values, weights, blocks, "upper", draws, seed, "drawn")
                    p = Permutations(blocks, draws, seed, "drawn")
                    stats = [statistic(values, weights, p.arrangement(k)) for k in range(p.count)]
                    released = p.p_value(t.observed, stats)
                    self.assertEqual((t.extreme, t.arrangements, t.p, t.exact),
                                     (released.extreme, released.arrangements, released.p, released.exact))
                    self.assertEqual(verify_block_test(values, weights, t), [])


class TheRefusals(unittest.TestCase):
    def assertRefused(self, variant, call, *words):
        with self.assertRaises(variant) as caught:
            call()
        for w in words:
            self.assertIn(w, str(caught.exception))

    def test_in_their_order(self):
        od, of = fastwsp.OutsideDomain, fastwsp.Overflow
        self.assertRefused(od, lambda: block_test([1, 2], [1, 1], [2], "two-sided", 5, 1, "x"), '"two-sided" is no tail')
        self.assertRefused(od, lambda: block_test([1, 2, 3], [1, 1], [3], "upper", 5, 1, "x"), "3 values and 2 weights")
        self.assertRefused(od, lambda: block_test([0] * 65537, [0] * 65537, [1] * 65537, "upper", 1, 0, "x"),
                           "65537 units")
        self.assertRefused(od, lambda: block_test([1, 2], [1, 1], [], "upper", 5, 1, "x"))
        self.assertRefused(od, lambda: block_test([1, 2], [1, 1], [2, 0], "upper", 5, 1, "x"))
        self.assertRefused(od, lambda: block_test([1, 2], [1, 1], [2], "upper", 0, 1, "x"))
        self.assertRefused(of, lambda: block_test([1, 2], [1, 1], [U64, 1], "upper", 5, 1, "x"))
        self.assertRefused(od, lambda: block_test([1] * 5, [1] * 5, [2, 2], "upper", 5, 1, "x"),
                           "the blocks hold 4 units for 5 values")
        self.assertRefused(od, lambda: block_test([1] * 16, [1] * 16, [16], "upper", 4194305, 1, "x"))
        self.assertRefused(od, lambda: block_test([1] * 11, [1] * 11, [11], "upper", 39916799, 1, "x"))
        self.assertRefused(od, lambda: block_test([1] * 21, [1] * 21, [21], "upper", U64, 1, "x"))
        self.assertRefused(of, lambda: block_test([I128, 1], [1, 1], [2], "upper", 5, 1, "x"))
        self.assertRefused(of, lambda: block_test([-I128 - 1], [1], [1], "both", 5, 1, "x"))
        self.assertRefused(od, lambda: BlockTest([2], "upper", 5, 1, "x", "xyz", F(1), 0, 1, True, F(1, 2)),
                           '"xyz" is not 64 hex digits')
        self.assertRefused(od, lambda: BlockTest([2], "upper", 5, 1, "x", DATA_B1.upper(), F(1), 0, 1, True, F(1)))
        self.assertRefused(od, lambda: BlockTest([], "upper", 5, 1, "x", DATA_B1, F(1), 0, 1, True, F(1)))
        self.assertRefused(od, lambda: BlockTest([2, 0], "upper", 5, 1, "x", DATA_B1, F(1), 0, 1, True, F(1)))
        self.assertRefused(od, lambda: BlockTest([2], "upper", 0, 1, "x", DATA_B1, F(1), 0, 1, True, F(1)))
        self.assertRefused(od, lambda: BlockTest([65537], "upper", 5, 1, "x", DATA_B1, F(1), 0, 1, True, F(1)))
        self.assertRefused(od, lambda: BlockTest([2], "sideways", 5, 1, "x", DATA_B1, F(1), 0, 1, True, F(1)))

    def test_the_largest_work_is_taken(self):
        t = block_test([1] * 16, [1] * 16, [16], "upper", 4194304, 1, "x")
        self.assertEqual((t.arrangements, t.exact, t.p), (4194304, False, 1))
        t = block_test([0] * 65536, [0] * 65536, [1] * 65536, "both", 1, 0, "x")
        self.assertEqual((t.arrangements, t.p, t.exact), (0, 1, True))

    def test_the_checker_refuses_as_the_method_refuses(self):
        t = block_test(*B1, "upper", 100, 1, "example")
        for values, weights in [([1, 2, 3], [1, 1]), ([1] * 5, [1] * 5)]:
            with self.subTest(values=values):
                with self.assertRaises(fastwsp.Refused) as v:
                    verify_block_test(values, weights, t)
                with self.assertRaises(fastwsp.Refused) as m:
                    block_test(values, weights, [2, 2, 2], "upper", 100, 1, "example")
                self.assertIs(type(m.exception), type(v.exception))
                self.assertEqual(str(m.exception), str(v.exception))
        # Data that are not the value's are named at once, with no arithmetic on them.
        values, weights = [I128, 1, 0, 0, 0, 0], [1, 1, 0, 0, 0, 0]
        with self.assertRaises(fastwsp.Overflow):
            block_test(values, weights, [2, 2, 2], "upper", 100, 1, "example")
        self.assertEqual(verify_block_test(values, weights, t), ["the data's digest is another's"])
        wide = BlockTest([21], "upper", U64, 1, "x", DATA_B1, F(1), 0, 1, False, F(1))
        with self.assertRaises(fastwsp.OutsideDomain):
            verify_block_test([1] * 21, [1] * 21, wide)

    def test_the_extremes_of_the_values(self):
        for tail in ("upper", "lower", "both"):
            t = block_test([I128], [1], [1], tail, 1, 0, "x")
            self.assertEqual(answer(t), (I128, 0, 0, 1))
        self.assertEqual(answer(block_test([I128, -1], [1, 1], [2], "upper", 1, 0, "x")), (I128 - 1, 1, 1, 1))
        for tail in ("upper", "lower"):
            self.assertEqual(block_test([-I128 - 1], [1], [1], tail, 1, 0, "x").p, 1)
            with self.assertRaises(fastwsp.Overflow):
                block_test([-I128 - 1], [-1], [1], tail, 1, 0, "x")
        with self.assertRaises(fastwsp.Overflow):
            block_test([I128, I128], [1, 1], [2], "upper", 1, 0, "x")

    def test_the_numbers_that_are_no_number(self):
        for bad, variant in [(1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain),
                             (-1, fastwsp.OutsideDomain), (1 << 64, fastwsp.Overflow), ("3", fastwsp.OutsideDomain)]:
            with self.subTest(bad=bad):
                for call in (lambda: block_test([1, 2], [1, 1], [bad], "upper", 5, 1, "x"),
                             lambda: block_test([1, 2], [1, 1], [2], "upper", bad, 1, "x"),
                             lambda: block_test([1, 2], [1, 1], [2], "upper", 5, bad, "x")):
                    with self.assertRaises(variant):
                        call()
        for call in (lambda: block_test([1.0, 2], [1, 1], [2], "upper", 5, 1, "x"),
                     lambda: block_test([1, 2], [0.5, 1], [2], "upper", 5, 1, "x"),
                     lambda: BlockTest([2], "upper", 5, 1, "x", DATA_B1, 1.0, 0, 1, True, F(1))):
            with self.assertRaises(fastwsp.InexactRefused):
                call()
        with self.assertRaises(fastwsp.Overflow):
            block_test([I128 + 1, 2], [1, 1], [2], "upper", 5, 1, "x")
        # An exact number reads True as 1, as every exact reader of the package does.
        self.assertEqual(block_test([True, 0], [1, 1], [2], "upper", 5, 1, "x").observed, 1)


class TheValue(unittest.TestCase):
    def rebuilt(self, t, **change):
        f = dict(blocks=t.blocks, tail=t.tail, draws=t.draws, seed=t.seed, name=t.name, data=t.data,
                 observed=t.observed, extreme=t.extreme, arrangements=t.arrangements, exact=t.exact, p=t.p)
        f.update(change)
        return BlockTest(f["blocks"], f["tail"], f["draws"], f["seed"], f["name"], f["data"], f["observed"],
                         f["extreme"], f["arrangements"], f["exact"], f["p"])

    def test_built_by_its_constructor(self):
        for t in (block_test(*B1, "both", 100, 1, "example"), block_test(*D1, "upper", 5, 7, "block.test")):
            self.assertEqual(self.rebuilt(t), t)
            self.assertEqual(self.rebuilt(t).digest(), t.digest())

    def test_b7_every_forgery_is_found(self):
        values, weights, _ = B1
        t = block_test(*B1, "upper", 100, 1, "example")
        forged = [dict(data="0" * 64), dict(observed=t.observed + 1), dict(extreme=1), dict(extreme=U64),
                  dict(arrangements=6), dict(arrangements=U64), dict(exact=False), dict(p=F(1, 4)),
                  dict(tail="lower"), dict(tail="both")]
        for change in forged:
            with self.subTest(change=change):
                self.assertNotEqual(verify_block_test(values, weights, self.rebuilt(t, **change)), [])
        self.assertNotEqual(verify_block_test(values[::-1], weights, t), [])
        self.assertNotEqual(verify_block_test(values, weights[::-1], t), [])
        d = block_test(*D1, "upper", 5, 7, "block.test")
        self.assertEqual(block_test(*D1, "upper", 5, 2, "block.test").extreme, 0)
        self.assertEqual(block_test(*D1, "upper", 5, 7, "block.tests").extreme, 3)
        for change in (dict(seed=2), dict(name="block.tests"), dict(extreme=0), dict(extreme=2)):
            with self.subTest(change=change):
                self.assertNotEqual(verify_block_test(D1[0], D1[1], self.rebuilt(d, **change)), [])
        for change in (dict(seed=4), dict(seed=5), dict(seed=6), dict(seed=8), dict(seed=10), dict(name="x")):
            with self.subTest(control=change):
                self.assertEqual(verify_block_test(D1[0], D1[1], self.rebuilt(d, **change)), [])
        self.assertTrue(all(isinstance(r, str) for r in verify_block_test(values, weights, self.rebuilt(t, p=1))))

    def test_a_value_of_another_kind_is_a_type_error(self):
        with self.assertRaises(TypeError):
            verify_block_test([1, 2], [1, 1], Permutations([2], 5, 1, "x"))


if __name__ == "__main__":
    unittest.main()
