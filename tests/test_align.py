"""fastwsp.ground.align: the fewest edits between two token sequences and the script that reaches them, the longest
common subsequence and its script of deletions and insertions, and every refusal, against the built package."""
import importlib.util
import itertools
import unittest
from fractions import Fraction
from pathlib import Path

import fastwsp
from fastwsp import registry
from fastwsp.ground.align import (Overlap, Script, SharedRuns, common_length, common_runs, diff_script, edit_distance,
                                  edit_script, error_rate, overlap)


def apart():
    """The plain reference of tests/reference/align.py, read as a file: it imports nothing of the library."""
    spec = importlib.util.spec_from_file_location("reference_align", Path(__file__).parent / "reference" / "align.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


reference = apart()
TOP = 2**64 - 1
CEILING = 67_108_864

# first, second, the edit script's cost and runs, the diff script's cost and runs: computed apart from the library.
VECTORS = [
    ("kitten", "sitting", 3, "substitute 1, keep 3, substitute 1, keep 1, insert 1",
     5, "insert 1, delete 1, keep 3, insert 1, delete 1, keep 1, insert 1"),
    ("Sunday", "Saturday", 3, "keep 1, insert 2, keep 1, substitute 1, keep 3",
     4, "keep 1, insert 2, keep 1, insert 1, delete 1, keep 3"),
    ("flaw", "lawn", 2, "delete 1, keep 3, insert 1", 2, "delete 1, keep 3, insert 1"),
    ("uninformed", "uniformed", 1, "keep 3, delete 1, keep 6", 1, "keep 3, delete 1, keep 6"),
    ("", "", 0, "", 0, ""),
    ("", "abc", 3, "insert 3", 3, "insert 3"),
    ("abc", "", 3, "delete 3", 3, "delete 3"),
    ("abc", "abc", 0, "keep 3", 0, "keep 3"),
    ("ABCABBA", "CBABAC", 4, "substitute 1, keep 1, delete 1, keep 2, substitute 2",
     5, "insert 1, delete 1, keep 1, delete 1, keep 1, delete 1, keep 2, insert 1"),
    ("ab", "ba", 2, "substitute 2", 2, "insert 1, keep 1, delete 1"),
    ("a", "bcd", 3, "insert 2, substitute 1", 4, "insert 3, delete 1"),
    ("aa", "a", 1, "delete 1, keep 1", 1, "delete 1, keep 1"),
]
REFERENCE = "the cat sat on the mat".split()
HYPOTHESIS = "the cat sat down on a mat".split()
# The SHA-256 of the canonical text of the edit script and of the diff script.
DIGESTS = {
    ("kitten", "sitting"): ("acb83bc0dd0e671cd6a1b8e45f5dffb5c7c2ccef18d6211c6bb7a609591495c7",
                            "f532e53511f0fce7e9240a6c15417a3faddbb43b650c8e0869437bb1c39e1988"),
    ("", ""): ("2c1c8c6ea379028af9a628c2818ba430d4e20395c64d9f4bd974f2c3313b99dd",
               "52ce7216c4d73685c4923e876951c92c78b0e9f3b8e293d5a2bac32f7b965898"),
    ("ABCABBA", "CBABAC"): ("661b4671075877de4f9f0269413a98e5c141554e0fea41e507b0537ff118fffe",
                            "b9433d5e91e5c5a693215eb03356036fed0b5f6d1ffad94aa92dfa7146c27d17"),
    ("ab", "ba"): ("730b89b52d3f272adfbf3994fc34c7aeb3acb9b29783c951c5c0b2c762aa3621",
                   "ea29649be3f0251fb2b70ba4d2995dd398aefc67db968b99d9c6d2c8b77f8e0f"),
}


def written(script):
    return ", ".join(f"{step} {count}" for step, count in script.runs)


def sequences(letters, longest):
    return [list(s) for n in range(longest + 1) for s in itertools.product(letters, repeat=n)]


class Vectors(unittest.TestCase):
    def test_the_vectors_give_their_costs_and_their_canonical_scripts(self):
        for first, second, edit_cost, edit_runs, diff_cost, diff_runs in VECTORS:
            a, b = list(first), list(second)
            edit, diff = edit_script(a, b, TOP), diff_script(a, b, TOP)
            self.assertEqual((edit.cost, written(edit)), (edit_cost, edit_runs), (first, second))
            self.assertEqual((diff.cost, written(diff)), (diff_cost, diff_runs), (first, second))
            self.assertEqual(edit_distance(a, b, TOP), edit_cost)
            self.assertEqual(diff_cost, len(a) + len(b) - 2 * common_length(a, b, TOP))
            self.assertEqual((edit.kind, diff.kind), ("edit", "diff"))
            self.assertIsNone(edit.check(a, b))
            self.assertIsNone(diff.check(a, b))

    def test_words_are_tokens_and_tokens_are_compared_whole(self):
        edit, diff = edit_script(REFERENCE, HYPOTHESIS, TOP), diff_script(REFERENCE, HYPOTHESIS, TOP)
        self.assertEqual(written(edit), "keep 3, insert 1, keep 1, substitute 1, keep 1")
        self.assertEqual(written(diff), "keep 3, insert 1, keep 1, insert 1, delete 1, keep 1")
        self.assertEqual(edit.digest(), "17e333c59f048161e66900c234ab897f5c073cdb22f4f143a465d1a614104e77")
        self.assertEqual(diff.digest(), "f2b7cbe7a757414580fb407961252f0585054be3e3238218b3d4465ea39d84a5")
        # "ab", "c" against "a", "bc": the same letters, and no token in common.
        first, second = ["ab", "c"], ["a", "bc"]
        self.assertEqual(edit_distance(first, second, TOP), 2)
        self.assertEqual(common_length(first, second, TOP), 0)
        apart = diff_script(first, second, TOP)
        self.assertEqual(written(apart), "insert 2, delete 2")
        self.assertEqual(apart.digest(), "68bfae5b6b0c6ec0f4ea8e2cf043670c7b0d09e84e14336a11ebf48482bd8226")

    def test_the_texts_and_digests_are_the_computed_ones(self):
        kitten = edit_script(list("kitten"), list("sitting"), TOP)
        text = "alignment\nkind edit\nsubstitute 1\nkeep 3\nsubstitute 1\nkeep 1\ninsert 1\n"
        self.assertEqual(kitten.text(), text)
        self.assertEqual(kitten.bytes(), text.encode())
        for (first, second), digests in DIGESTS.items():
            a, b = list(first), list(second)
            self.assertEqual((edit_script(a, b, TOP).digest(), diff_script(a, b, TOP).digest()), digests)
        self.assertEqual(diff_script([], [], 1).text(), "alignment\nkind diff\n")

    def test_the_error_rate_is_the_distance_over_the_reference(self):
        self.assertEqual(error_rate(REFERENCE, HYPOTHESIS, TOP), Fraction(1, 3))
        self.assertIsInstance(error_rate(REFERENCE, HYPOTHESIS, TOP), Fraction)
        self.assertEqual(error_rate(["a"], list("bcd"), TOP), 3)
        self.assertEqual(error_rate(list("abc"), [], TOP), 1)
        self.assertEqual(error_rate(list("abc"), list("abc"), TOP), 0)
        for first, second, *_ in VECTORS:
            if first:
                a, b = list(first), list(second)
                self.assertEqual(error_rate(a, b, TOP), Fraction(edit_distance(a, b, TOP), len(a)))
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            error_rate([], ["a"], 10)
        self.assertEqual(refused.exception.operation, "an alignment")
        self.assertIn("the reference is empty", refused.exception.reason)


class Laws(unittest.TestCase):
    def test_every_pair_of_short_sequences_keeps_the_laws(self):
        # Alphabet of 3, lengths 0 to 4: 121 sequences, 14,641 ordered pairs.
        every = sequences("abc", 4)
        self.assertEqual(len(every), 121)
        edits = diffs = 0
        for a in every:
            for b in every:
                m, n = len(a), len(b)
                edit, diff = edit_script(a, b, TOP), diff_script(a, b, TOP)
                distance, common = edit_distance(a, b, TOP), common_length(a, b, TOP)
                self.assertIsNone(edit.check(a, b))
                self.assertIsNone(diff.check(a, b))
                self.assertEqual(edit.cost, distance)
                self.assertEqual((diff.kind, diff.substituted, diff.kept), ("diff", 0, common))
                self.assertEqual(diff.cost, m + n - 2 * common)
                self.assertEqual((edit.first_len, edit.second_len, diff.first_len, diff.second_len), (m, n, m, n))
                self.assertTrue(abs(m - n) <= distance <= max(m, n))
                self.assertTrue(distance <= diff.cost <= 2 * distance)
                self.assertEqual(diff.cost % 2, (m + n) % 2)
                self.assertLessEqual(common, min(m, n))
                self.assertEqual(distance == 0, a == b)
                if a == b:
                    whole = [("keep", m)] if m else []
                    self.assertEqual((edit.runs, diff.runs), (whole, whole))
                self.assertEqual(distance, edit_distance(b, a, TOP))
                self.assertEqual(common, common_length(b, a, TOP))
                edits += distance
                diffs += diff.cost
        # The sums a plain table gives for these 14,641 pairs, computed here apart from the library.
        self.assertEqual((edits, diffs), (sum(plain(a, b, True) for a in every for b in every),
                                          sum(plain(a, b, False) for a in every for b in every)))

    def test_three_sequences_keep_the_triangle(self):
        every = sequences("ab", 3)
        edit = {(i, j): edit_distance(a, b, TOP) for i, a in enumerate(every) for j, b in enumerate(every)}
        diff = {(i, j): diff_script(a, b, TOP).cost for i, a in enumerate(every) for j, b in enumerate(every)}
        r = range(len(every))
        for a, b, c in itertools.product(r, r, r):
            self.assertLessEqual(edit[a, c], edit[a, b] + edit[b, c])
            self.assertLessEqual(diff[a, c], diff[a, b] + diff[b, c])

    def test_a_script_reads_back_and_is_a_value(self):
        for first, second, *_ in VECTORS:
            for script in (edit_script(list(first), list(second), TOP), diff_script(list(first), list(second), TOP)):
                again = Script.read(script.text())
                self.assertEqual(again, script)
                self.assertEqual(hash(again), hash(script))
                self.assertEqual(again.text(), script.text())
                self.assertEqual(Script(script.kind, script.runs), script)
        runs = [("keep", 1), ("delete", 1)]
        self.assertNotEqual(Script("edit", runs), Script("diff", runs))
        self.assertEqual(repr(Script("edit", runs)), "Script(kind=\"edit\", cost=1, runs=2)")
        with self.assertRaises(AttributeError):
            Script("edit", runs).cost = 0


def plain(a, b, substitute):
    """The least cost by the plain table, every cell the least of its neighbours."""
    rows = [[i + j if 0 in (i, j) else 0 for j in range(len(b) + 1)] for i in range(len(a) + 1)]
    for i in range(1, len(a) + 1):
        for j in range(1, len(b) + 1):
            around = [rows[i - 1][j] + 1, rows[i][j - 1] + 1]
            if a[i - 1] == b[j - 1]:
                around.append(rows[i - 1][j - 1])
            elif substitute:
                around.append(rows[i - 1][j - 1] + 1)
            rows[i][j] = min(around)
    return rows[-1][-1]


class Scripts(unittest.TestCase):
    def test_a_script_is_made_from_runs_joined_and_counted(self):
        script = Script("edit", [("keep", 2), ("keep", 3), ("substitute", 1), ("delete", 4), ("insert", 6)])
        self.assertEqual(script.runs, [("keep", 5), ("substitute", 1), ("delete", 4), ("insert", 6)])
        self.assertEqual((script.kept, script.substituted, script.deleted, script.inserted), (5, 1, 4, 6))
        self.assertEqual((script.cost, script.first_len, script.second_len, script.kind), (11, 10, 12, "edit"))
        self.assertEqual(Script("diff", []).text(), "alignment\nkind diff\n")
        for kind, runs in (("edit", [("keep", 0)]), ("diff", [("substitute", 1)]), ("merge", []),
                           ("edit", [("merge", 1)]), ("Edit", []), ("edit", [("keep", -1)]), ("edit", [("keep", 1.0)]),
                           ("edit", [("keep", True)])):
            with self.assertRaises(fastwsp.OutsideDomain, msg=(kind, runs)):
                Script(kind, runs)

    def test_the_largest_count_is_a_script_and_one_more_is_overflow(self):
        for step in ("keep", "substitute", "delete", "insert"):
            script = Script("edit", [(step, TOP)])
            self.assertEqual(script.cost, 0 if step == "keep" else TOP)
            self.assertEqual(Script.read(script.text()), script)
        script = Script("edit", [("insert", TOP)])
        self.assertEqual((script.cost, script.first_len, script.second_len), (TOP, 0, TOP))
        self.assertEqual(script.text(), "alignment\nkind edit\ninsert 18446744073709551615\n")
        for runs in ([("delete", TOP), ("keep", 1)], [("insert", TOP), ("insert", 1)], [("delete", TOP), ("insert", 1)],
                     [("keep", TOP), ("insert", 1)], [("keep", 2**64)], [("keep", 2**127 - 1)]):
            with self.assertRaises(fastwsp.Overflow, msg=runs):
                Script("edit", runs)
        with self.assertRaises(fastwsp.OutsideDomain):
            Script("edit", [("keep", -(2**127))])

    def test_only_the_canonical_text_is_read(self):
        cases = {
            "alignment\nkind edit\nkeep 03\n": [3],
            "alignment\nkind diff\nsubstitute 1\n": [3],
            "alignment\nkind edit\nkeep 1\nkeep 1\n": [4],
            "alignment\nkind edit\ninsert 18446744073709551616\n": [3],
            "alignment\nkind edit\nkeep 0\n": [3],
            "alignment\nkind edit\nkeep +1\n": [3],
            "alignment\nkind edit\nkeep 1 \n": [3],
            "alignment\nkind edit\nmerge 1\n": [3],
            "alignment\nkind edit\nkeep 1\n\n": [4],
            "alignment\nkind edit\nkeep 1\r\n": [3],
            "alignment\nkind edit\nkeep 1": [3],
            "alignment\nkind merge\nkeep 1\n": [2],
            "pieces\nkind edit\nkeep 0\ninsert x\n": [1, 3, 4],
            "": [1, 1, 2],
            "alignment\nkind edit\ndelete 18446744073709551615\nkeep 1\ninsert 5\n": [4],
        }
        for text, lines in cases.items():
            with self.assertRaises(fastwsp.GrammarError, msg=text) as refused:
                Script.read(text)
            self.assertEqual([line for line, _ in refused.exception.errors], lines, text)
        # A kind edit text relabelled kind diff is refused where it substitutes.
        relabelled = edit_script(list("kitten"), list("sitting"), TOP).text().replace("kind edit", "kind diff")
        with self.assertRaises(fastwsp.GrammarError) as refused:
            Script.read(relabelled)
        self.assertEqual([line for line, _ in refused.exception.errors], [3, 5])

    def test_a_forged_script_is_refused_and_a_true_one_passes(self):
        first, second = ["a", "b", "c"], ["a", "x", "c", "d"]
        self.assertIsNone(edit_script(first, second, TOP).check(first, second))
        # A true script that is not the least: delete all, insert all.
        self.assertIsNone(Script("diff", [("delete", 3), ("insert", 4)]).check(first, second))
        forged = {
            (("keep", 3), ("insert", 1)): "step 2 is `keep` over two unequal tokens, at 1 of the first sequence and 1 "
                                          "of the second",
            (("substitute", 3), ("insert", 1)): "step 1 is `substitute` over two equal tokens, at 0",
            (("delete", 1), ("insert", 2), ("keep", 2)): "step 4 is `keep` over two unequal tokens, at 1 of the first "
                                                         "sequence and 2 of the second",
            (("keep", 1), ("substitute", 1), ("keep", 2), ("insert", 1)): "the sequences have 3 and 4",
            (("keep", 1), ("substitute", 1), ("keep", 1), ("delete", 1)): "the sequences have 3 and 4",
        }
        for runs, reason in forged.items():
            with self.assertRaises(fastwsp.OutsideDomain, msg=runs) as refused:
                Script("edit", list(runs)).check(first, second)
            self.assertEqual(refused.exception.operation, "a script")
            self.assertIn(reason, refused.exception.reason)
        self.assertIsNone(Script("edit", []).check([], []))
        with self.assertRaises(fastwsp.OutsideDomain):
            Script("edit", []).check(["a"], [])
        with self.assertRaises(TypeError):
            Script("edit", [("keep", 1)]).check([1], [1])


class Refusals(unittest.TestCase):
    def test_a_table_past_the_stated_product_is_refused(self):
        # One token against one token is four cells.
        self.assertEqual(edit_distance(["a"], ["b"], 4), 1)
        self.assertEqual(common_length(["a"], ["b"], 4), 0)
        self.assertEqual(error_rate(["a"], ["b"], 4), 1)
        self.assertEqual(edit_script(["a"], ["b"], 4).cost, 1)
        self.assertEqual(diff_script(["a"], ["b"], 4).cost, 2)
        for cells in (0, 3):
            for call in (edit_distance, common_length, error_rate, edit_script, diff_script):
                with self.assertRaises(fastwsp.OutsideDomain, msg=(call, cells)) as refused:
                    call(["a"], ["b"], cells)
                self.assertEqual(refused.exception.operation, "an alignment")
                self.assertIn(f"4 cells, and the limit is {cells}", refused.exception.reason)
        with self.assertRaises(fastwsp.OutsideDomain):
            common_length([], [], 0)
        self.assertEqual(common_length([], [], 1), 0)
        self.assertEqual(edit_script([], [], 1).runs, [])
        self.assertEqual(edit_distance(["a"], [], 2), 1)

    def test_the_product_is_a_whole_number_inside_64_bits(self):
        for call in (edit_distance, common_length, error_rate, edit_script, diff_script):
            for cells in (-1, -(2**127), 4.0, True, "4", None):
                with self.assertRaises((fastwsp.Refused, TypeError), msg=(call, cells)):
                    call(["a"], ["b"], cells)
            for cells in (-1, -(2**127), 4.0, True):
                with self.assertRaises(fastwsp.OutsideDomain, msg=(call, cells)):
                    call(["a"], ["b"], cells)
            for cells in (2**64, 2**127 - 1):
                with self.assertRaises(fastwsp.Overflow, msg=(call, cells)):
                    call(["a"], ["b"], cells)
            with self.assertRaises(TypeError):
                call([1], ["b"], 4)

    def test_a_script_stops_at_the_ceiling_and_a_value_does_not(self):
        # The wheel is a release build, so this is that build probed at its limit. 8,192 tokens a side make
        # 8,193 x 8,193 = 67,125,249 cells, past the ceiling; 8,191 a side make exactly 67,108,864.
        long = ["a"] * 8_192
        for call in (edit_script, diff_script):
            with self.assertRaises(fastwsp.OutsideDomain) as refused:
                call(long, long, TOP)
            self.assertIn(f"67125249 cells, and the limit is {CEILING}", refused.exception.reason)
        self.assertEqual(edit_distance(long, long[:-1] + ["b"], TOP), 1)
        self.assertEqual(common_length(long, long[:-1] + ["b"], TOP), 8_191)
        at = long[:8_191]
        script = edit_script(at, at[:-1] + ["b"], CEILING)
        self.assertEqual((script.runs, script.cost), ([("keep", 8_190), ("substitute", 1)], 1))
        self.assertIsNone(script.check(at, at[:-1] + ["b"]))
        with self.assertRaises(fastwsp.OutsideDomain):
            diff_script(at, at, CEILING - 1)


class Reference(unittest.TestCase):
    """The built package against a plain reference written apart from it, exhaustive on the small."""

    def test_the_reference_gives_the_computed_vectors_and_digests(self):
        # The reference is held first, by figures computed apart from it as well.
        for first, second, edit_cost, edit_runs, diff_cost, diff_runs in VECTORS:
            for kind, cost, runs in (("edit", edit_cost, edit_runs), ("diff", diff_cost, diff_runs)):
                got = reference.script(list(first), list(second), kind)
                self.assertEqual((reference.cost(got), ", ".join(f"{step} {count}" for step, count in got)),
                                 (cost, runs), (first, second, kind))
        for (first, second), digests in DIGESTS.items():
            for kind, digest in zip(("edit", "diff"), digests):
                runs = reference.script(list(first), list(second), kind)
                self.assertEqual(reference.digest(kind, runs), digest, (first, second, kind))

    def test_the_reference_gives_the_sums_of_the_longer_run(self):
        # Alphabet of 3, lengths 0 to 5: 132,496 ordered pairs, and alphabet of 2, lengths 0 to 6: 16,129.
        every = sequences("abc", 5)
        self.assertEqual(sum(reference.edit_distance(a, b) for a in every for b in every), 399_384)
        self.assertEqual(sum(len(a) + len(b) - 2 * reference.common_length(a, b) for a in every for b in every),
                         568_026)
        every = sequences("ab", 6)
        self.assertEqual(sum(reference.common_length(a, b) for a in every for b in every), 51_144)

    def test_every_pair_of_short_sequences_agrees_with_the_reference(self):
        # Alphabet of 3, lengths 0 to 4: 14,641 ordered pairs; both values and both scripts, run for run.
        every = sequences("abc", 4)
        for a in every:
            for b in every:
                self.assertEqual(edit_distance(a, b, TOP), reference.edit_distance(a, b), (a, b))
                self.assertEqual(common_length(a, b, TOP), reference.common_length(a, b), (a, b))
                for kind, made in (("edit", edit_script), ("diff", diff_script)):
                    got, runs = made(a, b, TOP), reference.script(a, b, kind)
                    self.assertEqual((got.kind, got.runs), (kind, runs), (a, b))
                    self.assertEqual((got.text(), got.digest()),
                                     (reference.text(kind, runs), reference.digest(kind, runs)), (a, b))
                if a:
                    self.assertEqual(error_rate(a, b, TOP), Fraction(reference.edit_distance(a, b), len(a)), (a, b))

    def test_no_script_that_passes_costs_less_than_the_least(self):
        # Alphabet of 3, lengths 0 to 3: 1,600 ordered pairs, and for each every script of its two lengths, true
        # or not. The check passes exactly the true ones, and the least cost among them is the one returned.
        every, checked = sequences("abc", 3), 0
        made = {(m, n, kind): [(runs, Script(kind, runs)) for runs in reference.every_script(m, n, kind)]
                for m in range(4) for n in range(4) for kind in ("edit", "diff")}
        self.assertEqual((len(made[3, 3, "edit"]), len(made[3, 3, "diff"])), (136, 63))
        for a in every:
            for b in every:
                for kind in ("edit", "diff"):
                    least = None
                    for runs, script in made[len(a), len(b), kind]:
                        try:
                            script.check(a, b)
                        except fastwsp.OutsideDomain:
                            passed = False
                        else:
                            passed = True
                            least = script.cost if least is None else min(least, script.cost)
                        self.assertEqual(passed, reference.holds(kind, runs, a, b), (kind, runs, a, b))
                        checked += 1
                    returned = edit_distance(a, b, TOP) if kind == "edit" else diff_script(a, b, TOP).cost
                    self.assertEqual(least, returned, (kind, a, b))
                    self.assertEqual(least, reference.least_of_every_script(a, b, kind), (kind, a, b))
        self.assertEqual(checked, 186_035)

    def test_every_forged_script_is_refused_and_the_true_one_passes(self):
        # Every least script of 1,600 pairs, forged at every run in each way, with the true one as the control.
        other = {"keep": "substitute", "substitute": "keep", "delete": "insert", "insert": "delete"}
        forged = 0
        for a in sequences("abc", 3):
            for b in sequences("abc", 3):
                # A true script that is not the least: delete all, insert all. The check passes it.
                whole = [("delete", len(a))] * bool(a) + [("insert", len(b))] * bool(b)
                self.assertIsNone(Script("diff", whole).check(a, b))
                for kind, made in (("edit", edit_script), ("diff", diff_script)):
                    true = made(a, b, TOP)
                    self.assertIsNone(true.check(a, b))
                    self.assertTrue(reference.holds(kind, true.runs, a, b))
                    for at, (step, count) in enumerate(true.runs):
                        # The step renamed (a kept token for a substituted one, a deletion for an insertion), in
                        # the whole run and in its first step alone; the count raised by one, and lowered by one.
                        for run in ([(other[step], count)], [(other[step], 1), (step, count - 1)],
                                    [(step, count + 1)], [(step, count - 1)]):
                            runs = true.runs[:at] + [r for r in run if r[1]] + true.runs[at + 1:]
                            self.assertFalse(reference.holds(kind, runs, a, b), (kind, runs, a, b))
                            with self.assertRaises(fastwsp.OutsideDomain, msg=(kind, runs, a, b)):
                                Script(kind, runs).check(a, b)
                            forged += 1
                    # The true script held against the two sequences exchanged: passed only where it is true there.
                    try:
                        true.check(b, a)
                    except fastwsp.OutsideDomain:
                        self.assertFalse(reference.holds(kind, true.runs, b, a), (kind, a, b))
                    else:
                        self.assertTrue(reference.holds(kind, true.runs, b, a), (kind, a, b))
                # An edit script's text renamed a diff: refused where it substitutes, a true diff script where not.
                edit = edit_script(a, b, TOP)
                renamed = edit.text().replace("kind edit", "kind diff")
                if edit.substituted:
                    with self.assertRaises(fastwsp.GrammarError, msg=renamed):
                        Script.read(renamed)
                else:
                    self.assertIsNone(Script.read(renamed).check(a, b))
        self.assertGreater(forged, 20_000)

    def test_every_short_list_of_runs_is_made_or_refused_as_the_reference_says(self):
        # Every list of up to three runs over the four steps and the counts 0, 1, 2, 2^64 - 2 and 2^64 - 1.
        each = [(step, count) for step in ("keep", "substitute", "delete", "insert")
                for count in (0, 1, 2, TOP - 1, TOP)]
        scripts = 0
        for kind in ("edit", "diff"):
            for size in range(4):
                for runs in itertools.product(each, repeat=size):
                    what, value = reference.new(kind, runs)
                    try:
                        got = Script(kind, list(runs))
                    except fastwsp.OutsideDomain:
                        self.assertEqual(what, "refused", (kind, runs))
                        self.assertIn("domain", value, (kind, runs))
                    except fastwsp.Overflow:
                        self.assertEqual(what, "refused", (kind, runs))
                        self.assertIn("overflow", value, (kind, runs))
                    else:
                        self.assertEqual((what, value), ("script", got.runs), (kind, runs))
                        self.assertEqual((got.kept, got.substituted, got.deleted, got.inserted),
                                         reference.counts(value), (kind, runs))
                        self.assertEqual((got.cost, (got.first_len, got.second_len)),
                                         (reference.cost(value), reference.lengths(value)), (kind, runs))
                        self.assertEqual(got.text(), reference.text(kind, value), (kind, runs))
                        self.assertEqual(Script.read(got.text()), got, (kind, runs))
                        self.assertEqual(reference.read(got.text()), (kind, value), (kind, runs))
                        scripts += 1
        self.assertGreater(scripts, 400)

    def test_a_text_with_no_utf8_form_is_never_taken_for_another_token(self):
        # A lone surrogate cannot be carried as UTF-8: the carrier refuses it, and never reads it as another text.
        for call in (lambda: edit_distance(["\ud800"], ["\udfff"], 4), lambda: common_length(["\ud800"], ["\ufffd"], 4),
                     lambda: edit_script(["\ud800"], ["\udfff"], 4), lambda: diff_script(["\ud800"], ["\udfff"], 4),
                     lambda: error_rate(["\ud800"], ["\udfff"], 4),
                     lambda: Script("edit", [("keep", 1)]).check(["\ud800"], ["\udfff"])):
            with self.assertRaises(UnicodeEncodeError):
                call()
        self.assertEqual(edit_distance(["\U0001f600"], ["\U0001f601"], 4), 1)
        self.assertEqual(edit_distance(["a\x00"], ["a"], 4), 1)

    def test_a_text_one_byte_from_a_script_is_read_only_where_it_is_canonical(self):
        # Each text with one byte dropped, added or replaced, at every place: read exactly where the reference
        # reads it, to the same script, and written back byte for byte.
        bases = [
            "alignment\nkind edit\n",
            "alignment\nkind diff\ninsert 1\ndelete 1\nkeep 3\n",
            "alignment\nkind edit\nsubstitute 1\nkeep 30\nsubstitute 1\nkeep 1\ninsert 10\n",
            "alignment\nkind edit\ninsert 18446744073709551615\n",
            "alignment\nkind edit\nkeep 18446744073709551614\ndelete 1\n",
            "alignment\nkind edit\nsubstitute 9223372036854775807\ndelete 9223372036854775807\ninsert 1\n",
            "alignment\nkind diff\nkeep 9223372036854775807\ninsert 9223372036854775808\n",
        ]
        marks = ["\n", " ", "\r", "\t", "0", "1", "9", "-", "+", "k", "\u0661", "\u00a0", "\x00"]
        texts = {"", "\n", "alignment", "alignment\n", "\ufeffalignment\nkind edit\n", "alignment\nkind edit\nkeep \uff11\n"}
        for base in bases:
            self.assertIsNotNone(reference.read(base), base)
            texts.add(base)
            for at in range(len(base) + 1):
                texts.add(base[:at] + base[at + 1:])
                for mark in marks:
                    texts.add(base[:at] + mark + base[at:])
                    texts.add(base[:at] + mark + base[at + 1:])
        read = 0
        for text in sorted(texts):
            want = reference.read(text)
            try:
                got = Script.read(text)
            except fastwsp.GrammarError as refused:
                self.assertIsNone(want, text)
                self.assertTrue(refused.errors, text)
            else:
                self.assertEqual((got.kind, got.runs), want, text)
                self.assertEqual((got.text(), got.bytes()), (text, text.encode("utf-8")), text)
                read += 1
        self.assertGreater(len(texts), 5_000)
        self.assertGreater(read, 100)


def algorithm_x(a, b, change):
    """Algorithm X of Wagner & Fischer 1974 (pp. 171-172) as printed: the whole table D, a change costing change(x, y)
    and a deletion or an insertion 1."""
    d = [[0] * (len(b) + 1) for _ in range(len(a) + 1)]
    for i in range(1, len(a) + 1):
        d[i][0] = d[i - 1][0] + 1
    for j in range(1, len(b) + 1):
        d[0][j] = d[0][j - 1] + 1
    for i in range(1, len(a) + 1):
        for j in range(1, len(b) + 1):
            d[i][j] = min(d[i - 1][j - 1] + change(a[i - 1], b[j - 1]), d[i - 1][j] + 1, d[i][j - 1] + 1)
    return d


def algorithm_y(a, b, d):
    """Algorithm Y (p. 172) as printed, read forward as runs: a deletion where its test holds, else an insertion where
    its test holds, else the pair (i, j) printed, kept or changed; the rest of either sequence touched by no line once
    i or j is 0. Gives the runs and the pairs printed."""
    i, j, back, pairs = len(a), len(b), [], []
    while i != 0 and j != 0:
        if d[i][j] == d[i - 1][j] + 1:
            back.append("delete")
            i -= 1
        elif d[i][j] == d[i][j - 1] + 1:
            back.append("insert")
            j -= 1
        else:
            pairs.append((i, j))
            back.append("keep" if a[i - 1] == b[j - 1] else "substitute")
            i, j = i - 1, j - 1
    back += ["delete"] * i + ["insert"] * j
    runs = []
    for step in reversed(back):
        if runs and runs[-1][0] == step:
            runs[-1] = (step, runs[-1][1] + 1)
        else:
            runs.append((step, 1))
    return runs, pairs[::-1]


def unit(x, y):
    return int(x != y)


class ThePaper(unittest.TestCase):
    """Wagner & Fischer 1974, read by page: its one worked example, the trace of p. 169 and its split on p. 171, and
    its Algorithms X and Y and §5 written out as printed."""

    def test_the_trace_of_page_169_and_its_split_on_page_171(self):
        a, b = list("xyzwtwxzx"), list("ywxzxyxw")
        # The lines (2, 1), (3, 4), (4, 5) and (6, 8): w changed to x, five positions of A deleted, four of B inserted.
        trace = Script("edit", [("delete", 1), ("keep", 1), ("insert", 2), ("keep", 1), ("substitute", 1),
                                ("delete", 1), ("insert", 2), ("keep", 1), ("delete", 3)])
        self.assertIsNone(trace.check(a, b))
        self.assertEqual((trace.cost, trace.substituted, trace.deleted, trace.inserted), (10, 1, 5, 4))
        first = Script("edit", [("delete", 1), ("keep", 1), ("insert", 2)])
        second = Script("edit", [("keep", 1), ("substitute", 1), ("delete", 1), ("insert", 2), ("keep", 1),
                                 ("delete", 3)])
        self.assertIsNone(first.check(a[:2], b[:3]))
        self.assertIsNone(second.check(a[2:], b[3:]))
        self.assertEqual((first.cost, second.cost, first.cost + second.cost), (3, 7, trace.cost))
        # The paper draws a trace, not a least one: Algorithm X gives 6.
        self.assertEqual(algorithm_x(a, b, unit)[9][8], 6)
        self.assertEqual((edit_distance(a, b, TOP), edit_script(a, b, TOP).cost), (6, 6))

    def test_algorithm_y_reaches_the_least_cost_by_another_least_script(self):
        every = sequences("abc", 4)
        parted = 0
        for a in every:
            for b in every:
                d = algorithm_x(a, b, unit)
                runs, pairs = algorithm_y(a, b, d)
                paper, here = Script("edit", runs), edit_script(a, b, TOP)
                self.assertIsNone(paper.check(a, b))
                self.assertEqual((paper.cost, here.cost, edit_distance(a, b, TOP)), (d[-1][-1],) * 3)
                self.assertEqual(paper.kept + paper.substituted, len(pairs))
                parted += paper != here
        self.assertGreater(parted, 0)
        # A deletion is tried first by Algorithm Y, a kept token first here.
        self.assertEqual(algorithm_y(["a"], ["a", "a"], algorithm_x(["a"], ["a", "a"], unit)),
                         ([("keep", 1), ("insert", 1)], [(1, 1)]))
        self.assertEqual(written(edit_script(["a"], ["a", "a"], TOP)), "insert 1, keep 1")

    def test_section_5_on_page_173_gives_the_longest_common_subsequence(self):
        def two(x, y):
            return 2 * (x != y)

        every = sequences("abc", 4)
        for a in every:
            for b in every:
                d = algorithm_x(a, b, two)
                rho = common_length(a, b, TOP)
                self.assertEqual(d[-1][-1], len(a) + len(b) - 2 * rho)
                self.assertEqual(diff_script(a, b, TOP).cost, d[-1][-1])
                runs, pairs = algorithm_y(a, b, d)
                self.assertTrue(all(a[i - 1] == b[j - 1] for i, j in pairs))
                self.assertEqual(len(pairs), rho)
                self.assertNotIn("substitute", [step for step, _ in runs])

    def test_both_capabilities_are_credited_to_the_paper_read_by_page(self):
        found = {c.code: c for c in registry.capabilities() if c.code in ("ALIGN-EDIT", "ALIGN-DIFF")}
        self.assertEqual({code: (c.credit, c.relation) for code, c in found.items()},
                         {"ALIGN-EDIT": ("Wagner & Fischer 1974", "extended"),
                          "ALIGN-DIFF": ("Wagner & Fischer 1974", "extended")})
        for code, c in found.items():
            read = f"{c.method} {c.departure}"
            self.assertIn("p. ", read, code)
            self.assertNotIn("abstract", read, code)
        self.assertIn("Algorithm Y", found["ALIGN-EDIT"].departure)
        self.assertIn("§5 (p. 173)", found["ALIGN-DIFF"].departure)


# The examples of shared runs and of overlaps, computed apart from the library: the two sequences (characters, or words
# where they hold a space), the runs at each least length, and at each width the counts first_distinct,
# second_distinct, shared and pairs with the three ratios (None where refused). Example 13 is the account's own.
F = Fraction
ROSE = "a rose is a rose is a rose"
RUN_EXAMPLES = [
    ("ABCABBA", "CBABAC",
     {1: [(0, 2, 2), (0, 4, 1), (1, 1, 1), (2, 0, 1), (2, 5, 1), (3, 2, 2), (3, 4, 1), (4, 1, 1), (5, 1, 2), (5, 3, 2)],
      2: [(0, 2, 2), (3, 2, 2), (5, 1, 2), (5, 3, 2)], 3: []},
     {1: ((3, 3, 3, 14), (1, 1, 1)), 2: ((5, 4, 2, 4), (F(2, 7), F(2, 5), F(1, 2))), 3: ((5, 4, 0, 0), (0, 0, 0))}),
    ("kitten", "sitting", {1: [(1, 1, 3), (1, 4, 1), (2, 3, 1), (3, 2, 1), (5, 5, 1)], 2: [(1, 1, 3)], 3: [(1, 1, 3)], 4: []},
     {1: ((5, 5, 3, 7), (F(3, 7), F(3, 5), F(3, 5))), 2: ((5, 6, 2, 2), (F(2, 9), F(2, 5), F(1, 3))),
      3: ((4, 5, 1, 1), (F(1, 8), F(1, 4), F(1, 5))), 4: ((3, 4, 0, 0), (0, 0, 0))}),
    ("the cat sat on the mat", "the cat sat down on a mat",
     {1: [(0, 0, 3), (3, 4, 1), (4, 0, 1), (5, 6, 1)], 2: [(0, 0, 3)], 3: [(0, 0, 3)], 4: []},
     {1: ((5, 7, 5, 6), (F(5, 7), 1, F(5, 7))), 2: ((5, 6, 2, 2), (F(2, 9), F(2, 5), F(1, 3))),
      3: ((4, 5, 1, 1), (F(1, 8), F(1, 4), F(1, 5))), 4: ((3, 4, 0, 0), (0, 0, 0))}),
    ("", "", {1: []}, {1: ((0, 0, 0, 0), (None, None, None))}),
    ("", "abc", {1: []}, {1: ((0, 3, 0, 0), (0, None, 0))}),
    ("abc", "abc", {1: [(0, 0, 3)], 3: [(0, 0, 3)], 4: []},
     {1: ((3, 3, 3, 3), (1, 1, 1)), 3: ((1, 1, 1, 1), (1, 1, 1)), 4: ((0, 0, 0, 0), (None, None, None))}),
    ("aaa", "aa", {1: [(0, 0, 2), (0, 1, 1), (1, 0, 2), (2, 0, 1)], 2: [(0, 0, 2), (1, 0, 2)]},
     {1: ((1, 1, 1, 6), (1, 1, 1)), 2: ((1, 1, 1, 2), (1, 1, 1)), 3: ((1, 0, 0, 0), (0, 0, None))}),
    (["ab", "c"], ["a", "bc"], {1: []}, {1: ((2, 2, 0, 0), (0, 0, 0))}),
    ("a b c d e f g", "x c d e f y", {1: [(2, 1, 4)], 4: [(2, 1, 4)], 5: []},
     {4: ((4, 3, 1, 1), (F(1, 6), F(1, 4), F(1, 3))), 5: ((3, 2, 0, 0), (0, 0, 0))}),
    ("a", "a", {1: [(0, 0, 1)], 2: []}, {1: ((1, 1, 1, 1), (1, 1, 1)), 2: ((0, 0, 0, 0), (None, None, None))}),
    ("abab", "baba", {1: [(0, 1, 3), (0, 3, 1), (1, 0, 3), (3, 0, 1)], 2: [(0, 1, 3), (1, 0, 3)]},
     {1: ((2, 2, 2, 8), (1, 1, 1)), 2: ((2, 2, 2, 4), (1, 1, 1))}),
    ("abcabc", "abc", {1: [(0, 0, 3), (3, 0, 3)], 3: [(0, 0, 3), (3, 0, 3)]},
     {1: ((3, 3, 3, 6), (1, 1, 1)), 2: ((3, 2, 2, 4), (F(2, 3), F(2, 3), 1)), 3: ((3, 1, 1, 2), (F(1, 3), F(1, 3), 1))}),
    (ROSE, ROSE, {4: [(0, 0, 8), (0, 3, 5), (3, 0, 5)]}, {4: ((3, 3, 3, 9), (1, 1, 1))}),
    (ROSE, "a rose is a rose", {4: [(0, 0, 5), (3, 0, 5)]}, {4: ((3, 2, 2, 4), (F(2, 3), F(2, 3), 1))}),
]
# The SHA-256 of the canonical texts: (first, second, least) of runs and (first, second, width) of an overlap.
RUN_DIGESTS = {
    ("ABCABBA", "CBABAC", 2): "cc281142f11cf8af3c8db484ba9af4246061d5a09e7674c1bf9d64e72ae4a547",
    ("ABCABBA", "CBABAC", 1): "871f9a7605edd8af66bdfe936788ab8df36c8a50c0f6a415920134db48d08844",
    ("ABCABBA", "CBABAC", 3): "5604f1033531fa9dbaee3d61776e794bbf62bf21d2e0e0259d4fb0e195f6de1f",
    ("", "", 1): "9dcfdb75964d9f2f85a9f5388b130d809b5fe6f466c0cef0d04aab21438e3feb",
    ("the cat sat on the mat", "the cat sat down on a mat", 2):
        "3d44a56c7fc7d8feec325383eb282f895b66b9229f84de75e1a6045ed59bad6c",
    ("aaa", "aa", 1): "95d1d7ebfb1ed8e82dcdf47210531783199cbc54ec5d1e3e7b7a91cf029ed0e6",
    ("a b c d e f g", "x c d e f y", 4): "55b25ccf4ac43e6e351db4cf18033ff669c50735164a5844704c9c20c338f4af",
}
OVERLAP_DIGESTS = {
    ("ABCABBA", "CBABAC", 2): "bd6bae26ebd12e1c435d275d3531f89d3b752e0f29576920e02185113974b812",
    ("ABCABBA", "CBABAC", 1): "d4a3b56719e4aa14f5cb64e6490462656016e09a6d442403dd5abe2709be859b",
    ("kitten", "sitting", 2): "6abf5613e2f624c52f6ad540c36006f8653240abf4d903abfe26fe3a76007ffd",
    ("the cat sat on the mat", "the cat sat down on a mat", 2):
        "6abf5613e2f624c52f6ad540c36006f8653240abf4d903abfe26fe3a76007ffd",
    ("", "", 1): "02e379cd40c368045b82473d70a2f83a5c232f2481324210e7c4ddbb6e2b8334",
    ("a b c d e f g", "x c d e f y", 4): "1a31d11ee4a990d7574621ddfbe98738588146c7ae4fa71093f3a32d0a7b41cc",
    ("abcabc", "abc", 3): "7f99c5d1e0c7a1535431d23bd8b4c82140289c6adafc369bfde13abd95a72702",
    (ROSE, ROSE, 4): "3953b014faecdb773313992cc88b533bf994cd6f81daa68f04caf008156ccf25",
    (ROSE, "a rose is a rose", 4): "1993266626eaf2169c81a13b924d840cafec744bdd1c5a4b2a7969e936137722",
}


def tokens(text):
    """Characters, or words where the text holds a space; a list is taken as it is."""
    return list(text) if isinstance(text, list) else text.split() if " " in text else list(text)


def plain_runs(a, b, least):
    """The maximal shared runs of at least `least` tokens, by the definition, every triple tried."""
    found = []
    for i in range(len(a)):
        for j in range(len(b)):
            for length in range(1, min(len(a) - i, len(b) - j) + 1):
                if all(a[i + k] == b[j + k] for k in range(length)) and length >= least \
                        and (i == 0 or j == 0 or a[i - 1] != b[j - 1]) \
                        and (i + length == len(a) or j + length == len(b) or a[i + length] != b[j + length]):
                    found.append((i, j, length))
    return found


def plain_counts(a, b, width):
    """The four counts of an overlap, by the two sets of windows."""
    x = {tuple(a[i:i + width]) for i in range(len(a) - width + 1)}
    y = {tuple(b[j:j + width]) for j in range(len(b) - width + 1)}
    pairs = sum(a[i:i + width] == b[j:j + width] for i in range(len(a) - width + 1) for j in range(len(b) - width + 1))
    return len(x), len(y), len(x & y), pairs


class SharedRunsAndOverlaps(unittest.TestCase):
    def test_the_examples_give_their_runs_counts_and_ratios(self):
        for first, second, runs, widths in RUN_EXAMPLES:
            a, b = tokens(first), tokens(second)
            for least, want in runs.items():
                found = common_runs(a, b, least, TOP)
                self.assertEqual(found.runs, want, (first, second, least))
                self.assertEqual((found.least, found.first_len, found.second_len), (least, len(a), len(b)))
                self.assertEqual((found.count, found.longest), (len(want), max((r[2] for r in want), default=0)))
                self.assertIsNone(found.check(a, b))
            for width, (counts, ratios) in widths.items():
                value = overlap(a, b, width, TOP)
                self.assertEqual((value.first_distinct, value.second_distinct, value.shared, value.pairs), counts)
                self.assertEqual(value, Overlap(width, len(a), len(b), *counts))
                for call, want in zip((value.resemblance, value.first_contained, value.second_contained), ratios):
                    if want is None:
                        with self.assertRaises(fastwsp.OutsideDomain):
                            call()
                    else:
                        self.assertEqual(call(), want)
                        self.assertIsInstance(call(), Fraction)
                self.assertIsNone(value.check(a, b, TOP))
                for least in range(1, width + 1):
                    self.assertIsNone(value.check_runs(common_runs(a, b, least, TOP)))

    def test_the_texts_and_digests_are_the_computed_ones(self):
        for (first, second, least), digest in RUN_DIGESTS.items():
            found = common_runs(tokens(first), tokens(second), least, TOP)
            self.assertEqual((found.digest(), found.bytes()), (digest, found.text().encode()))
            self.assertEqual(SharedRuns.read(found.text()), found)
        for (first, second, width), digest in OVERLAP_DIGESTS.items():
            value = overlap(tokens(first), tokens(second), width, TOP)
            self.assertEqual((value.digest(), value.bytes()), (digest, value.text().encode()))
            self.assertEqual(Overlap.read(value.text()), value)
        self.assertEqual(common_runs(list("ABCABBA"), list("CBABAC"), 2, TOP).text(),
                         "shared-runs\nleast 2\nfirst 7\nsecond 6\nrun 0 2 2\nrun 3 2 2\nrun 5 1 2\nrun 5 3 2\n")
        self.assertEqual(overlap(ROSE.split(), ROSE.split(), 4, TOP).text(),
                         "overlap\nwidth 4\nfirst 8\nsecond 8\nfirst-distinct 3\nsecond-distinct 3\nshared 3\npairs 9\n")
        # The account's 4-shingling of the rose: three shingles of five windows.
        self.assertEqual((overlap(ROSE.split(), ROSE.split(), 4, TOP).first_windows,
                          len({tuple(ROSE.split()[i:i + 4]) for i in range(5)})), (5, 3))

    def test_every_pair_of_short_sequences_keeps_the_laws(self):
        # Alphabet of 3, lengths 0 to 4: 121 sequences, 14,641 ordered pairs, against the definition and the sets.
        all_ = sequences("abc", 4)
        self.assertEqual(len(all_), 121)
        for a in all_:
            for b in all_:
                runs = [common_runs(a, b, k, TOP) for k in (1, 2, 3)]
                for k, found in zip((1, 2, 3), runs):
                    self.assertEqual(found.runs, plain_runs(a, b, k), (a, b, k))
                    self.assertIsNone(found.check(a, b))
                    self.assertEqual(common_runs(b, a, k, TOP).runs, sorted((j, i, n) for i, j, n in found.runs))
                self.assertEqual(sum(n for _, _, n in runs[0].runs), sum(x == y for x in a for y in b))
                for w in (1, 2, 3):
                    value = overlap(a, b, w, TOP)
                    self.assertEqual((value.first_distinct, value.second_distinct, value.shared, value.pairs),
                                     plain_counts(a, b, w), (a, b, w))
                    self.assertEqual(value.pairs, runs[0].window_pairs(w))
                    self.assertIsNone(value.check_runs(runs[w - 1]))
                    self.assertEqual(value.shared == 0, runs[w - 1].count == 0)
                    back = overlap(b, a, w, TOP)
                    self.assertEqual((back.shared, back.pairs, back.either), (value.shared, value.pairs, value.either))

    def test_the_answer_depends_on_the_equality_of_tokens_only(self):
        rename = {"a": "z", "b": "y", "c": "x"}  # reverses the order of the three
        for a in sequences("abc", 3):
            for b in sequences("abc", 3):
                c, d = [rename[t] for t in a], [rename[t] for t in b]
                for w in (1, 2):
                    self.assertEqual(overlap(a, b, w, TOP), overlap(c, d, w, TOP))
                self.assertEqual(common_runs(a, b, 1, TOP), common_runs(c, d, 1, TOP))
        self.assertEqual(common_runs(["ab", "c"], ["a", "bc"], 1, TOP).count, 0)

    def test_the_shared_runs_are_refused_in_order_and_in_their_words(self):
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            common_runs(["a"], ["a"], 0, 0)
        self.assertEqual((refused.exception.operation, refused.exception.reason),
                         ("shared runs", "the least length is 0, and a shared run has at least 1 token"))
        self.assertEqual(common_runs(["a"], ["a"], 1, 4).runs, [(0, 0, 1)])
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            common_runs(["a"], ["a"], 1, 3)
        self.assertEqual(refused.exception.reason, "sequences of 1 and 1 tokens make a table of 4 cells, and the limit is 3")
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            common_runs([], [], 1, 0)
        self.assertEqual(refused.exception.reason, "sequences of 0 and 0 tokens make a table of 1 cell, and the limit is 0")
        self.assertEqual(common_runs([], [], 1, 1).text(), "shared-runs\nleast 1\nfirst 0\nsecond 0\n")
        self.assertEqual(common_runs(["a"], ["a"], TOP, TOP).count, 0)
        same = ["x"] * 6
        self.assertEqual((common_runs(same, same, 1, TOP).count, common_runs(same, same, 1, TOP).window_pairs(1)), (11, 36))
        # More than the most runs, and exactly the most: (ab)^1024 d against (ac)^1024 d, then without the d.
        first, second = ["a", "b"] * 1024 + ["d"], ["a", "c"] * 1024 + ["d"]
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            common_runs(first, second, 1, TOP)
        self.assertIn("more than 1048576 runs of a length of at least 1", refused.exception.reason)
        self.assertEqual(common_runs(first[:-1], second[:-1], 1, TOP).count, 1_048_576)
        # The constructor.
        for args, reason in [
            ((0, 1, 1, []), "the least length is 0, and a shared run has at least 1 token"),
            ((2, 3, 3, [(0, 0, 1)]), "run 1 has a length of 1, less than the least length, 2"),
            ((1, 3, 3, [(2, 0, 2)]), "run 1 ends at 4 of the first sequence and 2 of the second, past the lengths of "
                                     "the sequences, 3 and 3"),
            ((1, 3, 3, [(1, 0, 1), (0, 1, 1)]), "run 2 does not come after run 1 in the order of the two positions"),
            ((1, 3, 3, [(0, 0, 1), (0, 0, 1)]), "run 2 does not come after run 1 in the order of the two positions"),
        ]:
            with self.assertRaises(fastwsp.OutsideDomain) as refused:
                SharedRuns(*args)
            self.assertEqual(refused.exception.reason, reason)
        with self.assertRaises(fastwsp.Overflow) as refused:
            SharedRuns(1, TOP, TOP, [(TOP, 0, 1)])
        self.assertEqual(refused.exception.operation, "a shared run's end")
        longest = SharedRuns(1, TOP, TOP, [(0, 0, TOP)])
        self.assertEqual((longest.longest, longest.window_pairs(1), longest.window_pairs(TOP)), (TOP, TOP, 1))
        with self.assertRaises(fastwsp.Overflow):
            SharedRuns(1, TOP, TOP, [(0, 0, TOP), (0, 1, TOP - 1)]).window_pairs(1)
        with self.assertRaises(fastwsp.OutsideDomain):
            SharedRuns(2, 5, 5, []).window_pairs(1)
        with self.assertRaises(fastwsp.GrammarError) as refused:
            SharedRuns.read("shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 1 0 1\nrun 0 1 1\n")
        self.assertEqual([line for line, _ in refused.exception.errors], [6])

    def test_a_forged_run_is_refused_and_a_true_one_taken_out_passes(self):
        a, b = list("ABCABBA"), list("CBABAC")
        truth = common_runs(a, b, 1, TOP)
        for at, (i, j, n) in enumerate(truth.runs):
            for forged in [(i, j, n + 1), (i + 1, j, n), (i, j + 1, n)] + ([(i, j, n - 1), (i + 1, j + 1, n - 1)] if n > 1 else []):
                runs = sorted(truth.runs[:at] + [forged] + truth.runs[at + 1:])
                with self.assertRaises(fastwsp.OutsideDomain, msg=forged):
                    SharedRuns(1, 7, 6, runs).check(a, b)
            self.assertIsNone(SharedRuns(1, 7, 6, truth.runs[:at] + truth.runs[at + 1:]).check(a, b))
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            SharedRuns(1, 2, 2, [(1, 1, 1)]).check(["a", "b"], ["a", "b"])
        self.assertEqual(refused.exception.reason,
                         "run 1, at 1 of the first sequence and 1 of the second, can be extended on the left")
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            truth.check(a, b + ["x"])
        self.assertEqual(refused.exception.reason, "the runs are of sequences of 7 and 6 tokens, and the sequences have 7 and 7")

    def test_the_overlap_is_refused_in_order_and_in_its_words(self):
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            overlap(["a"], ["a"], 0, 9)
        self.assertEqual((refused.exception.operation, refused.exception.reason),
                         ("an overlap", "a window has at least 1 token, and the width is 0"))
        self.assertEqual(overlap(["a"], ["a"], 1, 2).shared, 1)
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            overlap(["a"], ["a"], 1, 1)
        self.assertEqual(refused.exception.reason, "the count of windows, 2, times the width, 1, is 2, and the limit is 1")
        self.assertEqual(overlap([], [], 1, 0).either, 0)
        self.assertEqual(overlap(["a", "b"], ["a"], TOP, 0).first_windows, 0)
        for args, reason in [
            ((0, 1, 1, 0, 0, 0, 0), "a window has at least 1 token, and the width is 0"),
            ((1, 2, 2, 3, 1, 1, 1), "the first sequence's count of different windows, 3, passes its count of windows, 2"),
            ((1, 2, 2, 1, 1, 1, 0), "the count of shared windows, 1, passes the count of window pairs, 0"),
            ((1, 2, 2, 0, 1, 0, 0), "the first sequence's count of different windows is 0 and its count of windows 2: "
                                    "one is 0 exactly when the other is"),
        ]:
            with self.assertRaises(fastwsp.OutsideDomain) as refused:
                Overlap(*args)
            self.assertEqual(refused.exception.reason, reason)
        with self.assertRaises(fastwsp.Overflow) as refused:
            Overlap(1, TOP, TOP, TOP, TOP, 0, 0)
        self.assertEqual(refused.exception.operation, "an overlap's counts")
        top = Overlap(1, TOP, TOP, TOP, TOP, TOP, TOP)
        self.assertEqual((top.either, top.first_windows, top.resemblance()), (TOP, TOP, 1))
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            overlap([], [], 1, 0).resemblance()
        self.assertEqual(refused.exception.reason, "neither sequence has a window, so the resemblance has no denominator")
        with self.assertRaises(fastwsp.OutsideDomain):
            overlap(["a"], ["a"], 2, 0).first_contained()
        with self.assertRaises(fastwsp.GrammarError) as refused:
            Overlap.read("overlap\nwidth 01\nfirst 1\nsecond 1\nfirst-distinct 1\nsecond-distinct 1\nshared 1\npairs 1\n")
        self.assertEqual([line for line, _ in refused.exception.errors], [2])

    def test_the_two_checkers_of_an_overlap_refuse_a_forged_count(self):
        a, b = list("ABCABBA"), list("CBABAC")
        value = overlap(a, b, 2, TOP)
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            value.check(list("kitten"), list("sitting"), 0)
        self.assertEqual(refused.exception.reason,
                         "the overlap is of sequences of 7 and 6 tokens, and the sequences have 6 and 7")
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            value.check(a, b, 241)
        self.assertEqual(refused.exception.reason,
                         "the count of windows, 11, squared and times the width, 2, is 242, and the limit is 241")
        self.assertIsNone(value.check(a, b, 242))
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            Overlap(2, 7, 6, 5, 4, 1, 4).check(a, b, TOP)
        self.assertEqual(refused.exception.reason, "the overlap's shared is 1, and a direct count gives 2")
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            value.check_runs(common_runs(list("kitten"), list("sitting"), 1, TOP))
        self.assertEqual(refused.exception.reason, "the runs are of sequences of 6 and 7 tokens, and the overlap of 7 and 6")
        with self.assertRaises(fastwsp.OutsideDomain):
            value.check_runs(common_runs(a, b, 3, TOP))
        with self.assertRaises(fastwsp.OutsideDomain) as refused:
            Overlap(2, 7, 6, 5, 4, 2, 3).check_runs(common_runs(a, b, 2, TOP))
        self.assertEqual(refused.exception.reason, "the overlap's count of window pairs is 3, and the runs give 4")

    def test_the_counts_are_whole_numbers_inside_64_bits_and_the_tokens_texts(self):
        for call in (lambda x: common_runs(["a"], ["a"], x, 9), lambda x: common_runs(["a"], ["a"], 1, x),
                     lambda x: overlap(["a"], ["a"], x, 9), lambda x: overlap(["a"], ["a"], 1, x),
                     lambda x: SharedRuns(x, 1, 1, []), lambda x: SharedRuns(1, 1, 1, [(0, 0, x)]),
                     lambda x: Overlap(1, 1, 1, 1, 1, 1, x), lambda x: overlap(["a"], ["a"], 1, 9).check(["a"], ["a"], x),
                     lambda x: SharedRuns(1, 1, 1, []).window_pairs(x)):
            for bad in (-1, -(2**127), 1.0, True):
                with self.assertRaises(fastwsp.OutsideDomain, msg=bad):
                    call(bad)
            for bad in (2**64, 2**127 - 1):
                with self.assertRaises(fastwsp.Overflow, msg=bad):
                    call(bad)
        for call in (common_runs, overlap):
            with self.assertRaises(TypeError):
                call([1], ["a"], 1, 9)
        with self.assertRaises(TypeError):
            overlap(["a"], ["a"], 1, 9).check_runs("runs")
        # The values are frozen and hashable.
        found = common_runs(list("abc"), list("abc"), 1, TOP)
        self.assertEqual(hash(found), hash(SharedRuns.read(found.text())))
        self.assertEqual(len({overlap(list("ab"), list("ab"), 1, TOP), Overlap(1, 2, 2, 2, 2, 2, 2)}), 1)
        with self.assertRaises(AttributeError):
            found.least = 2
        self.assertIn("SharedRuns(least=1", repr(found))
        self.assertIn("Overlap(width=1", repr(overlap(list("ab"), list("ab"), 1, TOP)))

    def test_the_two_new_capabilities_are_credited_as_the_registry_states(self):
        found = {c.code: c for c in registry.capabilities() if c.code in ("ALIGN-COMMON-RUN", "ALIGN-RESEMBLANCE")}
        self.assertEqual({code: (c.credit, c.relation) for code, c in found.items()},
                         {"ALIGN-COMMON-RUN": ("", "own"),
                          "ALIGN-RESEMBLANCE": ("Broder, Glassman, Manasse & Zweig 1997", "extended")})
        self.assertIn("never from a sketch", found["ALIGN-RESEMBLANCE"].departure)
        self.assertEqual(found["ALIGN-RESEMBLANCE"].rests_on, ("NUM-RATIONAL", "ALIGN-COMMON-RUN"))


if __name__ == "__main__":
    unittest.main()
