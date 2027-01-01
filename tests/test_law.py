"""The law stratum from Python: the counts, the symmetries that keep a network's function, and the table of its
outputs.

The vectors are D5's reference and its hot unit (unit 3). A network is held by the SHA-256 of its text, and each value
and digest is the one the npm package's tests pin, so the three languages are held to the same answers.
"""
import hashlib
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.net import Network
from fastwsp.ground.text import render
from fastwsp.law.count import compiled_size, edit_share, edit_size, params, rounding_shift, signature
from fastwsp.law.sym import canonical, flip, permute, rescale, symmetric_copy
from fastwsp.law.table import majority_floor, same_function, tabulate
from fastwsp.make.data import from_rule
from fastwsp.make.fault import plant

SEED = 20261204


def digest(net):
    return hashlib.sha256(render(net).encode()).hexdigest()


class Counts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ref = from_rule("D5", SEED).reference
        cls.hot = plant(cls.ref, "hot_unit", unit=3)

    def test_the_parameter_count_is_the_weights_and_biases(self):
        self.assertEqual(params([3, 6, 3, 3]), 3 * 6 + 6 + 6 * 3 + 3 + 3 * 3 + 3)
        self.assertEqual(params(self.ref), 57)
        self.assertEqual(params([2**30] * 3), 2 * (2**60 + 2**30))
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "a network needs an input width and at least one layer"):
            params([3])
        with self.assertRaises(fastwsp.OutsideDomain):
            params([3, 0])

    def test_an_edit_counts_the_weights_it_changes(self):
        self.assertEqual(edit_size(self.ref, self.hot), 2)
        self.assertEqual(edit_size(self.ref, self.ref), 0)
        self.assertEqual(edit_share(3, 12), F(1, 4))

    def test_the_signature_and_the_compiled_size(self):
        self.assertEqual(signature(self.ref), (F(31, 57), 7))
        self.assertEqual((compiled_size(3, 2, 4, 3, None), compiled_size(3, 2, 4, 3, "layered")), (51, 71))

    def test_rounding_moves_a_unit_by_at_most_its_shift(self):
        # δ(‖x‖₁ + 1) with δ = 1/(2·10^decimals): (1/200)(1/2 + 3 + 1).
        self.assertEqual(rounding_shift([F(1, 2), -3], 2), F(9, 400))
        self.assertEqual(rounding_shift([0], 0), F(1, 2))


class Symmetries(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.ref = cls.table.reference

    def same(self, net):
        return same_function(net, self.ref, self.table.domain)

    def test_a_symmetric_copy_computes_the_same_function_and_has_the_same_canonical_form(self):
        copy = symmetric_copy(self.ref, SEED)
        self.assertNotEqual(copy, self.ref)
        self.assertTrue(self.same(copy))
        self.assertEqual(digest(copy), "ba8c0f90210941f6b9bcd07d465feeca0d185a7241822c27dbf1940719cbd08a")
        self.assertEqual(symmetric_copy(self.ref, SEED), copy)
        self.assertEqual(canonical(copy), canonical(self.ref))
        self.assertEqual(digest(canonical(self.ref)), "5e02eb638fef0a4afc0ad88ea9289ef79b0f392b5d0a95c6bfa4d902ab71b52d")

    def test_a_unit_holding_the_least_i128_is_reduced_exactly_or_refused_as_an_overflow(self):
        """A relu unit's row is made coprime by the gcd of its numerators. Seed 0 draws the row (-2^127, -1), whose gcd
        is 1, so the row stays as it is (a release build once panicked on it); seed 2 draws (-2^127, -2^127), whose gcd
        2^127 no 128-bit number holds, so it is refused as an overflow of the canonical form."""
        least = -(2**127)
        coprime = Network.random([1, 1, 1], 0, [least, -1], [1])
        self.assertEqual(coprime.weights("L1"), [least, -1])
        self.assertEqual(canonical(coprime), coprime)
        with self.assertRaises(fastwsp.Overflow) as caught:
            canonical(Network.random([1, 1, 1], 2, [least, -1], [1]))
        self.assertEqual(caught.exception.operation, "the canonical form")

    def test_each_move_alone_keeps_the_canonical_form(self):
        """A permutation of one layer's units and a positive rescaling of one unit keep a relu network's canonical form,
        and a flip of one tanh unit keeps a tanh network's; a rescaling past 128 bits is refused, never wrapped."""
        c = canonical(self.ref)
        for layer, width in (("L1", 6), ("L2", 3)):
            for unit in range(1, width):
                order = list(range(width))
                order[0], order[unit] = unit, 0
                self.assertEqual(canonical(permute(self.ref, layer, order)), c, (layer, order))
                for factor in (F(1, 3), F(7, 2), F(1, 1000)):
                    self.assertEqual(canonical(rescale(self.ref, layer, unit, factor)), c, (layer, unit, factor))
        with self.assertRaises(fastwsp.Overflow) as caught:
            rescale(self.ref, "L1", 1, 2**127 - 1)
        self.assertEqual(caught.exception.operation, "rational multiplication")
        tanh = Network.random([3, 4, 4, 2], SEED, acts=["tanh", "tanh", "linear"])
        c = canonical(tanh)
        for layer in ("L1", "L2"):
            for unit in range(4):
                self.assertEqual(canonical(flip(tanh, layer, unit)), c, (layer, unit))

    def test_a_permutation_and_a_positive_rescaling_keep_the_function(self):
        self.assertTrue(self.same(permute(self.ref, "L1", [5, 4, 3, 2, 1, 0])))
        scaled = rescale(self.ref, "L1", 0, 2)
        self.assertTrue(self.same(scaled))
        self.assertEqual(scaled.weights("L1")[:3], [2, 0, 0])

    def test_a_move_that_would_change_a_relu_function_is_refused(self):
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "relu is not odd, so negating a relu unit changes the function"):
            flip(self.ref, "L1", 0)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "scaling a relu unit by -1 changes the function"):
            rescale(self.ref, "L1", 0, -1)


class Tables(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.table = from_rule("D5", SEED)
        cls.ref = cls.table.reference

    def test_a_table_lists_every_point_first_input_slowest(self):
        self.assertEqual(tabulate(self.ref, [[0, 1], [2], [5]]), [([0, 2, 5], [1, 10, 0]), ([1, 2, 5], [1, 10, 0])])

    def test_the_majority_floor_is_the_commonest_label_s_share(self):
        self.assertEqual(majority_floor(self.table.points), F(275, 512))
        self.assertEqual(majority_floor([((0,), 1), ((1,), 1), ((2,), 0)]), F(2, 3))

    def test_two_networks_are_the_same_function_only_where_every_output_agrees(self):
        self.assertTrue(same_function(self.ref, self.ref, self.table.domain))
        self.assertFalse(same_function(plant(self.ref, "hot_unit", unit=3), self.ref, self.table.domain))


if __name__ == "__main__":
    unittest.main()
