"""fastwsp.ground.wide's matrices from Python (WIDE-BAREISS): the elimination free of fractions under either pivot
rule, the solution of a system or its refutation, and the two checkers, held to the worked figures, to the laws of
the pivot rules on every small matrix and on seeded ones, and to Python's own fractions."""
import random
import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.num import Rational
from fastwsp.ground.wide import (Elimination, Matrix, Solution, WideInteger, WideRational, eliminate, solve,
                                 verify_elimination, verify_solution)

RULES = ("first", "fewest_bits")
P127 = 2**127


def frac(x):
    return Fraction(int(x.numerator), int(x.denominator))


def fracs(values):
    return [frac(x) for x in values]


def invariants(e):
    """The five values that do not depend on the rule."""
    return (e.rank, e.pivot_columns, fracs(e.reduced), [fracs(v) for v in e.null_space()],
            None if e.determinant is None else frac(e.determinant))


def determinant(rows):
    """The determinant by Gaussian elimination on Python's fractions, apart from the library."""
    rows, sign, out = [list(r) for r in rows], 1, Fraction(1)
    for k in range(len(rows)):
        pivot = next((i for i in range(k, len(rows)) if rows[i][k]), None)
        if pivot is None:
            return Fraction(0)
        if pivot != k:
            rows[k], rows[pivot], sign = rows[pivot], rows[k], -sign
        out *= rows[k][k]
        for i in range(k + 1, len(rows)):
            f = rows[i][k] / rows[k][k]
            rows[i] = [x - f * y for x, y in zip(rows[i], rows[k])]
    return sign * out


def entries_of(a):
    return [[frac(a.entry(i, j)) for j in range(a.columns)] for i in range(a.rows)]


def holds(test, a, e):
    """The laws of an elimination, read on Python's fractions: lower * upper is the pivot rows, reduced is the
    identity on the pivot columns, every null vector is sent to zero, and a square matrix's determinant."""
    rows, (r, n) = entries_of(a), (e.rank, a.columns)
    lower, upper, reduced = fracs(e.lower), fracs(e.upper), fracs(e.reduced)
    for t, row in enumerate(e.pivot_rows):
        test.assertEqual([sum(lower[t * r + k] * upper[k * n + j] for k in range(r)) for j in range(n)], rows[row])
        test.assertEqual([reduced[t * n + c] for c in e.pivot_columns], [int(t == s) for s in range(r)])
    for v in e.null_space():
        test.assertEqual([sum(x * y for x, y in zip(row, fracs(v))) for row in rows], [0] * a.rows)
    test.assertEqual(r + len(e.null_space()), n)
    if a.rows == a.columns:
        test.assertEqual(frac(e.determinant), determinant(rows))
    test.assertEqual(verify_elimination(a, e), [])


class Worked(unittest.TestCase):
    def test_the_worked_matrices_come_out_with_their_digests(self):
        hilbert = [Fraction(1, i + j + 1) for i in range(4) for j in range(4)]
        e63 = 2**63
        # Name, shape, entries, budget; rank, pivot rows, pivot columns, determinant; the digests of the matrix and
        # of the elimination.
        table = [
            ("M1", 3, 3, [2, 1, 1, 1, 3, 2, 1, 0, 0], 64, 3, (0, 1, 2), (0, 1, 2), -1,
             "b4ac20c0cda4b695ac1eb01b120bd3ebf532eb978475c39842db01f3e50e59e8",
             "9cb96b35f5e19ac89711d8c5ec55fdee1e2ff55dbf4dd750202422e5dba9075b"),
            ("M2", 2, 2, [0, 1, 1, 0], 64, 2, (1, 0), (0, 1), -1,
             "8f6634b01f066f282017b59cb56fbfd36563dd56a7a169fe482ab410b0c0a389",
             "ef7c777797b07511bcf5ec01ea3bff09e71f2ac018317df841aa7dcd51070969"),
            ("M3", 3, 3, list(range(1, 10)), 64, 2, (0, 1), (0, 1), 0,
             "1d404180c9374b103f40fb784332d75d93756c47cf1d47d6617c0643d9308207",
             "ab26f63f0cfa967363b199ce0030d96c5dc496f85bf4d234aea449617e20a89c"),
            ("M4", 2, 2, [Fraction(1, 2), Fraction(1, 3), Fraction(1, 4), Fraction(1, 5)], 64, 2, (0, 1), (0, 1),
             Fraction(1, 60), "6f3cac651f02e1b1476b99830da7c51cf91952eb3644191f7d24881ee854fbbc",
             "9f0384872935e899e73eb886a616259f2654c6eb2363c1d6c560eb50676ddee9"),
            ("M5", 3, 3, [0, 1, 2, 0, 3, 4, 5, 6, 7], 64, 3, (2, 0, 1), (0, 1, 2), -10,
             "364c4df0cd30038863f1ed7a437db2b660796b80c91047d343a33693cabbe545",
             "e79d22f77c8612dca83a724caf06a396e2492f97be2aad26788cf98eb7830ae5"),
            ("M6", 2, 4, [1, 2, 0, 3, 2, 4, 1, 7], 64, 2, (0, 1), (0, 2), None,
             "1b1fcd2a94e4f173c9e1471cae3c91f8c136264a307d3d0f55be0d4caa45f2cc",
             "a81644287bfb001f8b8e437d38ae6ddabdec1ac30a5c8f0ab66abcc6e54ac7e6"),
            ("M7", 4, 4, hilbert, 64, 4, (0, 1, 2, 3), (0, 1, 2, 3), Fraction(1, 6048000),
             "17bc711f57615be72c925ee16920c239d2228f364d51806eacfb283f593e9767",
             "e51dfaa6f9efc1f72f6c3e9065595ecfe03d0b4a8135b0996af2b22e16aa6115"),
            ("M8", 0, 0, [], 64, 0, (), (), 1,
             "e4064c457bf88aaea3b85b3c14804c241eee15985c43ac01f7f8a700e68e9605",
             "7e3a677a12698e5ba177c6c294312a6ccb6c48be3b6c9fcd4ae0784c93e975b4"),
            ("M9", 0, 3, [], 64, 0, (), (), None,
             "49c43dd7f98addf4ad1e75fd05c1b365686ddcf90697f41a50e6fbe2789c6b11",
             "b3897686142cef95fb4538338e45384b8e10a5548b89e1a8c2ebf26c38da2bcb"),
            ("M10", 3, 0, [], 64, 0, (), (), None,
             "04cffd26999411acd0a64f4777b2148a5bb6f6fdbe970806ba161d8828d81437",
             "c940ff266b583804cb85e61ed1fa6c3b1d1371703c3c04182bec86ebe0f20912"),
            ("M11", 1, 1, [0], 64, 0, (), (), 0,
             "d727c395643de3d434abab68e35b63c8d6e9b7475e13ea3a7ee78a1f05b63157",
             "2b8daf01fe04919f2fad1c05d96369dae3e650e8e6d73cf99cc26599c3352a16"),
            ("M12", 1, 1, [-P127], 64, 1, (0,), (0,), -P127,
             "5307bbe9622dcec05ec39dad1568316c7eaa8da1196c92ed568021091f8772e6",
             "2b5a331f0acf07ed7cfb0ece7ba729f0a54ffdeea2b423cba26107583d8f199e"),
            ("M13", 2, 2, [P127 - 1, -P127, -P127, P127 - 1], 2, 2, (0, 1), (0, 1), -(2 * P127 - 1),
             "9c3361bfdf460e4c05c6c6c73956323382f8e06463e30cc6deffc7df443ade9d",
             "7781751b1546a32cdde85210c843677a87acc086b2218829fe4488b9ddbaf0e2"),
            ("M14", 3, 2, [1, 1, 1, -1, 2, 0], 64, 2, (0, 1), (0, 1), None,
             "a7fb4b87af63f4a0aff5f0ee274b19994b49bd54adcbb2a48340209e88b87989",
             "69ebc6d18af9203457bc0b8bd8674f640eaaf73aa6f79bcd885b0b9ec3620223"),
            ("M15", 2, 2, [e63, e63, e63, -e63], 2, 2, (0, 1), (0, 1), -P127,
             "1c97aa0590a1cab3155509959493dbbd97f8ce32c0adf5b21773befd90e7b66b",
             "780d29dbf41c8974c02b8e90884b0bc7c95d1853f357b700cf5433f55f62565b"),
        ]
        for name, m, n, entries, budget, rank, rows, columns, det, matrix_digest, digest in table:
            a = Matrix(m, n, entries, budget)
            e = eliminate(a)
            self.assertEqual((e.rank, e.pivot_rows, e.pivot_columns), (rank, rows, columns), name)
            self.assertEqual(None if e.determinant is None else frac(e.determinant), det, name)
            self.assertEqual((a.digest(), e.digest()), (matrix_digest, digest), name)
            holds(self, a, e)
            for rule in RULES:
                self.assertEqual(invariants(eliminate(a, rule)), invariants(e), name)
            # The same value rebuilt through the constructor is equal, hashes alike, and passes.
            rebuilt = Elimination(m, n, e.pivot_rows, e.pivot_columns, e.lower, e.upper, e.reduced, e.determinant,
                                  budget)
            self.assertEqual((rebuilt, hash(rebuilt), rebuilt.budget), (e, hash(e), budget), name)
        # M15 at one limb: every entry fits, and the second pivot, -2**127, does not.
        m15 = Matrix(2, 2, [e63, e63, e63, -e63], 1)
        for call in (lambda: eliminate(m15), lambda: solve(m15, [1, 0])):
            with self.assertRaises(fastwsp.BudgetSpent) as caught:
                call()
            self.assertEqual(caught.exception.budget, 1)

    def test_the_worked_systems_come_out_with_their_digests(self):
        m1, m3, m6 = [2, 1, 1, 1, 3, 2, 1, 0, 0], list(range(1, 10)), [1, 2, 0, 3, 2, 4, 1, 7]
        half, third, fifth = Fraction(1, 2), Fraction(1, 3), Fraction(1, 5)
        table = [
            ("S1", 2, 2, [2, 1, 1, 3], [3, 5], True, [Fraction(4, 5), Fraction(7, 5)],
             "da971adb784091e48e9b3d9be0cc1fd4f613be3876aa0291d41e0ae709aa99be"),
            ("S2", 2, 2, [1, 2, 2, 4], [1, 3], False, [-2, 1],
             "41c943fcd521743c6a5d2ffe1bd40f2b00c7de748d1b5b951ed217309f63feb8"),
            ("S3", 2, 4, m6, [1, 2], True, [1, 0, 0, 0],
             "f236ba52e236a487516cb2bfec7de18b890b575f9dd39d6dd170605578074230"),
            ("S4", 2, 2, [half, third, Fraction(1, 4), fifth], [1, 1], True, [-8, 15],
             "4df255b7a2fcf7f9aed7f1708b2c477e87a92e55107dac40bf107f2d4f200717"),
            ("S5", 0, 2, [], [], True, [0, 0], "44111eabb99ade402e151b2d81412c768cc384009a96f4a67cae0956991653e3"),
            ("S6", 2, 0, [], [0, 5], False, [0, fifth],
             "0deca1144419e247d8429392f7c7ab80fc6404f52e252fa9c2733867f4c32090"),
            ("S7", 2, 0, [], [0, 0], True, [], "62e8927965d1c395690879fb8954b8a17923b4e580bebd891d8bdf224965ee02"),
            ("S8", 2, 2, [0, 0, 0, 0], [0, 3], False, [0, third],
             "4dd44d63f6942c0d76ce6d569b9cb2f1a1f3817de78836c00be75315dc6828a9"),
            ("S9", 3, 3, m1, [4, 6, 1], True, [1, 1, 1],
             "733caf68efc872ca2c341c40a2dcb204f8eaa9cee2e4b427c858db0414c67c97"),
            ("S10", 3, 3, m3, [6, 15, 24], True, [0, 3, 0],
             "52b5a75f07c055cca7988a1cd2a71589664658967bc78e11f8b9cf6fdf00b0ef"),
            ("S11", 3, 3, m3, [1, 1, 2], False, [1, -2, 1],
             "2d26ef35f5c0255544b409dd41040077383f071c5bcf7417ebc237fb31cabe5f"),
            ("S12", 2, 3, [1] * 6, [5, 4], False, [1, -1],
             "1376ae669f9a00118b54747aa8e14034716aa9ba183c23f7d46774df7c206d2c"),
            ("S13", 2, 3, [1, -1, 1, 2, 1, -1], [2, 7], True, [3, 1, 0],
             "54844784fc50ff259bd918e12e4c71edc309b991ab9812962c415520c2aa67b5"),
        ]
        for name, m, n, entries, b, solved, v, digest in table:
            a = Matrix(m, n, entries)
            got = solve(a, b)
            want = Solution.solved(v) if solved else Solution.refuted(v)
            self.assertEqual((got, hash(got), got.digest(), got.is_solved), (want, hash(want), digest, solved), name)
            self.assertEqual((got.point is None, got.combination is None), (not solved, solved), name)
            self.assertEqual(fracs(got.point if solved else got.combination), v, name)
            self.assertEqual(verify_solution(a, b, got), [], name)
            other = solve(a, b, "fewest_bits")
            self.assertEqual((other.is_solved, verify_solution(a, b, other)), (solved, []), name)
            if solved:
                self.assertEqual(other, got, name)
            # The other kind is refused.
            flipped = Solution.refuted(v) if solved else Solution.solved(v)
            self.assertEqual(len(verify_solution(a, b, flipped)), 1, name)
        three = Matrix(3, 0, [])
        refuted = solve(three, [0, 5, 0])
        self.assertEqual((fracs(refuted.combination), len(refuted.bytes()), refuted.digest()),
                         ([0, Fraction(1, 5), 0], 128,
                          "1e7e24d46c8d612e448e705743721539353417e5648054cdff9e121e6cd2b79d"))
        self.assertEqual((solve(three, [0, 0, 0]).point, Solution.solved([]).budget), ((), 4096))
        self.assertEqual(Solution.solved([WideRational(1, 2, 3), 1]).budget, 3)


class Rules(unittest.TestCase):
    def test_every_small_matrix_keeps_its_laws_under_both_rules(self):
        # FP1 on the grid: every matrix of at most 6 entries, 1 to 3 rows and columns, from {-1, 0, 1, 2}.
        matrices = differing = 0
        for m in range(4):
            for n in range(4):
                if m * n > 6:
                    continue
                for code in range(4 ** (m * n)):
                    a = Matrix(m, n, [(-1, 0, 1, 2)[code // 4**k % 4] for k in range(m * n)], 4)
                    first, fewest = eliminate(a, "first"), eliminate(a, "fewest_bits")
                    self.assertEqual(invariants(first), invariants(fewest))
                    differing += first.pivot_rows != fewest.pivot_rows
                    matrices += 1
                    if code % 11 == 0:
                        holds(self, a, first)
                        holds(self, a, fewest)
        self.assertEqual((matrices, differing), (8619, 1983))

    def test_seeded_matrices_and_systems_keep_their_laws(self):
        # FP1 and FP3 on seeded matrices of fractions up to 8 x 8: the invariants and the point do not depend on the
        # rule, and every value holds.
        rng = random.Random(0x5EED_0B4E)
        solved = refuted = 0
        for _ in range(40):
            m, n = rng.randint(1, 8), rng.randint(1, 8)
            entries = [0 if rng.random() < 0.3 else Fraction(rng.randint(-2**70, 2**70), rng.randint(1, 2**40))
                       for _ in range(m * n)]
            if rng.random() < 0.3 and m > 1:  # a row that repeats another, so that the rank falls short
                entries[n * (m - 1):] = entries[:n]
            a = Matrix(m, n, entries)
            first, fewest = eliminate(a, None), eliminate(a, "fewest_bits")
            self.assertEqual(invariants(first), invariants(fewest))
            holds(self, a, first)
            holds(self, a, fewest)
            b = [rng.randint(-9, 9) for _ in range(m)]
            x, y = solve(a, b, None), solve(a, b, "fewest_bits")
            self.assertEqual(x.is_solved, y.is_solved)
            if x.is_solved:
                self.assertEqual(x, y)
                rows = entries_of(a)
                self.assertEqual([sum(p * q for p, q in zip(row, fracs(x.point))) for row in rows], b)
            self.assertEqual((verify_solution(a, b, x), verify_solution(a, b, y)), ([], []))
            solved, refuted = solved + x.is_solved, refuted + (not x.is_solved)
        self.assertGreater(min(solved, refuted), 5)

    def test_the_rules_differ_where_the_design_says(self):
        # P3: one system refuted under each rule by a different combination, each a proof.
        a, b = Matrix(4, 1, [2, -2, 0, 1]), [1, -3, -2, 3]
        self.assertEqual(solve(a, b), Solution.refuted([Fraction(-1, 2), Fraction(-1, 2), 0, 0]))
        self.assertEqual(solve(a, b, "fewest_bits"), Solution.refuted([0, Fraction(1, 3), 0, Fraction(2, 3)]))
        # FP2: the budget depends on the rule, each way; at two limbs both answer, alike.
        ahead = [1443914797, 5597297493, -8246471015, -905785474, 5, 5]
        behind = [9, 1433162668, 5850832888, -3307918989, 4, -4968346840]
        for entries, refused, answered, rows in ((ahead, "first", "fewest_bits", (2, 0)),
                                                 (behind, "fewest_bits", "first", (0, 1))):
            with self.assertRaises(fastwsp.BudgetSpent) as caught:
                eliminate(Matrix(3, 2, entries, 1), refused)
            self.assertEqual(caught.exception.budget, 1)
            e = eliminate(Matrix(3, 2, entries, 1), answered)
            self.assertEqual((e.rank, e.pivot_columns, e.pivot_rows), (2, (0, 1), rows))
            self.assertEqual(invariants(eliminate(Matrix(3, 2, entries, 2), refused)), invariants(e))


class Claims(unittest.TestCase):
    def test_a_forged_elimination_or_solution_is_refused(self):
        a = Matrix(3, 3, [0, 1, 2, 0, 3, 4, 5, 6, 7])
        e = eliminate(a)
        parts = [e.pivot_rows, e.pivot_columns, list(e.lower), list(e.upper), list(e.reduced), e.determinant]
        for field, at in ((2, 7), (3, 4), (4, 8)):
            forged = [list(p) if isinstance(p, tuple) else p for p in parts]
            forged[field][at] = forged[field][at] + 1
            self.assertNotEqual(verify_elimination(a, Elimination(3, 3, *forged)), [], (field, at))
        for wrong in (parts[:5] + [e.determinant + 1], [(0, 2, 1)] + parts[1:]):
            self.assertNotEqual(verify_elimination(a, Elimination(3, 3, *wrong)), [])
        # A shape that belongs to another matrix: refused by the checker, never by an error.
        self.assertNotEqual(verify_elimination(Matrix(3, 3, list(range(1, 10))), e), [])
        b = [1, 1, 1]
        x = solve(a, b)
        self.assertEqual(verify_solution(a, b, x), [])
        for k in range(3):
            moved = list(x.point)
            moved[k] = moved[k] + 1
            self.assertEqual(len(verify_solution(a, b, Solution.solved(moved))), 1, k)
        self.assertEqual(len(verify_solution(a, b, Solution.solved([0, 0]))), 1)
        singular, c = Matrix(2, 2, [1, 2, 2, 4]), [1, 3]
        for y in ([-2, 1, 0], [0, 0], [1, 0], [1, -1]):
            self.assertNotEqual(verify_solution(singular, c, Solution.refuted(y)), [], y)
        for y in ([2, -1], [-4, 2], [Fraction(1, 3), Fraction(-1, 6)]):  # any multiple of a proof is one
            self.assertEqual(verify_solution(singular, c, Solution.refuted(y)), [], y)


class Surface(unittest.TestCase):
    def test_the_values_read_as_the_surface_reads_exact_numbers(self):
        a = Matrix(2, 2, [WideRational(1, 3), WideInteger(-5), Rational(7, 2), Fraction(-1, 9)], 8)
        self.assertEqual(entries_of(a), [[Fraction(1, 3), -5], [Fraction(7, 2), Fraction(-1, 9)]])
        self.assertEqual((a.rows, a.columns, a.budget, repr(a)), (2, 2, 8, "Matrix(rows=2, columns=2, budget=8)"))
        self.assertEqual((a.entry(2, 0), a.entry(0, 2)), (None, None))
        self.assertEqual((a, hash(a)), (Matrix(2, 2, a_values(a), 64), hash(Matrix(2, 2, a_values(a), 64))))
        self.assertNotEqual(a, Matrix(2, 2, [0, 0, 0, 0]))
        e = eliminate(a)
        self.assertEqual(repr(e), "Elimination(rows=2, columns=2, rank=2)")
        self.assertEqual((type(e.lower), type(e.pivot_rows), type(e.null_space())), (tuple, tuple, tuple))
        self.assertEqual(e.bytes()[:32], b"wide elimination 2 2 2 1       \n")
        self.assertEqual(a.bytes()[:16], b"wide matrix 2 2\n")
        x = solve(a, (1, 2))
        self.assertEqual((repr(x), repr(Solution.refuted([1])), x.budget), ("Solution(solved, len=2)",
                                                                            "Solution(refuted, len=1)", 8))
        self.assertEqual(x.bytes()[:24], b"wide solution x 2      \n")
        self.assertEqual(Elimination(2, 3, [], [], [], [], [], None, 5).budget, 5)

    def test_every_refusal_names_its_variant_and_operation(self):
        cases = [
            (lambda: Matrix(1, 1, [1.0]), fastwsp.InexactRefused, None),
            (lambda: Matrix(1, 1, [True]), fastwsp.OutsideDomain, "an integer"),
            (lambda: Matrix(1, 1, ["1"]), fastwsp.OutsideDomain, "an exact number"),
            (lambda: Matrix(1, 1, "1"), fastwsp.OutsideDomain, "a list of exact numbers"),
            (lambda: Matrix(1, 1, b"1"), fastwsp.OutsideDomain, "a list of exact numbers"),
            (lambda: Matrix(1, 1, 1), fastwsp.OutsideDomain, "a list of exact numbers"),
            (lambda: Matrix(-1, 1, []), fastwsp.OutsideDomain, "a count"),
            (lambda: Matrix(True, 1, [1]), fastwsp.OutsideDomain, "a count"),
            (lambda: Matrix(1.0, 1, [1]), fastwsp.OutsideDomain, "a count"),
            (lambda: Matrix(2**64, 1, []), fastwsp.Overflow, "a count"),
            (lambda: Matrix(1, 1, [1], 2**32), fastwsp.Overflow, "a count"),
            (lambda: Matrix(1, 1, [1], 0), fastwsp.OutsideDomain, "a wide matrix"),
            (lambda: Matrix(1, 1, [1], 1025), fastwsp.OutsideDomain, "a wide matrix"),
            (lambda: Matrix(65, 0, []), fastwsp.OutsideDomain, "a wide matrix"),
            (lambda: Matrix(2, 2, [1, 2, 3]), fastwsp.OutsideDomain, "a wide matrix"),
            (lambda: Matrix(23, 23, [0] * 529, 1024), fastwsp.OutsideDomain, "a wide matrix"),
            (lambda: Matrix(1, 1, [2**64], 1), fastwsp.BudgetSpent, None),
            (lambda: eliminate(Matrix(1, 1, [1]), "last"), fastwsp.OutsideDomain, "a pivot rule"),
            (lambda: solve(Matrix(1, 1, [1]), [1], "First"), fastwsp.OutsideDomain, "a pivot rule"),
            (lambda: solve(Matrix(2, 1, [1, 1]), [1]), fastwsp.OutsideDomain, "a wide solution"),
            (lambda: solve(Matrix(1, 1, [1], 1), [2**64]), fastwsp.BudgetSpent, None),
            (lambda: verify_solution(Matrix(2, 1, [1, 1]), [1], Solution.solved([1])), fastwsp.OutsideDomain,
             "a wide solution"),
            (lambda: Solution.solved([0.5]), fastwsp.InexactRefused, None),
            (lambda: Elimination(2, 3, [], [], [], [], [], 1), fastwsp.OutsideDomain, "a wide elimination"),
            (lambda: Elimination(2, 2, [], [], [], [], [], None), fastwsp.OutsideDomain, "a wide elimination"),
            (lambda: Elimination(2, 2, [0, 0], [0, 1], [1] * 4, [1] * 4, [1] * 4, 1), fastwsp.OutsideDomain,
             "a wide elimination"),
            (lambda: Elimination(1, 1, [-1], [0], [1], [1], [1], 1), fastwsp.OutsideDomain, "a count"),
            (lambda: Elimination(1, 1, [0], [0], [1], [1], [1], 1.5), fastwsp.InexactRefused, None),
            (lambda: Elimination(1, 1, [0], [0], [1], [2**64], [1], 1, 1), fastwsp.BudgetSpent, None),
        ]
        for k, (call, kind, operation) in enumerate(cases):
            with self.assertRaises(kind, msg=k) as caught:
                call()
            if operation is not None:
                self.assertEqual(caught.exception.operation, operation, k)
        self.assertEqual(len(Matrix(64, 64, [0] * 4096).bytes()), 24 + 4096 * 32)
        self.assertEqual(Matrix(22, 22, [0] * 484, 1024).budget, 1024)


def a_values(a):
    return [a.entry(i, j) for i in range(a.rows) for j in range(a.columns)]


if __name__ == "__main__":
    unittest.main()
