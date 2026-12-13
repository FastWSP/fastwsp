"""Recipes from Python: one canonical text, leaves that are the build functions, and compositions that compute what
they claim. A table's domain lists every value of each input, where a recipe takes ranges.

Each construction computes what it is built for at every input it is shown, and its text is the one the npm
package's tests pin by digest. A near-identity layer keeps the decisions, every draw of a drawn table is checked, and a
fault is invisible exactly when it moves the same numbers to other places.

A recipe is data: its text is read by the crate and never run. Its length does not grow with the network it
describes (NB §9.2).

Support says where the points of each part of a table lie on its domain, the part aimed at first, so a place no aim
point reaches is known to be answered from no data.
"""
import hashlib
import itertools
import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.net import decide, forward
from fastwsp.ground.text import parse, render
from fastwsp.make.build import (Recipe, compile_rules, compile_symmetric, compile_truth_table, conj, curve, disj, neg,
                                parity, priority, priority_layer, realize, soft_step, step, xor)
from fastwsp.law.table import same_function, support
from fastwsp.make.data import Draws, check_every_draw, from_rule, split
from fastwsp.make.fault import is_invisible, plant
from fastwsp.make.grow import add_near_identity_layer

D5 = "if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0"


class Recipes(unittest.TestCase):
    def test_a_recipe_has_one_canonical_text(self):
        r = Recipe("then( beside(step([1,0],2),step([0,1],2)) ,xor( ))")
        self.assertEqual(str(r), "then(beside(step([1, 0], 2), step([0, 1], 2)), xor())")
        self.assertEqual((r.name, r.length), ("then", len(str(r))))
        self.assertEqual(Recipe(str(r)), r)
        self.assertEqual(str(Recipe("step([-1, 2/4], -3)")), "step([-1, 1/2], -3)")
        for text in ["exec(1)", "__import__(1)"]:
            with self.assertRaises(fastwsp.OutsideDomain):
                Recipe(text)
        for text in ["step([1.5], 2)", "xor() xor()", "xor(", "1", "xor();"]:
            with self.assertRaises(fastwsp.GrammarError):
                Recipe(text)
        # A rule text's grammar error names the recipe's line, and the rule text's line in its reason.
        with self.assertRaises(fastwsp.GrammarError) as caught:
            Recipe('then(xor(),\n\n compile_rules("if x0 < 1: 0\\nif x9 < 2: 1\\nelse: 0", 2, [[0, 3]]))')
        self.assertEqual(caught.exception.errors, [(3, "rule line 2: if comes only first; a later rule is elif"),
                                                   (3, "rule line 2: x9 is not an input: there is 1 input")])

    def test_the_leaves_and_compositions_build_exactly(self):
        table = from_rule("D5")
        self.assertEqual(realize(Recipe(f'compile_rules("{D5}", 3, [[0, 7], [0, 7], [0, 7]])')), table.reference)
        self.assertEqual(realize(Recipe("parity(5)")), parity(5))
        net = realize(Recipe("then(beside(step([1, 0], 2), step([0, 1], 2)), xor())"))
        self.assertEqual(render(net).splitlines()[0], "arch 2-4-2-1 relu relu linear")
        for x0 in range(4):
            for x1 in range(4):
                self.assertEqual(forward(net, [x0, x1]), [int((x0 >= 2) != (x1 >= 2))])
        with self.assertRaises(fastwsp.OutsideDomain):
            realize(Recipe("beside(conj(2), then(conj(2), neg()))"))
        self.assertEqual(Recipe("parity(8)").length, 9)


class Domains(unittest.TestCase):
    def test_a_domain_lists_every_value_and_a_recipe_takes_ranges(self):
        table = from_rule("D5")
        own = lambda domain: from_rule(table.rules, None, table.default, 3, domain)
        whole = own([range(8)] * 3)
        self.assertEqual((len(whole.points), whole.domain[0]), (512, list(range(8))))
        self.assertEqual(whole.reference, realize(Recipe(f'compile_rules("{D5}", 3, [[0, 7], [0, 7], [0, 7]])')))
        for ends in ([[0, 7]] * 3, [(0, 7)] * 3):
            self.assertEqual((len(own(ends).points), own(ends).domain[0]), (8, [0, 7]))
        with self.assertRaises(fastwsp.OutsideDomain):
            from_rule(table.rules, None, table.default, table.classes, [range(8)] * 3)



class Support(unittest.TestCase):
    def test_each_part_is_counted_where_it_lies(self):
        net = parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]")
        aim = [([0, 0], 0), ([0, 0], 1), ([1, 2], 0)]
        places, reached = support(net, [[0, 1], [0, 1, 2]], [aim, [([0, 1], 0)], [([1, 2], 1), ([1, 0], 0)]])
        self.assertEqual([x for x, _, _ in places], [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2]])
        self.assertEqual([y for _, y, _ in places], [[0], [1], [2], [10], [11], [12]])
        self.assertEqual([c for _, _, c in places], [[2, 0, 0], [0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 0, 0], [1, 0, 1]])
        self.assertEqual(reached, Fraction(1, 3))

    def test_a_split_table_is_counted_whole(self):
        table = from_rule("D5")
        s = split(table, 7)
        places, reached = support(table.reference, table.domain, [s.aim, s.select, s.report])
        self.assertEqual(len(places), 512)
        self.assertEqual([sum(c[k] for _, _, c in places) for k in range(3)], [len(s.aim), len(s.select), len(s.report)])
        self.assertTrue(all(sum(c) == 1 for _, _, c in places))
        self.assertEqual(reached, Fraction(len(s.aim), 512))

    def test_a_point_off_the_domain_is_refused(self):
        net = parse("arch 2-1 linear")
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            support(net, [[0, 1], [0, 1, 2]], [[], [([1, 1], 0), ([0, 7], 1)]])
        self.assertEqual((e.exception.operation, e.exception.reason),
                         ("a support", "point 1 of part 1 has 7 at input 1, which the domain does not list"))
        with self.assertRaises(fastwsp.OutsideDomain):
            support(net, [[0, 1], [0, 1, 2]], [])


def bits(n):
    return [list(p) for p in itertools.product([0, 1], repeat=n)]


def outputs(net, points):
    return [forward(net, x) for x in points]


class Constructions(unittest.TestCase):
    def test_each_gate_computes_its_truth_table(self):
        self.assertEqual(outputs(xor(), bits(2)), [[int(a != b)] for a, b in bits(2)])
        self.assertEqual(outputs(conj(3), bits(3)), [[int(all(x))] for x in bits(3)])
        self.assertEqual(outputs(disj(3), bits(3)), [[int(any(x))] for x in bits(3)])
        self.assertEqual(outputs(neg(), [[0], [1]]), [[1], [0]])
        self.assertEqual(render(xor()), "arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n"
                                        "L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")

    def test_a_step_is_1_where_its_weighted_sum_reaches_the_threshold(self):
        net = step([1, -1, 2], 3)
        for x in [[3, 0, 0], [2, 0, 0], [0, 0, 2], [0, 1, 1], [1, 0, 1]]:
            self.assertEqual(forward(net, x), [int(x[0] - x[1] + 2 * x[2] >= 3)])
        with self.assertRaises(fastwsp.OutsideDomain):
            step([Fraction(1, 2)], 0)

    def test_the_priority_weights_and_the_one_hot_of_the_first_1(self):
        self.assertEqual((priority(3), priority(0)), ([8, 4, 2], []))
        with self.assertRaises(fastwsp.Overflow):
            priority(200)
        for x in bits(3):
            first = x.index(1) if 1 in x else None
            self.assertEqual(forward(priority_layer(3), x), [int(k == first) for k in range(3)])

    def test_a_curve_is_exact_at_its_knots_and_straight_between(self):
        net = curve([(0, 0), (1, 2), (3, Fraction(-1, 2))])
        self.assertEqual(outputs(net, [[0], [1], [3], [2]]), [[0], [2], [Fraction(-1, 2)], [Fraction(3, 4)]])

    def test_a_soft_step_is_one_tanh_unit_evaluated_in_float_mode(self):
        net = soft_step(Fraction(1, 2), 4)
        self.assertEqual(net.acts, ["tanh"])
        self.assertEqual(forward(net, [Fraction(1, 2)], mode="float"), [0.0])

    def test_a_symmetric_function_and_a_truth_table_compile_to_what_they_state(self):
        values = [0, 1, 1, 0]
        self.assertEqual(outputs(compile_symmetric(values), bits(3)), [[values[sum(x)]] for x in bits(3)])
        table = [0, 1, 1, 2]
        for layout in ["weighted", "layered"]:
            net = compile_truth_table(table, 0, 3, layout, 4)
            self.assertEqual([decide(net, x) for x in bits(2)], table)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "a table of 3 entries; a table has 2\\^n entries, n ≥ 1"):
            compile_truth_table([0, 1, 1], 0, 3)

    def test_a_rule_list_compiles_to_the_network_that_decides_it(self):
        rules = [([((1, 0, 0), ">=", 4)], 2), ([((0, 1, -1), "<", 0), ((0, 0, 1), "<=", 3)], 1)]
        domain = [range(8)] * 3
        digest = lambda net: hashlib.sha256(render(net).encode()).hexdigest()
        weighted = compile_rules(rules, 0, 3, domain)
        self.assertEqual(weighted.widths, [3, 6, 2, 3])
        self.assertEqual(digest(weighted), "100d08340181ce3c2e3d81aa9fc9dd1eb0d5ef8ba50bf639b2c998e8a6e1f9e4")
        self.assertEqual(digest(compile_rules(rules, 0, 3, domain, "layered")),
                         "527c32323f5c1f7035c59e5ade7070ce370062f4f03b953fcc356fa27786cef3")
        for x in itertools.product(range(8), repeat=3):
            want = 2 if x[0] >= 4 else 1 if x[1] - x[2] < 0 and x[2] <= 3 else 0
            self.assertEqual(decide(weighted, list(x)), want)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, 'there is no comparison "~"'):
            compile_rules([([((1, 0), "~", 4)], 2)], 0, 3, [[0, 1], [0, 1]])

    def test_the_constructions_have_the_texts_the_npm_package_pins(self):
        nets = [step([1, -1, 2], 3), conj(3), disj(3), neg(), xor(), parity(4), priority_layer(3),
                curve([(0, 0), (1, 2), (3, Fraction(-1, 2))]), soft_step(Fraction(1, 2), 4), compile_symmetric([0, 1, 1, 0]),
                compile_truth_table([0, 1, 1, 2], 0, 3), compile_truth_table([0, 1, 1, 2], 0, 3, "layered", 4)]
        self.assertEqual(hashlib.sha256("".join(map(render, nets)).encode()).hexdigest(),
                         "26b30a4a14accdd9ecde323691582e9629bc254f987572184cdab8b028c80b36")


class Growth(unittest.TestCase):
    def test_a_near_identity_layer_keeps_every_decision(self):
        table = from_rule("D5", 20261204)
        near = add_near_identity_layer(table.reference, "L2", Fraction(1, 100))
        self.assertEqual(near.acts, ["relu", "relu", "tanh", "linear"])
        self.assertEqual(hashlib.sha256(render(near).encode()).hexdigest(),
                         "d31621554f22006a075ac598881e055770616893d1386126a8c10ef5113311bf")
        # Evaluated in float mode, it misses each exact output by far less than the margin of 1 between D5's outputs.
        for x, label in table.points:
            got, want = forward(near, x, mode="float"), forward(table.reference, x)
            self.assertLess(max(abs(g - w) for g, w in zip(got, want)), Fraction(1, 1000))
            self.assertEqual(max(range(3), key=lambda k: (got[k], -k)), label)


class DrawsAndFaults(unittest.TestCase):
    def test_every_draw_of_a_drawn_table_is_checked(self):
        draws = check_every_draw("D2")
        self.assertIsInstance(draws, Draws)
        self.assertEqual((draws.count, draws.smallest_share, draws.compiler_exact), (72, Fraction(1, 8), True))
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "D5 has no drawn classes to check"):
            check_every_draw("D5")

    def test_a_fault_is_invisible_only_when_it_moves_the_same_numbers(self):
        ref = from_rule("D5", 20261204).reference
        self.assertFalse(is_invisible(plant(ref, "hot_unit", unit=3), ref))
        swapped = plant(ref, "swapped_outputs", rows=(0, 1))
        self.assertTrue(is_invisible(swapped, ref))
        self.assertFalse(same_function(swapped, ref, from_rule("D5", 20261204).domain))
        self.assertTrue(is_invisible(ref, ref))


if __name__ == "__main__":
    unittest.main()
