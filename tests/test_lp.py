"""Rows with strict ones from Python (LP-STRICT): the worked systems give the answers the crate's tests pin, each
answer is checked by verify_feasible and, apart from it, by Fractions; a forged answer is given its reasons word for
word; the canonical bytes and their digests are the ones hashlib gives; and every refusal crosses with its variant.

Each value is the one the npm package's tests pin, so the three languages are held to the same answers.

A second class holds the package to a plain reference written apart (tests/reference/lp.py): every system of one
or two unknowns and up to three rows over -1, 0 and 1 with every marking is decided as Fourier-Motzkin elimination
decides it and with the largest gap elimination finds; the checker gives the reference's reasons word for word on
grids of answers and on answers forged one field at a time; no system of up to two rows has passing answers of both
kinds among those grids; and each changed byte of an answer reads as the reference reads it.
"""

import functools
import hashlib
import importlib.util
import itertools
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.ground.lp import (
    feasible,
    feasible_bytes,
    feasible_digest,
    feasible_read,
    verify_feasible,
)

TOP = (1 << 127) - 1
LOW = -(1 << 127)

# The one system the source states, to be shown to have no point: Dantzig 1963, p. 144, problem 7, each relation
# multiplied by -1.
DANTZIG = [([-1, 1], -2), ([1, -1], 1), ([-1, 0], 0), ([0, -1], 0)]
BETWEEN = [([1], 25), ([-1], -32)]
EDGE = [([1], 1), ([-1], -1)]
OPEN = [([1], 1), ([-1], 0)]
CORNER = [([1, 1], 2), ([-1, 0], -1), ([0, -1], -1)]

# (rows, marks, the answer)
CASES = [
    (DANTZIG, [False] * 4, ("none", [1, 1, 0, 0])),
    (DANTZIG, [True] * 4, ("none", [F(1, 2), F(1, 2), 0, 0])),
    (BETWEEN, [False, False], ("none", [1, 1])),
    (EDGE, [True, True], ("none", [F(1, 2), F(1, 2)])),
    (EDGE, [False, False], ("point", [1], 1)),
    (EDGE, [True, False], ("none", [1, 1])),
    (OPEN, [True, True], ("point", [F(1, 2)], F(1, 2))),
    ([], [], ("point", [], 1)),
    ([([], 0)], [True], ("none", [1])),
    ([([], 0)], [False], ("point", [], 1)),
    ([([], -1)], [False], ("none", [1])),
    (CORNER, [True, False, False], ("none", [1, 1, 1])),
    (CORNER, [False, False, False], ("point", [1, 1], 1)),
    ([([1], 0), ([-1], -1)], [True, True], ("none", [F(1, 2), F(1, 2)])),
    ([([1], F(1, 3)), ([-1], F(-1, 4))], [True, True], ("point", [F(7, 24)], F(1, 24))),
    ([([0], 0)], [True], ("none", [1])),
    ([([TOP], TOP)], [True], ("point", [F(TOP - 1, TOP)], 1)),
    ([([1], TOP), ([-1], -TOP)], [False, False], ("point", [TOP], 1)),
    ([([1], TOP), ([-1], -TOP)], [True, False], ("none", [1, 1])),
    ([([1], LOW)], [False], ("point", [LOW], 1)),
    ([([2], TOP), ([-2], -TOP)], [False, False], ("point", [F(TOP, 2)], 1)),
]

# (an answer, the length of its bytes, their header, their digest)
BYTES = [
    (("none", [1, 1]), 80, b"feasible none 2\n", "f4a52b0fb2b43aaad7ff344dd02c1cd624585dd13be1d69d09f9ba653703c76c"),
    (("point", [F(1, 2)], F(1, 2)), 88, b"feasible point 1       \n",
     "d42f7d5b353a9a950d47f8981253e23a8e03c6cdc452a3e7d802025cf5e3b7db"),
    (("point", [], 1), 56, b"feasible point 0       \n", "c67006a67b6f584bd15ae8e84bf9589106e1db8d40c338a74ce6d47d602120cd"),
    (("point", [LOW], 1), 88, b"feasible point 1       \n",
     "3446534c41ceb30648cb9ef472e739a9b713e72cbf4e96e397fbe95a803edf69"),
    (("none", []), 16, b"feasible none 0\n", "99209302dd1bcae9d29bfd07cf8a64dd4519fea34dbfb12ea64bcaa9817c7b21"),
]


def holds(rows, strict, answer):
    """Whether the answer proves what it says, by Fractions alone and apart from verify_feasible."""
    width = len(rows[0][0]) if rows else 0
    if len(answer[1]) != (width if answer[0] == "point" else len(rows)):
        return False
    if answer[0] == "point":
        _, x, gap = answer
        at = [sum(F(c) * v for c, v in zip(a, x)) for a, _ in rows]
        return gap > 0 and all(ax + (gap if mark else 0) <= b for ax, (_, b), mark in zip(at, rows, strict))
    _, y = answer
    combined = [sum(F(v) * a[j] for v, (a, _) in zip(y, rows)) for j in range(width)]
    total = sum(F(v) * b for v, (_, b) in zip(y, rows))
    used = any(mark and v > 0 for v, mark in zip(y, strict))
    return all(v >= 0 for v in y) and not any(combined) and (total < 0 or (total == 0 and used))


def written(answer):
    """The canonical bytes of an answer, written here from their description."""
    numbers = list(answer[1]) + ([answer[2]] if answer[0] == "point" else [])
    head = f"feasible {answer[0]} {len(answer[1])}"
    head += " " * (-(len(head) + 1) % 8) + "\n"
    body = b"".join(F(v).numerator.to_bytes(16, "little", signed=True) + F(v).denominator.to_bytes(16, "little", signed=True)
                    for v in numbers)
    return head.encode() + body


class StrictRows(unittest.TestCase):
    def test_the_worked_systems_give_their_answers_each_proved(self):
        for rows, strict, want in CASES:
            answer = feasible(rows, strict)
            self.assertEqual(answer, want, (rows, strict))
            self.assertEqual(verify_feasible(rows, strict, answer), [], (rows, strict))
            self.assertTrue(holds(rows, strict, answer), (rows, strict))
            self.assertTrue(all(type(v) is F for v in answer[1]), answer)

    def test_every_number_comes_back_a_fraction_and_goes_in_as_an_int_or_a_fraction(self):
        tag, x, gap = feasible([([F(1)], F(1, 3)), ([-1], F(-1, 4))], [True, True])
        self.assertEqual((tag, x, gap), ("point", [F(7, 24)], F(1, 24)))
        self.assertTrue(type(gap) is F and type(x[0]) is F)

    def test_the_gap_is_the_largest_up_to_one(self):
        for rows, strict in ((OPEN, [True, True]), ([([1], F(1, 3)), ([-1], F(-1, 4))], [True, True])):
            _, _, gap = feasible(rows, strict)
            self.assertTrue(0 < gap < 1)
            lowered = [(a, b - gap - F(1, 1000)) for a, b in rows]
            self.assertEqual(feasible(lowered, [False, False]), ("none", [1, 1]))

    def test_a_forged_answer_is_given_its_reasons_word_for_word(self):
        no, first = [False, False], [True, False]
        for rows, strict, answer, reasons in (
            (BETWEEN, no, ("none", [-1, -1]),
             ["y[0] = -1 is negative", "y[1] = -1 is negative", "Σ y_r β_r = 7 is above zero"]),
            (BETWEEN, no, ("none", [1, 2]), ["the rows combined by y are not 0"]),
            (OPEN, no, ("none", [1, 1]), ["Σ y_r β_r = 1 is above zero"]),
            (EDGE, no, ("none", [1, 1]), ["Σ y_r β_r = 0 and y uses no strict row"]),
            (EDGE, first, ("none", [0, 0]), ["Σ y_r β_r = 0 and y uses no strict row"]),
            (BETWEEN, no, ("point", [25], 1), ["x does not meet row 1: a · x = -25 > -32"]),
            (EDGE, first, ("point", [1], 1), ["x does not meet strict row 0 by the gap: a · x + gap = 2 > 1"]),
            (EDGE, no, ("point", [1], 0), ["the gap 0 is not above zero"]),
            (EDGE, no, ("point", [1], F(-1, 2)), ["the gap -1/2 is not above zero"]),
            (EDGE, no, ("point", [1, 1], 1), ["x has 2 entries for 1 variables"]),
            (EDGE, no, ("none", [1]), ["y has 1 entries for 2 rows"]),
            (BETWEEN, no, ("none", [2, 2]), []),
            (OPEN, [True, True], ("point", [F(1, 4)], F(1, 4)), []),
        ):
            self.assertEqual(verify_feasible(rows, strict, answer), reasons, (rows, strict, answer))
            self.assertEqual(holds(rows, strict, answer), not reasons, (rows, strict, answer))

    def test_an_answer_that_does_not_read_is_a_reason_to_the_checker_and_a_refusal_to_the_bytes(self):
        for unread, reason in (
            ("point", "the answer is not a tuple"),
            ((), "the answer is empty"),
            ((1, [1]), "the answer's tag is not text"),
            (("maybe", [1]), 'an answer tagged "maybe"'),
            (("point", [1]), "a point answer has 2 parts, not 3"),
            (("none", [1], 1), "a none answer has 3 parts, not 2"),
            (("point", [0.5], 1), "the point of a point answer is not a list of exact numbers"),
            (("point", [1], 0.5), "the gap of a point answer is not an exact number"),
            (("none", [0.5, 1]), "the multipliers of a none answer is not a list of exact numbers"),
        ):
            self.assertEqual(verify_feasible(EDGE, [False, False], unread), [f"the answer does not read: {reason}"])
            for write in (feasible_bytes, feasible_digest):
                with self.assertRaises(OutsideDomain) as caught:
                    write(unread)
                self.assertEqual(caught.exception.operation, "rows with strict ones")
                self.assertEqual(caught.exception.reason, f"the answer does not read: {reason}")

    def test_what_rows_with_strict_ones_refuse(self):
        answer = ("none", [])
        for rows, strict, reason in (
            ([([1], 1)], [], "1 rows and 0 marks"),
            ([], [True], "0 rows and 1 marks"),
            ([([1], 1), ([1, 1], 1)], [False, False], "row 1 has 2 coefficients for 1 variables"),
            ([([1], 1), ([1, 1], 1)], [False], "2 rows and 1 marks"),
        ):
            for refused in (lambda: feasible(rows, strict), lambda: verify_feasible(rows, strict, answer)):
                with self.assertRaises(OutsideDomain) as caught:
                    refused()
                self.assertEqual((caught.exception.operation, caught.exception.reason), ("rows with strict ones", reason))
        # One row of 1,021 numbers is past the limit; one of 1,020 is decided; the checker has no limit.
        with self.assertRaises(OutsideDomain) as caught:
            feasible([([0] * 1021, 0)], [False])
        self.assertEqual(caught.exception.reason, "1 rows of 1021 numbers need more than 1048576 cells")
        self.assertEqual(feasible([([0] * 1020, 0)], [False]), ("point", [0] * 1020, 1))
        self.assertEqual(verify_feasible([([0] * 1021, 0)], [False], ("point", [0] * 1021, 1)), [])

    def test_numbers_past_128_bits_are_refused_as_overflow(self):
        for rows, strict in (([([LOW], 0)], [True]),
                             ([([TOP, 0], 1), ([0, TOP], 1), ([-1, -1], -1)], [False, False, True])):
            with self.assertRaises(Overflow):
                feasible(rows, strict)
        # The checker's sums are exact past 128 bits: a part past them is compared, never refused.
        for rows, strict, answer, reasons in (
                ([([TOP], 0)], [False], ("point", [2], 1), [f"x does not meet row 0: a · x = {2 * TOP} > 0"]),
                ([([TOP], 0), ([TOP], 0)], [False, False], ("none", [1, 1]),
                 ["the rows combined by y are not 0", "Σ y_r β_r = 0 and y uses no strict row"]),
                ([([1], TOP)], [True], ("point", [TOP], 1),
                 [f"x does not meet strict row 0 by the gap: a · x + gap = {TOP + 1} > {TOP}"]),
                ([([1], TOP), ([1], TOP)], [False, False], ("none", [1, 1]),
                 ["the rows combined by y are not 0", f"Σ y_r β_r = {2 * TOP} is above zero"])):
            self.assertEqual(verify_feasible(rows, strict, answer), reasons)
            self.assertEqual(reference.check(rows, strict, answer), reasons)
            self.assertFalse(reference.overflows(rows, strict, answer))
        # TOP/2 - TOP over the common denominator 2 passes 128 bits and is still exact; by two halves the rows are
        # refuted.
        between = [([1], TOP), ([-1], -TOP)]
        self.assertEqual(verify_feasible(between, [True, False], ("none", [F(1, 2), 1])),
                         ["the rows combined by y are not 0"])
        self.assertEqual(verify_feasible(between, [True, False], ("none", [F(1, 2), F(1, 2)])), [])
        # A part of a sum may pass 128 bits where the whole fits: the whole is what is compared.
        wide = [([TOP, TOP, -TOP], TOP)]
        self.assertEqual(verify_feasible(wide, [False], ("point", [1, 1, 1], 1)), [])
        self.assertEqual(verify_feasible(wide, [False], ("point", [1, -1, 1], 1)), [])
        # Every answer feasible gives is passed, where a product of the checker's passes 128 bits.
        for rows, strict in (([([0, 1], LOW), ([1 << 126, -1], TOP)], [False, True]),
                             ([([1 << 62, 1 << 62], 1 << 62), ([TOP, 0], (1 << 64) - 1)], [False, False])):
            answer = feasible(rows, strict)
            self.assertEqual(answer[0], "point")
            self.assertEqual(verify_feasible(rows, strict, answer), [])
            self.assertEqual(reference.check(rows, strict, answer), [])
        # The rows are taken in one order of their own: turned round, they are decided the same.
        for rows, strict in (([([1], 0), ([LOW], 0)], [False, False]),
                             ([([0], LOW), ([0], LOW), ([-(1 << 64)], 1 << 126), ([0], 1 << 100)],
                              [False, True, False, True])):
            given = feasible(rows, strict)
            turned = feasible(rows[::-1], strict[::-1])
            self.assertEqual(given[0], turned[0])
            self.assertEqual(given[1:], turned[1:] if given[0] == "point" else (turned[1][::-1],))
        # A number that no 128 bits hold does not cross at all.
        with self.assertRaises(Overflow):
            feasible([([1 << 127], 0)], [False])

    def test_a_mark_that_is_not_true_or_false_is_refused_as_outside_the_domain(self):
        # As JavaScript refuses it: OutsideDomain under the marks' own name, never a TypeError of the binding's.
        for strict, reason in (([1], "1 is not True or False"), ([None], "None is not True or False"),
                               (["yes"], "'yes' is not True or False"), ("ab", "'ab' is not a list")):
            for run in (lambda: feasible([([1], 1)], strict),
                        lambda: verify_feasible([([1], 1)], strict, ("point", [0], 1))):
                with self.assertRaises(OutsideDomain) as caught:
                    run()
                self.assertEqual((caught.exception.operation, caught.exception.reason),
                                 ("the marks of strict rows", reason))
        answer = feasible([([1], 1)], (True,))
        self.assertEqual((answer[0], verify_feasible([([1], 1)], (True,), answer)), ("point", []))

    def test_the_bytes_and_digests_are_the_ones_stated(self):
        for answer, length, header, digest in BYTES:
            data = feasible_bytes(answer)
            self.assertIs(type(data), bytes)
            self.assertEqual((len(data), data[:len(header)]), (length, header), answer)
            self.assertEqual(data, written(answer), answer)
            self.assertEqual(feasible_digest(answer), digest, answer)
            self.assertEqual(hashlib.sha256(data).hexdigest(), digest, answer)
            self.assertEqual(feasible_read(data), answer)
        for rows, strict, answer in CASES:
            data = feasible_bytes(answer)
            self.assertEqual(data, written(answer))
            self.assertEqual(feasible_read(data), answer)
            self.assertEqual(feasible_digest(answer), hashlib.sha256(data).hexdigest())

    def test_bytes_that_are_not_exactly_an_answers_are_refused(self):
        good = feasible_bytes(("point", [F(1, 2)], F(1, 2)))
        pair = lambda num, den: num.to_bytes(16, "little", signed=True) + den.to_bytes(16, "little", signed=True)  # noqa: E731
        bad = [b"", b"feasible none 1\n", b"feasible none 99999999999999999999999\n", b"feasible none 0 \n",
               b"feasible none 00\n", b"feasible some 0\n", good[:-1], good + b"\0",
               good[:24] + pair(2, 4) + good[56:], good[:24] + pair(1, 0) + good[56:],
               good[:24] + pair(-1, -2) + good[56:], good[:24] + pair(LOW, -1) + good[56:]]
        for data in bad:
            with self.assertRaises(OutsideDomain) as caught:
                feasible_read(data)
            self.assertEqual(caught.exception.operation, "reading an answer for rows with strict ones")
        self.assertEqual(feasible_read(good[:24] + pair(1, 2) + good[56:]), ("point", [F(1, 2)], F(1, 2)))
        # No single changed byte reads as an answer written in other bytes.
        for at in range(len(good)):
            for value in (0, 1, 2, 0x20, 0x30, 0x80, 0xFF):
                if good[at] == value:
                    continue
                changed = good[:at] + bytes([value]) + good[at + 1:]
                try:
                    answer = feasible_read(changed)
                except OutsideDomain:
                    continue
                self.assertEqual(feasible_bytes(answer), changed, (at, value))

    def test_the_decision_keeps_its_laws_over_seeded_systems(self):
        state = 20261224
        def draw(lo, hi):
            nonlocal state
            state = (state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
            return lo + (state >> 33) % (hi - lo + 1)
        kinds = {"point": 0, "none": 0}
        for _ in range(400):
            n, m = draw(1, 3), draw(0, 6)
            rows = [([draw(-3, 3) for _ in range(n)], draw(-4, 4)) for _ in range(m)]
            strict = [draw(0, 1) == 1 for _ in range(m)]
            answer = feasible(rows, strict)
            kinds[answer[0]] += 1
            self.assertEqual(verify_feasible(rows, strict, answer), [], (rows, strict))
            self.assertTrue(holds(rows, strict, answer), (rows, strict, answer))
            self.assertEqual(feasible_read(feasible_bytes(answer)), answer)
            if answer[0] == "point":
                self.assertTrue(0 < answer[2] <= 1)
                self.assertTrue(answer[2] == 1 or any(strict))
            else:
                self.assertTrue(len(answer[1]) == m and min(answer[1]) >= 0 and max(answer[1]) > 0)
                # A row marked strict never turns no point into a point, nor does a row added.
                self.assertEqual(feasible(rows, [True] * m)[0], "none")
                self.assertEqual(feasible(rows + [([1] * n, 0)], strict + [False])[0], "none")
            # The rows turned round with their marks decide the same.
            self.assertEqual(feasible(rows[::-1], strict[::-1])[0], answer[0])
        self.assertTrue(min(kinds.values()) > 40, kinds)


def load_reference():
    """The reference, loaded by its path: it is no part of any package."""
    spec = importlib.util.spec_from_file_location("reference_lp", Path(__file__).resolve().parent / "reference" / "lp.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


reference = load_reference()


def small_rows(n):
    """Every row of n numbers over -1, 0, 1 with its right side and its mark; a row and the same row marked are
    neighbours, the unmarked one first."""
    return [(list(a), b, s) for a in itertools.product((-1, 0, 1), repeat=n) for b in (-1, 0, 1) for s in (False, True)]


def checked(case, rows, strict, answer):
    """The checker's result beside the reference's: the same reasons word for word, or Overflow exactly where a
    number of the checker's sums needs more than 4,096 limbs, which none of these reach. Returns the reasons, or
    None for an overflow."""
    if reference.overflows(rows, strict, answer):
        with case.assertRaises(Overflow, msg=(rows, strict, answer)) as caught:
            verify_feasible(rows, strict, answer)
        case.assertEqual(caught.exception.operation, "rows with strict ones")
        return None
    reasons = verify_feasible(rows, strict, answer)
    case.assertEqual(reasons, reference.check(rows, strict, answer), (rows, strict, answer))
    if not reasons:
        # An answer that passes says what elimination says: a point where there is one, none where there is none.
        case.assertEqual(reference.decide(rows, strict), answer[0] == "point", (rows, strict, answer))
    return reasons


class AgainstTheReference(unittest.TestCase):
    def test_every_small_system_is_decided_as_elimination_decides_with_its_largest_gap(self):
        count = 0
        for n in (1, 2):
            one = small_rows(n)

            @functools.lru_cache(maxsize=None)
            def judged(system):  # the order of the rows does not enter what elimination decides
                rows, strict = [(one[i][0], one[i][1]) for i in system], [one[i][2] for i in system]
                return reference.decide(rows, strict), reference.largest_gap(rows, strict)

            decided = {}
            for m in (1, 2, 3):
                for system in itertools.product(range(len(one)), repeat=m):
                    rows, strict = [(one[i][0], one[i][1]) for i in system], [one[i][2] for i in system]
                    point, gap = judged(tuple(sorted(system)))
                    self.assertEqual(point, gap is not None and gap > 0, (rows, strict))
                    answer = feasible(rows, strict)
                    count += 1
                    decided[system] = point
                    self.assertEqual(answer[0], "point" if point else "none", (rows, strict, answer))
                    self.assertEqual(verify_feasible(rows, strict, answer), [], (rows, strict, answer))
                    self.assertEqual(reference.check(rows, strict, answer), [], (rows, strict, answer))
                    if point:
                        self.assertEqual(answer[2], gap, (rows, strict, answer))
                        self.assertTrue(0 < gap <= 1, (rows, strict, answer))
                        if not any(strict):
                            self.assertEqual(gap, 1, (rows, strict))
                    else:
                        y = answer[1]
                        self.assertTrue(len(y) == m and min(y) >= 0 and max(y) > 0, (rows, strict, answer))
            # A row marked strict, or a row added, never turns no point into a point.
            for system, point in decided.items():
                if point:
                    continue
                for r, i in enumerate(system):
                    if not one[i][2]:
                        self.assertFalse(decided[system[:r] + (i + 1,) + system[r + 1:]], system)
                if len(system) < 3:
                    for i in range(len(one)):
                        self.assertFalse(decided[system + (i,)], (system, i))
        self.assertEqual(count, 166608)

    def test_seeded_systems_are_decided_as_elimination_decides(self):
        state = 9
        def draw(lo, hi):
            nonlocal state
            state = (state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
            return lo + (state >> 33) % (hi - lo + 1)
        kinds = {"point": 0, "none": 0}
        for _ in range(2000):
            n, m = draw(1, 3), draw(0, 6)
            rows = [([draw(-3, 3) for _ in range(n)], draw(-4, 4)) for _ in range(m)]
            strict = [draw(0, 1) == 1 for _ in range(m)]
            answer = feasible(rows, strict)
            kinds[answer[0]] += 1
            gap = reference.largest_gap(rows, strict)
            self.assertEqual(answer[0] == "point", reference.decide(rows, strict), (rows, strict, answer))
            self.assertEqual(answer[0] == "point", gap is not None and gap > 0, (rows, strict, answer))
            self.assertEqual(checked(self, rows, strict, answer), [], (rows, strict, answer))
            if answer[0] == "point":
                self.assertEqual(answer[2], gap, (rows, strict, answer))
            self.assertEqual(feasible_bytes(answer), reference.to_bytes(answer))
            self.assertEqual(feasible_digest(answer), reference.digest(answer))
        self.assertTrue(min(kinds.values()) > 300, kinds)

    def test_no_small_system_has_passing_answers_of_both_kinds(self):
        half = F(1, 2)
        passed = {"point": 0, "none": 0}
        for n, m, points, gaps, weights in (
            (1, 1, (-2, -1, -half, 0, half, 1, 2), (1, half, F(1, 1000)), (0, half, 1, 2)),
            (1, 2, (-2, -1, -half, 0, half, 1, 2), (1, half, F(1, 1000)), (0, half, 1, 2)),
            (2, 1, (-1, 0, half, 2), (half,), (0, half, 1, 2)),
            (2, 2, (-1, 0, half, 2), (half,), (0, 1, 2)),
        ):
            one = small_rows(n)
            for system in itertools.product(one, repeat=m):
                rows, strict = [(a, b) for a, b, _ in system], [s for _, _, s in system]
                kinds = set()
                for x in itertools.product(points, repeat=n):
                    for gap in gaps:
                        if checked(self, rows, strict, ("point", list(x), gap)) == []:
                            kinds.add("point")
                for y in itertools.product(weights, repeat=m):
                    if checked(self, rows, strict, ("none", list(y))) == []:
                        kinds.add("none")
                # Only answers of the kind elimination decides pass; in one unknown the grids are wide enough to
                # hold such an answer for every system.
                truth = "point" if reference.decide(rows, strict) else "none"
                self.assertTrue(kinds <= {truth}, (rows, strict, kinds))
                if n == 1:
                    self.assertEqual(kinds, {truth}, (rows, strict))
                for kind in kinds:
                    passed[kind] += 1
        self.assertTrue(min(passed.values()) > 500, passed)

    def test_an_answer_forged_one_field_at_a_time_is_judged_as_the_reference_judges_it(self):
        def nearer(v):  # one step towards zero, or away from it at zero: never past 128 bits
            return v - 1 if v > 0 else v + 1
        refused = held = controlled = 0
        for rows, strict, answer in CASES:
            self.assertEqual(checked(self, rows, strict, answer), [], (rows, strict))  # the control: the true one passes
            forged = []
            if answer[0] == "none":
                y = answer[1]
                for r, v in enumerate(y):
                    for other in (-v if v else -1, v + 1, v - F(1, 2), 0, v * 3):
                        forged.append((rows, strict, ("none", y[:r] + [other] + y[r + 1:])))
                forged += [(rows, strict, ("none", y[:-1])), (rows, strict, ("none", y + [0])),
                           (rows, strict, ("none", y + [1])), (rows, strict, ("point", [0] * reference.width(rows), 1))]
            else:
                _, x, gap = answer
                for j, v in enumerate(x):
                    for other in (nearer(v), v - F(1, 1000), v + F(1, 1000), -v if v != LOW else 0, 0):
                        forged.append((rows, strict, ("point", x[:j] + [other] + x[j + 1:], gap)))
                for other in (0, -gap, gap + 1, 2, LOW, TOP):
                    forged.append((rows, strict, ("point", x, other)))
                forged += [(rows, strict, ("point", x[:-1], gap)), (rows, strict, ("point", x + [0], gap)),
                           (rows, strict, ("none", [1] * len(rows))), (rows, strict, ("none", [0] * len(rows)))]
            for r in range(len(rows)):
                forged.append((rows, strict[:r] + [not strict[r]] + strict[r + 1:], answer))
                a, b = rows[r]
                for other in (nearer(b), -b if b != LOW else 0):
                    forged.append((rows[:r] + [(a, other)] + rows[r + 1:], strict, answer))
                for j, v in enumerate(a):
                    for other in (nearer(v), -v if v != LOW else 0):
                        forged.append((rows[:r] + [(a[:j] + [other] + a[j + 1:], b)] + rows[r + 1:], strict, answer))
            for changed_rows, changed_strict, changed in forged:
                if (changed_rows, changed_strict, changed) == (rows, strict, answer):
                    continue
                if not all(reference.fits(F(v)) for v in changed[1] + list(changed[2:])):
                    continue  # a number 128 bits do not hold is no answer's: the test below
                reasons = checked(self, changed_rows, changed_strict, changed)
                refused += reasons != []
                held += reasons == []
            # The controls: a true answer stays true when the multipliers are scaled by a positive number, when
            # the rows, the marks and the multipliers are turned round together, and when the gap is made smaller.
            # Each passes, or its sums pass 128 bits where the reference says so (checked holds the two together).
            controls = [(rows[::-1], strict[::-1], (answer[0], answer[1][::-1]) if answer[0] == "none" else answer)]
            if answer[0] == "none":
                controls += [(rows, strict, ("none", [v * scale for v in answer[1]])) for scale in (2, F(1, 3))]
            else:
                controls += [(rows, strict, ("point", answer[1], F(answer[2]) / 2))]
            for control in controls:
                passed = checked(self, *control)
                self.assertIn(passed, ([], None), control)
                controlled += passed == []
        self.assertTrue(refused > 200 and held > 20 and controlled > 40, (refused, held, controlled))

    def test_the_checker_at_the_ends_of_128_bits_is_the_reference_or_an_overflow(self):
        third = F(1, 3)
        for rows, strict, answer in (
            ([([LOW], LOW)], [False], ("point", [1], 1)),
            ([([LOW], LOW)], [True], ("point", [1], 1)),
            ([([LOW], 0)], [False], ("point", [-1], 1)),
            ([([-1], 0)], [False], ("point", [LOW], 1)),
            ([([1], LOW)], [False], ("point", [LOW], 1)),
            ([([1], LOW)], [True], ("point", [LOW], 1)),
            ([([1], TOP)], [True], ("point", [TOP - 1], 1)),
            ([([1], TOP)], [True], ("point", [TOP], 1)),
            ([([1], 0)], [True], ("point", [0], LOW)),
            ([([1], 0)], [True], ("point", [-1], LOW)),
            ([([1], 0)], [True], ("point", [-1], TOP)),
            ([([1], 0)], [True], ("point", [1], TOP)),
            ([([1], F(TOP, 3))], [False], ("point", [F(TOP, 2)], 1)),
            ([([1], F(TOP, 2))], [False], ("point", [F(TOP, 3)], 1)),
            ([([1], F(TOP, 2))], [True], ("point", [F(TOP, 3)], third)),
            ([([1], F(LOW, 3))], [False], ("point", [F(LOW + 1, 2)], 1)),
            ([([1], F(1, TOP))], [True], ("point", [F(1, TOP - 1)], 1)),
            ([([F(1, TOP)], F(1, TOP))], [False], ("point", [F(1, TOP)], 1)),
            ([([F(1, TOP)], F(1, TOP))], [False], ("point", [TOP], 1)),
            ([([TOP, TOP], TOP)], [True], ("point", [1, -1], 1)),
            ([([TOP, LOW], -2)], [True], ("point", [1, 1], 1)),
            ([([LOW, LOW], 0)], [False], ("point", [1, 1], 1)),
            ([([LOW], LOW), ([LOW], LOW)], [False, False], ("none", [1, 1])),
            ([([1], LOW), ([-1], TOP)], [False, False], ("none", [1, 1])),
            ([([1], LOW), ([-1], TOP)], [False, False], ("none", [TOP, TOP])),
            ([([1], 0), ([-1], 0)], [True, False], ("none", [TOP, TOP])),
            ([([1], 0), ([-1], 0)], [False, True], ("none", [TOP, TOP])),
            ([([1], 0), ([-1], 0)], [False, False], ("none", [TOP, TOP])),
            ([([1], 0), ([-1], 0)], [True, True], ("none", [LOW, LOW])),
            ([([1], 0), ([1], 0)], [True, True], ("none", [LOW, LOW])),
            ([([1], 1), ([-1], 1)], [True, True], ("none", [LOW, LOW])),
            ([([1], -1), ([-1], 1)], [True, True], ("none", [LOW, LOW])),
            ([([1], TOP), ([-1], LOW)], [True, True], ("none", [1, 1])),
            ([([1], TOP), ([-1], LOW)], [True, True], ("none", [F(1, TOP), F(1, TOP)])),
            ([([F(1, TOP)], 0), ([F(-1, TOP)], 0)], [True, True], ("none", [F(1, TOP), F(1, TOP)])),
            ([([F(1, TOP)], -1), ([F(-1, TOP)], 0)], [False, False], ("none", [third, third])),
            ([([], TOP), ([], LOW)], [False, False], ("none", [1, 1])),
            ([([], TOP), ([], TOP)], [False, False], ("none", [1, 1])),
            ([([], LOW), ([], LOW)], [False, False], ("none", [1, 1])),
            ([([], LOW)], [False], ("none", [TOP])),
            ([([], LOW)], [False], ("point", [], TOP)),
            ([([], LOW)], [True], ("point", [], LOW)),
            ([([], TOP)], [True], ("point", [], TOP)),
            ([([], TOP)], [True], ("point", [], 1)),
        ):
            checked(self, rows, strict, answer)

    def test_the_method_at_the_ends_of_128_bits_answers_truly_or_refuses(self):
        for rows, strict in (
            ([([1], LOW), ([-1], TOP)], [False, False]),
            ([([1], TOP), ([-1], LOW)], [False, False]),
            ([([1], TOP), ([-1], LOW + 1)], [True, False]),
            ([([1], LOW)], [True]),
            ([([-1], LOW)], [False]),
            ([([-1], LOW)], [True]),
            ([([LOW], LOW)], [False]),
            ([([LOW], LOW)], [True]),
            ([([LOW], TOP)], [True]),
            ([([TOP], LOW)], [True]),
            ([([TOP], TOP), ([-TOP], -TOP)], [False, False]),
            ([([TOP], TOP), ([-TOP], -TOP)], [True, False]),
            ([([TOP, TOP], TOP)], [True]),
            ([([TOP, LOW], LOW)], [False]),
            ([([], LOW)], [False]),
            ([([], LOW)], [True]),
            ([([], TOP)], [True]),
            ([([], TOP), ([], LOW)], [True, False]),
            ([([F(1, TOP)], F(1, TOP)), ([F(-1, TOP)], F(-1, TOP))], [False, False]),
            ([([F(1, TOP)], F(1, TOP)), ([F(-1, TOP)], F(-1, TOP))], [True, True]),
            ([([F(1, TOP)], 0), ([F(-1, TOP)], F(-1, TOP))], [True, True]),
            ([([1], F(1, TOP)), ([-1], 0)], [True, True]),
            ([([1], F(1, TOP)), ([-1], F(-1, TOP - 1))], [True, True]),
            ([([0], LOW)], [True]),
            ([([0], TOP)], [True]),
            ([([0, 0], LOW), ([0, 0], TOP)], [True, True]),
        ):
            try:
                answer = feasible(rows, strict)
            except Overflow:
                continue
            self.assertEqual(answer[0] == "point", reference.decide(rows, strict), (rows, strict, answer))
            self.assertEqual(reference.check(rows, strict, answer), [], (rows, strict, answer))
            if answer[0] == "point":
                self.assertEqual(answer[2], reference.largest_gap(rows, strict), (rows, strict, answer))
            self.assertEqual(feasible_read(feasible_bytes(answer)), answer)

    def test_a_number_128_bits_do_not_hold_is_refused_in_the_rows_and_does_not_read_in_an_answer(self):
        wide = (1 << 127, -(1 << 127) - 1, F(1, 1 << 127), F(TOP, TOP + 2))
        for v in wide:
            for rows in ([([v], 1)], [([1], v)]):
                for run in (lambda: feasible(rows, [False]), lambda: verify_feasible(rows, [False], ("none", [1]))):
                    with self.assertRaises(Overflow):
                        run()
            for answer, part in ((("point", [v], 1), "the point of a point answer is not a list of exact numbers"),
                                 (("point", [1], v), "the gap of a point answer is not an exact number"),
                                 (("none", [v]), "the multipliers of a none answer is not a list of exact numbers")):
                self.assertEqual(verify_feasible([([1], 1)], [False], answer), [f"the answer does not read: {part}"])
                for write in (feasible_bytes, feasible_digest):
                    with self.assertRaises(OutsideDomain) as caught:
                        write(answer)
                    self.assertEqual(caught.exception.reason, f"the answer does not read: {part}")
        # The ends themselves are held, in the rows and in an answer.
        for v in (TOP, LOW, F(1, TOP), F(LOW, TOP)):
            self.assertEqual(feasible_read(feasible_bytes(("none", [v]))), ("none", [v]))
            self.assertEqual(reference.read(feasible_bytes(("point", [v], v))), ("point", [v], v))

    def test_bytes_are_written_and_read_as_the_reference_writes_and_reads_them(self):
        answers = [answer for _, _, answer in CASES] + [answer for answer, _, _, _ in BYTES] + [
            ("none", [1] * 10), ("point", [F(LOW, 3), F(TOP, 2), 0], F(1, TOP)), ("none", [LOW, TOP, F(-1, TOP)]),
        ]
        for answer in answers:
            data = feasible_bytes(answer)
            self.assertEqual(data, reference.to_bytes(answer), answer)
            self.assertEqual(feasible_digest(answer), reference.digest(answer), answer)
            self.assertEqual(feasible_read(data), answer)
            self.assertEqual(reference.read(data), answer)

        def same(data):
            try:
                want = reference.read(data)
            except reference.Refused:
                with self.assertRaises(OutsideDomain) as caught:
                    feasible_read(data)
                self.assertEqual(caught.exception.operation, "reading an answer for rows with strict ones")
                return 0
            self.assertEqual(feasible_read(data), want, data)
            self.assertEqual(feasible_bytes(want), data)
            return 1

        read = 0
        for answer in (("point", [F(1, 2)], F(1, 2)), ("none", [1, 1]), ("point", [LOW], 1), ("none", []),
                       ("none", [1] * 10), ("point", [], F(-3, 7))):
            data = reference.to_bytes(answer)
            for at in range(len(data)):
                for value in (0, 1, 2, 0x0A, 0x20, 0x30, 0x31, 0x39, 0x7F, 0x80, 0xFF):
                    read += same(data[:at] + bytes([value]) + data[at + 1:])
            for cut in range(len(data)):
                read += same(data[:cut])
            for more in (b"\0", b" ", b"\n", bytes(32), data):
                read += same(data + more)
                read += same(more + data)
        self.assertTrue(read > 1000, read)
        # A count no length can keep: past the machine's word, at it, and where 32 a number passes it.
        for head in ("feasible none 18446744073709551616", "feasible none 18446744073709551615",
                     "feasible point 18446744073709551615", "feasible point 18446744073709551614",
                     "feasible none 576460752303423488", "feasible point 576460752303423487",
                     "feasible none 4294967296", "feasible none 4294967295", "feasible point 4294967295",
                     "feasible none 134217728", "feasible point 134217727", "feasible point 134217728",
                     "feasible none -1", "feasible none +1", "feasible none 1_0", "feasible none ١",
                     "feasible  none 1", "Feasible none 1", "feasible none", "feasible none 1 1"):
            line = head.encode("utf-8")
            for data in (line + b"\n", line + b" " * (-(len(line) + 1) % 8) + b"\n",
                         line + b" " * (-(len(line) + 1) % 8) + b"\n" + bytes(32)):
                self.assertEqual(same(data), 0, head)


if __name__ == "__main__":
    unittest.main()
