"""Shared runs and the overlap of windows against a plain reference written apart (`tests/reference/align.py`,
standard library only).

Three kinds of test, each on the built package as a black box. Every small pair of sequences, with the reference's
answer beside the package's: the runs, their bytes and digest, the window pairs, the seven counts of an overlap, its
three ratios and its bytes, each limit at its value and one past. Forged runs and forged counts, each refused by the
constructor or by a checker exactly where the reference's rule refuses it, beside true values that pass. And values
read from forged bytes: each refused as a whole text, or read back as the text it is.
"""
import importlib.util
import itertools
import re
import unittest
from fractions import Fraction
from pathlib import Path

from fastwsp import GrammarError, OutsideDomain, Overflow, Refused
from fastwsp.ground.align import Overlap, SharedRuns, common_runs, overlap

_spec = importlib.util.spec_from_file_location("align_reference", Path(__file__).parent / "reference" / "align.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

TOP = 2**64 - 1
I128_MAX = 2**127 - 1
I128_MIN = -(2**127)
RUNS_OP = "shared runs"
OVERLAP_OP = "an overlap"
# A count of one followed by a noun in the plural; "of 1 and 1 tokens" counts two things and is left as it is.
ONE_PLURAL = re.compile(r"(?<![0-9,.^])(?<!and )(?<!or )1 (cells|tokens|runs|windows|positions|counts|comparisons|lines"
                        r"|pairs)\b")


def sequences(letters, longest):
    for length in range(longest + 1):
        for word in itertools.product(letters, repeat=length):
            yield list(word)


def fields(value):
    return (value.width, value.first_len, value.second_len, value.first_distinct, value.second_distinct,
            value.shared, value.pairs)


def ratio(call):
    try:
        return call()
    except OutsideDomain as refused:
        assert refused.operation == OVERLAP_OP, refused.operation
        return None


def made(call, *args):
    """("value", what the call returned) or ("refused", the variant's name)."""
    try:
        return ("value", call(*args))
    except Refused as refused:
        return ("refused", type(refused).__name__)


class Words:
    reasons = []

    def refused(self, variant, operation, call, *args):
        with self.assertRaises(Refused) as caught:
            call(*args)
        self.assertIs(type(caught.exception), variant, (args, caught.exception))
        if operation is not None:
            self.assertEqual(caught.exception.operation, operation, args)
        self.words(str(caught.exception))
        return caught.exception

    def words(self, text):
        self.assertIsNone(ONE_PLURAL.search(text), text)
        Words.reasons.append(text)


SMALL = list(sequences("abc", 4))


class EverySmallPair(Words, unittest.TestCase):
    def test_every_pair_over_three_letters_of_up_to_four_tokens(self):
        """Every ordered pair over {a, b, c} of lengths 0 to 4, at least lengths and widths 1 to 4."""
        for first, second in itertools.product(SMALL, repeat=2):
            m, n = len(first), len(second)
            product = (m + 1) * (n + 1)
            runs_at = {}
            for least in range(1, 6):
                expected = ref.maximal_runs(first, second, least)
                found = common_runs(first, second, least, product)
                runs_at[least] = found
                self.assertEqual(found.runs, expected, (first, second, least))
                self.assertEqual((found.least, found.first_len, found.second_len), (least, m, n))
                self.assertEqual(found.count, len(expected))
                self.assertEqual(found.longest, max([run[2] for run in expected], default=0))
                text = ref.runs_text(least, m, n, expected)
                self.assertEqual(found.text(), text)
                self.assertEqual(found.bytes(), text.encode("ascii"))
                self.assertEqual(found.digest(), ref.runs_digest(least, m, n, expected))
                self.assertEqual(SharedRuns.read(text), found)
                self.assertEqual(SharedRuns(least, m, n, expected), found)
                self.assertIsNone(found.check(first, second))
                self.refused(OutsideDomain, RUNS_OP, common_runs, first, second, least, product - 1)
                for width in range(1, 7):
                    answer = ref.runs_window_pairs(least, expected, width)
                    if answer[0] == "value":
                        self.assertEqual(found.window_pairs(width), answer[1])
                    else:
                        self.refused(OutsideDomain, RUNS_OP, found.window_pairs, width)
            for width in range(1, 6):
                counts = ref.overlap(first, second, width)
                wa, wb = ref.window_count(m, width), ref.window_count(n, width)
                cells = (wa + wb) * width
                value = overlap(first, second, width, cells)
                self.assertEqual(fields(value), counts, (first, second, width))
                self.assertEqual((value.first_windows, value.second_windows), (wa, wb))
                self.assertEqual(value.either, counts[3] + counts[4] - counts[5])
                self.assertEqual((ratio(value.resemblance), ratio(value.first_contained),
                                  ratio(value.second_contained)), ref.ratios(*counts))
                for got in (ratio(value.resemblance), ratio(value.first_contained), ratio(value.second_contained)):
                    self.assertTrue(got is None or type(got) is Fraction)
                text = ref.overlap_text(*counts)
                self.assertEqual(value.text(), text)
                self.assertEqual(value.bytes(), text.encode("ascii"))
                self.assertEqual(value.digest(), ref.overlap_digest(*counts))
                self.assertEqual(Overlap.read(text), value)
                self.assertEqual(Overlap(*counts), value)
                if cells:
                    self.refused(OutsideDomain, OVERLAP_OP, overlap, first, second, width, cells - 1)
                checked = (wa + wb) ** 2 * width
                self.assertIsNone(value.check(first, second, checked))
                if checked:
                    self.refused(OutsideDomain, OVERLAP_OP, value.check, first, second, checked - 1)
                for least, runs in runs_at.items():
                    if least <= width:
                        self.assertIsNone(value.check_runs(runs))
                        self.assertEqual(value.pairs, runs.window_pairs(width))
                    else:
                        self.refused(OutsideDomain, OVERLAP_OP, value.check_runs, runs)

    def test_the_answer_is_the_same_under_a_renaming_of_the_tokens(self):
        renamings = [{"a": "z", "b": "y", "c": "x"}, {"a": "b", "b": "c", "c": "a"}, {"a": "a b", "b": "", "c": "ab"}]
        for first, second in itertools.product(list(sequences("abc", 3)), repeat=2):
            for names in renamings:
                other = ([names[t] for t in first], [names[t] for t in second])
                for k in range(1, 5):
                    self.assertEqual(common_runs(first, second, k, TOP), common_runs(*other, k, TOP))
                    self.assertEqual(overlap(first, second, k, TOP), overlap(*other, k, TOP))

    def test_the_two_domains_of_the_design_against_their_sums(self):
        """{a, b, c} to length 5 and {a, b} to length 7, at least lengths and widths 1 to 3: the sums computed apart
        when the capability was designed, a second anchor beside the reference."""
        anchors = {
            ("abc", 5): (364, [716_151, 150_264, 27_243], [897_627, 331_740, 85_698], [271_803, 138_252, 29_529],
                         [897_627, 181_476, 31_212], 15),
            ("ab", 7): (255, [770_558, 279_036, 94_712], [1_182_722, 691_200, 322_552], [122_018, 152_370, 94_490],
                        [1_182_722, 412_164, 133_128], 28),
        }
        for (letters, longest), (count, runs, lengths, shared, pairs, most) in anchors.items():
            every = list(sequences(letters, longest))
            self.assertEqual(len(every), count)
            sums = [[0] * 3 for _ in range(4)]
            widest = 0
            for first, second in itertools.product(every, repeat=2):
                for k in range(1, 4):
                    found = common_runs(first, second, k, TOP)
                    value = overlap(first, second, k, TOP)
                    sums[0][k - 1] += found.count
                    sums[1][k - 1] += sum(run[2] for run in found.runs)
                    sums[2][k - 1] += value.shared
                    sums[3][k - 1] += value.pairs
                    widest = max(widest, found.count)
            self.assertEqual(sums, [runs, lengths, shared, pairs], letters)
            self.assertEqual(widest, most)


class Limits(Words, unittest.TestCase):
    def test_least_and_width_of_zero_one_and_past_both(self):
        for first, second in ([], []), (["a"], []), (["a"], ["a"]), (list("abc"), list("cab")):
            self.refused(OutsideDomain, RUNS_OP, common_runs, first, second, 0, TOP)
            self.refused(OutsideDomain, OVERLAP_OP, overlap, first, second, 0, TOP)
            for k in (len(first) + len(second) + 1, TOP):
                runs = common_runs(first, second, k, TOP)
                self.assertEqual((runs.runs, runs.count, runs.longest), ([], 0, 0))
                self.assertEqual(runs.text(), ref.runs_text(k, len(first), len(second), []))
                value = overlap(first, second, k, 0)
                self.assertEqual(fields(value), (k, len(first), len(second), 0, 0, 0, 0))
                for call in (value.resemblance, value.first_contained, value.second_contained):
                    self.refused(OutsideDomain, OVERLAP_OP, call)
                self.assertIsNone(value.check(first, second, 0))
                self.assertIsNone(value.check_runs(common_runs(first, second, 1, TOP)))

    def test_empty_and_one_token(self):
        self.refused(OutsideDomain, RUNS_OP, common_runs, [], [], 1, 0)
        self.assertEqual(common_runs([], [], 1, 1).text(), "shared-runs\nleast 1\nfirst 0\nsecond 0\n")
        self.assertEqual(common_runs([], [], 1, 1).digest(),
                         "9dcfdb75964d9f2f85a9f5388b130d809b5fe6f466c0cef0d04aab21438e3feb")
        self.assertEqual(common_runs(["a"], ["a"], 1, 4).runs, [(0, 0, 1)])
        self.refused(OutsideDomain, RUNS_OP, common_runs, ["a"], ["a"], 1, 3)
        one = overlap(["a"], ["a"], 1, 2)
        self.assertEqual(fields(one), (1, 1, 1, 1, 1, 1, 1))
        self.assertEqual(one.resemblance(), 1)
        self.refused(OutsideDomain, OVERLAP_OP, overlap, ["a"], ["a"], 1, 1)
        empty = overlap([], [], 1, 0)
        self.assertEqual(empty.digest(), "02e379cd40c368045b82473d70a2f83a5c232f2481324210e7c4ddbb6e2b8334")
        side = overlap([], list("abc"), 1, 3)
        self.assertEqual((side.resemblance(), side.second_contained()), (0, 0))
        self.refused(OutsideDomain, OVERLAP_OP, side.first_contained)

    def test_the_most_runs_a_value_holds_and_one_more(self):
        first, second = list("ab") * 1024, list("ac") * 1024
        found = common_runs(first, second, 1, TOP)
        self.assertEqual(found.count, ref.MAX_RUNS)
        self.assertEqual(found.runs[:3], [(0, 0, 1), (0, 2, 1), (0, 4, 1)])
        self.assertEqual(found.runs[-1], (2046, 2046, 1))
        self.assertIsNone(found.check(first, second))
        self.assertEqual(SharedRuns.read(found.text()), found)
        refused = self.refused(OutsideDomain, RUNS_OP, common_runs, first + ["d"], second + ["d"], 1, TOP)
        self.assertIn("least", refused.reason)
        self.assertTrue(re.search(r"1,?048,?576", refused.reason), refused.reason)
        # A greater least length gives fewer: none of these runs has two tokens.
        self.assertEqual(common_runs(first + ["d"], second + ["d"], 2, TOP).count, 0)
        runs = [(i, 0, 1) for i in range(ref.MAX_RUNS + 1)]
        self.assertEqual(SharedRuns(1, ref.MAX_RUNS + 1, 1, runs[:-1]).count, ref.MAX_RUNS)
        self.refused(OutsideDomain, RUNS_OP, SharedRuns, 1, ref.MAX_RUNS + 1, 1, runs)

    def test_the_most_windows_and_one_more(self):
        half = 1 << 21
        tokens = ["a"] * (half + 1)
        value = overlap(tokens[:half], tokens[:half], 1, TOP)
        self.assertEqual(fields(value), (1, half, half, 1, 1, 1, half * half))
        self.refused(OutsideDomain, OVERLAP_OP, overlap, tokens, tokens[:half], 1, TOP)
        self.refused(OutsideDomain, OVERLAP_OP, overlap, tokens[:half], tokens, 1, TOP)
        # At width 2 the same sequences have one window fewer each, and pass.
        self.assertEqual(overlap(tokens, tokens, 2, TOP).first_windows, half)

    def test_the_constructors_at_sixty_four_bits(self):
        self.refused(Overflow, "a shared run's end", SharedRuns, 1, TOP, TOP, [(TOP, 0, 1)])
        self.refused(Overflow, "a shared run's end", SharedRuns, 1, TOP, TOP, [(0, TOP, 1)])
        self.assertEqual(SharedRuns(1, TOP, TOP, [(TOP - 1, 0, 1)]).count, 1)
        self.assertEqual(SharedRuns(1, TOP, TOP, [(0, 0, TOP)]).longest, TOP)
        self.assertEqual(SharedRuns(TOP, TOP, TOP, [(0, 0, TOP)]).window_pairs(TOP), 1)
        twice = SharedRuns(1, TOP, TOP, [(0, 0, TOP), (0, 1, TOP - 1)])
        self.refused(Overflow, "shared runs' window pairs", twice.window_pairs, 1)
        # At width 2^63 the two runs give 2^63 and 2^63 - 1 pairs, the sum exactly 2^64 - 1; one width less passes it.
        self.assertEqual(twice.window_pairs(2**63), TOP)
        self.refused(Overflow, "shared runs' window pairs", twice.window_pairs, 2**63 - 1)
        self.refused(OutsideDomain, RUNS_OP, SharedRuns(2, 5, 5, []).window_pairs, 1)
        self.refused(OutsideDomain, RUNS_OP, SharedRuns(2, 5, 5, []).window_pairs, 0)
        self.refused(Overflow, "an overlap's counts", Overlap, 1, TOP, TOP, TOP, TOP, 0, 0)
        full = Overlap(1, TOP, TOP, TOP, TOP, TOP, TOP)
        self.assertEqual((full.first_windows, full.either, full.resemblance()), (TOP, TOP, 1))
        self.assertEqual(Overlap(TOP, TOP, TOP, 1, 1, 1, 1).first_windows, 1)
        self.assertEqual(Overlap(TOP, TOP - 1, TOP, 0, 1, 0, 0).first_windows, 0)
        for counts in ((0, 1, 1, 0, 0, 0, 0), (1, 2, 2, 3, 1, 1, 1), (1, 2, 2, 1, 1, 1, 0), (1, 2, 2, 0, 1, 0, 0)):
            self.refused(OutsideDomain, OVERLAP_OP, Overlap, *counts)
        for runs in ([(0, 0, 1), (0, 0, 1)], [(1, 0, 1), (0, 1, 1)], [(2, 0, 2)]):
            self.refused(OutsideDomain, RUNS_OP, SharedRuns, 1, 3, 3, runs)
        self.refused(OutsideDomain, RUNS_OP, SharedRuns, 2, 3, 3, [(0, 0, 1)])
        self.refused(OutsideDomain, RUNS_OP, SharedRuns, 0, 1, 1, [])

    def test_counts_from_the_carriers(self):
        for bad in (1.0, True, -1, I128_MIN):
            self.refused(OutsideDomain, None, common_runs, ["a"], ["a"], bad, 9)
            self.refused(OutsideDomain, None, common_runs, ["a"], ["a"], 1, bad)
            self.refused(OutsideDomain, None, overlap, ["a"], ["a"], bad, 9)
            self.refused(OutsideDomain, None, overlap, ["a"], ["a"], 1, bad)
            self.refused(OutsideDomain, None, SharedRuns, 1, 1, 1, [(0, 0, bad)])
            self.refused(OutsideDomain, None, Overlap, 1, 1, 1, 1, 1, 1, bad)
            self.refused(OutsideDomain, None, common_runs([], [], 1, 1).window_pairs, bad)
            self.refused(OutsideDomain, None, overlap([], [], 1, 1).check, [], [], bad)
        for big in (2**64, I128_MAX):
            self.refused(Overflow, None, common_runs, ["a"], ["a"], big, 9)
            self.refused(Overflow, None, overlap, ["a"], ["a"], 1, big)
            self.refused(Overflow, None, SharedRuns, 1, big, 1, [])
            self.refused(Overflow, None, Overlap, 1, 1, 1, 1, 1, 1, big)
        for tokens in ([1], [None], ["a", b"b"]):
            with self.assertRaises(TypeError):
                common_runs(tokens, ["a"], 1, 9)
            with self.assertRaises(TypeError):
                overlap(["a"], tokens, 1, 9)
            with self.assertRaises(TypeError):
                common_runs([], [], 1, 1).check(tokens, [])


class Order(Words, unittest.TestCase):
    """Every refusal in its order: where an input is wrong in two ways, it is refused for the first in the order the
    design gives, with the words it has when it is wrong in that way alone."""

    def same(self, call, args, alone):
        first = self.refused(OutsideDomain, None, call, *args)
        second = self.refused(OutsideDomain, None, call, *alone)
        self.assertEqual(str(first), str(second), args)

    def test_common_runs_least_then_cells_then_runs(self):
        self.same(common_runs, (["a"], ["a"], 0, 0), (["a"], ["a"], 0, TOP))
        first, second = list("ab") * 1024 + ["d"], list("ac") * 1024 + ["d"]
        cells = 2050 * 2050 - 1
        refused = self.refused(OutsideDomain, RUNS_OP, common_runs, first, second, 1, cells)
        self.assertIn(str(2050 * 2050), refused.reason)
        self.assertIn(str(cells), refused.reason)
        self.assertIn("4", self.refused(OutsideDomain, RUNS_OP, common_runs, ["a"], ["a"], 1, 3).reason)
        self.assertIn("1 cell", self.refused(OutsideDomain, RUNS_OP, common_runs, [], [], 1, 0).reason)

    def test_overlap_width_then_cells_then_windows(self):
        self.same(overlap, (["a"], ["a"], 0, 0), (["a"], ["a"], 0, TOP))
        tokens = ["a"] * (1 << 21)
        refused = self.refused(OutsideDomain, OVERLAP_OP, overlap, tokens + ["a"], tokens, 1, 5)
        self.assertNotEqual(str(refused), str(self.refused(OutsideDomain, OVERLAP_OP, overlap, tokens + ["a"],
                                                            tokens, 1, TOP)))
        windows = self.refused(OutsideDomain, OVERLAP_OP, overlap, tokens + ["a"], tokens, 1, TOP)
        self.assertTrue(re.search(r"4,?194,?304", windows.reason), windows.reason)

    def test_the_checkers_read_membership_first(self):
        first, second = list("ABCABBA"), list("CBABAC")
        value = overlap(first, second, 2, 242)
        self.assertIsNone(value.check(first, second, 242))
        self.refused(OutsideDomain, OVERLAP_OP, value.check, first, second, 241)
        # The lengths before the limit, the limit before the recount.
        self.same(value.check, (list("kitten"), list("sitting"), 0), (list("kitten"), list("sitting"), TOP))
        forged = Overlap(2, 7, 6, 5, 4, 1, 4)
        self.assertEqual(str(self.refused(OutsideDomain, OVERLAP_OP, forged.check, first, second, 241)),
                         str(self.refused(OutsideDomain, OVERLAP_OP, value.check, first, second, 241)))
        recount = self.refused(OutsideDomain, OVERLAP_OP, forged.check, first, second, 242)
        self.assertIn("shared", recount.reason)
        self.assertIn("1", recount.reason)
        self.assertIn("2", recount.reason)
        runs = common_runs(first, second, 2, TOP)
        other = common_runs(list("kitten"), list("sitting"), 2, TOP)
        self.refused(OutsideDomain, OVERLAP_OP, value.check_runs, other)
        self.refused(OutsideDomain, OVERLAP_OP, Overlap(2, 7, 6, 5, 4, 2, 3).check_runs, runs)
        self.refused(OutsideDomain, OVERLAP_OP, value.check_runs, common_runs(first, second, 3, TOP))
        # A run's check: the lengths first, then each run, its number from 1 and both positions named.
        self.same(SharedRuns(1, 1, 1, [(0, 0, 1)]).check, (["a", "b"], ["b"]), (["a", "b"], ["a"]))
        value = SharedRuns(1, 5, 5, [(0, 0, 1), (1, 3, 1), (3, 2, 2)])
        reason = self.refused(OutsideDomain, RUNS_OP, value.check, list("abcde"), list("axcde")).reason
        self.assertTrue("2" in reason and "3" in reason and "1" in reason, reason)


def forged_runs(least, runs, m, n):
    """Forgeries of a list of runs: each run lengthened, shortened at either end, moved by one, a run taken out (the
    control), two neighbours exchanged, the lengths changed."""
    for k, (i, j, length) in enumerate(runs):
        for run in ((i, j, length + 1), (i, j, length - 1), (i + 1, j + 1, length - 1), (i + 1, j, length),
                    (i, j + 1, length), (i - 1, j, length), (i, j - 1, length)):
            if min(run) >= 0:
                yield "forged", least, m, n, runs[:k] + [run] + runs[k + 1:]
        yield "control", least, m, n, runs[:k] + runs[k + 1:]
        if k:
            yield "forged", least, m, n, runs[:k - 1] + [runs[k], runs[k - 1]] + runs[k + 1:]
    for dm, dn in ((1, 0), (0, 1), (-1, 0), (0, -1)):
        if m + dm >= 0 and n + dn >= 0:
            yield "forged", least, m + dm, n + dn, runs


class Forgeries(Words, unittest.TestCase):
    def test_forged_runs_are_refused_and_true_ones_pass(self):
        tally = {"forged": [0, 0], "control": [0, 0]}
        for first, second in itertools.product(SMALL, repeat=2):
            for least in (1, 2):
                runs = ref.maximal_runs(first, second, least)
                for kind, k, m, n, forged in forged_runs(least, runs, len(first), len(second)):
                    expected = ref.runs_new(k, m, n, forged)
                    got = made(SharedRuns, k, m, n, forged)
                    self.assertEqual(got[0], expected[0], (k, m, n, forged))
                    text = ref.runs_text(k, m, n, forged)
                    if got[0] == "refused":
                        with self.assertRaises(GrammarError):
                            SharedRuns.read(text)
                        tally[kind][0] += 1
                        continue
                    self.assertEqual(SharedRuns.read(text), got[1])
                    accepted = ref.runs_check(k, m, n, forged, first, second)
                    try:
                        got[1].check(first, second)
                        verdict = True
                    except OutsideDomain as refused:
                        self.assertEqual(refused.operation, RUNS_OP)
                        self.words(str(refused))
                        verdict = False
                    self.assertEqual(verdict, accepted, (first, second, k, m, n, forged))
                    tally[kind][0 if not verdict else 1] += 1
        # Every forgery refused, every control accepted.
        self.assertEqual(tally["forged"][1], 0, tally)
        self.assertEqual(tally["control"][0], 0, tally)
        self.assertGreater(tally["forged"][0], 100_000, tally)

    def test_forged_counts_are_refused_and_true_ones_pass(self):
        tally = {"refused": 0, "accepted": 0, "control": 0}
        for first, second in itertools.product(SMALL, repeat=2):
            m, n = len(first), len(second)
            runs = {k: common_runs(first, second, k, TOP) for k in (1, 2, 3, 4)}
            for width in (1, 2, 3):
                counts = ref.overlap(first, second, width)
                self.assertIsNone(Overlap(*counts).check(first, second, TOP))
                tally["control"] += 1
                changes = []
                for at in range(3, 7):
                    for step in (1, -1):
                        if counts[at] + step >= 0:
                            changes.append(counts[:at] + (counts[at] + step,) + counts[at + 1:])
                for at in (1, 2):
                    for step in (1, -1):
                        if counts[at] + step >= 0:
                            changes.append(counts[:at] + (counts[at] + step,) + counts[at + 1:])
                changes.append((width + 1,) + counts[1:])
                if width > 1:
                    changes.append((width - 1,) + counts[1:])
                for forged in changes:
                    expected = ref.overlap_new(*forged)
                    got = made(Overlap, *forged)
                    self.assertEqual(got[0], expected[0], forged)
                    if got[0] == "refused":
                        self.assertEqual(got[1], "OutsideDomain")
                        with self.assertRaises(GrammarError):
                            Overlap.read(ref.overlap_text(*forged))
                        tally["refused"] += 1
                        continue
                    verdict = ref.overlap_check(forged, first, second, TOP)
                    try:
                        got[1].check(first, second, TOP)
                        self.assertIsNone(verdict, (first, second, forged))
                        tally["accepted"] += 1
                    except OutsideDomain as refused:
                        self.assertIsNotNone(verdict, (first, second, forged))
                        self.words(str(refused))
                        tally["refused"] += 1
                    for k, found in runs.items():
                        tie = ref.overlap_check_runs(forged, k, m, n, found.runs)
                        try:
                            got[1].check_runs(found)
                            self.assertIsNone(tie, (first, second, forged, k))
                        except OutsideDomain as refused:
                            self.assertIsNotNone(tie, (first, second, forged, k))
                            self.words(str(refused))
        # Only a changed width whose four counts are the same at the new width is accepted, as the true value there.
        self.assertGreater(tally["refused"], 100_000, tally)
        self.assertLess(tally["accepted"], tally["refused"] // 10, tally)


class ForgedBytes(Words, unittest.TestCase):
    def texts(self):
        yield SharedRuns.read, ref.runs_read, common_runs(list("ABCABBA"), list("CBABAC"), 1, TOP).text()
        yield SharedRuns.read, ref.runs_read, common_runs(list("aaa"), list("aa"), 1, TOP).text()
        yield SharedRuns.read, ref.runs_read, "shared-runs\nleast 1\nfirst 0\nsecond 0\n"
        yield Overlap.read, ref.overlap_read, overlap(list("ABCABBA"), list("CBABAC"), 2, TOP).text()
        yield Overlap.read, ref.overlap_read, overlap([], [], 1, 0).text()

    def test_every_byte_changed_removed_or_doubled(self):
        alphabet = sorted(set("0123456789 \nabcdefghijklmnopqrstuvwxyz-+\r\t"))
        tried = 0
        for read, plain, text in self.texts():
            variants = set()
            for at in range(len(text) + 1):
                variants.add(text[:at] + text[at + 1:])
                for c in alphabet:
                    variants.add(text[:at] + c + text[at + 1:])
                    variants.add(text[:at] + c + text[at:])
            lines = text.split("\n")
            for k in range(len(lines)):
                variants.add("\n".join(lines[:k] + lines[k + 1:]))
                variants.add("\n".join(lines[:k] + [lines[k]] + lines[k:]))
            for variant in sorted(variants):
                expected = plain(variant)
                try:
                    value = read(variant)
                except GrammarError as refused:
                    self.assertIsNone(expected, variant)
                    self.assertTrue(refused.errors and all(line >= 1 for line, _ in refused.errors), variant)
                    for _, words in refused.errors:
                        self.words(words)
                else:
                    self.assertIsNotNone(expected, variant)
                    self.assertEqual(value.text(), variant)
                tried += 1
        self.assertGreater(tried, 10_000)

    def test_the_wrong_lines_are_collected(self):
        with self.assertRaises(GrammarError) as caught:
            SharedRuns.read("shared-runs\nleast 0\nfirst 1\nsecond 1\n")
        self.assertTrue(caught.exception.errors)
        with self.assertRaises(GrammarError) as caught:
            SharedRuns.read("shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 1 0 1\nrun 0 1 1\n")
        with self.assertRaises(GrammarError) as caught:
            Overlap.read("overlap\nwidth 01\nfirst 01\nsecond 1\nfirst-distinct 1\nsecond-distinct 1\nshared 1\n"
                         "pairs 1\n")
        self.assertEqual([line for line, _ in caught.exception.errors][:2], [2, 3])
        with self.assertRaises(GrammarError):
            Overlap.read(ref.overlap_text(2, 7, 6, 5, 4, 1, 0))


if __name__ == "__main__":
    unittest.main()
