"""The span module from Python (SPAN-UNITS, SPAN-COVER, SPAN-NEST): an offset converted among bytes, scalar values
and UTF-16 units, labelled spans as the one partition into maximal runs, and spans as a forest or a crossing pair.

The worked values are those of the crate's own tests and of the npm package's, digest for digest, so the three
languages are held to the same bytes. The counts of the two RFCs' examples (RFC 3629 section 7, RFC 2781 section 5)
are checked as the RFCs print them. The laws are checked against Python's own encoders and against a count position
by position, written here from the definitions.
"""
import hashlib
import itertools
import unittest

from fastwsp import OutsideDomain, Overflow, Refused
from fastwsp.ground.span import (
    Cover,
    Forest,
    Nesting,
    Run,
    Span,
    UnitIndex,
    check_cover,
    check_index,
    check_nesting,
    cover,
    nest,
)

E1 = "aé€😀z"  # characters of 1, 2, 3, 4 and 1 bytes
UNITS = ("byte", "scalar", "utf16")
I128_MAX, I128_MIN = 2**127 - 1, -(2**127)


def boundaries(text):
    """Every boundary of a text as (bytes, scalar values, UTF-16 units), by Python's own encoders."""
    return [(len(text[:i].encode("utf-8")), i, len(text[:i].encode("utf-16-le")) // 2) for i in range(len(text) + 1)]


def runs(c):
    return [(r.start, r.end, r.labels) for r in c.runs()]


def spans(*triples):
    return [Span(*t) for t in triples]


class Units(unittest.TestCase):
    def test_the_worked_text_converts_at_every_width(self):
        for stride in (1, 4, 5, 64):
            ix = UnitIndex(E1, stride)
            self.assertEqual([ix.length(u) for u in UNITS], [11, 5, 6])
            self.assertEqual((ix.length("scalar"), ix.stride, ix.marks), (len(E1), stride, 11 // stride))
            self.assertEqual(ix.convert(E1, 10, "byte", "utf16"), 5)
            self.assertEqual(ix.convert(E1, 10, "byte", "scalar"), 4)
            self.assertEqual(ix.convert(E1, 3, "utf16", "byte"), 6)
            self.assertEqual(ix.convert(E1, 5, "utf16", "scalar"), 4)
            self.assertEqual(ix.convert(E1, 4, "scalar", "byte"), 10)
            self.assertEqual(ix.convert(E1, 11, "byte", "utf16"), 6)
            self.assertEqual(ix.convert(E1, 3, "byte", "byte"), 3)
            self.assertEqual(ix.neighbours(E1, 8, "byte"), (6, 10))
            self.assertEqual(ix.neighbours(E1, 6, "byte"), (6, 6))
            self.assertEqual(ix.neighbours(E1, 4, "utf16"), (3, 5))
            for offset, source, target, reason in (
                (2, "byte", "byte", "byte offset 2 is inside a character; the boundaries beside it are 1 and 3"),
                (2, "byte", "utf16", "byte offset 2 is inside a character; the boundaries beside it are 1 and 3"),
                (8, "byte", "scalar", "byte offset 8 is inside a character; the boundaries beside it are 6 and 10"),
                (4, "utf16", "byte", "utf16 offset 4 is inside a character; the boundaries beside it are 3 and 5"),
                (7, "utf16", "byte", "utf16 offset 7 is past the end, 6"),
                (6, "scalar", "byte", "scalar offset 6 is past the end, 5"),
            ):
                with self.assertRaises(OutsideDomain) as refused:
                    ix.convert(E1, offset, source, target)
                self.assertEqual((refused.exception.operation, refused.exception.reason), ("a unit index", reason))
            with self.assertRaises(OutsideDomain) as refused:
                ix.neighbours(E1, 7, "utf16")
            self.assertEqual(refused.exception.reason, "utf16 offset 7 is past the end, 6")

    def test_the_index_has_the_bytes_and_digests_worked_by_hand(self):
        for stride, size, digest in (
            (64, 53, "3662ebaee121a870f20d73c16f335fcb0dec954b2b1703e85e4d9f1e2c134739"),
            (4, 101, "8e9cc17552bb2f1eb83ef6522a9a9bda54c1492143b64afb75eb104e54396f08"),
            (5, 101, "28d84874d6a9152fbaf1bdd3d165c376b95f5c85c67816f4253856243209d223"),
            (1, 317, "73b080aba175d5671bda080c2a064913991be49133823553ef82e30b820a5414"),
        ):
            ix = UnitIndex(E1, stride)
            data = ix.bytes()
            self.assertEqual((len(data), ix.digest()), (size, digest))
            self.assertEqual(hashlib.sha256(data).hexdigest(), digest)
            self.assertEqual(data[:13], b"span-units 1\n")
            self.assertEqual(UnitIndex.read(data), ix)
            self.assertTrue(check_index(E1, ix))
        marks = UnitIndex(E1, 4).bytes()[53:]
        self.assertEqual([int.from_bytes(marks[i:i + 8], "little") for i in range(0, 48, 8)], [6, 3, 3, 10, 4, 5])
        self.assertEqual(repr(UnitIndex(E1, 4)), "UnitIndex(stride=4, marks=2)")
        self.assertNotEqual(UnitIndex(E1, 4), UnitIndex(E1, 5))

    def test_the_empty_text_is_an_index_of_nothing(self):
        ix = UnitIndex("", 1)
        self.assertEqual(([ix.length(u) for u in UNITS], ix.marks), ([0, 0, 0], 0))
        for source, target in itertools.product(UNITS, UNITS):
            self.assertEqual(ix.convert("", 0, source, target), 0)
            with self.assertRaises(OutsideDomain):
                ix.convert("", 1, source, target)
        self.assertEqual(ix.bytes(), b"span-units 1\n" + (1).to_bytes(8, "little") + bytes(32))
        self.assertEqual(ix.digest(), "4605a31ea9b36a9cd615536c69221832064e4b43470600ba61c7e4926fb50291")
        self.assertTrue(check_index("", ix))
        self.assertFalse(check_index("a", ix))

    def test_the_examples_of_the_two_rfcs_count_as_they_print(self):
        for text, octets, lengths in (
            ("\u0041\u2262\u0391\u002e", "41 E2 89 A2 CE 91 2E", [7, 4, 4]),  # RFC 3629, section 7
            ("\ud55c\uad6d\uc5b4", "ED 95 9C EA B5 AD EC 96 B4", [9, 3, 3]),
            ("\u65e5\u672c\u8a9e", "E6 97 A5 E6 9C AC E8 AA 9E", [9, 3, 3]),
            ("\ufeff\U000233b4", "EF BB BF F0 A3 8E B4", [7, 2, 3]),
            ("\U00012345=Ra", "F0 92 8D 85 3D 52 61", [7, 4, 5]),  # RFC 2781, section 5: D808 DF45 003D 0052 0061
        ):
            self.assertEqual(text.encode("utf-8"), bytes.fromhex(octets))
            ix = UnitIndex(text, 2)
            self.assertEqual([ix.length(u) for u in UNITS], lengths, text)
            self.assertTrue(check_index(text, ix))
        self.assertEqual("\U00012345=Ra".encode("utf-16-be").hex(), "d808df45003d00520061")

    def test_every_small_text_converts_as_pythons_encoders_count_at_every_stride(self):
        texts = [""]
        for size in range(1, 4):
            texts += ["".join(t) for t in itertools.product("aé€😀", repeat=size)]
        for text in texts:
            bounds = boundaries(text)
            for stride in (1, 2, 3, 5, 64):
                ix = UnitIndex(text, stride)
                self.assertEqual(tuple(ix.length(u) for u in UNITS), bounds[-1])
                self.assertTrue(check_index(text, ix))
                self.assertEqual(UnitIndex.read(ix.bytes()), ix)
                for f, source in enumerate(UNITS):
                    for offset in range(bounds[-1][f] + 2):
                        at = [b for b in bounds if b[f] == offset]
                        for t, target in enumerate(UNITS):
                            if at:
                                self.assertEqual(ix.convert(text, offset, source, target), at[0][t])
                                self.assertEqual(ix.convert(text, at[0][t], target, source), offset)
                            else:
                                with self.assertRaises(OutsideDomain):
                                    ix.convert(text, offset, source, target)
                        if at:
                            self.assertEqual(ix.neighbours(text, offset, source), (offset, offset))
                        elif offset <= bounds[-1][f]:
                            lo = max(b[f] for b in bounds if b[f] < offset)
                            hi = min(b[f] for b in bounds if b[f] > offset)
                            self.assertEqual(ix.neighbours(text, offset, source), (lo, hi))

    def test_what_is_refused_and_as_what(self):
        ix = UnitIndex(E1, 4)
        with self.assertRaises(OutsideDomain) as refused:
            UnitIndex("abc", 0)
        self.assertEqual((refused.exception.operation, refused.exception.reason), ("a unit index", "a stride of 0"))
        with self.assertRaises(OutsideDomain) as refused:
            UnitIndex("a" * (2**20 + 1), 1)
        self.assertIn("1048577 marks, past MAX_MARKS, 1048576", refused.exception.reason)
        self.assertEqual(UnitIndex("a" * 2**20, 1).marks, 2**20)
        with self.assertRaises(OutsideDomain) as refused:
            ix.length("chars")
        self.assertEqual(refused.exception.operation, "a unit of offsets")
        for call in (lambda: ix.convert(E1, 0, "Byte", "utf16"), lambda: ix.convert(E1, 0, "byte", ""),
                     lambda: ix.neighbours(E1, 0, "utf-16")):
            with self.assertRaises(OutsideDomain):
                call()
        with self.assertRaises(OutsideDomain) as refused:
            ix.convert("abc", 1, "byte", "byte")
        self.assertEqual(refused.exception.reason, "the text has 3 bytes and the index was built from 11")
        with self.assertRaises(OutsideDomain) as refused:
            ix.convert("😀€éaz", 7, "byte", "scalar")
        self.assertEqual(refused.exception.reason, "the index was not built from this text")
        self.assertFalse(check_index("😀€éaz", ix))
        # A number that is not a whole number a usize holds: below 0 is OutsideDomain, past 64 bits Overflow.
        for value, error in ((-1, OutsideDomain), (I128_MIN, OutsideDomain), (2**64, Overflow), (I128_MAX, Overflow),
                             (1.0, OutsideDomain), ("1", OutsideDomain), (True, OutsideDomain), (None, OutsideDomain)):
            for call in (lambda: UnitIndex(E1, value), lambda: ix.convert(E1, value, "byte", "byte"),
                         lambda: ix.neighbours(E1, value, "byte"), lambda: Span(value, 2**64 - 1, 0),
                         lambda: Span(0, value, 0), lambda: cover(value, []), lambda: nest([]).forest.chain(value)):
                with self.assertRaises(error, msg=repr(value)):
                    call()
        with self.assertRaises(OutsideDomain):
            ix.convert(E1, 2**64 - 1, "scalar", "byte")
        self.assertEqual(UnitIndex(E1, 2**64 - 1).marks, 0)

    def test_a_lone_surrogate_is_refused_by_python_before_the_crate(self):
        # A str with a lone surrogate has no UTF-8: Python refuses it before the crate reads a byte, with its own
        # UnicodeEncodeError and none of the six refusals. JavaScript replaces it with U+FFFD (test_js_span.mjs).
        lone, ix = "a\ud800b", UnitIndex("abc", 1)
        for call in (lambda: UnitIndex(lone, 1), lambda: ix.convert(lone, 0, "byte", "byte"),
                     lambda: ix.neighbours(lone, 0, "byte"), lambda: check_index(lone, ix)):
            with self.assertRaises(UnicodeEncodeError):
                call()

    def test_a_text_of_the_same_bytes_is_the_callers_to_vouch_for(self):
        # "éa" has the bytes of "aé" in number: the index of "aé" answers for "aé", and only check_index tells.
        ix = UnitIndex("aé", 1)
        self.assertFalse(check_index("éa", ix))
        self.assertEqual(ix.convert("éa", 1, "scalar", "byte"), 1)
        self.assertEqual(UnitIndex("éa", 1).convert("éa", 1, "scalar", "byte"), 2)
        # Where the marks are found not to fit while the text is read, it is refused.
        with self.assertRaises(OutsideDomain):
            UnitIndex("aé€😀z", 4).convert("😀€éaz", 7, "byte", "scalar")
        self.assertEqual(ix.convert("aé", 1, "byte", "scalar"), 1)

    def test_bytes_that_are_not_canonical_are_refused(self):
        good = UnitIndex(E1, 4).bytes()
        for data, word in ((b"", "header"), (b"span-units 2\n", "header"), (good[:20], "the bytes end inside the stride"),
                           (good[:-1], "100 bytes, where 2 marks take 101"), (good + b"\0", "102 bytes"),
                           (good[:13] + bytes(8) + good[21:], "the stride is 0"),
                           (good[:53] + (12).to_bytes(8, "little") + good[61:], "mark 1")):
            with self.assertRaises(OutsideDomain) as refused:
                UnitIndex.read(data)
            self.assertEqual(refused.exception.operation, "a unit index read from bytes")
            self.assertIn(word, refused.exception.reason)
        # A forged index reads, and the checker refuses it: mark 1 moved to the next boundary.
        forged = UnitIndex.read(good[:53] + good[77:101] + good[77:])
        self.assertFalse(check_index(E1, forged))
        self.assertEqual(forged.bytes(), good[:53] + good[77:101] + good[77:])


class Covers(unittest.TestCase):
    def test_a_span_holds_what_it_is_given(self):
        s = Span(2, 6, 7)
        self.assertEqual((s.start, s.end, s.label, repr(s)), (2, 6, 7, "Span(2, 6, 7)"))
        self.assertEqual(s, Span(2, 6, 7))
        self.assertNotEqual(s, Span(2, 6, 8))
        self.assertEqual(len({s, Span(2, 6, 7), Span(2, 7, 7)}), 2)
        top = Span(0, 2**64 - 1, 2**32 - 1)
        self.assertEqual((top.end, top.label), (2**64 - 1, 2**32 - 1))
        with self.assertRaises(OutsideDomain) as refused:
            Span(5, 4, 0)
        self.assertEqual((refused.exception.operation, refused.exception.reason),
                         ("a span", "the start 5 is past the end 4"))
        for label, error in ((-1, OutsideDomain), (2**32, Overflow), (I128_MAX, Overflow), (I128_MIN, OutsideDomain)):
            with self.assertRaises(error):
                Span(0, 1, label)
        with self.assertRaises(AttributeError):
            s.start = 3

    def test_the_worked_cover_has_an_overlap_a_merge_and_an_empty_span(self):
        given = spans((2, 6, 7), (4, 9, 3), (6, 9, 7), (10, 10, 5))
        c = cover(12, given)
        self.assertEqual(runs(c), [(0, 2, ()), (2, 4, (7,)), (4, 9, (3, 7)), (9, 12, ())])
        self.assertEqual((c.length, c.count, repr(c)), (12, 4, "Cover(length=12, count=4)"))
        run = c.run(2)
        self.assertIsInstance(run, Run)
        self.assertEqual((run.start, run.end, run.labels, repr(run)), (4, 9, (3, 7), "Run(start=4, end=9, labels=[3, 7])"))
        self.assertEqual(run, c.runs()[2])
        self.assertEqual(hash(run), hash(c.runs()[2]))
        self.assertIsNone(c.run(4))
        self.assertIsNone(c.run(2**64 - 1))
        data = c.bytes()
        self.assertEqual(len(data), 137)
        self.assertEqual(data[:13] + data[13:29], b"span-cover 1\n" + (12).to_bytes(8, "little") + (4).to_bytes(8, "little"))
        self.assertEqual(c.digest(), "85f6030cad5367c2b86034f31a3f6dd1547c72461dd901840b85c55f9ba2bc8b")
        self.assertEqual(hashlib.sha256(data).hexdigest(), c.digest())
        self.assertEqual(Cover.read(data), c)
        self.assertTrue(check_cover(12, given, c))
        # Order and repetition do not matter, and an empty span changes nothing.
        self.assertEqual(cover(12, given[::-1] + given[:2]).bytes(), data)
        self.assertEqual(cover(12, given[:3]), c)

    def test_covers_at_the_extremes(self):
        none = cover(0, [])
        self.assertEqual((none.count, none.length, none.runs(), none.run(0)), (0, 0, [], None))
        self.assertEqual(none.bytes(), b"span-cover 1\n" + bytes(16))
        self.assertEqual(none.digest(), "9a952ae2faabeb56cd084f0bdb875064fd8a95c90d85517b3710fb6f9885c678")
        gap = cover(5, [])
        self.assertEqual(runs(gap), [(0, 5, ())])
        self.assertEqual(gap.digest(), "286ad727f22de05124de548ebd3492371d5c8dde4f9cc977c100e52f87f658c4")
        whole = spans((0, 2**64 - 1, 2**32 - 1))
        top = cover(2**64 - 1, whole)
        self.assertEqual(runs(top), [(0, 2**64 - 1, (2**32 - 1,))])
        self.assertEqual(top.digest(), "acdd731ecfa9f645931a5f14250e5a662fa4278e322f67fcdda7d9b8ff12dc2c")
        self.assertTrue(check_cover(2**64 - 1, whole, top))
        self.assertEqual(Cover.read(top.bytes()), top)
        self.assertEqual(runs(cover(4, spans((0, 2, 1), (2, 4, 1)))), [(0, 4, (1,))])
        self.assertEqual(runs(cover(4, spans((0, 2, 1), (2, 4, 2)))), [(0, 2, (1,)), (2, 4, (2,))])

    def test_every_small_cover_keeps_the_laws_against_a_count_by_position(self):
        one = [Span(s, e, label) for s in range(5) for e in range(s, 5) for label in (0, 1)]
        lists = [[]] + [[a] for a in one] + [[a, b] for a in one for b in one]
        for given in lists:
            c = cover(4, given)
            at = [tuple(sorted({s.label for s in given if s.start <= p < s.end})) for p in range(4)]
            found = runs(c)
            self.assertEqual([labels for start, end, labels in found for _ in range(start, end)], at)
            self.assertEqual([start for start, _, _ in found], [0] + [end for _, end, _ in found][:-1])
            self.assertTrue(all(a[2] != b[2] for a, b in zip(found, found[1:])))
            self.assertLessEqual(c.count, 2 * len(given) + 1)
            for label in (0, 1):
                carried = sum(end - start for start, end, labels in found if label in labels)
                self.assertEqual(carried, sum(label in labels for labels in at))
            self.assertTrue(check_cover(4, given, c))
            self.assertEqual(cover(4, given[::-1]).bytes(), c.bytes())
            self.assertEqual(Cover.read(c.bytes()), c)

    def test_what_is_refused_and_a_forged_cover(self):
        with self.assertRaises(OutsideDomain) as refused:
            cover(3, spans((0, 4, 0)))
        self.assertEqual((refused.exception.operation, refused.exception.reason),
                         ("a cover of spans", "interval 0 ends at 4, past the length 3"))
        with self.assertRaises(OutsideDomain):
            cover(3, spans((0, 3, 0), (4, 4, 0)))
        with self.assertRaises(TypeError):
            cover(3, [(0, 1, 0)])
        # n spans [i, 2n - i) labelled i give 2n - 1 runs and n² labels: 2,048 is the most that is held.
        stairs = [Span(i, 4096 - i, i) for i in range(2048)]
        held = cover(4096, stairs)
        self.assertEqual((held.count, sum(len(r.labels) for r in held.runs())), (4095, 2**22))
        self.assertTrue(check_cover(4096, stairs, held))
        with self.assertRaises(OutsideDomain) as refused:
            cover(4098, [Span(i, 4098 - i, i) for i in range(2049)])
        self.assertEqual(refused.exception.reason, "more than MAX_CELLS, 4194304, labels over the runs")
        many = [Span(0, 1, 0)] * (2**22 + 1)
        for call in (lambda: cover(1, many), lambda: nest(many)):
            with self.assertRaises(OutsideDomain) as refused:
                call()
            self.assertEqual(refused.exception.reason, "4194305 intervals, past MAX_SPANS, 4194304")
        given = spans((2, 6, 7), (4, 9, 3))
        good = cover(12, given)
        self.assertFalse(check_cover(12, given[:1], good))
        self.assertFalse(check_cover(13, given, good))
        self.assertFalse(check_cover(12, given, cover(12, spans((2, 6, 7), (4, 8, 3)))))
        self.assertFalse(check_cover(3, spans((0, 4, 0)), cover(3, [])))
        data = good.bytes()
        for forged, word in ((data[:-1], "the bytes end inside"), (data + b"\0", "1 bytes follow the last field"),
                             (b"span-cover 2\n", "header"),
                             (data[:13] + (13).to_bytes(8, "little") + data[21:], "the runs end at 12, where the length is 13")):
            with self.assertRaises(OutsideDomain) as refused:
                Cover.read(forged)
            self.assertEqual(refused.exception.operation, "a cover read from bytes")
            self.assertIn(word, refused.exception.reason)
        # A boundary moved by one reads as a cover, and the checker refuses it.
        moved = bytearray(data)
        moved[37], moved[53] = 3, 3
        self.assertEqual(runs(Cover.read(bytes(moved)))[:2], [(0, 3, ()), (3, 4, (7,))])
        self.assertFalse(check_cover(12, given, Cover.read(bytes(moved))))


class Nestings(unittest.TestCase):
    def test_the_worked_forest_has_a_tie_and_answers_each_position(self):
        given = spans((0, 10, 1), (2, 5, 2), (2, 5, 3), (6, 9, 2), (7, 8, 4), (12, 14, 1))
        nesting = nest(given)
        self.assertIsInstance(nesting, Nesting)
        self.assertEqual((nesting.kind, nesting.crossing, repr(nesting)), ("laminar", None, "Nesting(laminar, 6 spans)"))
        forest = nesting.forest
        self.assertIsInstance(forest, Forest)
        self.assertEqual((len(forest), repr(forest)), (6, "Forest(6 spans)"))
        self.assertEqual([forest.parent(i) for i in range(6)], [None, 0, 1, 0, 3, None])
        self.assertEqual([forest.depth(i) for i in range(6)], [0, 1, 2, 1, 2, 0])
        self.assertEqual([forest.span(i) for i in range(6)], given)
        self.assertEqual((forest.parent(6), forest.depth(6), forest.span(6)), (None, None, None))
        for position, chain in ((0, [0]), (2, [0, 1, 2]), (4, [0, 1, 2]), (5, [0]), (7, [0, 3, 4]), (9, [0]), (10, []),
                                (11, []), (14, []), (2**64 - 1, []), (13, [5])):
            self.assertEqual(forest.chain(position), chain)
            self.assertEqual(forest.innermost(position), chain[-1] if chain else None)
            self.assertEqual(chain, [i for i in sorted(range(6), key=forest.depth)
                                     if given[i].start <= position < given[i].end])
        data = nesting.bytes()
        self.assertEqual((len(data), data[:14]), (190, b"span-forest 1\n"))
        self.assertEqual(nesting.digest(), "8e049ae2f337908355aa3e2f89f62e70bc0bdde2275b5fda6b2b7e2817b22114")
        self.assertEqual(hashlib.sha256(data).hexdigest(), nesting.digest())
        self.assertEqual(Nesting.read(data), nesting)
        self.assertEqual(Nesting.read(data).forest, forest)
        self.assertTrue(check_nesting(given, nesting))

    def test_crossing_abutting_shared_ends_and_nothing(self):
        crossed = nest(spans((0, 5, 0), (3, 8, 0)))
        self.assertEqual((crossed.kind, crossed.crossing, crossed.forest), ("crossing", (0, 1), None))
        self.assertEqual(repr(crossed), "Nesting(crossing=(0, 1))")
        self.assertEqual(crossed.bytes(), b"span-crossing 1\n" + bytes(8) + (1).to_bytes(8, "little"))
        self.assertEqual(crossed.digest(), "2cdf5eb3a7b1835a301f89364d004ebb3fafb1d30282965566495d230cbef813")
        self.assertEqual(Nesting.read(crossed.bytes()), crossed)
        self.assertEqual(nest(spans((3, 8, 0), (0, 5, 0))).crossing, (1, 0))
        touching = nest(spans((0, 5, 0), (5, 8, 0))).forest
        self.assertEqual([touching.parent(0), touching.parent(1)], [None, None])
        shared = nest(spans((0, 5, 0), (0, 8, 0))).forest
        self.assertEqual([shared.parent(0), shared.parent(1)], [1, None])
        three = spans((0, 4, 0), (2, 6, 0), (5, 9, 0), (1, 3, 0))
        pair = nest(three)
        self.assertEqual(pair.crossing, (3, 1))
        self.assertEqual(pair.digest(), "4a059a837faadc681d4bf05df735647615680a471a756e5b521cb1cea878b3e5")
        self.assertTrue(check_nesting(three, pair))
        nothing = nest([])
        self.assertEqual((nothing.kind, len(nothing.forest), nothing.forest.chain(0)), ("laminar", 0, []))
        self.assertEqual(nothing.bytes(), b"span-forest 1\n" + bytes(8))
        self.assertEqual(nothing.digest(), "ca9a46ec5370f75ceef6508010ac9835bce2e4a47be958e1560ef2dbcd6ad688")
        self.assertTrue(check_nesting([], nothing))
        wide = spans((0, 2**64 - 1, 2**32 - 1), (2**64 - 2, 2**64 - 1, 0))
        far = nest(wide)
        self.assertEqual((far.forest.chain(2**64 - 2), far.forest.innermost(2**64 - 1)), ([0, 1], None))
        self.assertEqual(Nesting.read(far.bytes()), far)

    def test_every_small_list_nests_or_crosses_as_a_search_of_all_pairs_says(self):
        one = [Span(s, e, 0) for s in range(5) for e in range(s + 1, 6)]
        for size in range(4):
            for given in itertools.product(one, repeat=size):
                given = list(given)
                n = len(given)
                pairs = [(a, b) for a in range(n) for b in range(n)
                         if given[a].start < given[b].start < given[a].end < given[b].end]
                nesting = nest(given)
                self.assertTrue(check_nesting(given, nesting))
                self.assertEqual(nesting.kind, "crossing" if pairs else "laminar")
                if pairs:
                    self.assertIn(nesting.crossing, pairs)
                    order = sorted(range(n), key=lambda i: (given[i].start, -given[i].end, i))
                    second = min((b for _, b in pairs), key=order.index)
                    first = max((a for a, b in pairs if b == second), key=order.index)
                    self.assertEqual(nesting.crossing, (first, second))
                    continue
                forest = nesting.forest
                for k in range(n):
                    holders = [q for q in range(n) if q != k and given[q].start <= given[k].start
                               and given[k].end <= given[q].end
                               and ((given[q].start, given[q].end) != (given[k].start, given[k].end) or q < k)]
                    self.assertEqual(forest.depth(k), len(holders))
                    inner = [q for q in holders if forest.depth(q) == len(holders) - 1]
                    self.assertEqual(forest.parent(k), inner[0] if inner else None)
                for position in range(7):
                    holding = sorted((q for q in range(n) if given[q].start <= position < given[q].end),
                                     key=forest.depth)
                    self.assertEqual(forest.chain(position), holding)
                for a in range(n):
                    for b in range(n):
                        forged = Nesting.read(b"span-crossing 1\n" + a.to_bytes(8, "little") + b.to_bytes(8, "little"))
                        self.assertFalse(check_nesting(given, forged))

    def test_what_is_refused_and_a_forged_nesting(self):
        with self.assertRaises(OutsideDomain) as refused:
            nest(spans((0, 4, 0), (3, 3, 0)))
        self.assertEqual((refused.exception.operation, refused.exception.reason),
                         ("a nesting of spans",
                          "interval 1 is empty: it contains no position and has no place in a nesting"))
        with self.assertRaises(TypeError):
            nest([(0, 1, 0)])
        given = spans((0, 10, 1), (2, 5, 2), (2, 5, 3), (6, 9, 2), (7, 8, 4), (12, 14, 1))
        good = nest(given)
        data = good.bytes()

        def with_parent(i, parent):
            at = 22 + 28 * i + 20
            return Nesting.read(data[:at] + parent.to_bytes(8, "little") + data[at + 8:])

        root = 2**64 - 1
        self.assertTrue(check_nesting(given, with_parent(2, 1)))
        for i, parent, why in ((2, 0, "the grandparent"), (4, 0, "the grandparent"), (3, 1, "a sibling"),
                               (5, 0, "a root under a span that does not hold it"),
                               (1, root, "a child made a root")):
            self.assertFalse(check_nesting(given, with_parent(i, parent)), why)
        # A span under itself, and two equal spans each under the other, are no forest at all.
        for i, parent, word in ((1, 1, "an interval is its own ancestor"), (1, 2, "an interval is its own ancestor"),
                                (4, 6, "not an index below 6")):
            with self.assertRaises(OutsideDomain) as refused:
                with_parent(i, parent)
            self.assertEqual(refused.exception.operation, "a nesting read from bytes")
            self.assertIn(word, refused.exception.reason)
        for forged, word in ((data[:-1], "189 bytes, where 6 intervals take 190"), (b"span-forest 2\n", "header"),
                             (b"span-crossing 1\n", "the bytes end inside the first index"),
                             (data[:22] + bytes(8) + data[22:30] + data[38:], "interval 0 is [0, 0)")):
            with self.assertRaises(OutsideDomain) as refused:
                Nesting.read(forged)
            self.assertIn(word, refused.exception.reason)
        crossing = lambda first, second: Nesting.read(  # noqa: E731
            b"span-crossing 1\n" + first.to_bytes(8, "little") + second.to_bytes(8, "little"))
        for first, second in ((0, 1), (1, 3), (1, 2), (0, 0), (0, 6), (root, 0)):
            self.assertFalse(check_nesting(given, crossing(first, second)))
        pair = spans((0, 5, 0), (3, 8, 0))
        self.assertTrue(check_nesting(pair, crossing(0, 1)))
        self.assertFalse(check_nesting(pair, crossing(1, 0)))
        self.assertFalse(check_nesting(spans((0, 5, 0), (5, 8, 0)), crossing(0, 1)))
        self.assertFalse(check_nesting(pair, nest(spans((0, 5, 0), (5, 8, 0)))))
        self.assertFalse(check_nesting(given[:5], good))
        self.assertIsInstance(Refused("x"), Exception)


if __name__ == "__main__":
    unittest.main()
