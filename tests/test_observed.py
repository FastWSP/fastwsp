"""A table of observed points, with its ceiling and its conflicts, and a report part given from outside."""

import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.net import decide
from fastwsp.law.table import agreement
from fastwsp.make.data import Observed, SplitGiven, from_points, split, split_given

NAMES = ["no", "yes"]


def twice_seen():
    """64 inputs, each seen twice: x >= 32 says yes, and every eighth input is also seen once the other way."""
    points = []
    for x in range(64):
        y = int(x >= 32)
        points.append(([x], y))
        points.append(([x], 1 - y if x % 8 == 0 else y))
    return from_points([list(range(64))], NAMES, points)


class FromPoints(unittest.TestCase):
    def test_an_observed_table_has_its_ceiling_and_its_conflicts(self):
        points = [([0], 0), ([1], 1), ([0], 0), ([2], 1), ([0], 1), ([1], 0)]
        o = from_points([[0, 1, 2, 3]], NAMES, points)
        self.assertIsInstance(o, Observed)
        self.assertEqual(o.ceiling, Fraction(2, 3))
        self.assertEqual(o.conflicts, [[0], [1]])
        t = o.table
        self.assertEqual((t.name, t.features, t.classes, t.default), ("observed", ["x0"], NAMES, 0))
        self.assertEqual(t.points, [(x, y) for x, y in points])
        # The majority lookup: a tie goes to the lowest class, an input never seen to the commonest class.
        self.assertEqual([decide(t.reference, [x]) for x in range(4)], [0, 0, 1, 0])
        self.assertEqual(agreement(t.reference, t.points), o.ceiling)

    def test_with_nothing_in_conflict_the_ceiling_is_one(self):
        o = from_points([[0, 1], [0, 1, 2]], ["a", "b", "c"], [([1, 2], 1), ([0, 0], 0), ([1, 2], 1), ([0, 1], 2)])
        self.assertEqual((o.ceiling, o.conflicts), (1, []))
        self.assertEqual(agreement(o.table.reference, o.table.points), 1)

    def test_what_an_observed_table_refuses(self):
        cases = [
            (([[0, 1]], NAMES, []), "there are no points"),
            (([[0, 1]], [], [([0], 0)]), "there are no classes"),
            (([[0, 1, 0]], NAMES, [([0], 0)]), "input 0 lists 0 twice"),
            (([[0, 1]], NAMES, [([0], 0), ([0, 1], 1)]), "point 1 gives 2 values and the domain has 1 input"),
            (([[0, 1]], NAMES, [([5], 0)]), "point 0 has 5 at input 0, which the domain does not list"),
            (([[0, 1]], NAMES, [([1], 2)]), "point 0 has class 2, and the classes run from 0 to 1"),
        ]
        for args, reason in cases:
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                from_points(*args)
            self.assertEqual((e.exception.operation, e.exception.reason), ("an observed table", reason))


class Splits(unittest.TestCase):
    def test_a_split_keeps_every_observation_of_an_input_in_one_part(self):
        s = split(twice_seen().table, 20261204)
        parts = [[x for x, _ in p] for p in (s.aim, s.select, s.report)]
        self.assertEqual([len(p) for p in parts], [64, 32, 32])
        for x in range(64):
            homes = [p.count([x]) for p in parts]
            self.assertEqual(sorted(homes), [0, 0, 2], x)

    def test_a_given_report_part_is_kept_apart_and_its_shared_inputs_are_named(self):
        o = twice_seen()
        report = [([x], 1) for x in range(48, 64)]
        g = split_given(o.table, report, 20261204)
        self.assertIsInstance(g, SplitGiven)
        self.assertTrue(g.split.split)
        self.assertEqual(g.split.report, [(x, y) for x, y in report])
        self.assertEqual((len(g.split.aim), len(g.split.select)), (84, 44))
        aim = {x[0] for x, _ in g.split.aim}
        self.assertFalse(aim & {x[0] for x, _ in g.split.select})
        self.assertEqual(g.shared, [[x] for x in range(48, 64)])

    def test_what_a_given_split_refuses(self):
        o = twice_seen()
        cases = [
            (([([0], 0)], 20261204, 0), "the smallest part must hold at least one point"),
            (([], 20261204, 1), "the given report part has no points"),
            (([([64], 1)], 20261204, 1), "report point 0 has 64 at input 0, which the domain does not list"),
            (([([0], 0)], 20261204, 2), "the report part holds 1 point, under the minimum of 2"),
        ]
        for args, reason in cases:
            with self.assertRaises(fastwsp.OutsideDomain) as e:
                split_given(o.table, *args)
            self.assertEqual((e.exception.operation, e.exception.reason), ("a split with a given report part", reason))


if __name__ == "__main__":
    unittest.main()
