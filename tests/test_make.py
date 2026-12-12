"""Recipes from Python: one canonical text, leaves that are the build functions, and compositions that compute what
they claim. A table's domain lists every value of each input, where a recipe takes ranges.

A recipe is data: its text is read by the crate and never run. Its length does not grow with the network it
describes (NB §9.2).

Support says where the points of each part of a table lie on its domain, the part aimed at first, so a place no aim
point reaches is known to be answered from no data.
"""
import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.net import forward
from fastwsp.ground.text import parse, render
from fastwsp.make.build import Recipe, parity, realize
from fastwsp.law.table import support
from fastwsp.make.data import from_rule, split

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


if __name__ == "__main__":
    unittest.main()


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
