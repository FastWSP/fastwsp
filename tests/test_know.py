"""Bounds, shrinking and the readers from Python: exact intervals, unit status, each shrink undoing its growth, the
position and structure readers and the rule list they give, readings of networks no compiler wrote, and the smallest
reading proved within a class of comparisons.

The network N0 is a fixed 3-4-4-2 relu network with small rational weights. Each shrink is checked against the growth
move it undoes, a silent input among them, which must come back weight for weight and name for name, and `drop_dead` against a unit that is dead
on one box and unstable on a larger one.
"""
import operator
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.edit import apply
from fastwsp.ground.text import parse, render
from fastwsp.know.bound import complete, decision_safe, interval, linear, query, unit_status, verify
from fastwsp.know.read import RuleList, by_position, by_structure, general, grade, smallest
from fastwsp.ground.net import forward
from fastwsp.law.sym import rescale, symmetric_copy
from fastwsp.know.shrink import drop_dead, drop_identity_layers, drop_unheard, drop_unheard_input, merge_duplicates
from fastwsp.make.build import compile_rules
from fastwsp.make.data import from_rule
from fastwsp.make.fault import plant
from fastwsp.make.grow import add_identity_layer, add_silent_input, add_silent_unit, split_unit

N0 = ("arch 3-4-4-2 relu relu linear\n"
      "L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n"
      "L1.b[:] = [1/2, -1, 1/4, 0]\n"
      "L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n"
      "L2.b[:] = [-1/4, 1/2, 0, 3/4]\n"
      "L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n"
      "L3.b[:] = [0, 1/4]")


def cube(lo, hi):
    return [(F(lo), F(hi))] * 3


class Bounds(unittest.TestCase):
    def setUp(self):
        self.n0 = parse(N0)

    def test_the_interval_is_exact(self):
        self.assertEqual(interval(self.n0, cube(-2, 2)), [(F(-133, 8), F(243, 16)), (F(-235, 32), F(193, 8))])
        layers = interval(self.n0, cube(-2, 2), layers=True)
        self.assertEqual(len(layers), 3)
        self.assertEqual(layers[-1], interval(self.n0, cube(-2, 2)))

    def test_linear_bounds_sit_inside_the_interval(self):
        self.assertEqual(linear(self.n0, cube(-2, 2)), [(F(-133, 8), F(1297, 112)), (F(-1241, 224), F(193, 8))])
        self.assertEqual(linear(self.n0, cube(-2, 2), layers=True)[0], interval(self.n0, cube(-2, 2), layers=True)[0])

    def test_a_decision_is_safe_only_strictly(self):
        line = parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]")
        self.assertFalse(decision_safe(line, [F(1)], F(0)))
        self.assertTrue(decision_safe(line, [F(2)], F(1, 7)))
        self.assertFalse(decision_safe(line, [F(2)], F(1, 6)))
        with self.assertRaises(fastwsp.OutsideDomain):
            decision_safe(line, [F(2)], F(-1, 2))

    def test_branch_and_bound_proves_the_exact_maximum(self):
        y0 = ([F(1), F(0)], F(0))
        cert = complete(self.n0, cube(-2, 2), y0)
        self.assertEqual((cert["bound"], cert["x"]), (F(9), [F(2), F(-2), F(2)]))
        self.assertEqual((cert["leaves"], cert["branches"], cert["fixed"]), (71, 70, 74))
        self.assertEqual(verify(self.n0, cube(-2, 2), y0, cert), [])
        self.assertEqual(query(self.n0, cube(-2, 2), y0, F(9)), ("proven", F(9)))
        self.assertEqual(query(self.n0, cube(-2, 2), y0, F(8)), ("counterexample", [F(2), F(-2), F(2)]))
        with self.assertRaises(fastwsp.OutsideDomain):
            complete(self.n0, cube(-2, 2), y0, cap=2)

    def test_the_checker_gives_reasons_for_a_forgery(self):
        y0 = ([F(1), F(0)], F(0))
        cert = complete(self.n0, cube(-2, 2), y0)
        self.assertNotEqual(verify(self.n0, cube(-2, 2), y0, dict(cert, bound=cert["bound"] - F(1, 1000))), [])
        tag, active, _ = cert["tree"] if cert["tree"][0] == "branch" else (None, None, None)
        self.assertEqual(tag, "branch")
        reasons = verify(self.n0, cube(-2, 2), y0, dict(cert, tree=("branch", active)))
        self.assertEqual(len(reasons), 1)
        self.assertIn("missing a child", reasons[0])

    def test_unit_status_names_each_relu_unit(self):
        self.assertEqual(unit_status(self.n0, cube(-2, 2)), [["unstable"] * 4, ["unstable"] * 4, None])
        self.assertNotIn("unstable", sum(unit_status(self.n0, cube(0, 0))[:2], []))

    def test_a_bad_box_or_a_float_is_refused(self):
        with self.assertRaises(fastwsp.OutsideDomain):
            interval(self.n0, cube(-2, 2)[:2])
        with self.assertRaises(fastwsp.OutsideDomain):
            interval(self.n0, cube(2, -2))
        with self.assertRaises(fastwsp.InexactRefused):
            interval(self.n0, [(-2.0, 2.0)] * 3)

    def test_an_overflow_names_the_operation_that_overflows_low_end_first(self):
        # 2x + (2^126 - 1) on [2^125 + 1, 2^126]: the low end's sum overflows before the high end's product would.
        net = parse(f"arch 1-1 linear\nL1.W[:, :] = [2]\nL1.b[:] = [{2**126 - 1}]")
        for bound in (interval, unit_status):
            with self.assertRaises(fastwsp.Overflow) as e:
                bound(net, [(2**125 + 1, 2**126)])
            self.assertEqual(e.exception.operation, "rational addition")
        edge = [(2**125, 2**125)]
        self.assertEqual(interval(net, edge), [(2**127 - 1, 2**127 - 1)])
        self.assertEqual(linear(net, edge), [(2**127 - 1, 2**127 - 1)])


class Shrinks(unittest.TestCase):
    def setUp(self):
        self.n0 = parse(N0)

    def test_each_shrink_undoes_its_growth_exactly(self):
        grown = [
            (add_silent_unit(self.n0, "L1", [F(1), F(-2), F(3)], F(-3)), drop_unheard),
            (split_unit(self.n0, "L2", 2), merge_duplicates),
            (add_identity_layer(self.n0, "L1"), drop_identity_layers),
            (add_identity_layer(self.n0, "L1", paired=True), drop_identity_layers),
        ]
        for net, shrink in grown:
            self.assertEqual(render(shrink(net)), render(self.n0), shrink.__name__)

    def test_a_silent_input_comes_last_and_goes_again(self):
        grown = add_silent_input(self.n0)
        self.assertEqual(grown.widths, [4, 4, 4, 2])
        for x in ([F(1), F(-2), F(2)], [F(0), F(1, 2), F(-1)]):
            for v in (F(-3), F(5, 2)):
                self.assertEqual(forward(grown, x + [v]), forward(self.n0, x))
        self.assertEqual(render(drop_unheard_input(grown, 3)), render(self.n0))

    def test_an_input_something_hears_stays(self):
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            drop_unheard_input(self.n0, 1)
        self.assertEqual((e.exception.operation, e.exception.reason),
                         ("an unheard input", "unit 0 of L1 listens to input 1"))
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            drop_unheard_input(self.n0, 3)
        self.assertEqual(e.exception.reason, "the network reads 3 inputs; there is no input 3")

    def test_a_dead_unit_goes_on_its_box_only(self):
        dead = apply(add_silent_unit(self.n0, "L1", [F(1)] * 3, F(-7)), "L2.W[:, 4] = [9, -9, 9, -9]")
        self.assertEqual(render(drop_dead(dead, cube(-2, 2))), render(self.n0))
        self.assertEqual(render(drop_dead(dead, cube(-2, 3))), render(dead))


class Readers(unittest.TestCase):
    D5 = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"

    def test_the_position_reader_reads_the_compiler_s_layout_only(self):
        ref = from_rule("D5").reference
        position = by_position(ref)
        self.assertIsInstance(position, RuleList)
        self.assertEqual((str(position), position.default, position.inputs, position.outputs, position.size),
                         (self.D5, 0, 3, 3, 4))
        self.assertIsNone(by_position(symmetric_copy(ref, 20261204)))
        self.assertIsNone(by_position(parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]")))

    def test_the_structure_reader_reads_through_permutation_and_rescaling(self):
        ref = from_rule("D5").reference
        for net in [ref, symmetric_copy(ref, 20261204), rescale(ref, "L1", 0, 3)]:
            self.assertEqual(str(by_structure(net)), self.D5)
        self.assertIsNone(by_structure(plant(ref, "hot_unit", unit=3)))

    def test_a_rule_list_reads_decides_and_normalizes(self):
        rules = RuleList("if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelse: 0", 3, 3)
        self.assertEqual(rules.rules, [([([1, 0, 0], "<", 2)], 1), ([([0, 1, 0], ">=", 1), ([1, 0, -1], ">=", 1)], 2)])
        self.assertEqual([rules.size] + [rules.decide(x) for x in [[3, 1, 0], [0, 0, 0], [5, 0, 0]]], [3, 2, 1, 0])
        repeated = RuleList("if x1 >= 1 and x0 >= 1 and x1 >= 1: 2\nelse: 0", 3, 3)
        self.assertEqual(str(repeated.normal_form()), "if x1 >= 1 and x0 >= 1: 2\nelse: 0")
        self.assertEqual(repeated, repeated.normal_form())
        self.assertEqual(RuleList(str(rules), 3, 3), rules)
        compiled = [([((1, 0, 0), ">=", 4)], 2), ([((0, 1, -1), "<", 0), ((0, 0, 1), "<=", 3)], 1)]
        self.assertEqual(str(RuleList.from_rules(compiled, 0, 3, 3)),
                         "if x0 >= 4: 2\nelif x1 - x2 < 0 and x2 < 4: 1\nelse: 0")
        self.assertEqual(str(RuleList.lookup([((0, 0), 1), ((1, 0), 0), ((1, 1), 2)], 0, 2, 3)),
                         "if x0 >= 0 and x0 < 1 and x1 >= 0 and x1 < 1: 1\n"
                         "elif x0 >= 1 and x0 < 2 and x1 >= 1 and x1 < 2: 2\nelse: 0")
        with self.assertRaises(fastwsp.GrammarError) as caught:
            RuleList("if x9 < 2: 1\nelse: 0", 3, 3)
        self.assertEqual(caught.exception.errors, [(1, "x9 is not an input: there are 3 inputs")])

    def test_a_comparison_read_in_place_is_the_written_one_at_whole_points_and_refused_between_them(self):
        # A reading stores `x <= c` as `x < c + 1`, `x > c` as `x >= c + 1` and `x == c` as both: the written
        # comparison wherever the sum is whole, and nowhere else. At 3/2 the stored `x0 < 2` holds and the written
        # `x0 <= 1` does not. Up to 0.8.18 `decide` answered there by the stored form, and `grade` gave a right
        # reading 3/4.
        written = {"<=": operator.le, ">": operator.gt, "==": operator.eq, ">=": operator.ge, "<": operator.lt}
        for relation, holds in written.items():
            for c in range(-3, 4):
                # One input, and a sum of two with a negative and a larger coefficient.
                one = RuleList(f"if x0 {relation} {c}: 1\nelse: 0", 1, 2)
                two = RuleList(f"if 2*x0 - 3*x1 {relation} {c}: 1\nelse: 0", 2, 2)
                for a in range(-6, 7):
                    self.assertEqual(one.decide([a]) == 1, holds(a, c), (relation, c, a))
                    for b in range(-3, 4):
                        self.assertEqual(two.decide([a, b]) == 1, holds(2 * a - 3 * b, c), (relation, c, a, b))
        # Between two whole numbers no answer is given: whatever the comparison, and with no rule.
        why = "a reading's comparisons are exact only on whole numbers"

        def refused(call, reason):
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                call()
            self.assertEqual(caught.exception.reason, reason)

        for text in ("if x0 <= 1: 1\nelse: 0", "if x0 > 1: 1\nelse: 0", "if x0 == 1: 1\nelse: 0",
                     "if x0 >= 1: 1\nelse: 0", "if x0 < 2: 1\nelse: 0", "else: 0"):
            refused(lambda: RuleList(text, 1, 2).decide([F(3, 2)]), f"input 0 has the value 3/2; {why}")
        refused(lambda: RuleList("if 2*x0 + 2*x1 <= 3: 1\nelse: 0", 2, 2).decide([1, F(-1, 2)]),
                f"input 1 has the value -1/2; {why}")
        # A value of any size is whole or it is not: both ends of i128, and the smallest fraction.
        wide, most = RuleList("if x0 >= 1: 1\nelse: 0", 1, 2), 2**127 - 1
        self.assertEqual((wide.decide([most]), wide.decide([-2**127])), (1, 0))
        refused(lambda: wide.decide([F(1, most)]), f"input 0 has the value 1/{most}; {why}")
        # The grader: this network answers 1 where 3 > 2x, so `x0 <= 1` reads it on 0, 1, 3/2 and 2. Over the whole
        # points the reading is right; with 3/2 among them it is refused, as the rule compiler refuses that domain,
        # and so is every reader that would grade a reading.
        net = parse("arch 1-2 linear\nL1.W[:, :] = [2, 0]\nL1.b[:] = [0, 3]")
        reading, whole, mixed = RuleList("if x0 <= 1: 1\nelse: 0", 1, 2), [[0, 1, 2]], [[0, 1, F(3, 2), 2]]
        self.assertEqual(grade(reading, net, whole), (1, 1))
        for call in (lambda: grade(reading, net, mixed), lambda: general(net, mixed, 4),
                     lambda: smallest(net, mixed, 1, 4)):
            refused(call, f"input 0 has the value 3/2; {why}")
        refused(lambda: compile_rules(reading.rules, 0, 2, mixed),
                "input 0 has the value 3/2; the steps are exact only on whole numbers")
        self.assertIsNotNone(general(net, whole, 4))


class GeneralReader(unittest.TestCase):
    D5 = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"

    def test_it_reads_the_reference_and_its_faults(self):
        table = from_rule("D5")
        self.assertEqual(str(general(table.reference, table.domain)), self.D5)
        hot = plant(table.reference, "hot_unit", unit=3)
        r = general(hot, table.domain)
        self.assertEqual(str(r), "if x0 < 2: 1\nelif x1 >= 2: 0\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1")
        self.assertEqual(grade(r, hot, table.domain), (1, 4))
        self.assertIsNone(general(hot, table.domain, cap=3))

    def test_a_network_no_compiler_wrote(self):
        net = parse("arch 1-1-2 relu linear\nL1.W[:, :] = [1]\nL1.b[:] = [-2]\nL2.W[:, :] = [0, 1]\nL2.b[:] = [1/2, 0]")
        self.assertEqual(str(general(net, [[0, 1, 2, 3, 4]])), "if x0 >= 3: 1\nelse: 0")
        with self.assertRaises(fastwsp.InexactRefused):
            general(net, [[0.5, 1]])

    def test_the_smallest_reading_is_proved_within_its_class(self):
        table = from_rule("D5")
        lower, best, exact = smallest(table.reference, table.domain, weight=1, cap=4)
        self.assertEqual((lower, str(best), exact),
                         (3, "if x0 < 2: 1\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1", True))
        self.assertEqual(grade(best, table.reference, table.domain), (1, 3))
        lower, best, exact = smallest(table.reference, table.domain, cap=2)
        self.assertEqual((lower, str(best), exact), (3, self.D5, False))
        for weight in (0, 10, -1, True):
            with self.assertRaises(fastwsp.OutsideDomain):
                smallest(table.reference, table.domain, weight=weight, cap=1)
        for cap in (-1, True, 1.0):
            with self.assertRaises(fastwsp.OutsideDomain):
                smallest(table.reference, table.domain, cap=cap)
            with self.assertRaises(fastwsp.OutsideDomain):
                general(table.reference, table.domain, cap=cap)


if __name__ == "__main__":
    unittest.main()
