"""The span module against a plain reference written apart (`tests/reference/span.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small input, with the reference's answer and
its bytes beside the package's. Forged answers, built as bytes by the reference and read back by the package: each
is refused, by the reader where it is no value at all and by the checker where it is a value that is not true, and
beside each group a true answer that the checker accepts. And values read from forged bytes, asked every question
they answer: none may fail in any way but a typed refusal.
"""
import importlib.util
import itertools
import random
import struct
import unittest
from pathlib import Path

from fastwsp import OutsideDomain, Refused
from fastwsp.ground.span import (
    Cover,
    Nesting,
    Span,
    UnitIndex,
    check_cover,
    check_index,
    check_nesting,
    cover,
    nest,
)

_spec = importlib.util.spec_from_file_location("span_reference", Path(__file__).parent / "reference" / "span.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

LETTERS = "aé€😀"  # characters of 1, 2, 3 and 4 bytes; the last is two UTF-16 units
E1 = "aé€😀z"
U64 = 2**64 - 1


def texts(longest):
    for n in range(longest + 1):
        for letters in itertools.product(LETTERS, repeat=n):
            yield "".join(letters)


def made(triples):
    return [Span(*t) for t in triples]


def runs_of(c):
    return [(r.start, r.end, tuple(r.labels)) for r in c.runs()]


class UnitsAgainstTheReference(unittest.TestCase):
    def test_every_text_of_up_to_five_characters_at_five_strides(self):
        count = 0
        for text in texts(5):
            count += 1
            totals = ref.boundaries(text)[-1]
            # The answers do not depend on the stride (the law), so the reference is asked once a text.
            expected = {}
            for k, unit in enumerate(ref.UNITS):
                for offset in range(totals[k] + 2):
                    try:
                        beside = ref.neighbours(text, offset, unit)
                    except ref.Refusal as refusal:
                        expected[unit, offset] = str(refusal)
                        continue
                    if beside[0] == beside[1]:
                        expected[unit, offset] = (beside, [ref.convert(text, offset, unit, t) for t in ref.UNITS])
                    else:
                        with self.assertRaises(ref.Refusal) as inside:
                            ref.convert(text, offset, unit, "byte")
                        expected[unit, offset] = (beside, str(inside.exception))
            for stride in (1, 2, 3, 5, 64):
                ix = UnitIndex(text, stride)
                self.assertEqual(ix.bytes(), ref.index_of(text, stride), (text, stride))
                self.assertEqual(ix.digest(), ref.digest(ref.index_of(text, stride)))
                self.assertEqual(tuple(ix.length(u) for u in ref.UNITS), totals)
                self.assertEqual(ix.marks, totals[0] // stride)
                self.assertTrue(check_index(text, ix))
                for (unit, offset), want in expected.items():
                    if isinstance(want, str):  # past the end
                        for call in (lambda: ix.neighbours(text, offset, unit),
                                     lambda: ix.convert(text, offset, unit, "scalar")):
                            with self.assertRaises(OutsideDomain) as refused:
                                call()
                            self.assertEqual(refused.exception.reason, want)
                        continue
                    beside, answer = want
                    self.assertEqual(ix.neighbours(text, offset, unit), beside, (text, stride, unit, offset))
                    for target, value in zip(ref.UNITS, answer if isinstance(answer, list) else (None,) * 3):
                        if value is None:  # inside a character: refused whatever the target, with the reason
                            with self.assertRaises(OutsideDomain) as refused:
                                ix.convert(text, offset, unit, target)
                            self.assertEqual(refused.exception.reason, answer)
                        else:
                            self.assertEqual(ix.convert(text, offset, unit, target), value,
                                             (text, stride, unit, offset, target))
        self.assertEqual(count, 1365)

    def test_an_index_is_true_of_exactly_the_texts_it_describes(self):
        # Every pair of texts of up to three characters with the same number of bytes: the index of one is true
        # of the other exactly where the totals and every mark are the same.
        by_length = {}
        for text in texts(3):
            by_length.setdefault(len(text.encode()), []).append(text)
        true_of_another = refused = 0
        for same in by_length.values():
            for stride in (1, 2, 3, 64):
                forms = {text: ref.index_of(text, stride) for text in same}
                for text, other in itertools.product(same, repeat=2):
                    verdict = check_index(text, UnitIndex(other, stride))
                    self.assertEqual(verdict, forms[text] == forms[other], (text, other, stride))
                    true_of_another += verdict and text != other
                    refused += not verdict
        self.assertGreater(true_of_another, 0)
        self.assertGreater(refused, 0)


class ForgedIndexes(unittest.TestCase):
    """E1 at stride 4: totals (11, 5, 6), marks (6, 3, 3) and (10, 4, 5)."""

    TOTALS, MARKS = (11, 5, 6), [(6, 3, 3), (10, 4, 5)]

    def forged(self, stride=4, totals=None, marks=None):
        return ref.index_bytes(stride, totals or self.TOTALS, self.MARKS if marks is None else marks)

    def test_the_true_index_passes(self):
        true = UnitIndex.read(self.forged())
        self.assertEqual(true.bytes(), UnitIndex(E1, 4).bytes())
        self.assertTrue(check_index(E1, true))
        # The same index is true of another text whose marks and totals are the same, and that is no forgery.
        self.assertTrue(check_index("éa€😀z", true))

    def test_each_forgery_that_reads_is_refused_by_the_checker(self):
        forgeries = {
            "bytes one fewer": self.forged(totals=(10, 5, 6)),
            "scalars one more": self.forged(totals=(11, 6, 6)),
            "scalars one fewer": self.forged(totals=(11, 4, 6)),
            "utf16 one more": self.forged(totals=(11, 5, 7)),
            "utf16 one fewer": self.forged(totals=(11, 5, 5)),
            "a mark moved to the next boundary": self.forged(marks=[(10, 4, 5), (10, 4, 5)]),
            "a mark moved to the boundary before": self.forged(marks=[(3, 2, 2), (10, 4, 5)]),
            "a mark off a boundary": self.forged(marks=[(7, 3, 3), (10, 4, 5)]),
            "a mark's scalars one fewer": self.forged(marks=[(6, 2, 3), (10, 4, 5)]),
            "a mark's scalars one more": self.forged(marks=[(6, 4, 3), (10, 4, 5)]),
            "a mark's units one fewer": self.forged(marks=[(6, 3, 2), (10, 4, 5)]),
            "a mark's units one more": self.forged(marks=[(6, 3, 4), (10, 4, 5)]),
            "the last mark at the end": self.forged(marks=[(6, 3, 3), (11, 5, 6)]),
            "another stride with marks of its own": self.forged(stride=5, marks=[(6, 3, 3), (11, 5, 6)]),
            "the stride of another count of marks": ref.index_bytes(6, self.TOTALS, [(10, 4, 5)]),
        }
        for what, data in forgeries.items():
            index = UnitIndex.read(data)
            self.assertEqual(index.bytes(), data, what)
            self.assertFalse(check_index(E1, index), what)
        # A true index of the text at another stride is no forgery: the control beside the last two.
        self.assertTrue(check_index(E1, UnitIndex.read(self.forged(stride=5))))
        self.assertTrue(check_index(E1, UnitIndex.read(ref.index_bytes(6, self.TOTALS, [(6, 3, 3)]))))

    def test_each_forgery_that_is_no_index_is_refused_by_the_reader(self):
        forgeries = {
            "one mark short": self.forged(marks=self.MARKS[:1]),
            "one mark more": self.forged(marks=self.MARKS + [(11, 5, 6)]),
            "bytes one more, which is a third mark": self.forged(totals=(12, 5, 6)),
            "marks that go back": self.forged(marks=self.MARKS[::-1]),
            "a mark past the total": self.forged(marks=[(6, 3, 3), (12, 4, 5)]),
            "a mark's scalars past the total": self.forged(marks=[(6, 3, 3), (10, 6, 5)]),
            "a mark's units past the total": self.forged(marks=[(6, 3, 3), (10, 4, 7)]),
            "more scalars than units": self.forged(totals=(11, 7, 6)),
            "more units than bytes": self.forged(totals=(11, 5, 12)),
            "stride 0": self.forged(stride=0, marks=[]),
            "a count of marks past every size": b"span-units 1\n" + struct.pack("<5Q", 1, U64, U64, U64, U64),
            "a count that wraps to the length": b"span-units 1\n" + struct.pack("<5Q", 1, 2**61, 0, 0, 2**61),
            "a stride and a length past every size": b"span-units 1\n" + struct.pack("<5Q", U64, U64, 0, 0, 1),
        }
        for what, data in forgeries.items():
            with self.assertRaises(Refused, msg=what) as refused:
                UnitIndex.read(data)
            self.assertEqual(refused.exception.operation, "a unit index read from bytes", what)

    def test_a_forged_index_answers_or_refuses_and_never_fails(self):
        # Every index the reader accepts for a text of these totals, asked everything: a typed refusal or a
        # number, whatever the marks say.
        rng = random.Random(20261224)
        asked = 0
        for text in (E1, "😀😀😀", "éa€😀z", "abcdefghijk", "€€€é"):
            totals = ref.boundaries(text)[-1]
            for stride in (1, 2, 3, 4, 7):
                m = totals[0] // stride
                for _ in range(40):
                    columns = [sorted(rng.randint(0, total) for _ in range(m)) for total in totals]
                    data = ref.index_bytes(stride, totals, list(zip(*columns)))
                    try:
                        index = UnitIndex.read(data)
                    except Refused:
                        continue
                    self.assertEqual(index.bytes(), data)
                    self.assertEqual(check_index(text, index), data == ref.index_of(text, stride))
                    for k, unit in enumerate(ref.UNITS):
                        for offset in list(range(totals[k] + 2)) + [U64]:
                            for call in (lambda: index.neighbours(text, offset, unit),
                                         lambda: index.convert(text, offset, unit, "byte"),
                                         lambda: index.convert(text, offset, unit, "utf16")):
                                asked += 1
                                try:
                                    self.assertIsInstance(call(), (int, tuple))
                                except Refused:
                                    pass
        self.assertGreater(asked, 10000)

    def test_an_index_of_sizes_no_text_has_is_held_without_harm(self):
        # No marks, so nothing is allocated: totals at the top of 64 bits read, and every question is refused.
        giant = UnitIndex.read(b"span-units 1\n" + struct.pack("<5Q", U64, U64 - 1, 0, 0, 0))
        self.assertEqual((giant.stride, giant.marks, giant.length("byte")), (U64, 0, U64 - 1))
        self.assertFalse(check_index(E1, giant))
        for call in (lambda: giant.convert(E1, 0, "byte", "utf16"), lambda: giant.neighbours(E1, U64, "scalar")):
            with self.assertRaises(OutsideDomain):
                call()


class CoversAgainstTheReference(unittest.TestCase):
    SPANS = [(s, e, label) for s in range(6) for e in range(s, 6) for label in (0, 1)]

    def compare(self, length, triples):
        given = made(triples)
        try:
            want = ref.cover(length, triples)
        except ref.Refusal:
            with self.assertRaises(OutsideDomain):
                cover(length, given)
            return None
        got = cover(length, given)
        self.assertEqual(runs_of(got), want, (length, triples))
        self.assertEqual((got.length, got.count), (length, len(want)))
        self.assertEqual(got.bytes(), ref.cover_bytes(length, want), (length, triples))
        self.assertTrue(check_cover(length, given, got), (length, triples))
        return got

    def test_every_list_of_up_to_three_spans_over_five_positions(self):
        self.assertEqual(len(self.SPANS), 42)
        count = 0
        for n in range(4):
            for triples in itertools.product(self.SPANS, repeat=n):
                count += 1
                self.compare(5, triples)
        self.assertEqual(count, 1 + 42 + 42**2 + 42**3)

    def test_every_length_up_to_five_with_up_to_two_spans(self):
        for length in range(6):
            for n in range(3):
                for triples in itertools.product(self.SPANS, repeat=n):
                    self.compare(length, triples)

    def test_a_cover_is_true_of_exactly_the_lists_it_partitions(self):
        # Every pair of lists of up to two spans over three positions: the cover of one is true of the other
        # exactly where the two partitions are the same.
        small = [(s, e, label) for s in range(4) for e in range(s, 4) for label in (0, 1)]
        lists = [t for n in range(3) for t in itertools.product(small, repeat=n)]
        covers = [(made(t), cover(3, made(t)), ref.cover(3, t)) for t in lists]
        accepted = refused = 0
        for (given, _, runs), (_, other, other_runs) in itertools.product(covers, repeat=2):
            verdict = check_cover(3, given, other)
            self.assertEqual(verdict, runs == other_runs)
            accepted += verdict
            refused += not verdict
        self.assertGreater(accepted, len(lists))
        self.assertGreater(refused, len(lists))


class ForgedCovers(unittest.TestCase):
    """The worked cover: over 12, [2, 6) and [6, 9) labelled 7, [4, 9) labelled 3, and the empty [10, 10)."""

    GIVEN = [(2, 6, 7), (4, 9, 3), (6, 9, 7), (10, 10, 5)]
    RUNS = [(0, 2, ()), (2, 4, (7,)), (4, 9, (3, 7)), (9, 12, ())]

    def test_the_true_cover_passes(self):
        self.assertEqual(ref.cover(12, self.GIVEN), self.RUNS)
        true = Cover.read(ref.cover_bytes(12, self.RUNS))
        self.assertEqual(true.bytes(), cover(12, made(self.GIVEN)).bytes())
        self.assertTrue(check_cover(12, made(self.GIVEN), true))
        # The spans in another order, one of them twice and the empty one gone: the same cover, still true.
        again = made([self.GIVEN[2], self.GIVEN[1], self.GIVEN[0], self.GIVEN[1]])
        self.assertTrue(check_cover(12, again, true))
        self.assertEqual(cover(12, again).bytes(), true.bytes())
        # One longer, with its last run one longer, is the true cover of a sequence of 13 and of no other.
        longer = Cover.read(ref.cover_bytes(13, self.RUNS[:3] + [(9, 13, ())]))
        self.assertTrue(check_cover(13, made(self.GIVEN), longer))
        self.assertFalse(check_cover(12, made(self.GIVEN), longer))
        self.assertFalse(check_cover(13, made(self.GIVEN), true))
        self.assertFalse(check_cover(11, made(self.GIVEN), true))

    def test_each_forgery_that_reads_is_refused_by_the_checker(self):
        r = self.RUNS
        forgeries = {
            "a boundary moved right": [(0, 3, ()), (3, 4, (7,)), r[2], r[3]],
            "a boundary moved left": [(0, 1, ()), (1, 4, (7,)), r[2], r[3]],
            "an inner boundary moved right": [r[0], (2, 5, (7,)), (5, 9, (3, 7)), r[3]],
            "an inner boundary moved left": [r[0], (2, 3, (7,)), (3, 9, (3, 7)), r[3]],
            "the last boundary moved": [r[0], r[1], (4, 10, (3, 7)), (10, 12, ())],
            "a label added that no span has": [r[0], (2, 4, (7, 9)), r[2], r[3]],
            "a label added that an empty span has": [(0, 2, (5,)), r[1], r[2], r[3]],
            "a label added where its spans are not": [r[0], r[1], r[2], (9, 12, (3,))],
            "a label removed": [r[0], r[1], (4, 9, (3,)), r[3]],
            "two runs merged under one's labels": [r[0], (2, 9, (7,)), r[3]],
            "two runs merged under the other's": [r[0], (2, 9, (3, 7)), r[3]],
            "the gaps given a label": [(0, 2, (3,)), r[1], r[2], r[3]],
            "everything one run": [(0, 12, (3, 7))],
            "nothing covered": [(0, 12, ())],
        }
        given = made(self.GIVEN)
        for what, runs in forgeries.items():
            data = ref.cover_bytes(12, runs)
            forged = Cover.read(data)
            self.assertEqual(forged.bytes(), data, what)
            self.assertFalse(check_cover(12, given, forged), what)
        # A span left out of what is given, or one added, makes the true cover false.
        true = cover(12, given)
        self.assertFalse(check_cover(12, given[:2], true))
        self.assertFalse(check_cover(12, given + made([(0, 1, 7)]), true))
        self.assertFalse(check_cover(12, given + made([(0, 1, 8)]), true))
        self.assertTrue(check_cover(12, given + made([(3, 3, 8)]), true))

    def test_each_forgery_that_is_no_cover_is_refused_by_the_reader(self):
        r = self.RUNS
        forgeries = {
            "a run split in two with equal sets": ref.cover_bytes(12, [r[0], r[1], (4, 6, (3, 7)), (6, 9, (3, 7)), r[3]]),
            "a label removed, leaving two gaps in a row": ref.cover_bytes(12, [r[0], (2, 4, ()), r[2], r[3]]),
            "a label removed, leaving two equal sets in a row": ref.cover_bytes(12, [r[0], r[1], (4, 9, (7,)), r[3]]),
            "an empty run": ref.cover_bytes(12, [r[0], (2, 2, (7,)), (2, 9, (3, 7)), r[3]]),
            "a hole": ref.cover_bytes(12, [r[0], (3, 4, (7,)), r[2], r[3]]),
            "an overlap": ref.cover_bytes(12, [r[0], (1, 4, (7,)), r[2], r[3]]),
            "labels that go back": ref.cover_bytes(12, [r[0], r[1], (4, 9, (7, 3)), r[3]]),
            "a label twice": ref.cover_bytes(12, [r[0], r[1], (4, 9, (3, 3)), r[3]]),
            "not from 0": ref.cover_bytes(12, [(1, 2, ()), r[1], r[2], r[3]]),
            "short of the length": ref.cover_bytes(13, r),
            "runs over a sequence of nothing": ref.cover_bytes(0, [(0, 0, ())]),
            "a count of runs past every size": b"span-cover 1\n" + struct.pack("<2Q", 12, U64),
            "a count of runs that wraps": b"span-cover 1\n" + struct.pack("<2Q", 12, 2**61),
            "a count of labels past every size": b"span-cover 1\n" + struct.pack("<5Q", 12, 1, 0, 12, U64),
            "a count of labels that wraps": b"span-cover 1\n" + struct.pack("<5Q", 12, 1, 0, 12, 2**62),
            "a run that goes back": b"span-cover 1\n" + struct.pack("<5Q", 12, 1, 12, 0, 0),
        }
        for what, data in forgeries.items():
            with self.assertRaises(Refused, msg=what) as refused:
                Cover.read(data)
            self.assertEqual(refused.exception.operation, "a cover read from bytes", what)

    def test_a_cover_of_the_longest_sequence(self):
        whole = Cover.read(ref.cover_bytes(U64, [(0, U64, (2**32 - 1,))]))
        self.assertEqual((whole.length, whole.count), (U64, 1))
        self.assertTrue(check_cover(U64, [Span(0, U64, 2**32 - 1)], whole))
        self.assertTrue(check_cover(U64, made([(0, 2**63, 2**32 - 1), (2**63, U64, 2**32 - 1)]), whole))
        self.assertFalse(check_cover(U64, [Span(1, U64, 2**32 - 1)], whole))
        self.assertFalse(check_cover(U64, [Span(0, U64 - 1, 2**32 - 1)], whole))
        self.assertFalse(check_cover(U64 - 1, [Span(0, U64 - 1, 2**32 - 1)], whole))
        self.assertFalse(check_cover(U64, [Span(0, U64, 0)], whole))
        self.assertIsNone(whole.run(U64))
        ends = cover(U64, made([(0, 1, 0), (U64 - 1, U64, 0), (U64, U64, 9)]))
        self.assertEqual(runs_of(ends), [(0, 1, (0,)), (1, U64 - 1, ()), (U64 - 1, U64, (0,))])
        self.assertEqual(ends.bytes(), ref.cover_bytes(U64, runs_of(ends)))


class NestingsAgainstTheReference(unittest.TestCase):
    SPANS = [(s, e, 0) for s in range(6) for e in range(s + 1, 6)]

    def test_every_list_of_up_to_four_spans_over_six_boundaries(self):
        self.assertEqual(len(self.SPANS), 15)
        count = crossings = 0
        for n in range(5):
            for triples in itertools.product(self.SPANS, repeat=n):
                count += 1
                given = made(triples)
                want = ref.nest(triples)
                got = nest(given)
                self.assertTrue(check_nesting(given, got), triples)
                if want[0] == "crossing":
                    crossings += 1
                    self.assertEqual((got.kind, got.crossing, got.forest), ("crossing", want[1:], None), triples)
                    self.assertEqual(got.bytes(), ref.crossing_bytes(*want[1:]))
                    continue
                forest = got.forest
                self.assertEqual((got.kind, got.crossing, len(forest)), ("laminar", None, n), triples)
                self.assertEqual([forest.parent(i) for i in range(n)], want[1], triples)
                self.assertEqual(got.bytes(), ref.forest_bytes(triples, want[1]), triples)
                if n < 4 or count % 7 == 0:  # every question of every list of up to three, and of a seventh of the rest
                    self.assertEqual([forest.depth(i) for i in range(n)], [ref.depth(triples, i) for i in range(n)])
                    for position in range(7):
                        self.assertEqual(forest.chain(position), ref.chain(triples, position), (triples, position))
                        self.assertEqual(forest.innermost(position), ref.innermost(triples, position))
        self.assertEqual(count, 54241)
        self.assertGreater(crossings, 10000)

    def test_any_true_crossing_is_accepted_and_nothing_else(self):
        # Every list of up to three spans, every pair of indices and some beyond: a crossing is true exactly
        # where the first crosses the second from the left.
        accepted = 0
        for n in range(4):
            for triples in itertools.product(self.SPANS, repeat=n):
                given = made(triples)
                for first, second in itertools.product(list(range(n + 1)) + [U64], repeat=2):
                    claim = Nesting.read(ref.crossing_bytes(first, second))
                    true = first < n and second < n and ref.crosses(triples[first], triples[second])
                    self.assertEqual(check_nesting(given, claim), true, (triples, first, second))
                    accepted += true
        self.assertGreater(accepted, 100)

    def test_a_forest_is_true_only_with_the_parents_of_the_reference(self):
        # Every list of up to three spans, every way of giving each a parent or none: the reader refuses what is
        # no forest, and the checker accepts exactly the one forest the reference gives, and none for a crossing.
        accepted = refused_by_reader = refused_by_checker = asked = 0
        for n in range(4):
            for triples in itertools.product(self.SPANS, repeat=n):
                given = made(triples)
                want = ref.nest(triples)
                for parents in itertools.product([None] + list(range(n)), repeat=n):
                    data = ref.forest_bytes(triples, parents)
                    try:
                        claim = Nesting.read(data)
                    except OutsideDomain:
                        refused_by_reader += 1
                        self.assertNotEqual(("laminar", list(parents)), want)
                        continue
                    self.assertEqual(claim.bytes(), data)
                    verdict = check_nesting(given, claim)
                    self.assertEqual(verdict, ("laminar", list(parents)) == want, (triples, parents))
                    accepted += verdict
                    refused_by_checker += not verdict
                    asked += 1
                    if n < 3 or asked % 11 == 0:  # a forged forest answers every question without failing
                        forest = claim.forest
                        for i in range(n + 1):
                            forest.depth(i), forest.parent(i), forest.span(i)
                        for position in range(7):
                            self.assertIsInstance(forest.chain(position), list)
                            forest.innermost(position)
        self.assertGreater(accepted, 1000)
        self.assertGreater(refused_by_reader, 1000)
        self.assertGreater(refused_by_checker, 1000)


class ForgedNestings(unittest.TestCase):
    """The worked forest: parents [None, 0, 1, 0, 3, None]; spans 1 and 2 are equal, the later the inner."""

    GIVEN = [(0, 10, 1), (2, 5, 2), (2, 5, 3), (6, 9, 2), (7, 8, 4), (12, 14, 1)]
    PARENTS = [None, 0, 1, 0, 3, None]

    def test_the_true_forest_passes(self):
        self.assertEqual(ref.nest(self.GIVEN), ("laminar", self.PARENTS))
        true = Nesting.read(ref.forest_bytes(self.GIVEN, self.PARENTS))
        self.assertEqual(true.bytes(), nest(made(self.GIVEN)).bytes())
        self.assertTrue(check_nesting(made(self.GIVEN), true))

    def test_each_forged_forest_is_refused(self):
        given = made(self.GIVEN)

        def parents(**changed):
            return [changed.get(f"p{i}", p) for i, p in enumerate(self.PARENTS)]

        reads = {
            "the grandparent for the parent": parents(p2=0),
            "the grandparent for the parent, again": parents(p4=0),
            "a sibling for the parent": parents(p3=1),
            "a nephew for the parent": parents(p3=2),
            "a root under a span that does not hold it": parents(p5=0),
            "a root under a span apart from it": parents(p0=5),
            "a child made a root": parents(p1=None),
            "another child made a root": parents(p4=None),
            "of two equal spans the later made the outer": parents(p1=2, p2=0),
            "every span a root": [None] * 6,
        }
        for what, forged in reads.items():
            data = ref.forest_bytes(self.GIVEN, forged)
            claim = Nesting.read(data)
            self.assertEqual(claim.bytes(), data, what)
            self.assertFalse(check_nesting(given, claim), what)
        no_forest = {
            "a span its own parent": parents(p1=1),
            "a root under its own child": parents(p0=1),
            "two spans each the other's parent": parents(p1=2),
            "a loop of three": parents(p0=4),
            "a parent past the last": parents(p4=6),
            "a parent far past the last": parents(p4=U64 - 1),
        }
        for what, forged in no_forest.items():
            with self.assertRaises(OutsideDomain, msg=what):
                Nesting.read(ref.forest_bytes(self.GIVEN, forged))
        # A span changed, a span left out and a span added: the true parents of other spans are not true of these.
        true = Nesting.read(ref.forest_bytes(self.GIVEN, self.PARENTS))
        for i, changed in ((0, (0, 11, 1)), (0, (0, 10, 2)), (4, (7, 9, 4)), (5, (11, 14, 1))):
            other = list(self.GIVEN)
            other[i] = changed
            self.assertFalse(check_nesting(made(other), true), (i, changed))
        self.assertFalse(check_nesting(given[:5], true))
        self.assertFalse(check_nesting(given + made([(20, 21, 0)]), true))
        self.assertFalse(check_nesting(made(self.GIVEN[::-1]), true))

    def test_each_forged_verdict_is_refused(self):
        given = made(self.GIVEN)
        crossing = lambda first, second: Nesting.read(ref.crossing_bytes(first, second))  # noqa: E731
        # A crossing named for a nested pair, an equal pair, two apart, a span with itself, and indices past the end.
        for first, second in ((0, 1), (1, 0), (1, 2), (2, 1), (1, 3), (3, 4), (0, 5), (0, 0), (0, 6), (6, 0),
                              (U64, 0), (0, U64), (U64, U64)):
            self.assertFalse(check_nesting(given, crossing(first, second)), (first, second))
        pair = [(0, 5, 0), (3, 8, 0)]
        self.assertEqual(ref.nest(pair), ("crossing", 0, 1))
        self.assertTrue(check_nesting(made(pair), crossing(0, 1)))
        self.assertFalse(check_nesting(made(pair), crossing(1, 0)))  # the two indices exchanged
        self.assertFalse(check_nesting(made([(0, 5, 0), (5, 8, 0)]), crossing(0, 1)))  # abutting
        self.assertFalse(check_nesting(made([(0, 5, 0), (0, 8, 0)]), crossing(0, 1)))  # one start
        self.assertFalse(check_nesting(made([(0, 8, 0), (3, 8, 0)]), crossing(0, 1)))  # one end
        self.assertFalse(check_nesting([], crossing(0, 1)))
        # A forest returned for spans that cross, whatever parents it gives.
        for forged in ([None, None], [None, 0], [1, None]):
            self.assertFalse(check_nesting(made(pair), Nesting.read(ref.forest_bytes(pair, forged))), forged)
        # Several pairs cross: any of them is accepted, the one the method names and the others.
        several = [(0, 4, 0), (2, 6, 0), (5, 9, 0), (1, 3, 0)]
        self.assertEqual(ref.nest(several), ("crossing", 3, 1))
        self.assertEqual(nest(made(several)).crossing, (3, 1))
        for first, second in itertools.product(range(4), repeat=2):
            self.assertEqual(check_nesting(made(several), crossing(first, second)),
                             (first, second) in ((0, 1), (1, 2), (3, 1)), (first, second))

    def test_bytes_that_are_no_nesting_are_refused_by_the_reader(self):
        forgeries = {
            "a count of spans past every size": b"span-forest 1\n" + struct.pack("<Q", U64),
            "a count of spans that wraps": b"span-forest 1\n" + struct.pack("<Q", 2**62),
            "a count that wraps to the length": b"span-forest 1\n" + struct.pack("<3QIQ", 2**62 + 1, 0, 1, 0, U64),
            "an empty span": ref.forest_bytes([(3, 3, 0)], [None]),
            "a span that goes back": ref.forest_bytes([(4, 3, 0)], [None]),
            "a crossing cut short": ref.crossing_bytes(0, 1)[:-1],
            "a crossing with more": ref.crossing_bytes(0, 1) + b"\0",
            "a forest with more": ref.forest_bytes([(0, 1, 0)], [None]) + b"\0",
            "no head": b"",
            "another head": b"span-nest 1\n" + bytes(8),
        }
        for what, data in forgeries.items():
            with self.assertRaises(Refused, msg=what) as refused:
                Nesting.read(data)
            self.assertEqual(refused.exception.operation, "a nesting read from bytes", what)

    def test_spans_at_the_top_of_the_range(self):
        top = [(0, U64, 1), (U64 - 1, U64, 2), (0, 1, 3), (U64 - 2, U64, 4)]
        want = ref.nest(top)
        self.assertEqual(want, ("laminar", [None, 3, 0, 0]))
        got = nest(made(top))
        self.assertEqual(got.bytes(), ref.forest_bytes(top, want[1]))
        self.assertTrue(check_nesting(made(top), got))
        forest = got.forest
        self.assertEqual(forest.chain(U64 - 1), [0, 3, 1])
        self.assertEqual((forest.innermost(U64 - 1), forest.innermost(U64 - 2), forest.innermost(0)), (1, 3, 2))
        self.assertEqual((forest.chain(U64), forest.innermost(U64), forest.innermost(5)), ([], None, 0))
        self.assertEqual((forest.parent(U64), forest.depth(U64), forest.span(U64)), (None, None, None))
        crossed = nest(made([(0, U64 - 1, 0), (1, U64, 0)]))
        self.assertEqual((crossed.kind, crossed.crossing), ("crossing", (0, 1)))


class DeepAndWide(unittest.TestCase):
    """Sizes a slow method would not finish: each must be quick, and true."""

    def test_a_chain_and_a_row_of_fifty_thousand(self):
        n = 50_000
        chain = [(i, 2 * n - i, 0) for i in range(n)]
        row = [(i, i + 1, 0) for i in range(n)]
        for triples, parents, deep, runs in ((chain, [None] + list(range(n - 1)), n, 1), (row, [None] * n, 1, 2),
                                             (chain[::-1], list(range(1, n)) + [None], n, 1)):
            given = made(triples)
            got = nest(given)
            data = ref.forest_bytes(triples, parents)
            self.assertEqual(got.bytes(), data)
            self.assertTrue(check_nesting(given, got))
            again = Nesting.read(data)
            self.assertEqual(again.bytes(), data)
            self.assertTrue(check_nesting(given, again))
            self.assertEqual(len(got.forest.chain(n - 1)), deep)
            held = cover(2 * n, given)
            self.assertTrue(check_cover(2 * n, given, held))
            self.assertEqual(held.count, runs)


if __name__ == "__main__":
    unittest.main()
