"""Formulas over linear comparisons from Python (LOGIC-FORMULA): the worked texts give the canonical text, the
digest, the answers, the base rows and the clauses the crate's tests pin; the digest is the one hashlib gives for
the canonical text; the rows of literals are what fastwsp.ground.lp.feasible takes; every answer is checked apart
from the library, with Fractions, from the rows and the clauses alone; and every refusal crosses with its variant
and, for a text that does not read, the number and the reason of each line.

Each value is the one the npm package's tests pin, so the three languages are held to the same answers.

A second class holds the package to a plain reference written apart (tests/reference/logic.py): every formula of
depth three over two statements and one comparison, every one of depth two over each pair of relations, and 2,000
seeded values have the reference's canonical text, digest, answers and clauses, and at each truth of the statements
and the base rows exactly one truth of the definitions, in which each claim's literal is the claim; every small
comparison is its literal and its rows at every point of a grid; the two gates of the account the clause form is
credited to are the clauses of and and or; and a clause removed, a literal turned or a top changed breaks the law.
"""

import hashlib
import importlib.util
import itertools
import random
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import GrammarError, InexactRefused, OutsideDomain, Overflow
from fastwsp.ground.logic import canonical, clauses, digest, rows, value
from fastwsp.ground.lp import feasible

TOP = (1 << 127) - 1
LOW = -(1 << 127)
LIMIT = 1 << 20

T1 = "whole n\nreal x\nstatement p\nc1: n <= 25\nc2: n >= 32\nc3: p implies x < 100\nc4: not (2 n - 3 x = 1 or p)\n"
T3 = "whole n\nc1: n <= 25\nc2: n >= 32\n"
LOOSE = "real x\nreal y\n\na:  ((1 x+ 2/4 y>=0.50))"
TIDY = "real x\nreal y\na: x + 1/2 y >= 1/2\n"
ENDS = f"real x\na: {LOW} x <= 0\n"

# (text, the length of its canonical text, its digest)
DIGESTS = [
    ("", 0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
    (T1, 102, "e29ed5513951970af04cdbbce4121a6a08236bc17ae750adb3d943b492a22aed"),
    (TIDY, 34, "a414fee8853048875d3e791cc05d4e36210b85291397be0489f5e0d3657895bb"),
    (ENDS, 58, "8c8ac1912965d3dcc59f081216956fd8f80befcf9fb41b31b29957868231bb29"),
    (T3, 32, "79e57dc9a32d1fb975abe3cddb23c6422eef9a11c83fd03aa6f5869f8b48ae29"),
]

T1_ROWS = [([1, 0], 25, False), ([1, 0], 32, True), ([0, 1], 100, True), ([2, -3], 1, False), ([2, -3], 1, True)]
T1_CLAUSES = [[-7, -1, 4], [7, 1], [7, -4], [-8, 5], [-8, -6], [8, -5, 6], [-9, 8, 1], [9, -8], [9, -1]]

# (the lines after four declarations, the reason line 5 is refused for)
HEAD = "statement a\nstatement b\nreal x\nreal y\n"
UNREAD = [
    ("a", "neither a declaration nor a claim"),
    ("real x", "x is declared twice"),
    ("a: x <= 1", "a is declared twice"),
    ("c: z <= 1", "z is not declared"),
    ("c: c", "c is not declared"),
    ("c: 2 a <= 1", "a is a statement, not a number"),
    ("c: 1/0 x <= 1", "1/0 is not a number"),
    ("c: x", "a comparison needs one of <= < >= > = !="),
    ("c: (x + 1) <= 2", "a comparison needs one of <= < >= > = !="),
    ("real and", "and is not a name"),
    ("real 2", "2 is not a name"),
    ("real z w", "unexpected w"),
    ("c: a iff b iff a", "unexpected iff"),
    ("c: 2 x y <= 1", "unexpected y"),
    ("c: (a", "unexpected end of line"),
    ("c: " + "not " * 64 + "a", "nested deeper than 64"),
    ("c: " + "(" * 65 + "a" + ")" * 65, "nested deeper than 64"),
    ("c: a\tand b", "a control character"),
    ("c: a\r", "a control character"),
]


def truths(found, statements, point):
    """The truth of every variable at a point, from the rows and the clauses alone: each definition takes the one
    truth its clauses allow. Place 0 is not a variable."""
    count, base, definitions, listed, _ = found
    truth = [None, *statements]
    for a, beta, strict in base:
        total = sum((F(c) * F(v) for c, v in zip(a, point)), F(0))
        truth.append(total < beta if strict else total <= beta)
    assert len(truth) == 1 + count + len(base)
    for _ in range(definitions):
        d = len(truth)
        own = [c for c in listed if max(map(abs, c)) == d]
        fits = [t for t in (False, True)
                if all(any((t if abs(l) == d else truth[abs(l)]) == (l > 0) for l in c) for c in own)]
        assert len(fits) == 1, (d, fits)
        truth.append(fits[0])
    assert all(any(truth[abs(l)] == (l > 0) for l in c) for c in listed)
    return truth


class TheText(unittest.TestCase):
    def test_each_text_has_its_canonical_text_and_the_digest_hashlib_gives(self):
        for text, length, pinned in DIGESTS:
            with self.subTest(text=text):
                tidy = canonical(text)
                self.assertEqual(tidy, text)
                self.assertEqual(len(tidy.encode()), length)
                self.assertEqual(digest(text), pinned)
                self.assertEqual(hashlib.sha256(tidy.encode()).hexdigest(), pinned)

    def test_a_loose_text_reads_to_the_one_canonical_text(self):
        self.assertEqual(canonical(LOOSE), TIDY)
        self.assertEqual(canonical(canonical(LOOSE)), TIDY)
        self.assertEqual(digest(LOOSE), digest(TIDY))
        self.assertEqual(canonical("real x\na:0.50x>=-x+2/4"), "real x\na: 1/2 x >= -x + 1/2\n")
        self.assertEqual(canonical("statement p\nstatement q\nreal x\nc:(p and q)and not(x-1>=-x)\n"),
                         "statement p\nstatement q\nreal x\nc: (p and q) and not x - 1 >= -x\n")
        self.assertEqual(canonical("statement é\nreal ２\nc: é or 3２<=1"), "statement é\nreal ２\nc: é or 3 ２ <= 1\n")
        for text in ("", "\n", "   \n\n  "):
            self.assertEqual(canonical(text), "")
        self.assertNotEqual(digest("real x\nreal y\na: 1/2 y + x >= 1/2\n"), digest(TIDY))

    def test_the_ends_of_the_numbers_read_and_are_written_back(self):
        self.assertEqual(canonical(ENDS), ENDS)
        ends = f"real x\na: {LOW} x + {TOP} - {TOP} x >= {LOW}\nb: {TOP} = {TOP} x\n"
        self.assertEqual(canonical(ends), ends)
        self.assertEqual(value(ends, [], [0]), [True, False])
        with self.assertRaises(GrammarError) as caught:
            canonical(f"real x\na: {TOP + 1} x <= 0\nb: x <= {LOW - 1}\n")
        self.assertEqual(caught.exception.errors, [(2, f"{TOP + 1} is not a number"), (3, f"{LOW - 1} is not a number")])


class TheAnswers(unittest.TestCase):
    def test_the_worked_text_answers_at_an_assignment(self):
        self.assertEqual(value(T1, [True], [30, 50]), [False, False, True, False])
        self.assertEqual(value(T1, [False], [2, F(1, 2)]), [True, False, True, True])
        self.assertEqual(value(T1, [False], [2, 1]), [True, False, True, False])
        self.assertEqual(value("", [], []), [])
        self.assertEqual(value("real x\na: 2 x = 1\n", [], [F(1, 2)]), [True])

    def test_the_worked_text_has_its_rows_and_clauses(self):
        self.assertEqual(clauses(T1), (1, T1_ROWS, 3, T1_CLAUSES, [2, -3, 7, -9]))
        found = clauses(T1)
        self.assertTrue(all(type(v) is F for a, beta, _ in found[1] for v in (*a, beta)))
        self.assertEqual(clauses(T3), (0, [([1], 25, False), ([1], 32, True)], 0, [], [1, -2]))
        self.assertEqual(clauses(""), (0, [], 0, [], []))
        self.assertEqual(clauses(LOOSE), (0, [([2, 1], 1, True)], 0, [], [-1]))
        self.assertEqual(clauses("real x\nreal y\na: -1/2 x + 1/3 y < 1/4\n"), (0, [([3, -2], F(-3, 2), False)], 0, [], [-1]))
        self.assertEqual(clauses(f"real x\na: {TOP} x <= 0\n"), (0, [([1], 0, False)], 0, [], [1]))
        same = (0, [([0], 1, False)], 0, [], [1])
        self.assertEqual(clauses("real x\na: x + 1 <= x + 2\n"), same)
        self.assertEqual(clauses("real x\na: 2 x + 2 <= 2 x + 4\n"), same)
        self.assertEqual(clauses("real x\na: x = 1\nb: 2 != 2 x\n"),
                         (0, [([1], 1, False), ([1], 1, True)], 2,
                          [[-3, 1], [-3, -2], [3, -1, 2], [-4, 2, -1], [4, -2], [4, 1]], [3, 4]))
        self.assertEqual(clauses("statement p\nstatement q\nreal x\na: p and q and x <= 1\nb: p iff x <= 1\n"),
                         (2, [([1], 1, False)], 2,
                          [[-4, 1], [-4, 2], [-4, 3], [4, -1, -2, -3], [-5, -1, 3], [-5, 1, -3], [5, 1, 3], [5, -1, -3]],
                          [4, 5]))

    def test_the_rows_of_literals_are_what_the_linear_program_takes(self):
        found, strict = rows(T3, [1, -2])
        self.assertEqual((found, strict), ([([1], 25), ([-1], -32)], [False, False]))
        self.assertEqual(feasible(found, strict), ("none", [1, 1]))
        other, marks = rows(T3, [-1, 2])
        self.assertEqual((other, marks), ([([-1], -25), ([1], 32)], [True, True]))
        self.assertEqual(feasible(other, marks)[0], "point")
        self.assertEqual(rows(T1, []), ([], []))
        self.assertEqual(rows(T1, [6, -5]), ([([2, -3], 1), ([-2, 3], -1)], [True, True]))

    def test_the_clauses_are_the_claims_at_every_point_of_a_grid(self):
        # Apart from the library's own answers: each claim's literal, read from the rows at the point and the one
        # truth of each definition, against value.
        texts = [T1, "statement p\nstatement q\nreal x\nreal y\n"
                     "a: p iff x + y != 1\nb: (p implies q) and not (x = y or 2 x - y > 1/2)\nc: p or q or x <= y\n"]
        grid = [F(k, 2) for k in range(-3, 4)]
        for text in texts:
            found = clauses(text)
            statements = found[0]
            first = [(x, y) for x in grid for y in grid] if text is not T1 else [(n, x) for n in (-2, 0, 24, 25, 32, 33) for x in (*grid, 100)]
            for point in first:
                for given in itertools.product([False, True], repeat=statements):
                    truth = truths(found, given, point)
                    tops = [truth[abs(l)] == (l > 0) for l in found[4]]
                    self.assertEqual(tops, value(text, list(given), list(point)), (text, given, point))
                    literals = [s * v for v in range(statements + 1, statements + 1 + len(found[1])) for s in (1, -1)]
                    for literal, (a, beta), strict in zip(literals, *rows(text, literals)):
                        total = sum((c * v for c, v in zip(a, point)), F(0))
                        self.assertEqual(total < beta if strict else total <= beta, truth[abs(literal)] == (literal > 0))


class TheRefusals(unittest.TestCase):
    def test_every_unreadable_line_is_reported_with_its_number_and_reason(self):
        with self.assertRaises(GrammarError) as caught:
            canonical("real x\nc: y <= 1\nreal x\nd: x <\n")
        self.assertEqual(caught.exception.errors,
                         [(2, "y is not declared"), (3, "a declaration after a claim"), (4, "unexpected end of line")])
        for line, reason in UNREAD:
            for call in (canonical, digest, clauses, lambda t: value(t, [], []), lambda t: rows(t, [1 << 40])):
                with self.subTest(line=line), self.assertRaises(GrammarError) as caught:
                    call(f"{HEAD}{line}\n")
                self.assertEqual(caught.exception.errors, [(5, reason)])

    def test_a_text_past_the_limit_is_refused_before_it_is_read(self):
        self.assertEqual(canonical(" " * LIMIT), "")
        with self.assertRaises(OutsideDomain) as caught:
            canonical(" " * (LIMIT + 1))
        self.assertEqual((caught.exception.operation, caught.exception.reason),
                         ("reading claims", "a text of 1048577 bytes is over 1048576"))
        with self.assertRaises(OutsideDomain) as caught:
            digest("real x\na: " + "0.1+" * 200_000 + "x <= 1\n")
        self.assertEqual(caught.exception.reason, "the value's text is over 1048576 bytes")

    def test_an_assignment_that_does_not_fit_is_refused(self):
        for statements, numbers, reason in [
            ([True], [F(1, 2), 0], "n is whole and was given 1/2"),
            ([], [1, 0], "0 truths for 1 declared statements"),
            ([True, True], [1, 0], "2 truths for 1 declared statements"),
            ([True], [1], "1 numbers for 2 declared numbers"),
        ]:
            with self.subTest(reason=reason), self.assertRaises(OutsideDomain) as caught:
                value(T1, statements, numbers)
            self.assertEqual(caught.exception.reason, reason)
        with self.assertRaises(InexactRefused):
            value(T1, [True], [1, 0.5])
        with self.assertRaises(Overflow):
            value(ENDS, [], [2])
        self.assertEqual(value(ENDS, [], [1]), [True])
        with self.assertRaises(Overflow):
            value("real x\na: x <= 1\n", [], [1 << 127])

    def test_a_number_past_128_bits_in_the_normal_form_is_refused(self):
        for text in (ENDS, f"real x\na: {TOP} x + {TOP} x <= 0\n", f"real x\na: 1/{TOP} x <= {TOP}\n"):
            with self.subTest(text=text), self.assertRaises(Overflow) as caught:
                clauses(text)
            self.assertEqual(caught.exception.operation, "reading claims")
        edge = f"real x\nreal y\na: x {LOW} y <= 0\n"
        self.assertEqual(rows(edge, [1]), ([([1, LOW], 0)], [False]))
        with self.assertRaises(Overflow):
            rows(edge, [-1])

    def test_a_literal_that_is_no_base_row_is_refused(self):
        for literals, refused in [([3], 3), ([0], 0), ([1, -3], -3), ([1 << 31], 1 << 31), ([-(1 << 31)], -(1 << 31)),
                                  ([-(1 << 31) - 1], -(1 << 31) - 1), ([0, 1 << 40], 0), ([1, 1 << 40, 0], 1 << 40)]:
            with self.subTest(literals=literals), self.assertRaises(OutsideDomain) as caught:
                rows(T3, literals)
            self.assertEqual((caught.exception.operation, caught.exception.reason),
                             ("reading claims", f"{refused} is not a base row"))
        for literal in (1, 7, 9, 10):
            with self.subTest(literal=literal), self.assertRaises(OutsideDomain):
                rows(T1, [literal])
        with self.assertRaises(OutsideDomain) as caught:
            rows(T3, [1] * LIMIT)
        self.assertEqual(caught.exception.reason, "1048576 rows of 1 numbers are over 1048576 cells")
        with self.assertRaises(Overflow):
            rows(T3, [1 << 127])
        with self.assertRaises(OutsideDomain):
            rows(T3, [True])

    def test_the_base_rows_are_held_to_the_limit_of_cells(self):
        def text(claims):
            return "".join(f"real x{j}\n" for j in range(1024)) + "".join(f"c{j}: x{j} <= 1\n" for j in range(claims))

        with self.assertRaises(OutsideDomain) as caught:
            clauses(text(1024))
        self.assertEqual(caught.exception.reason, "1024 rows of 1024 numbers are over 1048576 cells")
        found = clauses(text(1023))
        self.assertEqual((len(found[1]), len(found[1][0][0]), found[4]), (1023, 1024, list(range(1, 1024))))


def load_reference():
    """The reference, loaded by its path: it is no part of any package."""
    spec = importlib.util.spec_from_file_location("reference_logic", Path(__file__).resolve().parent / "reference" / "logic.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


reference = load_reference()

RELATIONS = ["<=", "<", ">=", ">", "=", "!="]
P, Q = ("statement", "p"), ("statement", "q")
PQX = [("statement", "p"), ("statement", "q"), ("real", "x")]
XY = [("real", "x"), ("real", "y")]


def as_built(found):
    """The package's clauses in the reference's form: a row's coefficients as a tuple."""
    count, base, definitions, listed, tops = found
    return count, [(tuple(a), beta, strict) for a, beta, strict in base], definitions, listed, tops


def formulas(leaves, depth):
    """Every formula of at most the depth over the leaves, `and` and `or` of two parts."""
    found = list(leaves)
    for _ in range(depth - 1):
        found = (list(leaves) + [("not", f) for f in found]
                 + [(kind, [f, g]) for kind in ("and", "or") for f in found for g in found]
                 + [(kind, f, g) for kind in ("implies", "iff") for f in found for g in found])
    return found


def broken(first, definitions, listed, tops, declarations, claims):
    """Whether clauses and tops fail the law of the clauses at some truth of the first variables: a definition
    left with no value or with two, or a claim's literal that is not the claim."""
    for truth in itertools.product([False, True], repeat=first):
        full = reference.sole_extension(first, definitions, listed, list(truth))
        if full is None:
            return True
        if [full[abs(l) - 1] == (l > 0) for l in tops] != reference.claim_truths(declarations, claims, list(truth)):
            return True
    return False


class TheReference(unittest.TestCase):
    """The package held to the reference written apart (tests/reference/logic.py)."""

    def held(self, declarations, claims, every=False):
        """One value: its text is canonical, its clauses are the reference's item for item, they are within their
        size, and at every truth of the statements and the base rows the definitions have one truth, in which each
        claim's literal is the claim."""
        text = reference.render(declarations, claims)
        self.assertEqual(canonical(text), text)
        self.assertEqual(digest(text), reference.digest(declarations, claims))
        found = as_built(clauses(text))
        self.assertEqual(found, reference.clauses(declarations, claims), text)
        count, base, definitions, listed, tops = found
        first = count + len(base)
        self.assertLessEqual(len(listed), 4 * sum(reference.nodes(f) for _, f in claims), text)
        self.assertTrue(all(1 <= abs(l) <= first + definitions for clause in listed for l in clause), text)
        for truth in itertools.product([False, True], repeat=first):
            full = reference.sole_extension(first, definitions, listed, list(truth))
            self.assertIsNotNone(full, (text, truth))
            if every:
                self.assertEqual(reference.extensions(first, definitions, listed, list(truth)), [full], (text, truth))
            self.assertEqual([full[abs(l) - 1] == (l > 0) for l in tops],
                             reference.claim_truths(declarations, claims, list(truth), base), (text, truth))
        return text, found

    def test_every_formula_of_depth_three_has_the_references_clauses_and_one_truth_of_its_definitions(self):
        leaves = [P, Q, ("compare", [(1, "x")], "<=", [(1, None)])]
        every = formulas(leaves, 3)
        self.assertEqual(len(every), 7101)
        for f in every:
            self.held(PQX, [("c", f)])

    def test_every_formula_of_depth_two_over_each_relation_has_exactly_one_truth_of_its_definitions(self):
        # Here every truth of the definitions is tried, so "exactly one" rests on no order among them.
        count = 0
        for relation in RELATIONS:
            for other in RELATIONS:
                leaves = [P, ("compare", [(2, "x"), (-1, None)], relation, [(F(1, 2), "x")]),
                          ("compare", [(3, None)], other, [(-4, "x"), (1, "x")])]
                for f in formulas(leaves, 2):
                    self.held(PQX, [("c", f)], every=True)
                    count += 1
        self.assertEqual(count, 36 * 42)
        # Several claims in one text share their base rows and number their definitions on.
        claims = [(f"c{k}", f) for k, f in enumerate(formulas([P, Q, ("compare", [(1, "x")], "=", [(1, None)])], 2))]
        text, found = self.held(PQX, claims[:14], every=False)
        self.assertEqual(len(found[1]), 2)

    def test_every_small_comparison_is_its_literal_and_its_rows_at_every_point_of_a_grid(self):
        grid = [F(k, 2) for k in range(-4, 5)]
        small = range(-2, 3)
        checks = 0
        for c1, c2, c3 in itertools.product(small, repeat=3):
            claims = []
            for relation in RELATIONS:
                claims.append((f"a{len(claims)}", ("compare", [(c1, "x"), (c2, "y")], relation, [(c3, None)])))
                claims.append((f"a{len(claims)}", ("compare", [(c1, "x")], relation, [(c2, "y"), (c3, None)])))
            text = reference.render(XY, claims)
            self.assertEqual(canonical(text), text)
            found = as_built(clauses(text))
            self.assertEqual(found, reference.clauses(XY, claims), text)
            count, base, definitions, listed, tops = found
            self.assertEqual(count, 0)
            literals = [sign * v for v in range(1, len(base) + 1) for sign in (1, -1)]
            asked, marks = rows(text, literals)
            self.assertEqual((asked, marks), reference.rows_of(0, base, literals), text)
            for point in itertools.product(grid, repeat=2):
                truth = [reference.met(a, beta, strict, point) for a, beta, strict in base]
                full = reference.sole_extension(len(base), definitions, listed, truth)
                self.assertIsNotNone(full, (text, point))
                answers = value(text, [], list(point))
                self.assertEqual(answers, reference.value(XY, claims, [], point), (text, point))
                self.assertEqual([full[abs(l) - 1] == (l > 0) for l in tops], answers, (text, point))
                checks += len(answers)
                for literal, (a, beta), strict in zip(literals, asked, marks):
                    self.assertEqual(reference.met(a, beta, strict, point), truth[abs(literal) - 1] == (literal > 0),
                                     (text, point, literal))
        self.assertEqual(checks, 121500)

    def test_values_drawn_by_seed_keep_their_text_their_answers_and_their_clauses(self):
        rng = random.Random(20261224)
        declarations = [("statement", "p"), ("real", "x"), ("statement", "q"), ("whole", "n"), ("real", "y")]

        def side():
            return [(F(rng.randint(-6, 6), rng.randint(1, 4)), rng.choice(["x", "n", "y", None]))
                    for _ in range(rng.randint(1, 3))]

        def drawn(depth):
            kind = rng.choice(["statement", "compare"] if depth == 1 else
                              ["statement", "compare", "not", "and", "or", "implies", "iff"])
            if kind == "statement":
                return rng.choice([P, Q])
            if kind == "compare":
                return ("compare", side(), rng.choice(RELATIONS), side())
            if kind == "not":
                return ("not", drawn(depth - 1))
            if kind in ("and", "or"):
                return (kind, [drawn(depth - 1) for _ in range(rng.randint(2, 4))])
            return (kind, drawn(depth - 1), drawn(depth - 1))

        for _ in range(2000):
            claims = [(f"c{k}", drawn(rng.randint(1, 5))) for k in range(rng.randint(1, 3))]
            text = reference.render(declarations, claims)
            self.assertEqual(canonical(text), text)
            self.assertEqual(digest(text), reference.digest(declarations, claims))
            self.assertEqual(as_built(clauses(text)), reference.clauses(declarations, claims), text)
            statements = [rng.random() < 0.5, rng.random() < 0.5]
            numbers = [F(rng.randint(-8, 8), rng.randint(1, 3)), F(rng.randint(-3, 3)), F(rng.randint(-8, 8), 2)]
            self.assertEqual(value(text, statements, numbers),
                             reference.value(declarations, claims, statements, numbers), (text, statements, numbers))

    def test_the_two_gates_the_account_gives_are_the_clauses_of_and_and_or(self):
        # The article "Tseytin transformation" of the English Wikipedia (read 2026-12-24): for C = A·B
        # "(A‾∨B‾∨C)∧(A∨C‾)∧(B∨C‾)", for C = A+B "(A∨B∨C‾)∧(A‾∨C)∧(B‾∨C)"; A and B are 1 and 2, C is 3.
        def gate(join):
            count, base, definitions, listed, tops = clauses(f"statement a\nstatement b\nc: a {join} b\n")
            self.assertEqual((count, base, definitions, tops), (2, [], 1, [3]))
            return sorted(sorted(clause) for clause in listed)

        self.assertEqual(gate("and"), sorted(sorted(c) for c in [[-1, -2, 3], [1, -3], [2, -3]]))
        self.assertEqual(gate("or"), sorted(sorted(c) for c in [[1, 2, -3], [-1, 3], [-2, 3]]))
        # Each join adds at most two clauses more than its parts: an iff of two parts adds four.
        self.assertEqual(len(clauses("statement a\nstatement b\nc: a iff b\n")[3]), 4)

    def test_a_changed_clause_or_literal_breaks_the_law_and_the_true_ones_keep_it(self):
        # The control first: the clauses the package gives for the worked text keep the law at all 64 truths.
        declarations = [("whole", "n"), ("real", "x"), ("statement", "p")]
        claims = [("c1", ("compare", [(1, "n")], "<=", [(25, None)])),
                  ("c2", ("compare", [(1, "n")], ">=", [(32, None)])),
                  ("c3", ("implies", ("statement", "p"), ("compare", [(1, "x")], "<", [(100, None)]))),
                  ("c4", ("not", ("or", [("compare", [(2, "n"), (-3, "x")], "=", [(1, None)]), ("statement", "p")])))]
        self.assertEqual(reference.render(declarations, claims), T1)
        count, base, definitions, listed, tops = clauses(T1)
        first = count + len(base)
        self.assertFalse(broken(first, definitions, listed, tops, declarations, claims))
        forged = 0
        for k, clause in enumerate(listed):
            self.assertTrue(broken(first, definitions, listed[:k] + listed[k + 1:], tops, declarations, claims), k)
            forged += 1
            for j in range(len(clause)):
                turned = clause[:j] + [-clause[j]] + clause[j + 1:]
                self.assertTrue(broken(first, definitions, listed[:k] + [turned] + listed[k + 1:], tops, declarations, claims), (k, j))
                forged += 1
        for j in range(len(tops)):
            self.assertTrue(broken(first, definitions, listed, tops[:j] + [-tops[j]] + tops[j + 1:], declarations, claims), j)
            forged += 1
        self.assertTrue(broken(first, definitions, listed, [tops[1], tops[0], *tops[2:]], declarations, claims))
        self.assertEqual(forged, 9 + 21 + 4)


if __name__ == "__main__":
    unittest.main()
