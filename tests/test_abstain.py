"""A decision that may abstain, and the measures of a classifier that may."""

import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.net import decide, decide_or_abstain
from fastwsp.ground.text import parse
from fastwsp.measure.stat import Selective, se_paired, selective, selective_paired

# The 1-2-1-2 reference network: between 10 and 11 its outputs are [1, 2(x - 10)].
D1 = parse(
    "arch 1-2-1-2 relu relu linear\n"
    "L1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n"
    "L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\n"
    "L3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]"
)


class DecideOrAbstain(unittest.TestCase):
    def test_it_answers_as_decide_does_or_abstains_within_the_margin(self):
        margins = [0, Fraction(1, 4), Fraction(1, 2), 1]
        cases = [
            (Fraction(41, 4), [0, 0, None, None]),
            (Fraction(21, 2), [None, None, None, None]),
            (Fraction(43, 4), [1, 1, None, None]),
        ]
        for x, answers in cases:
            for mode in ("exact", "float"):
                got = [decide_or_abstain(D1, [x], m, mode) for m in margins]
                self.assertEqual(got, answers, (x, mode))
                for a in got:
                    if a is not None:
                        self.assertEqual(a, decide(D1, [x]))

    def test_a_negative_margin_and_interval_mode_are_refused(self):
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            decide_or_abstain(D1, [1], Fraction(-1, 2))
        self.assertEqual((e.exception.operation, e.exception.reason),
                         ("a decision that may abstain", "a margin of -1/2; a margin is at least 0"))
        with self.assertRaises(fastwsp.OutsideDomain):
            decide_or_abstain(D1, [1], 0, "interval")


class Selectives(unittest.TestCase):
    def test_answers_are_counted_right_wrong_or_asked(self):
        s = selective([0, 1, None, 2, None], [0, 0, 1, 2, 2])
        self.assertIsInstance(s, Selective)
        self.assertEqual((s.right, s.wrong, s.asked), (2, 1, 2))
        self.assertEqual((s.coverage, s.risk), (Fraction(3, 5), Fraction(1, 3)))
        nothing = selective([None, None], [0, 1])
        self.assertEqual((nothing.coverage, nothing.risk), (0, None))

    def test_two_classifiers_give_wins_and_losses_for_the_paired_error(self):
        a = [0, None, 1, None, 0]
        b = [None, 1, 1, None, 1]
        key = [0, 0, 1, 1, 1]
        self.assertEqual(selective_paired(a, b, key), (2, 1))
        self.assertEqual(selective_paired(b, a, key), (1, 2))
        self.assertGreater(se_paired(2, 1, len(key)), 0)

    def test_answers_and_keys_must_match_in_number(self):
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            selective([0], [0, 1])
        self.assertEqual((e.exception.operation, e.exception.reason),
                         ("a selective count", "1 answer for 2 keys; each item has one of each"))
        with self.assertRaises(fastwsp.OutsideDomain):
            selective_paired([], [], [])


if __name__ == "__main__":
    unittest.main()
