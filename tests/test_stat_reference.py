"""The agreement of many coders and the block test against a plain reference written apart
(`tests/reference/stat.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small table of counts and every small block
test, the package's value, its bytes and its digest beside the reference's, and each refusal the reference's.
The fold added, counted, labelled and merged, beside the reference's counts. And forged values, each changed in one
field from a true one: every one is found by the checker, and beside each group the true value passes.
"""
import importlib.util
import itertools
import unittest
from fractions import Fraction
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.measure.stat import (BlockTest, ManyCoders, ManyCodersFold, block_test, many_coders,
                                  verify_block_test, verify_many_coders)

_spec = importlib.util.spec_from_file_location("stat_reference", Path(__file__).parent / "reference" / "stat.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

U64 = (1 << 64) - 1
TAILS = ("upper", "lower", "both")


def answer(f, *args):
    """The package's answer, or the name of its refusal."""
    try:
        return f(*args)
    except OutsideDomain:
        return "OutsideDomain"
    except Overflow:
        return "Overflow"


def rows(categories, coders):
    """Every row of counts that sums to `coders`."""
    return [list(r) for r in itertools.product(range(coders + 1), repeat=categories) if sum(r) == coders]


def tables(items, categories, coders):
    return itertools.product(rows(categories, coders), repeat=items)


def coders_value(v):
    return {"coders": v.coders, "items": v.items, "counts": list(v.counts), "agreeing": v.agreeing,
            "observed": v.observed, "expected": v.expected, "pi": v.pi}


def block_value(v):
    return {"blocks": list(v.blocks), "tail": v.tail, "draws": v.draws, "seed": v.seed, "name": v.name,
            "data": v.data, "observed": v.observed, "extreme": v.extreme, "arrangements": v.arrangements,
            "exact": v.exact, "p": v.p}


def cuts(n):
    """Every cut of n units into blocks, in order."""
    if n == 0:
        yield []
        return
    for first in range(1, n + 1):
        for rest in cuts(n - first):
            yield [first] + rest


def fast_counts(values, weights, blocks):
    """The statistic at every arrangement within the blocks, in whole numbers, for small whole inputs."""
    return [sum(w * values[u] for w, u in zip(weights, a)) for a in ref.arrangements_within(blocks)]


class ManyCodersAgainstReference(unittest.TestCase):
    def test_every_small_table(self):
        """Every table of 1 to 4 items, 2 to 4 coders and 1 to 3 categories: 68,156 tables, 72 of them 0/0."""
        seen = refused = 0
        for coders in (2, 3, 4):
            for categories in (1, 2, 3):
                for items in (1, 2, 3, 4):
                    for table in tables(items, categories, coders):
                        table = [list(r) for r in table]
                        seen += 1
                        want = ref.many_coders(table, coders)
                        got = answer(many_coders, table, coders)
                        if isinstance(want, str):
                            refused += 1
                            self.assertEqual(got, want, (table, coders))
                            self.assertEqual(answer(verify_many_coders, table, coders, ManyCoders(
                                coders, items, [1] * categories, 0, 0, 0, 0)), want, (table, coders))
                            continue
                        self.assertEqual(coders_value(got), want, (table, coders))
                        self.assertEqual(got.bytes(), ref.many_coders_bytes(want))
                        self.assertEqual(got.digest(), ref.digest(ref.many_coders_bytes(want)))
                        self.assertEqual(verify_many_coders(table, coders, got), [], (table, coders))
                        self.assertTrue(Fraction(-1, coders - 1) <= got.pi <= 1)
        self.assertEqual((seen, refused), (68156, 72))

    def test_the_fold_on_every_small_table(self):
        """Added a row at a time, counted, labelled and merged at every cut: the reference's counts, and the
        value of `many_coders`."""
        for coders in (2, 3):
            for categories in (1, 2, 3):
                for items in (1, 2, 3):
                    for table in tables(items, categories, coders):
                        table = [list(r) for r in table]
                        want = ref.many_coders(table, coders)
                        folds = [ManyCodersFold(categories, coders) for _ in range(3)]
                        for row in table:
                            folds[0].add(row)
                            folds[1].add_count(row, 1)
                            folds[2].add_labels([k for k, n in enumerate(row) for _ in range(n)][::-1])
                        for cut in range(items + 1):
                            a, b = ManyCodersFold(categories, coders), ManyCodersFold(categories, coders)
                            for row in table[:cut]:
                                a.add(row)
                            for row in table[cut:]:
                                b.add(row)
                            b.merge(a)
                            folds.append(b)
                        for f in folds:
                            self.assertEqual((f.categories, f.coders, f.items), (categories, coders, items))
                            self.assertEqual(list(f.counts), [sum(r[k] for r in table) for k in range(categories)])
                            self.assertEqual(f.agreeing, sum(ref.pairs_agreeing(r) for r in table))
                            got = answer(f.result)
                            self.assertEqual(want if isinstance(want, str) else want,
                                             got if isinstance(got, str) else coders_value(got))

    def test_the_mean_over_pairs_of_coders(self):
        """The observed agreement is the mean over the pairs of coders of each pair's share of items in one
        category, on every list of labels of up to three items, three coders and three categories."""
        for items in (1, 2, 3):
            for labels in itertools.product(itertools.product(range(3), repeat=3), repeat=items):
                table = [ref.row_of_labels(item, 3) for item in labels]
                want = ref.many_coders(table, 3)
                if isinstance(want, str):
                    continue
                shares = [Fraction(sum(item[a] == item[b] for item in labels), items)
                          for a, b in itertools.combinations(range(3), 2)]
                self.assertEqual(many_coders(table, 3).observed, sum(shares) / 3)

    def test_refusals_in_their_order(self):
        cases = [
            ([], 2), ([[]], 2), ([[2, 0]], 1), ([[2, 0]], 0), ([[2, 0], [2]], 2), ([[2, 0], [1, 0]], 2),
            ([[1, 0], [2, 0]], 2), ([[U64, 1]], 2), ([[2, 0], [2, 0]], 2), ([[3, 0, 0]], 3),
            ([[0, 2]], (1 << 32) + 1), ([[0, 2]], U64), ([[]], U64), ([[1] + [0] * (1 << 20)], 1 << 33),
            ([[2] + [0] * ((1 << 20) - 1), [0, 2] + [0] * ((1 << 20) - 2)], 2),
            ([[(1 << 32) - 1, 1], [1, (1 << 32) - 1]], 1 << 32), ([[(1 << 32) - 1, 1], [1, 2]], 1 << 32),
            ([[1, 2], [(1 << 32) - 1, 1]], 1 << 32),
        ]
        for table, coders in cases:
            want = ref.many_coders(table, coders)
            self.assertEqual(answer(lambda t, c: coders_value(many_coders(t, c)), table, coders),
                             want, (len(table), coders))
            checked = answer(verify_many_coders, table, coders, ManyCoders(2, 1, [1], 0, 0, 0, 0))
            if isinstance(want, str):
                self.assertEqual(checked, want, (len(table), coders))
            else:
                self.assertNotEqual(checked, [])
                self.assertEqual(verify_many_coders(table, coders, many_coders(table, coders)), [])

    def test_the_refusals_say_their_counts_in_plain_words(self):
        """An item judged once is judged "1 time", in the method and the checker alike."""
        for f in (lambda: many_coders([[1, 0]], 3), lambda: ManyCodersFold(2, 3).add([0, 1]),
                  lambda: verify_many_coders([[1, 0]], 3, many_coders([[2, 1]], 3))):
            with self.assertRaises(OutsideDomain) as e:
                f()
            self.assertIn("an item judged 1 time by 3 coders: a gap", str(e.exception))
        with self.assertRaises(OutsideDomain) as e:
            BlockTest([1], "upper", 1, 0, "x", "A" * 64, 0, 0, 0, True, 1)
        self.assertIn("is not 64 hex digits in lower case", str(e.exception))

    def test_the_pair_bound_by_count(self):
        """2^63 - 1 items of two coders are the most; one more is refused, on the fold and the table alike."""
        f = ManyCodersFold(2, 2)
        f.add_count([2, 0], 1 << 62)
        f.add_count([0, 2], (1 << 62) - 1)
        v = f.result()
        self.assertEqual((v.items, v.agreeing, v.observed, v.pi), ((1 << 63) - 1, U64 - 1, 1, 1))
        before = (f.items, list(f.counts), f.agreeing)
        self.assertEqual(answer(f.add, [1, 1]), "Overflow")
        self.assertEqual(answer(f.add_count, [1, 1], U64), "Overflow")
        self.assertEqual((f.items, list(f.counts), f.agreeing), before)

    def test_forged_values(self):
        """Each field of a true value changed alone, two unequal counts exchanged, and the true value of another
        table: each found by the checker, on every table of 1 to 2 items, 2 to 3 coders and 2 to 3 categories."""
        others = {}
        for coders in (2, 3):
            for categories in (2, 3):
                for items in (1, 2):
                    for table in tables(items, categories, coders):
                        table = [list(r) for r in table]
                        if isinstance(ref.many_coders(table, coders), str):
                            continue
                        v = many_coders(table, coders)
                        self.assertEqual(verify_many_coders(table, coders, v), [])
                        f = [v.coders, v.items, list(v.counts), v.agreeing, v.observed, v.expected, v.pi]
                        forged = []
                        for i, delta in ((0, 1), (0, -1), (1, 1), (1, -1), (3, 1), (3, -1), (3, 2)):
                            g = list(f)
                            g[i] += delta
                            forged.append(g)
                        for k in range(categories):
                            for delta in (1, -1):
                                g = list(f)
                                g[2] = list(f[2])
                                g[2][k] += delta
                                forged.append(g)
                        for i in (4, 5, 6):
                            for delta in (Fraction(1, 7), Fraction(-1, 3), 1):
                                g = list(f)
                                g[i] = f[i] + delta
                                forged.append(g)
                        for a, b in itertools.combinations(range(categories), 2):
                            if f[2][a] != f[2][b]:
                                g = list(f)
                                g[2] = list(f[2])
                                g[2][a], g[2][b] = g[2][b], g[2][a]
                                forged.append(g)
                        g = list(f)
                        g[2] = list(f[2]) + [0]
                        forged.append(g)
                        key = (coders, categories, items)
                        if key in others and coders_value(others[key]) != coders_value(v):
                            o = others[key]
                            forged.append([o.coders, o.items, list(o.counts), o.agreeing, o.observed, o.expected,
                                           o.pi])
                        others[key] = v
                        for g in forged:
                            if g[0] < 2 or g[1] < 1 or any(n < 0 for n in g[2]) or g[3] < 0:
                                continue
                            w = ManyCoders(*g)
                            self.assertNotEqual(verify_many_coders(table, coders, w), [], (table, g))

    def test_forged_values_at_the_extremes(self):
        table = [[4, 0, 0], [2, 2, 0], [1, 1, 2], [0, 3, 1], [0, 0, 4]]
        for g in ([4, 5, [6, 7, 7], 36, Fraction(3, 5), Fraction(67, 200), Fraction(53, 133)],
                  [4, 5, [7, 6, 7], U64, Fraction(3, 5), Fraction(67, 200), Fraction(53, 133)],
                  [4, U64, [7, 6, 7], 36, Fraction(3, 5), Fraction(67, 200), Fraction(53, 133)],
                  [U64, 5, [U64, U64, U64], U64, (1 << 127) - 1, -(1 << 127), Fraction(1, (1 << 127) - 1)]):
            self.assertNotEqual(verify_many_coders(table, 4, ManyCoders(*g)), [])
        self.assertEqual(verify_many_coders(table, 4, ManyCoders(4, 5, [7, 6, 7], 36, Fraction(3, 5),
                                                                 Fraction(67, 200), Fraction(53, 133))), [])


class BlockTestAgainstReference(unittest.TestCase):
    def test_every_small_exact_test(self):
        """Every cut of 1 to 4 units into blocks, every list of values from {-1, 0, 1, 2} and of weights from
        {-1, 0, 1}, under the three tails: 173,100 inputs. The counts by every arrangement listed plainly, and the
        value, its bytes, its digest and the checker's empty answer on every input of up to three units."""
        seen = 0
        for n in (1, 2, 3, 4):
            for blocks in cuts(n):
                for values in itertools.product((-1, 0, 1, 2), repeat=n):
                    for weights in itertools.product((-1, 0, 1), repeat=n):
                        seen += 1
                        stats = fast_counts(values, weights, blocks)
                        t = sum(w * v for w, v in zip(weights, values))
                        m = len(stats) - 1
                        for tail in TAILS:
                            b = sum(ref.in_tail(tail, s, t) for s in stats) - 1
                            got = block_test(list(values), list(weights), blocks, tail, 30, 3, "small")
                            self.assertEqual((got.observed, got.extreme, got.arrangements, got.exact, got.p),
                                             (t, b, m, True, Fraction(b + 1, m + 1)), (values, weights, blocks))
                            if n <= 3:
                                want = ref.block_test(values, weights, blocks, tail, 30, 3, "small")
                                self.assertEqual(block_value(got), want)
                                self.assertEqual(got.bytes(), ref.block_test_bytes(want))
                                self.assertEqual(got.digest(), ref.digest(ref.block_test_bytes(want)))
                                self.assertEqual(verify_block_test(list(values), list(weights), got), [])
        self.assertEqual(seen, 173100)

    def test_every_small_drawn_test(self):
        """Every cut of three and four units with more than two other arrangements, values from {-1, 0, 2} and
        weights from {-1, 1}, with one and two draws from the seeds 0, 1 and 2^64 - 1 under the three tails: the
        arrangements dealt by the reference's own port of the stream."""
        for n in (3, 4):
            for blocks in cuts(n):
                total = 1
                for b in blocks:
                    for j in range(2, b + 1):
                        total *= j
                if total - 1 <= 2:
                    continue
                for seed in (0, 1, U64):
                    dealt = {d: [ref.dealt(blocks, seed, "drawn", k) for k in range(d)] for d in (1, 2)}
                    for values in itertools.product((-1, 0, 2), repeat=n):
                        for weights in itertools.product((-1, 1), repeat=n):
                            t = sum(w * v for w, v in zip(weights, values))
                            for d in (1, 2):
                                stats = [sum(w * values[u] for w, u in zip(weights, a)) for a in dealt[d]]
                                for tail in TAILS:
                                    b = sum(ref.in_tail(tail, s, t) for s in stats)
                                    got = block_test(list(values), list(weights), blocks, tail, d, seed, "drawn")
                                    self.assertEqual(
                                        (got.observed, got.extreme, got.arrangements, got.exact, got.p),
                                        (t, b, d, False, Fraction(b + 1, d + 1)), (values, weights, blocks, seed))
                                    self.assertEqual(verify_block_test(list(values), list(weights), got), [])
                                    self.assertEqual(got.bytes(), ref.block_test_bytes(block_value(got)))

    def test_the_worked_tests(self):
        F = Fraction
        cases = [
            ([5, 3, 4, 1, 6, 2], [1, -1, 1, -1, 1, -1], [2, 2, 2], 100, 1, "example"),
            ([1, 2, 3, 5], [1, 1, -1, -1], [4], 23, 0, "t"),
            ([7, -2, 9], [1, 1, 1], [1, 1, 1], 1, 5, "x"),
            ([F(1, 2), F(1, 3), F(1, 6)], [1, 0, -1], [3], 5, 9, "fractions"),
            ([3, 1, 2, 5, 4], [1, 0, -1, 1, -1], [3, 2], 5, 7, "block.test"),
            ([5, 3, 4, 1, 6, 2, 9, 8], [1, -1] * 4, [2, 2, 2, 2], 6, U64, "pairs"),
            ([F(1, 2), F(-1, 3), 0, F(5, 7), F(-2, 9)], [F(3, 4), 1, F(-1, 6), 0, 2], [2, 3], 3, 11, "é ü"),
        ]
        for values, weights, blocks, draws, seed, name in cases:
            for tail in TAILS:
                want = ref.block_test(values, weights, blocks, tail, draws, seed, name)
                got = block_test(values, weights, blocks, tail, draws, seed, name)
                self.assertEqual(block_value(got), want, (values, tail))
                self.assertEqual(got.bytes(), ref.block_test_bytes(want))
                self.assertEqual(verify_block_test(values, weights, got), [])

    def test_refusals_in_their_order(self):
        I = (1 << 127) - 1
        cases = [
            ([1, 2, 3], [1, 2], [3], "upper", 1),
            ([0] * 65537, [0] * 65537, [65537], "upper", 1),
            ([0] * 65537, [0] * 65536, [], "upper", 0),
            ([], [], [], "upper", 1), ([], [], [1], "upper", 1), ([1, 2], [1, 1], [2, 0], "upper", 1),
            ([1, 2], [1, 1], [2], "upper", 0), ([1, 2], [1, 1], [], "upper", 0),
            ([1, 2], [1, 1], [U64, 1], "upper", 1), ([1, 2], [1, 1], [U64, 1], "upper", 0),
            ([1] * 5, [1] * 5, [2, 2], "upper", 1), ([1] * 4, [1] * 4, [2, 2, 1], "upper", 1),
            ([0] * 16, [0] * 16, [16], "upper", 4194305),
            ([0] * 11, [0] * 11, [11], "upper", 39916799),
            ([I, 1] + [0] * 14, [1] * 16, [16], "upper", 4194305),
            ([0] * 21, [0] * 21, [21], "upper", U64),
            ([I, 1], [1, 1], [2], "upper", 5), ([I, I], [1, 1], [2], "lower", 5),
            ([-(1 << 127)], [1], [1], "both", 5), ([-(1 << 127)], [-1], [1], "upper", 5),
            ([-(1 << 127), 0], [1, 0], [2], "lower", 5), ([-(1 << 127), 0], [-1, 0], [2], "upper", 5),
            ([I, 0, -I], [1, 1, 0], [3], "upper", 1),
            ([Fraction(I, 2), Fraction(1, 3)], [1, 1], [2], "upper", 5),
            ([Fraction(1, I), Fraction(1, I - 1)], [1, 1], [2], "upper", 5),
            ([Fraction(1, 1 << 64), Fraction(1, 3)], [Fraction(1, 1 << 64), 1], [2], "upper", 5),
        ]
        for values, weights, blocks, tail, draws in cases:
            want = ref.block_test(values, weights, blocks, tail, draws, 0, "r")
            got = answer(block_test, values, weights, blocks, tail, draws, 0, "r")
            self.assertEqual(got if isinstance(got, str) else block_value(got), want,
                             (len(values), blocks, tail, draws))
        self.assertEqual(answer(block_test, [1], [1], [1], "two-sided", 1, 0, "r"), "OutsideDomain")

    def test_the_checker_refuses_as_the_test_refuses(self):
        """Read against values and weights it was not made of: refused where the test would refuse the lengths
        or the work, in the test's order, before the digest is looked at."""
        for blocks, draws in (([16], 4194305), ([21], U64), ([11], 39916799)):
            n = sum(blocks)
            values, weights = [(1 << 127) - 1, 1] + [0] * (n - 2), [1] * n
            data = ref.digest(ref.block_data_bytes(values, weights, blocks))
            forged = BlockTest(blocks, "upper", draws, 0, "r", data, 0, 0, draws, False, Fraction(1, draws + 1))
            self.assertEqual(answer(verify_block_test, values, weights, forged), "OutsideDomain", blocks)
            self.assertEqual(answer(verify_block_test, values, weights[1:], forged), "OutsideDomain")
            self.assertEqual(answer(verify_block_test, values[1:], weights[1:], forged), "OutsideDomain")

    def test_forged_values(self):
        """Each field of a true value changed alone, the tail, the seed or the name changed where the true count
        differs, and a true value read against its values in another order: each found by the checker."""
        cases = [
            ([5, 3, 4, 1, 6, 2], [1, -1, 1, -1, 1, -1], [2, 2, 2], 100, 1, "example"),
            ([3, 1, 2, 5, 4], [1, 0, -1, 1, -1], [3, 2], 5, 7, "block.test"),
            ([5, 3, 4, 1, 6, 2, 9, 8], [1, -1] * 4, [2, 2, 2, 2], 6, U64, "pairs"),
            ([1, 2, 3, 5], [1, 1, -1, -1], [4], 23, 0, "t"),
        ]
        for values, weights, blocks, draws, seed, name in cases:
            for tail in TAILS:
                v = block_test(values, weights, blocks, tail, draws, seed, name)
                f = block_value(v)
                self.assertEqual(verify_block_test(values, weights, v), [])
                changes = [("data", "0" * 64), ("data", v.data[:-1] + ("0" if v.data[-1] != "0" else "1")),
                           ("observed", v.observed + 1), ("observed", -v.observed - 1),
                           ("extreme", v.extreme + 1), ("arrangements", v.arrangements + 1),
                           ("exact", not v.exact), ("p", v.p / 2), ("p", Fraction(v.extreme + 1, v.arrangements)
                                                                       if v.arrangements > 0 else 2),
                           ("extreme", U64), ("arrangements", U64)]
                if v.extreme > 0:
                    changes.append(("extreme", v.extreme - 1))
                if v.arrangements > 0:
                    changes.append(("arrangements", v.arrangements - 1))
                for key, new in changes:
                    g = dict(f, **{key: new})
                    w = BlockTest(g["blocks"], g["tail"], g["draws"], g["seed"], g["name"], g["data"],
                                  g["observed"], g["extreme"], g["arrangements"], g["exact"], g["p"])
                    self.assertNotEqual(verify_block_test(values, weights, w), [], (values, tail, key, new))
                for other in TAILS:
                    o = ref.block_test(values, weights, blocks, other, draws, seed, name)
                    if o["extreme"] != f["extreme"]:
                        w = BlockTest(blocks, other, draws, seed, name, v.data, v.observed, v.extreme,
                                      v.arrangements, v.exact, v.p)
                        self.assertNotEqual(verify_block_test(values, weights, w), [])
                for order in itertools.permutations(range(len(values))):
                    moved = [values[i] for i in order]
                    if moved != values:
                        self.assertNotEqual(verify_block_test(moved, weights, v), [])
                        break

    def test_the_key_of_a_drawn_test(self):
        """The seed and the name of a drawn test changed where the true count differs: found. Seed 8 in place of
        7 gives the same count, and is that call's true value: passed."""
        values, weights = [3, 1, 2, 5, 4], [1, 0, -1, 1, -1]
        v = block_test(values, weights, [3, 2], "upper", 5, 7, "block.test")
        for seed, name in ((2, "block.test"), (7, "block.tests")):
            want = ref.block_test(values, weights, [3, 2], "upper", 5, seed, name)
            self.assertNotEqual(want["extreme"], v.extreme)
            w = BlockTest([3, 2], "upper", 5, seed, name, v.data, v.observed, v.extreme, v.arrangements, v.exact,
                          v.p)
            self.assertNotEqual(verify_block_test(values, weights, w), [])
        for seed in (4, 5, 6, 8, 10):
            w = BlockTest([3, 2], "upper", 5, seed, "block.test", v.data, v.observed, v.extreme, v.arrangements,
                          v.exact, v.p)
            self.assertEqual(verify_block_test(values, weights, w), [])
            self.assertEqual(ref.block_test(values, weights, [3, 2], "upper", 5, seed, "block.test")["extreme"],
                             v.extreme)

    def test_forged_values_on_every_small_input(self):
        """On every input of up to three units with values from {-1, 0, 2} and weights from {-1, 1}: the true
        value of every other tail, of every other seed and of every other name, passed exactly when its counts
        are the true ones."""
        for n in (2, 3):
            for blocks in cuts(n):
                for values in itertools.product((-1, 0, 2), repeat=n):
                    for weights in itertools.product((-1, 1), repeat=n):
                        values, weights = list(values), list(weights)
                        for tail in TAILS:
                            v = block_test(values, weights, blocks, tail, 1, 0, "a")
                            want = ref.block_test(values, weights, blocks, tail, 1, 0, "a")
                            for seed, name in ((1, "a"), (U64, "a"), (0, "b")):
                                o = ref.block_test(values, weights, blocks, tail, 1, seed, name)
                                w = BlockTest(blocks, tail, 1, seed, name, v.data, v.observed, v.extreme,
                                              v.arrangements, v.exact, v.p)
                                same = (o["extreme"], o["p"]) == (want["extreme"], want["p"])
                                self.assertEqual(verify_block_test(values, weights, w) == [], same)


if __name__ == "__main__":
    unittest.main()
