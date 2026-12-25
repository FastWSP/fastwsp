"""fastwsp.ground.tally on the built package: the pair fold, the heavy fold and the association ratio.

TALLY-PAIRS: the worked folds with their bytes and digests, the definition counted by two plain loops, a fold cut
anywhere and merged, every refusal with the fold left as it was, check_pairs on true and forged folds, and the
sentence Church and Hanks work on their page 24.
TALLY-HEAVY: the worked folds, Misra and Gries's bag of their page 146, the bound of Agarwal and others' Lemma 1 on
every short list however it is cut, a merge that is not the stream, the two groupings that differ, and check_heavy.
TALLY-ASSOCIATION: the worked values of Church and Hanks's pages 24 to 27 with their bytes, digests and ends, the
refusals in their order, every short sequence of marks, every small association and every two of them against the
plain reference, and forged counts and ends.
The extremes of every whole number that goes in are tried, and the exception each gives is written here.
"""
import hashlib
import importlib.util
import itertools
import pathlib
import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.lex import pair_likelihood
from fastwsp.ground.tally import (
    Association,
    HeavyFold,
    PairFold,
    check_association,
    check_enclosure,
    check_heavy,
    check_pairs,
    order,
)

X1 = (b"record 11\ntally-pairs\nreach 1\n1\ntokens 1\n4\ncuts 1\n0\nhead 1\n1\ntoken 1\na\ntail 1\n1\ntoken 1\nb\n"
      b"ones 1\n2\ntoken 1\na\ncount 1\n2\ntoken 1\nb\ncount 1\n2\npairs 1\n2\nfirst 1\na\nsecond 1\nb\ncount 1\n2\n"
      b"first 1\nb\nsecond 1\na\ncount 1\n1\n")
X5 = b"record 11\ntally-pairs\nreach 1\n5\ntokens 1\n0\ncuts 1\n0\nhead 1\n0\ntail 1\n0\nones 1\n0\npairs 1\n0\n"
Y1 = b"record 11\ntally-heavy\ncounters 1\n2\nseen 1\n7\nheld 1\n1\ntoken 1\na\ncount 1\n1\n"
MOST = 2**64 - 1
# What each whole number gives where it is not taken: below 0 is outside the domain, past 32 bits an overflow.
EXTREMES = ((-1, fastwsp.OutsideDomain), (2**32, fastwsp.Overflow), (2**64, fastwsp.Overflow),
            (-2**127, fastwsp.OutsideDomain), (2**127 - 1, fastwsp.Overflow), (1.0, fastwsp.OutsideDomain),
            (True, fastwsp.OutsideDomain), ("1", fastwsp.OutsideDomain))


def pairs_of(reach, marks, budget=2**32 - 1):
    fold = PairFold(reach, budget)
    for mark in marks:
        if mark is None:
            fold.cut()
        else:
            fold.push([mark])
    return fold


def plain(reach, marks):
    """The definition, by two plain loops: tokens, cuts, head, tail, ones, pairs."""
    ones, pairs = {}, {}
    for i, x in enumerate(marks):
        if x is None:
            continue
        ones[x] = ones.get(x, 0) + 1
        for j in range(i + 1, min(len(marks), i + reach + 1)):
            if marks[j] is None:
                break
            pairs[(x, marks[j])] = pairs.get((x, marks[j]), 0) + 1
    stretches, at = [[]], 0
    for mark in marks:
        if mark is None:
            stretches.append([])
        else:
            stretches[-1].append(mark)
    key = lambda t: t.encode()  # noqa: E731
    return (sum(m is not None for m in marks), sum(m is None for m in marks), stretches[0][:reach],
            stretches[-1][-reach:], sorted(ones.items(), key=lambda e: key(e[0])),
            sorted(((x, y, c) for (x, y), c in pairs.items()), key=lambda e: (key(e[0]), key(e[1]))))


def fields(fold):
    return fold.tokens(), fold.cuts(), fold.head(), fold.tail(), fold.ones(), fold.pairs()


def heavy_of(counters, tokens):
    fold = HeavyFold(counters)
    fold.push(list(tokens))
    return fold


def merged(a, b):
    """A fold of a's bytes with b merged in, so neither is changed."""
    out = HeavyFold.read(a.bytes()) if isinstance(a, HeavyFold) else PairFold.read(a.bytes(), a.budget())
    out.merge(b)
    return out


class Pairs(unittest.TestCase):
    def test_the_worked_folds_are_the_ones_written(self):
        x1 = PairFold(1, 9)
        x1.push(["a", "b", "a", "b"])
        self.assertEqual(fields(x1), (4, 0, ["a"], ["b"], [("a", 2), ("b", 2)], [("a", "b", 2), ("b", "a", 1)]))
        self.assertEqual((x1.reach(), x1.budget(), x1.entries(), x1.count("a"), x1.count("c")), (1, 9, 4, 2, 0))
        self.assertEqual((x1.pair("a", "b"), x1.pair("b", "a"), x1.pair("a", "a")), (2, 1, 0))
        self.assertEqual((x1.bytes(), len(x1.bytes())), (X1, 211))
        self.assertIsInstance(x1.bytes(), bytes)
        self.assertEqual(x1.digest(), "481f0d12a747ba301857244f1fb4f25b3efdd4507f3ae0013e3dfc6809d14091")
        self.assertEqual(repr(x1), "PairFold(reach=1, budget=9, tokens=4, cuts=0, entries=4)")
        x2 = PairFold(2, 9)
        x2.push(["a", "b", "a", "b"])
        self.assertEqual(x2.pairs(), [("a", "a", 1), ("a", "b", 2), ("b", "a", 1), ("b", "b", 1)])
        self.assertEqual((x2.head(), x2.tail(), x2.entries(), len(x2.bytes())), (["a", "b"], ["a", "b"], 6, 293))
        self.assertEqual(x2.digest(), "fa0a02116de756d44c4c43fba56804ea93ba28142a721359a933b379f347a198")
        x3 = pairs_of(2, ["a", "b", None, "a", "b"])
        self.assertEqual((x3.pairs(), x3.cuts(), len(x3.bytes())), ([("a", "b", 2)], 1, 200))
        self.assertEqual(x3.digest(), "fe5c64ffa61ae9c51b4cacf8850909492a1fa3323998dc4269d9b36a5e878f94")
        # X4: the halves merged are X2.
        left, right = pairs_of(2, ["a", "b"], 9), pairs_of(2, ["a", "b"], 9)
        left.merge(right)
        self.assertEqual((left.digest(), right.tokens()), (x2.digest(), 2))
        x5 = PairFold(5, 0)
        self.assertEqual((x5.bytes(), len(x5.bytes())), (X5, 89))
        self.assertEqual(x5.digest(), "81eb1ab2b64dc088d09b3a1c5b51fef5cdcbe7198d406e77a8341e4f75469422")
        x6 = PairFold(3, 9)
        x6.push(["x"] * 5)
        self.assertEqual((x6.pair("x", "x"), x6.count("x"), x6.head(), x6.tail()), (9, 5, ["x"] * 3, ["x"] * 3))
        x7 = pairs_of(4, ["a", None, None, "b"])
        self.assertEqual((x7.cuts(), x7.pairs(), x7.head(), x7.tail()), (2, [], ["a"], ["b"]))
        self.assertEqual(x7.digest(), "0094376b8be67490affdb3e03edc0e59d4e38890c5f524b67a76176d3a958a4d")

    def test_a_fold_is_the_definition_and_may_be_cut_anywhere(self):
        for reach in (1, 2, 3):
            for n in range(6):
                for marks in itertools.product(("a", "b", None), repeat=n):
                    marks = list(marks)
                    whole = pairs_of(reach, marks)
                    self.assertEqual(fields(whole), plain(reach, marks), (reach, marks))
                    self.assertTrue(check_pairs(marks, reach, whole))
                    self.assertFalse(check_pairs(marks, reach + 1, whole))
                    self.assertEqual(sum(c for _, c in whole.ones()), whole.tokens())
                    read = PairFold.read(whole.bytes(), whole.budget())
                    self.assertEqual((read.bytes(), read.budget()), (whole.bytes(), whole.budget()))
                    for at in range(n + 1):
                        left = pairs_of(reach, marks[:at])
                        left.merge(pairs_of(reach, marks[at:]))
                        self.assertEqual(left.digest(), whole.digest(), (reach, marks, at))
                    if None not in marks:
                        once = PairFold(reach, 99)
                        once.push(marks)
                        self.assertEqual(once.digest(), whole.digest())
                        self.assertEqual(sum(c for _, _, c in whole.pairs()), sum(min(j, reach) for j in range(n)))

    def test_merging_is_associative_with_an_identity(self):
        for reach in (1, 2):
            for n in range(5):
                for marks in itertools.product(("a", "b", None), repeat=n):
                    marks, whole = list(marks), pairs_of(reach, list(marks))
                    self.assertEqual(merged(PairFold(reach, 99), whole).digest(), whole.digest())
                    self.assertEqual(merged(whole, PairFold(reach, 0)).digest(), whole.digest())
                    for i in range(n + 1):
                        for j in range(i, n + 1):
                            a, b, c = (pairs_of(reach, part) for part in (marks[:i], marks[i:j], marks[j:]))
                            first, second = merged(merged(a, b), c), merged(a, merged(b, c))
                            self.assertEqual((first.digest(), second.digest()), (whole.digest(), whole.digest()))

    def test_bytes_written_elsewhere_go_on_as_the_fold_would(self):
        # The same bytes, read and pushed further, give one digest on every surface.
        fold = PairFold.read(X1, 9)
        fold.push(["a"])
        fold.cut()
        fold.push(["c", "a"])
        own = pairs_of(1, ["a", "b", "a", "b", "a", None, "c", "a"])
        self.assertEqual(fold.digest(), own.digest())
        self.assertEqual(fold.digest(), "9c023077b07bda12e0a59c6a8238ecc9612235b938b0a39931fa669d9e81a00a")

    def test_the_whole_numbers_at_their_extremes(self):
        self.assertEqual((PairFold(1024, 2**32 - 1).reach(), PairFold(1024, 2**32 - 1).budget()), (1024, 2**32 - 1))
        self.assertEqual(PairFold(1, 0).budget(), 0)
        for reach in (0, 1025, 2**32 - 1):
            with self.assertRaises(fastwsp.OutsideDomain) as refused:
                PairFold(reach, 1)
            self.assertIn("the pair tally", str(refused.exception))
        fold = PairFold.read(X1, 9)
        for value, refusal in EXTREMES:
            for call in (lambda v: PairFold(v, 1), lambda v: PairFold(1, v), lambda v: PairFold.read(X1, v),
                         lambda v: check_pairs(["a"], v, fold), HeavyFold):
                with self.subTest(value=value), self.assertRaises(refusal):
                    call(value)
        self.assertFalse(check_pairs(["a", "b", "a", "b"], 0, fold))
        self.assertFalse(check_pairs(["a", "b", "a", "b"], 2**32 - 1, fold))

    def test_a_refused_call_leaves_the_fold_as_it_was(self):
        fold = PairFold(1, 3)
        fold.push(["a", "b"])
        before = (fold.digest(), fold.entries())
        with self.assertRaises(fastwsp.BudgetSpent) as spent:
            fold.push(["c"])
        self.assertEqual(spent.exception.budget, 3)
        fold.push([])
        long = "x" * 65_536
        with self.assertRaises(fastwsp.OutsideDomain) as outside:
            fold.push(["a", long])
        self.assertEqual(outside.exception.operation, "the pair tally")
        with self.assertRaises(fastwsp.OutsideDomain):
            fold.merge(PairFold(2, 3))
        with self.assertRaises(fastwsp.BudgetSpent):
            fold.merge(pairs_of(1, ["c"]))
        self.assertEqual((fold.digest(), fold.entries()), before)
        taken = PairFold(1, 1)
        taken.push([long[1:]])
        self.assertEqual(taken.count(long[1:]), 1)
        with self.assertRaises(fastwsp.BudgetSpent):
            PairFold(1, 0).push(["a"])
        with self.assertRaises(fastwsp.BudgetSpent):
            PairFold.read(X1, 3)
        # The cuts at their largest read, and one more is refused.
        most = PairFold.read(X5.replace(b"cuts 1\n0\n", b"cuts 20\n%d\n" % MOST), 0)
        self.assertEqual(most.cuts(), MOST)
        with self.assertRaises(fastwsp.Overflow) as over:
            most.cut()
        self.assertEqual(over.exception.operation, "the pair tally")
        with self.assertRaises(fastwsp.Overflow):
            most.merge(most)
        self.assertEqual(most.cuts(), MOST)
        for bad in (b"", b"not fields", Y1, X1[:-1], X1 + b"extra 1\nx\n", X1.replace(b"reach 1\n1\n", b"reach 2\n01\n"),
                    X1.replace(b"tokens 1\n4\n", b"tokens 1\n5\n"), X1.replace(b"token 1\na\ntail", b"token 1\nc\ntail")):
            with self.subTest(bad=bad), self.assertRaises(fastwsp.OutsideDomain):
                PairFold.read(bad, 9)
        for wrong in (None, "abc", 3, [1], ["a", None]):
            with self.subTest(wrong=wrong), self.assertRaises(TypeError):
                PairFold(1, 9).push(wrong)

    def test_check_pairs_accepts_the_fold_of_the_marks_and_no_other(self):
        marks = ["a", "b", "a", "b"]
        self.assertTrue(check_pairs(marks, 1, PairFold.read(X1, 4)))
        self.assertTrue(check_pairs([], 5, PairFold(5, 0)))
        self.assertTrue(check_pairs(["a", None, "b"], 2, pairs_of(2, ["a", None, "b"])))
        self.assertFalse(check_pairs(marks, 2, PairFold.read(X1, 9)))
        self.assertFalse(check_pairs(marks[:3], 1, PairFold.read(X1, 9)))
        self.assertFalse(check_pairs(["a", "b", None, "a", "b"], 1, PairFold.read(X1, 9)))
        for old, new in ((b"cuts 1\n0\n", b"cuts 1\n1\n"), (b"head 1\n1\ntoken 1\na\n", b"head 1\n1\ntoken 1\nb\n"),
                         (b"second 1\nb\ncount 1\n2\n", b"second 1\nb\ncount 1\n3\n"),
                         (b"pairs 1\n2\n", b"pairs 1\n3\nfirst 1\na\nsecond 1\na\ncount 1\n1\n"),
                         (b"pairs 1\n2\nfirst 1\na\nsecond 1\nb\ncount 1\n2\n", b"pairs 1\n1\n")):
            self.assertEqual(X1.count(old), 1)
            try:
                forged = PairFold.read(X1.replace(old, new), 9)
            except fastwsp.OutsideDomain:
                continue
            self.assertFalse(check_pairs(marks, 1, forged), old)


class Heavy(unittest.TestCase):
    def test_the_worked_folds_are_the_ones_written(self):
        y1 = heavy_of(2, "abacabd")
        self.assertEqual((y1.items(), y1.counters(), y1.seen(), y1.kept(), y1.slack()), ([("a", 1)], 2, 7, 1, 2))
        self.assertEqual((y1.floor("a"), y1.ceiling("a"), y1.floor("b"), y1.ceiling("b")), (1, 3, 0, 2))
        self.assertEqual(y1.bytes(), Y1)
        self.assertEqual(y1.digest(), "58a90625ac683c1e79a4740f75ec6d17b42b5e97be9f40c48cc21b65a296ce4f")
        self.assertEqual(repr(y1), "HeavyFold(counters=2, seen=7, kept=1)")
        # Misra and Gries's bag {1,1,2,3,3} (page 146): its 2-reduced bags are {3}, {2} and {1}.
        bag = ["1", "1", "2", "3", "3"]
        y2 = heavy_of(1, bag)
        self.assertEqual((y2.items(), y2.seen(), y2.slack()), ([("3", 1)], 5, 2))
        orders = set(itertools.permutations(bag))
        self.assertEqual(len(orders), 30)
        self.assertEqual({tuple(heavy_of(1, order).items()) for order in orders},
                         {(("1", 1),), (("2", 1),), (("3", 1),)})
        # A merge that is not the stream; both keep the bound.
        left, right = heavy_of(2, "aab"), heavy_of(2, "cccd")
        self.assertEqual((left.items(), right.items()), ([("a", 2), ("b", 1)], [("c", 3), ("d", 1)]))
        left.merge(right)
        self.assertEqual((left.items(), left.seen(), left.kept(), left.slack()), ([("c", 2), ("a", 1)], 7, 3, 1))
        self.assertEqual(left.digest(), "0cac948dad6c755654301ff1fc5d2b936bed0d1fb5d35caec752c34afaed1f8a")
        stream = heavy_of(2, "aabcccd")
        self.assertEqual((stream.items(), stream.slack()), ([("c", 1)], 2))
        self.assertTrue(check_heavy(list("aabcccd"), left) and check_heavy(list("aabcccd"), stream))
        self.assertEqual(((stream.seen() - stream.kept()) % 3, (left.seen() - left.kept()) % 3), (0, 1))
        self.assertEqual((heavy_of(1, "x" * 9).items(), heavy_of(1, "x" * 9).slack()), ([("x", 9)], 0))
        self.assertEqual((heavy_of(1, "abcdef").items(), heavy_of(1, "abcdef").slack()), ([], 3))
        y6 = heavy_of(2, "abcabcabca")
        self.assertEqual((y6.items(), y6.seen(), y6.slack(), y6.ceiling("a")), ([("a", 1)], 10, 3, 4))
        # Three folds merged in two groupings hold different tokens: merging is not associative.
        a, b, c = heavy_of(1, "a"), heavy_of(1, "b"), heavy_of(1, "c")
        first, second = merged(merged(a, b), c), merged(a, merged(b, c))
        self.assertEqual((first.items(), second.items()), ([("c", 1)], [("a", 1)]))
        for fold in (first, second):
            self.assertEqual((fold.seen(), fold.slack(), check_heavy(["a", "b", "c"], fold)), (3, 1, True))

    def test_the_bound_holds_however_the_tokens_are_cut(self):
        for k in (1, 2, 3):
            for n in range(7):
                for tokens in itertools.product("abc", repeat=n):
                    tokens, whole = list(tokens), heavy_of(k, tokens)
                    self.assertTrue(check_heavy(tokens, whole))
                    self.assertEqual((whole.seen() - whole.kept()) % (k + 1), 0)
                    self.assertLessEqual(len(whole.items()), k)
                    for name in "abc":
                        true = tokens.count(name)
                        self.assertLessEqual(whole.floor(name), true)
                        self.assertLessEqual(true, whole.ceiling(name))
                        self.assertEqual(whole.ceiling(name), whole.floor(name) + whole.slack())
                        self.assertTrue(true * (k + 1) <= n or whole.floor(name) >= 1)
                    one = HeavyFold(k)
                    for token in tokens:
                        one.push([token])
                    self.assertEqual(one.digest(), whole.digest())
                    self.assertEqual(HeavyFold.read(whole.bytes()).bytes(), whole.bytes())
                    for at in range(n + 1):
                        left, right = heavy_of(k, tokens[:at]), heavy_of(k, tokens[at:])
                        ab, ba = merged(left, right), merged(right, left)
                        self.assertEqual(ab.digest(), ba.digest())
                        self.assertTrue(check_heavy(tokens, ab), (k, tokens, at))
                    self.assertEqual(merged(HeavyFold(k), whole).digest(), whole.digest())
                    self.assertEqual(merged(whole, HeavyFold(k)).digest(), whole.digest())

    def test_the_whole_numbers_at_their_extremes_and_every_refusal(self):
        self.assertEqual(HeavyFold(1_048_576).counters(), 1_048_576)
        for counters in (0, 1_048_577, 2**32 - 1):
            with self.assertRaises(fastwsp.OutsideDomain) as refused:
                HeavyFold(counters)
            self.assertEqual(refused.exception.operation, "the heavy tally")
        empty = HeavyFold(3)
        self.assertEqual(empty.bytes(), b"record 11\ntally-heavy\ncounters 1\n3\nseen 1\n0\nheld 1\n0\n")
        self.assertEqual(empty.digest(), "36a50ab697f5453360c1fd5ce9b425ad2bf31908a2df6bbe85a0f363b95e6ec6")
        most = HeavyFold.read(b"record 11\ntally-heavy\ncounters 1\n3\nseen 20\n%d\nheld 1\n0\n" % MOST)
        before = most.digest()
        with self.assertRaises(fastwsp.Overflow) as over:
            most.push(["a"])
        self.assertEqual(over.exception.operation, "the heavy tally")
        with self.assertRaises(fastwsp.Overflow):
            most.merge(heavy_of(3, "a"))
        self.assertEqual((most.digest(), most.seen(), most.slack()), (before, MOST, MOST // 4))
        fold = heavy_of(2, "a")
        fold.push(["y" * 65_535])
        before = fold.digest()
        with self.assertRaises(fastwsp.OutsideDomain):
            fold.push(["b", "x" * 65_536])
        with self.assertRaises(fastwsp.OutsideDomain):
            fold.merge(heavy_of(3, "a"))
        self.assertEqual(fold.digest(), before)
        for bad in (b"", b"not fields", X1, Y1[:-1], Y1 + b"extra 1\nx\n", Y1.replace(b"counters 1\n2\n", b"counters 1\n0\n"),
                    Y1.replace(b"held 1\n1\n", b"held 1\n2\n"), Y1.replace(b"count 1\n1\n", b"count 1\n0\n"),
                    Y1.replace(b"count 1\n1\n", b"count 1\n8\n"), Y1.replace(b"seen 1\n7\n", b"seen 2\n07\n")):
            with self.subTest(bad=bad), self.assertRaises(fastwsp.OutsideDomain):
                HeavyFold.read(bad)

    def test_check_heavy_accepts_a_fold_within_its_bound_and_no_other(self):
        tokens = list("abacabd")
        self.assertTrue(check_heavy(tokens, HeavyFold.read(Y1)))
        self.assertTrue(check_heavy([], HeavyFold(1)))
        self.assertFalse(check_heavy(tokens[:6], HeavyFold.read(Y1)))
        for old, new in ((b"count 1\n1\n", b"count 1\n4\n"), (b"seen 1\n7\n", b"seen 1\n8\n"),
                         (b"token 1\na\n", b"token 1\ne\n"), (b"counters 1\n2\n", b"counters 1\n6\n"),
                         (b"token 1\na\n", b"token 1\nc\n")):
            self.assertEqual(Y1.count(old), 1)
            self.assertFalse(check_heavy(tokens, HeavyFold.read(Y1.replace(old, new))), old)


if __name__ == "__main__":
    unittest.main()


# The built package held to a plain reference written apart from it (tests/reference/tally.py), on every short
# input; and folds forged through their bytes, each refused by read or by the check, beside true ones that pass.

_SPEC = importlib.util.spec_from_file_location("tally_reference", pathlib.Path(__file__).parent / "reference" / "tally.py")
reference = importlib.util.module_from_spec(_SPEC)
_SPEC.loader.exec_module(reference)
BUDGET = 2**32 - 1
MARKS = ("a", "b", None)


def built(reach, marks, budget=BUDGET):
    """The fold of the marks, each run of tokens pushed in one call."""
    fold = PairFold(reach, budget)
    for call in reference.stretches(marks):
        if call is None:
            fold.cut()
        else:
            fold.push(call)
    return fold


def stream(counters, tokens):
    fold = HeavyFold(counters)
    fold.push(list(tokens))
    return fold


def sha(data):
    return hashlib.sha256(data).hexdigest()


class ReferencePairs(unittest.TestCase):
    def test_the_reference_gives_the_worked_bytes(self):
        tokens = ["a", "b", "a", "b"]
        self.assertEqual(reference.pairs_bytes(reference.pairs_of(tokens, 1)), X1)
        self.assertEqual(len(X1), 211)
        self.assertEqual(sha(X1), "481f0d12a747ba301857244f1fb4f25b3efdd4507f3ae0013e3dfc6809d14091")
        two = reference.pairs_bytes(reference.pairs_of(tokens, 2))
        self.assertEqual((len(two), sha(two)), (293, "fa0a02116de756d44c4c43fba56804ea93ba28142a721359a933b379f347a198"))
        cut = reference.pairs_bytes(reference.pairs_of(["a", "b", None, "a", "b"], 2))
        self.assertEqual((len(cut), sha(cut)), (200, "fe5c64ffa61ae9c51b4cacf8850909492a1fa3323998dc4269d9b36a5e878f94"))
        self.assertEqual(reference.pairs_bytes(reference.pairs_of([], 5)), X5)
        self.assertEqual(reference.pairs_of(["x"] * 5, 3).pairs, {("x", "x"): 9})
        twice = reference.pairs_bytes(reference.pairs_of(["a", None, None, "b"], 4))
        self.assertEqual(sha(twice), "0094376b8be67490affdb3e03edc0e59d4e38890c5f524b67a76176d3a958a4d")

    def test_every_short_run_of_marks_is_the_reference_to_the_byte(self):
        """Every run of marks over two tokens and a cut up to length 7, at reaches 1 to 4: 13,120 folds."""
        count = 0
        for reach in (1, 2, 3, 4):
            for marks in reference.sequences(MARKS, 7):
                want = reference.pairs_of(marks, reach)
                fold = built(reach, marks)
                data = fold.bytes()
                self.assertEqual(data, reference.pairs_bytes(want), (reach, marks))
                self.assertEqual(fold.digest(), sha(data))
                self.assertEqual((fold.reach(), fold.tokens(), fold.cuts(), fold.head(), fold.tail()),
                                 (reach, want.tokens, want.cuts, want.head, want.tail), (reach, marks))
                self.assertEqual(fold.entries(), want.entries())
                self.assertEqual(fold.ones(), sorted(want.ones.items()))
                self.assertEqual(fold.pairs(), sorted((x, y, c) for (x, y), c in want.pairs.items()))
                for x in ("a", "b", "c", ""):
                    self.assertEqual(fold.count(x), want.ones.get(x, 0))
                    for y in ("a", "b", "c", ""):
                        self.assertEqual(fold.pair(x, y), want.pairs.get((x, y), 0))
                self.assertEqual(PairFold.read(data, BUDGET), fold)
                self.assertTrue(PairFold.read(data, BUDGET) == fold and not PairFold.read(data, BUDGET) != fold)
                self.assertNotEqual(PairFold.read(data, BUDGET - 1), fold)
                self.assertNotEqual(fold, data)
                self.assertEqual(PairFold.read(data, want.entries()).bytes(), data)
                if want.entries():
                    with self.assertRaises(fastwsp.BudgetSpent):
                        PairFold.read(data, want.entries() - 1)
                self.assertEqual(sum(c for _, c in fold.ones()), fold.tokens())
                if not want.cuts:
                    self.assertEqual(sum(c for _, _, c in fold.pairs()), sum(min(j, reach) for j in range(want.tokens)))
                self.assertTrue(check_pairs(list(marks), reach, fold), (reach, marks))
                self.assertEqual(pairs_of(reach, marks).bytes(), data)
                count += 1
        self.assertEqual(count, 13120)

    def test_every_cut_of_the_marks_merges_to_the_whole(self):
        """Every two-way cut of those runs (98,416), and every three-way cut up to length 5 (26,608)."""
        two = three = 0
        for reach in (1, 2, 3, 4):
            plain = {marks: reference.pairs_of(marks, reach) for marks in reference.sequences(MARKS, 7)}
            folds = {marks: built(reach, marks) for marks in plain}
            data = {marks: fold.bytes() for marks, fold in folds.items()}
            for marks, whole in data.items():
                for at in range(len(marks) + 1):
                    left = PairFold.read(data[marks[:at]], BUDGET)
                    left.merge(folds[marks[at:]])
                    self.assertEqual(left.bytes(), whole, (reach, marks, at))
                    self.assertTrue(reference.pairs_merge(plain[marks[:at]], plain[marks[at:]]).same(plain[marks]))
                    two += 1
                    if len(marks) > 5:
                        continue
                    for to in range(at, len(marks) + 1):
                        first = PairFold.read(data[marks[:at]], BUDGET)
                        first.merge(folds[marks[at:to]])
                        first.merge(folds[marks[to:]])
                        second = PairFold.read(data[marks[at:to]], BUDGET)
                        second.merge(folds[marks[to:]])
                        other = PairFold.read(data[marks[:at]], BUDGET)
                        other.merge(second)
                        self.assertEqual((first.bytes(), other.bytes()), (whole, whole), (reach, marks, at, to))
                        three += 1
        self.assertEqual((two, three), (98416, 26608))

    def test_the_budget_is_the_number_of_entries_and_a_refused_call_changes_nothing(self):
        """Every run up to length 5 pushed whole into a fold one entry short of what it needs, then at it."""
        for reach in (1, 2, 3):
            for marks in reference.sequences(("a", "b", "c"), 5):
                if not marks:
                    continue
                need = reference.pairs_of(marks, reach).entries()
                for start in range(len(marks)):
                    held = reference.pairs_of(marks[:start], reach).entries()
                    if held == need:
                        continue
                    fold = PairFold(reach, need - 1)
                    fold.push(list(marks[:start]))
                    before = fold.bytes()
                    with self.assertRaises(fastwsp.BudgetSpent) as caught:
                        fold.push(list(marks[start:]))
                    self.assertEqual(caught.exception.budget, need - 1)
                    # The message is the variant's, which speaks of evaluations; the number is the budget of entries.
                    self.assertEqual(str(caught.exception), f"the budget of {need - 1} evaluations is spent")
                    self.assertEqual(fold.bytes(), before)
                    other = PairFold(reach, BUDGET)
                    other.push(list(marks[start:]))
                    with self.assertRaises(fastwsp.BudgetSpent):
                        fold.merge(other)
                    self.assertEqual(fold.bytes(), before)
                    exact = PairFold(reach, need)
                    exact.push(list(marks[:start]))
                    exact.merge(other)
                    self.assertEqual(exact.bytes(), reference.pairs_bytes(reference.pairs_of(marks, reach)))


# Church & Hanks (1990), p. 24: the sentence they work at their window of five words, where f(prohibited) = 1 and
# f(prohibited, from) = 2. Their window is a word and the four after it: a reach of 4.
SENTENCE = "Library workers were prohibited from saving books from this heap of ruins".split()
SENTENCE_DIGEST = "87f01141ca048be68256c9140b35fbb40691202aa0c4ad1120a8a3c14c041f66"


class Source(unittest.TestCase):
    def test_the_reference_counts_the_sentence_as_church_and_hanks_print_it(self):
        """The reference alone, before the library is asked."""
        plain = reference.pairs_of(SENTENCE, 4)
        self.assertEqual((plain.tokens, plain.cuts, plain.ones["prohibited"], plain.ones["from"]), (12, 0, 1, 2))
        self.assertEqual(plain.pairs[("prohibited", "from")], 2)
        self.assertNotIn(("from", "prohibited"), plain.pairs)
        self.assertEqual((len(plain.ones), len(plain.pairs), plain.entries()), (11, 36, 47))
        # The second "from" stands four places after "prohibited": one place fewer and the pair is counted once.
        self.assertEqual([i for i, token in enumerate(SENTENCE) if token in ("prohibited", "from")], [3, 4, 7])
        self.assertEqual(reference.pairs_of(SENTENCE, 3).pairs[("prohibited", "from")], 1)
        data = reference.pairs_bytes(plain)
        self.assertEqual((len(data), sha(data)), (1895, SENTENCE_DIGEST))

    def test_the_sentence_church_and_hanks_work_is_counted_as_they_print_it(self):
        fold = PairFold(4, 47)
        fold.push(SENTENCE)
        self.assertEqual((fold.count("prohibited"), fold.count("from")), (1, 2))
        self.assertEqual((fold.pair("prohibited", "from"), fold.pair("from", "prohibited")), (2, 0))
        self.assertEqual((fold.tokens(), fold.cuts(), fold.entries()), (12, 0, 47))
        self.assertEqual(fold.bytes(), reference.pairs_bytes(reference.pairs_of(SENTENCE, 4)))
        self.assertEqual((len(fold.bytes()), fold.digest()), (1895, SENTENCE_DIGEST))
        self.assertTrue(check_pairs(SENTENCE, 4, fold))
        self.assertFalse(check_pairs(SENTENCE, 3, fold))
        # One entry short and the sentence is refused whole.
        short = PairFold(4, 46)
        with self.assertRaises(fastwsp.BudgetSpent) as caught:
            short.push(SENTENCE)
        self.assertEqual((caught.exception.budget, short.tokens()), (46, 0))
        self.assertEqual(built(3, SENTENCE).pair("prohibited", "from"), 1)
        # They divide by w − 1 for the pair counts to sum to the size of the text, each word opening w − 1 pairs.
        # Counted exactly, n tokens with no cut hold r·n − r(r + 1)/2 pairs at reach r.
        for reach in range(1, 8):
            at_reach = built(reach, SENTENCE)
            self.assertEqual(at_reach.bytes(), reference.pairs_bytes(reference.pairs_of(SENTENCE, reach)))
            self.assertEqual(sum(count for _, _, count in at_reach.pairs()), reach * 12 - reach * (reach + 1) // 2)
        # Cut anywhere and merged, it is the fold of the whole.
        for at in range(len(SENTENCE) + 1):
            left, right = PairFold(4, 47), PairFold(4, 47)
            left.push(SENTENCE[:at])
            right.push(SENTENCE[at:])
            left.merge(right)
            self.assertEqual(left.digest(), SENTENCE_DIGEST)


class ReferenceItself(unittest.TestCase):
    def test_a_fold_merged_with_itself_is_the_fold_of_the_input_twice(self):
        for reach in (1, 2, 3):
            for marks in reference.sequences(MARKS, 4):
                fold = built(reach, marks)
                fold.merge(fold)
                self.assertEqual(fold.bytes(), reference.pairs_bytes(reference.pairs_of(marks + marks, reach)))
                self.assertEqual(fold, fold)
        for counters in (1, 2, 3):
            for tokens in reference.sequences("abc", 4):
                fold = stream(counters, tokens)
                fold.merge(fold)
                plain = reference.heavy_of(tokens, counters)
                self.assertEqual(fold.bytes(), reference.heavy_bytes(reference.heavy_merge(plain, plain)))
                self.assertTrue(check_heavy(list(tokens + tokens), fold))


class ReferenceHeavy(unittest.TestCase):
    def test_the_reference_gives_the_worked_bytes(self):
        self.assertEqual(reference.heavy_bytes(reference.heavy_of("abacabd", 2)), Y1)
        self.assertEqual(sha(Y1), "58a90625ac683c1e79a4740f75ec6d17b42b5e97be9f40c48cc21b65a296ce4f")
        merged = reference.heavy_merge(reference.heavy_of("aab", 2), reference.heavy_of("cccd", 2))
        self.assertEqual((merged.held, merged.seen, merged.kept(), merged.slack()), ({"a": 1, "c": 2}, 7, 3, 1))
        self.assertEqual(sha(reference.heavy_bytes(merged)), "0cac948dad6c755654301ff1fc5d2b936bed0d1fb5d35caec752c34afaed1f8a")
        self.assertEqual(reference.heavy_of("aabcccd", 2).held, {"c": 1})
        self.assertEqual(sha(reference.heavy_bytes(reference.Heavy(3))), "36a50ab697f5453360c1fd5ce9b425ad2bf31908a2df6bbe85a0f363b95e6ec6")
        bags = {tuple(reference.heavy_of(order, 1).held.items()) for order in set(itertools.permutations("11233"))}
        self.assertEqual(bags, {(("1", 1),), (("2", 1),), (("3", 1),)})

    def test_every_short_stream_and_every_cut_of_it_is_the_reference_to_the_byte(self):
        """Every stream up to length 8 over 3 tokens and 6 over 4, under 1, 2 and 3 counters: 360,186 cuts."""
        cuts = differ = 0
        for letters, longest in (("abc", 8), ("abcd", 6)):
            for counters in (1, 2, 3):
                plain = {s: reference.heavy_of(s, counters) for s in reference.sequences(letters, longest)}
                folds, data = {}, {}
                for s, want in plain.items():
                    fold = stream(counters, s)
                    data[s] = fold.bytes()
                    self.assertEqual(data[s], reference.heavy_bytes(want), (counters, s))
                    self.assertEqual((fold.counters(), fold.seen(), fold.kept(), fold.slack(), fold.items()),
                                     (counters, want.seen, want.kept(), want.slack(), want.items()))
                    self.assertEqual((fold.seen() - fold.kept()) % (counters + 1), 0)
                    self.assertTrue(HeavyFold.read(data[s]) == fold and not HeavyFold.read(data[s]) != fold)
                    self.assertNotEqual(fold, data[s])
                    self.assertLessEqual(len(fold.items()), counters)
                    for x in letters + "z":
                        floor = want.held.get(x, 0)
                        self.assertEqual((fold.floor(x), fold.ceiling(x)), (floor, floor + want.slack()))
                        self.assertTrue(floor <= s.count(x) <= floor + want.slack())
                        if s.count(x) * (counters + 1) > len(s):
                            self.assertGreater(fold.floor(x), 0)
                    folds[s] = fold
                for s in plain:
                    tokens = list(s)
                    for at in range(len(s) + 1):
                        want = reference.heavy_merge(plain[s[:at]], plain[s[at:]])
                        got = HeavyFold.read(data[s[:at]])
                        got.merge(folds[s[at:]])
                        merged = got.bytes()
                        self.assertEqual(merged, reference.heavy_bytes(want), (counters, s, at))
                        back = HeavyFold.read(data[s[at:]])
                        back.merge(folds[s[:at]])
                        self.assertEqual(back.bytes(), merged, (counters, s, at))
                        self.assertTrue(reference.heavy_holds(tokens, want), (counters, s, at))
                        self.assertTrue(check_heavy(tokens, got), (counters, s, at))
                        cuts += 1
                        differ += merged != data[s]
        self.assertEqual(cuts, 360186)
        self.assertGreater(differ, 0)

    def test_three_folds_merged_in_either_grouping_are_the_reference_and_within_the_bound(self):
        """Every three-way cut of every stream up to length 6 over 3 tokens: the groupings may differ, both hold."""
        triples = differ = 0
        for counters in (1, 2, 3):
            plain = {s: reference.heavy_of(s, counters) for s in reference.sequences("abc", 6)}
            folds = {s: stream(counters, s) for s in plain}
            data = {s: fold.bytes() for s, fold in folds.items()}
            for s in plain:
                tokens = list(s)
                for at in range(len(s) + 1):
                    for to in range(at, len(s) + 1):
                        a, b, c = s[:at], s[at:to], s[to:]
                        first = HeavyFold.read(data[a])
                        first.merge(folds[b])
                        first.merge(folds[c])
                        inner = HeavyFold.read(data[b])
                        inner.merge(folds[c])
                        second = HeavyFold.read(data[a])
                        second.merge(inner)
                        want_first = reference.heavy_merge(reference.heavy_merge(plain[a], plain[b]), plain[c])
                        want_second = reference.heavy_merge(plain[a], reference.heavy_merge(plain[b], plain[c]))
                        self.assertEqual(first.bytes(), reference.heavy_bytes(want_first), (counters, s, at, to))
                        self.assertEqual(second.bytes(), reference.heavy_bytes(want_second), (counters, s, at, to))
                        self.assertTrue(check_heavy(tokens, first) and check_heavy(tokens, second), (counters, s, at, to))
                        triples += 1
                        differ += first.bytes() != second.bytes()
        self.assertEqual(triples, 81192)
        self.assertGreater(differ, 0)


class Forged(unittest.TestCase):
    """A fold changed through its bytes is refused by read or by the check; a true one built another way passes."""

    def pairs_refused(self, forged, marks, reach):
        try:
            fold = PairFold.read(reference.pairs_bytes(forged), BUDGET)
        except fastwsp.OutsideDomain:
            return "read"
        self.assertFalse(check_pairs(list(marks), reach, fold), (marks, reach, vars(forged)))
        return "check"

    def test_every_one_step_change_of_a_pair_fold_is_refused(self):
        seen = set()
        for reach in (1, 2, 3):
            for marks in reference.sequences(MARKS, 5):
                true = reference.pairs_of(marks, reach)
                control = PairFold.read(reference.pairs_bytes(true), BUDGET)
                self.assertTrue(check_pairs(list(marks), reach, control))
                forgeries = []
                for step in (-1, 1):
                    if 1 <= reach + step:
                        forgeries.append(("reach", dict(reach=reach + step)))
                    if true.tokens + step >= 0:
                        forgeries.append(("tokens", dict(tokens=true.tokens + step)))
                    if true.cuts + step >= 0:
                        forgeries.append(("cuts", dict(cuts=true.cuts + step)))
                    for token, count in true.ones.items():
                        forgeries.append(("a count", dict(ones={**true.ones, token: count + step})))
                    for key, count in true.pairs.items():
                        forgeries.append(("a pair count", dict(pairs={**true.pairs, key: count + step})))
                for at in range(len(true.head)):
                    for other in ("a", "b", "z"):
                        if other != true.head[at]:
                            forgeries.append(("a head token", dict(head=true.head[:at] + [other] + true.head[at + 1:])))
                for at in range(len(true.tail)):
                    for other in ("a", "b", "z"):
                        if other != true.tail[at]:
                            forgeries.append(("a tail token", dict(tail=true.tail[:at] + [other] + true.tail[at + 1:])))
                forgeries.append(("a longer head", dict(head=true.head + ["a"])))
                forgeries.append(("a longer tail", dict(tail=true.tail + ["a"])))
                if true.head:
                    forgeries.append(("a shorter head", dict(head=true.head[:-1])))
                if true.tail:
                    forgeries.append(("a shorter tail", dict(tail=true.tail[1:])))
                for x in ("a", "b", "z"):
                    for y in ("a", "b", "z"):
                        if (x, y) not in true.pairs:
                            forgeries.append(("a pair added", dict(pairs={**true.pairs, (x, y): 1})))
                for key in true.pairs:
                    forgeries.append(("a pair dropped", dict(pairs={k: c for k, c in true.pairs.items() if k != key})))
                for token in true.ones:
                    forgeries.append(("a token dropped", dict(ones={t: c for t, c in true.ones.items() if t != token})))
                forgeries.append(("a token added", dict(ones={**true.ones, "z": 1})))
                for name, change in forgeries:
                    forged = true.copy()
                    for key, value in change.items():
                        setattr(forged, key, value)
                    seen.add((name, self.pairs_refused(forged, marks, reach)))
                    if name == "reach":
                        try:
                            fold = PairFold.read(reference.pairs_bytes(forged), BUDGET)
                        except fastwsp.OutsideDomain:
                            continue
                        self.assertEqual(check_pairs(list(marks), forged.reach, fold),
                                         reference.pairs_of(marks, forged.reach).same(forged))
        self.assertEqual({name for name, _ in seen},
                         {"reach", "tokens", "cuts", "a count", "a pair count", "a head token", "a tail token",
                          "a longer head", "a longer tail", "a shorter head", "a shorter tail", "a pair added",
                          "a pair dropped", "a token dropped", "a token added"})
        self.assertIn(("a pair count", "check"), seen)
        # read is a check of form: a head or a tail of the right length naming counted tokens reads, and only
        # the check against the marks refuses it.
        self.assertIn(("a head token", "check"), seen)
        self.assertIn(("a tail token", "check"), seen)
        self.assertIn(("a pair added", "check"), seen)

    def test_check_pairs_is_true_exactly_when_the_fold_is_the_count_of_the_marks(self):
        """Every fold of a run up to length 4 against every such run, at the reach claimed and at another."""
        runs = list(reference.sequences(MARKS, 4))
        for reach in (1, 2):
            folds = [(built(reach, marks), reference.pairs_of(marks, reach)) for marks in runs]
            for claimed in (1, 2):
                wanted = [reference.pairs_of(marks, claimed) for marks in runs]
                for fold, plain in folds:
                    for marks, want in zip(runs, wanted):
                        self.assertEqual(check_pairs(list(marks), claimed, fold), claimed == reach and want.same(plain),
                                         (reach, claimed, marks))

    def test_a_pair_fold_cut_another_way_passes(self):
        marks = ["a", "b", None, "b", "b", "a", None, None, "a", "b", "a"]
        for reach in (1, 2, 3, 1024):
            whole = built(reach, marks)
            for at in range(len(marks) + 1):
                left = built(reach, marks[:at])
                left.merge(built(reach, marks[at:]))
                self.assertEqual(left.digest(), whole.digest())
                self.assertTrue(check_pairs(marks, reach, left))
                self.assertFalse(check_pairs(marks + ["a"], reach, left))
                self.assertFalse(check_pairs(marks + [None], reach, left))

    def test_every_one_step_change_of_a_heavy_fold_is_judged_as_the_reference_judges_it(self):
        """A forged summary reads or is refused; one that reads is accepted exactly when it is within the bound."""
        refused = accepted = denied = 0
        for counters in (1, 2, 3):
            for s in reference.sequences("abc", 6):
                true = reference.heavy_of(s, counters)
                tokens = list(s)
                self.assertTrue(check_heavy(tokens, HeavyFold.read(reference.heavy_bytes(true))))
                forgeries = []
                for step in (-1, 1):
                    forgeries.append(dict(counters=counters + step))
                    forgeries.append(dict(seen=true.seen + step))
                    for token, count in true.held.items():
                        forgeries.append(dict(held={**true.held, token: count + step}))
                        forgeries.append(dict(held={**true.held, token: count + step * (true.slack() + 1)}))
                for token, count in true.held.items():
                    forgeries.append(dict(held={**{t: c for t, c in true.held.items() if t != token}, "z": count}))
                    forgeries.append(dict(held={t: c for t, c in true.held.items() if t != token}))
                for token in "abcz":
                    if token not in true.held:
                        forgeries.append(dict(held={**true.held, token: 1}))
                for change in forgeries:
                    forged = true.copy()
                    for key, value in change.items():
                        setattr(forged, key, value)
                    if forged.counters < 0 or forged.seen < 0 or any(c < 0 for c in forged.held.values()):
                        continue
                    try:
                        fold = HeavyFold.read(reference.heavy_bytes(forged))
                    except fastwsp.OutsideDomain:
                        refused += 1
                        formed = (1 <= forged.counters and len(forged.held) <= forged.counters
                                  and all(c >= 1 for c in forged.held.values()) and forged.kept() <= forged.seen)
                        self.assertFalse(formed, (counters, s, change))
                        continue
                    holds = reference.heavy_holds(tokens, forged)
                    self.assertEqual(check_heavy(tokens, fold), holds, (counters, s, change))
                    accepted += holds
                    denied += not holds
        self.assertTrue(refused and accepted and denied, (refused, accepted, denied))

    def test_the_named_forgeries_of_a_heavy_fold_are_each_refused(self):
        tokens = list("abacabd")
        true = reference.heavy_of(tokens, 2)
        self.assertEqual((true.held, true.seen, true.slack()), ({"a": 1}, 7, 2))
        for change in (dict(counters=3), dict(seen=8), dict(seen=6), dict(held={"a": 4}), dict(held={"z": 1}),
                       dict(held={"a": 1, "z": 1}), dict(held={"b": 3}), dict(held={"a": 1, "b": 1, "c": 1}),
                       dict(held={"a": 0}), dict(held={"a": 8}), dict(counters=0)):
            forged = true.copy()
            for key, value in change.items():
                setattr(forged, key, value)
            try:
                fold = HeavyFold.read(reference.heavy_bytes(forged))
            except fastwsp.OutsideDomain:
                continue
            self.assertFalse(check_heavy(tokens, fold), change)
        down = reference.heavy_of("aaaab", 1)
        self.assertEqual((down.held, down.slack()), ({"a": 3}, 1))
        down.held = {"a": 2}
        self.assertFalse(check_heavy(list("aaaab"), HeavyFold.read(reference.heavy_bytes(down))))
        # The controls: the stream of the seven tokens and the merge of its two parts differ, and both pass.
        streamed, left = stream(2, "aabcccd"), stream(2, "aab")
        left.merge(stream(2, "cccd"))
        self.assertNotEqual(streamed.digest(), left.digest())
        self.assertTrue(check_heavy(list("aabcccd"), streamed) and check_heavy(list("aabcccd"), left))

    def test_check_heavy_is_true_exactly_when_the_fold_is_within_its_bound(self):
        streams = list(reference.sequences("abc", 4))
        for counters in (1, 2, 3):
            folds = [(stream(counters, s), reference.heavy_of(s, counters)) for s in streams]
            for fold, plain in folds:
                for s in streams:
                    self.assertEqual(check_heavy(list(s), fold), reference.heavy_holds(s, plain), (counters, s))



# The association ratio.

UNIT = Fraction(1, 2**48)
V1_BYTES = b"record 17\ntally-association\nreach 1\n4\npair 1\n2\nfirst 1\n1\nsecond 1\n2\ntokens 2\n12\n"
V1_DIGEST = "1caedc450f96e8242a8f4535afb04538a31f272d8f901e88ae2ec6ddb7c7955e"
OP = "the association"


def units(end):
    """An end in units of 2^-48."""
    assert 2**48 % end.denominator == 0, end
    return end.numerator * (2**48 // end.denominator)


def unit_ends(ends):
    return tuple(units(end) for end in ends)


def five(v):
    return (v.pair(), v.first(), v.second(), v.tokens(), v.reach())


def small(tokens_most, reach_most):
    """Every five numbers an association takes with tokens and reach at most these."""
    return [(c, x, y, n, r) for r in range(1, reach_most + 1) for n in range(1, tokens_most + 1)
            for x in range(1, n + 1) for y in range(1, n + 1) for c in range(r * min(x, y) + 1)]


class AssociationWorked(unittest.TestCase):
    def test_the_sentence_on_page_24(self):
        at4 = Association.of(built(4, SENTENCE), "prohibited", "from")
        self.assertEqual(at4, Association(2, 1, 2, 12, 4))
        # A window of five words is a reach of four: one place fewer and the pair is counted once.
        self.assertEqual(Association.of(built(3, SENTENCE), "prohibited", "from").pair(), 1)
        self.assertEqual(at4.ratio(), 12)
        self.assertTrue(at4.exceeds(3) and not at4.exceeds(4))
        self.assertEqual(unit_ends(at4.information()), (1009077236399061, 1009077236399065))
        self.assertEqual(unit_ends(at4.adjusted()), (446127282977749, 446127282977753))
        self.assertEqual((at4.bytes(), at4.digest()), (V1_BYTES, V1_DIGEST))
        self.assertEqual((reference.association_bytes(2, 1, 2, 12, 4), sha(V1_BYTES)), (V1_BYTES, V1_DIGEST))
        self.assertEqual(Association.read(V1_BYTES), at4)
        self.assertTrue(check_association(SENTENCE, "prohibited", "from", at4))
        self.assertFalse(check_association(SENTENCE, "prohibited", "from", Association(1, 1, 2, 12, 4)))
        self.assertEqual(repr(at4), "Association(pair=2, first=1, second=2, tokens=12, reach=4)")
        self.assertEqual(order(at4, at4), 0)

    def test_set_and_the_words_after_it_on_page_25(self):
        # set (13,046 in 44,344,077) followed by up, off, out, on, in and about, with the values the page prints.
        rows = ((64601, 2713, 7.3, 2014607218940403, 2014607218940419),
                (20693, 463, 6.2, 1758917807693099, 1758917807693115),
                (47956, 301, 4.4, 1242744148951105, 1242744148951121),
                (258170, 162, 1.1, 307597636773270, 307597636773286),
                (739932, 795, 1.8, 525991177703575, 525991177703591),
                (82319, 16, -0.6, -168327571934397, -168327571934385))
        for second, pair, printed, lo, hi in rows:
            v = Association(pair, 13046, second, 44344077, 1)
            self.assertEqual(unit_ends(v.information()), (lo, hi))
            self.assertTrue(check_enclosure(v, False, *v.information()))
            if second == 64601:
                # "set up": its printed counts give 7.157, where the page prints 7.3.
                self.assertGreater(abs(lo / 2**48 - printed), 0.1)
            else:
                self.assertLess(abs(lo / 2**48 - printed), 0.07, second)
        off = Association(463, 13046, 20693, 44344077, 1)
        self.assertEqual((len(off.bytes()), off.digest()),
                         (96, "a791ad94e0c1e36cf45b5a7bd614bdbff9c69c413b4676d15a1827445afe7893"))
        self.assertEqual(off.ratio(), Fraction(20531307651, 269960878))
        self.assertTrue(off.exceeds(6) and not off.exceeds(7))

    def test_section_7_and_tables_3_and_7(self):
        v = Association(7, 84, 481, 4112943, 1)
        self.assertEqual((v.ratio(), unit_ends(v.information())),
                         (Fraction(1370981, 1924), (2667505720907643, 2667505720907651)))
        w = Association(29, 660, 195, 4112943, 1)
        self.assertEqual((w.ratio(), unit_ends(w.information())),
                         (Fraction(39758449, 42900), (2774236543007371, 2774236543007387)))
        n = 15_000_000
        table_3 = ((12, 111, 621, 11.3), (8, 1105, 44, 11.3), (30, 1105, 241, 10.7), (8, 1105, 154, 9.4),
                   (6, 275, 621, 9.0), (11, 1105, 317, 8.9), (25, 621, 1407, 8.7), (6, 621, 350, 8.7),
                   (19, 1105, 676, 8.6), (6, 241, 1105, 8.4), (6, 621, 73785, 0.96), (41, 284690, 1105, 0.95),
                   (12, 84716, 1105, 0.93))
        for i, (pair, first, second, printed) in enumerate(table_3):
            v = Association(pair, first, second, n, 1)
            self.assertLess(abs(units(v.information()[0]) / 2**48 - printed), 0.1, i)
            self.assertEqual(v.exceeds(3), i < 10, i)
        self.assertEqual(unit_ends(Association(6, 621, 73785, n, 1).information()),
                         (274137563607526, 274137563607538))
        # "from 0.96 down to - 1.04": the window's adjustment at reach 4 is 2 bits.
        self.assertEqual(unit_ends(Association(6, 621, 73785, n, 4).adjusted()),
                         (-288812389813786, -288812389813774))
        table_7 = ((6, 170, 9.5), (6, 180, 9.4), (37, 1697, 8.8), (6, 301, 8.7), (7, 447, 8.3), (20, 2001, 7.7),
                   (64, 6776, 7.6), (36, 4875, 7.2), (8, 1668, 6.6), (7, 1719, 6.4), (6, 1481, 6.4),
                   (9, 2590, 6.2), (6, 2311, 5.7), (6, 2387, 5.7), (7, 3141, 5.5), (24, 10880, 5.5),
                   (39, 20846, 5.3), (8, 4398, 5.2), (6, 3513, 5.1), (7, 4590, 5.0), (7, 5798, 4.6),
                   (7, 6028, 4.6), (15, 13010, 4.6), (8, 7434, 4.5), (15, 14296, 4.4), (64, 61262, 4.4),
                   (23, 23258, 4.3), (25, 27367, 4.2), (8, 9249, 4.1), (6, 7114, 4.1))
        for pair, second, printed in table_7:
            v = Association(pair, 724, second, n, 1)
            self.assertLess(abs(units(v.information()[0]) / 2**48 - printed), 0.1, second)
            self.assertTrue(v.exceeds(3))

    def test_powers_of_two_are_exact_and_the_extremes_hold(self):
        most = 2**64 - 1
        for v, e in ((Association(1, 2, 2, 8, 1), 1), (Association(1, 2, 4, 8, 1), 0),
                     (Association(1, 4, 4, 8, 1), -1), (Association(most, most, most, most, 1), 0)):
            self.assertEqual(v.information(), (e, e))
        self.assertEqual(unit_ends(Association(1, 1, 1, most, 1).information()),
                         (18014398509481982, 18014398509481986))
        self.assertEqual(unit_ends(Association(1, most, most, most, 1).information()),
                         (-18014398509481986, -18014398509481982))
        self.assertEqual(unit_ends(Association(1, most, most, most, 1024).adjusted()),
                         (-20829148276588546, -20829148276588542))
        huge = Association(most, 2**63, 2**63, most, 1024)
        with self.assertRaises(fastwsp.Overflow) as caught:
            huge.ratio()
        self.assertEqual(caught.exception.operation, OP)
        self.assertEqual(unit_ends(huge.adjusted()), (-2251799813685252, -2251799813685244))
        self.assertEqual(order(huge, huge), 0)
        # (2^64 − 1)² / 2^126 is just below 4.
        self.assertTrue(huge.exceeds(1) and not huge.exceeds(2))
        longest = Association(most, most, most, most, 1024)
        self.assertEqual((len(longest.bytes()), longest.digest()),
                         (162, "5fc5568295cfea3ab41bdea97c54b5a06a89513043f7034577cd73384566bac3"))
        one = Association(1, 1, 1, 1, 1)
        self.assertTrue(one.exceeds(-2**31) and not one.exceeds(2**31 - 1))
        lone = Association.of(built(1, ["x"]), "x", "x")
        self.assertEqual((lone, len(lone.bytes()), lone.ratio()), (Association(0, 1, 1, 1, 1), 79, 0))
        self.assertFalse(any(lone.exceeds(t) for t in (-2**31, -300, 0, 300, 2**31 - 1)))
        for call in (lone.information, lone.adjusted):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                call()
            self.assertEqual(caught.exception.operation, OP)
        with self.assertRaises(fastwsp.OutsideDomain) as caught:
            lone.likelihood()
        self.assertNotEqual(caught.exception.operation, OP)
        self.assertEqual((order(lone, one), order(lone, Association(0, 5, 5, 9, 3))), (-1, 0))
        with self.assertRaises(fastwsp.OutsideDomain):
            Association.of(PairFold(1, 10), "x", "x")
        self.assertFalse(check_association([], "x", "x", one))

    def test_the_order_decides_where_the_enclosures_cannot(self):
        left = Association(2**50 - 1, 2**50, 2**50, 2**62, 1)
        right = Association(2**50 - 2, 2**50, 2**50, 2**62, 1)
        self.assertEqual((left.ratio(), right.ratio()),
                         (Fraction(1125899906842623, 274877906944), Fraction(562949953421311, 137438953472)))
        self.assertEqual(unit_ends(left.information()), (3377699720527870, 3377699720527874))
        self.assertEqual(left.information(), right.information())
        self.assertEqual((order(left, right), order(right, left)), (1, -1))

    def test_the_likelihood_is_dunnings_unchanged(self):
        rows = ((270.72, (110, 2552, 221, 31777), (110, 2552, 111, 29225)),
                (263.90, (29, 42, 152, 31777), (29, 42, 123, 31735)),
                (256.84, (31, 54, 170, 31777), (31, 54, 139, 31723)),
                (167.23, (10, 10, 13, 31777), (10, 10, 3, 31767)),
                (157.21, (76, 180, 2552, 31777), (76, 180, 2476, 31597)))
        for printed, (c, x, y, n), counts in rows:
            found = Association(c, x, y, n, 1).likelihood()
            self.assertEqual(found, pair_likelihood(c, x, y, n))
            self.assertEqual(found.counts, counts)
            self.assertTrue(found.ratio.lo - 0.005 <= printed <= found.ratio.hi + 0.005, printed)
        with self.assertRaises(fastwsp.OutsideDomain) as caught:
            Association(1, 1, 1, 2, 2).likelihood()
        self.assertEqual(caught.exception.operation, OP)
        # "x x": first + second − pair is 3, past 2 tokens; the log-likelihood ratio refuses, as it does.
        with self.assertRaises(fastwsp.OutsideDomain) as ours:
            Association(1, 2, 2, 2, 1).likelihood()
        with self.assertRaises(fastwsp.OutsideDomain) as theirs:
            pair_likelihood(1, 2, 2, 2)
        self.assertEqual(str(ours.exception), str(theirs.exception))
        self.assertNotEqual(ours.exception.operation, OP)

    def test_the_spare_unit_is_used(self):
        v = Association(1, 1, 1, 12146769, 1)
        self.assertEqual((v.ratio(), unit_ends(v.information())), (12146769, (6624251601652713, 6624251601652717)))
        self.assertTrue(check_enclosure(v, False, *v.information()))
        self.assertEqual((len(v.bytes()), v.digest()),
                         (86, "a78f1b8b9d52e1469c3b2fbd700a6bdc3df375478679c8840ea384d6eb518b06"))


class AssociationRefused(unittest.TestCase):
    def test_new_refuses_in_its_order(self):
        def reason(*numbers):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                Association(*numbers)
            self.assertEqual(caught.exception.operation, OP)
            return caught.exception.reason

        # The reach comes first, then a word that never occurs, then the tokens, then the pair.
        self.assertEqual(reason(1, 1, 1, 1, 0), "a reach of 0; it is 1 to 1024")
        self.assertEqual(reason(1, 1, 1, 1, 1025), "a reach of 1025; it is 1 to 1024")
        self.assertEqual(reason(9, 0, 0, 0, 0), "a reach of 0; it is 1 to 1024")
        for numbers in ((0, 0, 1, 1, 1), (0, 1, 0, 1, 1), (0, 0, 0, 0, 1)):
            self.assertIn("a word never occurs", reason(*numbers))
        self.assertIn("more often than there are tokens", reason(0, 2, 1, 1, 1))
        self.assertIn("more often than a reach of 1 allows", reason(2, 1, 2, 12, 1))
        self.assertEqual(five(Association(2, 1, 2, 12, 2)), (2, 1, 2, 12, 2))
        # Wider than what marks give: one x and one y make at most one pair, and this is taken.
        self.assertEqual(five(Association(2, 1, 1, 12, 4)), (2, 1, 1, 12, 4))
        with self.assertRaises(fastwsp.OutsideDomain) as caught:
            Association(0, 1, 1, 2, 1).information()
        self.assertEqual(caught.exception.operation, OP)

    def test_of_refuses_a_token_the_fold_never_saw(self):
        fold = built(1, ["x", "y"])
        for first, second in (("x", "z"), ("z", "y")):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                Association.of(fold, first, second)
            self.assertEqual(caught.exception.operation, OP)
        self.assertEqual(Association.of(fold, "x", "y"), Association(1, 1, 1, 2, 1))
        # A fold read from bytes with a pair past what its counts allow is refused as a fold.
        forged = (b"record 11\ntally-pairs\nreach 1\n1\ntokens 1\n2\ncuts 1\n0\nhead 1\n1\ntoken 1\nx\ntail 1\n1\n"
                  b"token 1\ny\nones 1\n2\ntoken 1\nx\ncount 1\n1\ntoken 1\ny\ncount 1\n1\npairs 1\n1\nfirst 1\nx\n"
                  b"second 1\ny\ncount 1\n3\n")
        try:
            read = PairFold.read(forged, 100)
        except fastwsp.OutsideDomain:
            read = None
        if read is not None:
            with self.assertRaises(fastwsp.OutsideDomain):
                Association.of(read, "x", "y")

    def test_read_takes_its_own_bytes_and_nothing_else(self):
        text = V1_BYTES.decode()
        bad = [text.replace("tally-association", "tally-associatioN"), text.replace("reach 1\n4\n", ""),
               text.replace("tokens 2\n12\n", "tokens 2\n12\nextra 1\n1\n"),
               text.replace("pair 1\n2\n", "pair 2\n02\n"), text.replace("pair 1\n2\n", "pair 2\n+2\n"),
               text.replace("pair 1\n2\n", "pair 1\nx\n"), text.replace("reach 1\n4\n", "reach 1\n0\n"),
               text.replace("first 1\n1\n", "first 1\n0\n"),
               text.replace("pair 1\n2\nfirst 1\n1\n", "first 1\n1\npair 1\n2\n"), "not fields", ""]
        for data in bad:
            with self.subTest(data=data), self.assertRaises(fastwsp.OutsideDomain):
                Association.read(data.encode())

    def test_the_extremes_of_every_number_that_goes_in(self):
        outside, over = fastwsp.OutsideDomain, fastwsp.Overflow
        # Each value in place of pair, first, second, tokens and reach of (1, 2, 2, 4, 1); None where it is taken.
        rows = ((-1, (outside,) * 5),
                (0, (None, outside, outside, outside, outside)),
                (2**32, (outside, outside, outside, None, over)),
                (2**64, (over,) * 5),
                (-2**127, (outside,) * 5),
                (2**127 - 1, (over,) * 5),
                (1.5, (outside,) * 5),
                (True, (outside,) * 5),
                (1.0, (outside,) * 5))
        for value, refusals in rows:
            for place, refusal in enumerate(refusals):
                numbers = [1, 2, 2, 4, 1]
                numbers[place] = value
                with self.subTest(value=value, place=place):
                    if refusal is None:
                        self.assertEqual(five(Association(*numbers)), tuple(numbers))
                    else:
                        with self.assertRaises(refusal):
                            Association(*numbers)
        # bits: a whole number that fits in 32 bits, signed.
        even = Association(1, 2, 2, 4, 1)
        self.assertEqual((even.exceeds(-1), even.exceeds(0)), (True, False))
        for value, refusal in ((2**32, over), (2**64, over), (-2**127, over), (2**127 - 1, over), (2**127, over),
                               (1.5, outside), (True, outside), (1.0, outside)):
            with self.subTest(bits=value), self.assertRaises(refusal):
                even.exceeds(value)


class AssociationEvery(unittest.TestCase):
    def test_every_short_sequence_of_marks(self):
        taken = refused = zero = 0
        values = set()
        for marks in reference.sequences(MARKS, 7):
            marks = list(marks)
            for reach in range(1, 5):
                fold = built(reach, marks)
                for first, second in itertools.product("ab", repeat=2):
                    plain = reference.association_counts(marks, first, second, reach)
                    if plain is None:
                        with self.assertRaises(fastwsp.OutsideDomain):
                            Association.of(fold, first, second)
                        self.assertFalse(check_association(marks, first, second, Association(0, 1, 1, 1, reach)))
                        refused += 1
                        continue
                    v = Association.of(fold, first, second)
                    self.assertEqual(five(v), plain, (marks, reach, first, second))
                    self.assertTrue(check_association(marks, first, second, v))
                    taken += 1
                    zero += plain[0] == 0
                    values.add(plain)
        self.assertEqual((taken + refused, taken, refused, zero, len(values)), (52480, 46424, 6056, 20392, 633))

    def test_every_small_association_against_the_reference(self):
        values = small(12, 3)
        self.assertEqual(len(values), 16146)
        enclosures = exact = widest = 0
        for numbers in values:
            c, x, y, n, r = numbers
            self.assertTrue(reference.association_taken(*numbers))
            v = Association(*numbers)
            self.assertEqual(v.bytes(), reference.association_bytes(*numbers))
            self.assertEqual(Association.read(v.bytes()), v)
            self.assertEqual(v.ratio(), reference.association_ratio(c, x, y, n))
            for t in range(-8, 9):
                self.assertEqual(v.exceeds(t), reference.association_exceeds(c, x, y, n, t), (numbers, t))
            if c == 0:
                continue
            for adjusted in (False, True):
                ends = v.adjusted() if adjusted else v.information()
                lo, hi = unit_ends(ends)
                low, high = reference.association_bounds(*numbers, adjusted)
                # The method's ends hold the reference's, which hold the value.
                self.assertTrue(lo <= low and high <= hi, (numbers, adjusted))
                self.assertLessEqual(hi - lo, 20 if adjusted else 16)
                self.assertEqual(lo == hi, reference.association_power(*numbers, adjusted), numbers)
                self.assertTrue(check_enclosure(v, adjusted, *ends))
                self.assertTrue(check_enclosure(v, adjusted, ends[0] - UNIT, ends[1] + UNIT))
                if not adjusted:
                    for t in range(-8, 9):
                        self.assertTrue(hi > t << 48 if v.exceeds(t) else lo <= t << 48, (numbers, t))
                if r == 1:
                    self.assertEqual(v.adjusted(), v.information())
                enclosures += 1
                exact += lo == hi
                widest = max(widest, hi - lo)
        self.assertEqual((enclosures, exact, widest), (28392, 3142, 20))

    def test_the_order_of_every_two_small_associations(self):
        values = small(6, 3)
        self.assertEqual(len(values), 1449)
        built_values = [Association(*numbers) for numbers in values]
        keys = [reference.association_key(*numbers) for numbers in values]
        distinct = set()
        for left, key in zip(built_values, keys):
            distinct.add(key)
            for right, other in zip(built_values, keys):
                self.assertEqual(order(left, right), (key > other) - (key < other))
        self.assertEqual(len(distinct), 118)


class AssociationForged(unittest.TestCase):
    def test_forged_counts_are_refused_or_denied(self):
        v = Association.of(built(4, SENTENCE), "prohibited", "from")
        true = five(v)
        denied = 0
        for place in range(5):
            for step in (-1, 1):
                numbers = list(true)
                numbers[place] += step
                try:
                    forged = Association.read(reference.association_bytes(*numbers))
                except fastwsp.OutsideDomain:
                    self.assertFalse(reference.association_taken(*numbers), numbers)
                    continue
                holds = reference.association_counts(SENTENCE, "prohibited", "from", numbers[4]) == tuple(numbers)
                self.assertEqual(check_association(SENTENCE, "prohibited", "from", forged), holds, numbers)
                denied += not holds
                # Reach 5 is no forgery: the second "from" is four places on, so the counts are the same there.
                self.assertEqual(holds, numbers == [2, 1, 2, 12, 5], numbers)
        self.assertEqual(denied, 8)
        self.assertFalse(check_association(SENTENCE, "prohibited", "ruins!", v))
        # The control: the same marks pushed in two parts and merged.
        left, right = PairFold(4, BUDGET), PairFold(4, BUDGET)
        left.push(SENTENCE[:5])
        right.push(SENTENCE[5:])
        left.merge(right)
        self.assertTrue(check_association(SENTENCE, "prohibited", "from", Association.of(left, "prohibited", "from")))

    def test_forged_ends_are_not_confirmed(self):
        v = Association(2, 1, 2, 12, 4)
        lo, hi = v.information()
        for forged in ((lo + 32 * UNIT, hi + 32 * UNIT), (lo - 32 * UNIT, hi - 32 * UNIT), (hi, lo),
                       (lo - UNIT / 2, hi), (lo, hi + UNIT / 2), (2**100, 2**101)):
            self.assertFalse(check_enclosure(v, False, *forged), forged)
        # The ends of the ratio offered for the ratio over the reach: they differ by 2 bits.
        self.assertFalse(check_enclosure(v, True, lo, hi))
        self.assertFalse(check_enclosure(Association(0, 1, 2, 12, 4), False, -2**100, 2**100))
        for control in ((lo, hi), (lo - UNIT, hi + UNIT), (-2**100, 2**100), (3, 4)):
            self.assertTrue(check_enclosure(v, False, *control), control)
