"""Every refusal crosses into Python as fastwsp's own exception, never as a builtin error.

A number given where a whole number is meant is read as one or refused: a `bool`, a `float` or a number below the
least is `OutsideDomain`, and one too large for its Rust type is `Overflow`. A `float` given for an exact number is
`InexactRefused`.
"""
import unittest

import fastwsp
from fastwsp.ground.net import Address, Network, forward
from fastwsp.ground.num import Rational
from fastwsp.ground.text import length, render


class Refusals(unittest.TestCase):
    def test_a_number_on_the_way_in_is_read_exactly_or_refused(self):
        net = Network.random([1, 1], 0)
        cases = [
            (lambda: Rational(2**130), fastwsp.Overflow),
            (lambda: Rational(1, 2**130), fastwsp.Overflow),
            (lambda: Rational(1.5), fastwsp.OutsideDomain),
            (lambda: Rational(True), fastwsp.OutsideDomain),
            (lambda: Address("L1", -1), fastwsp.OutsideDomain),
            (lambda: Address("L1", 1.0), fastwsp.OutsideDomain),
            (lambda: Address("L1", 0, 2**70), fastwsp.Overflow),
            (lambda: render(net, decimals=-1), fastwsp.OutsideDomain),
            (lambda: length(net, decimals=2**40), fastwsp.Overflow),
            (lambda: Network.random([2, 1], 0.5), fastwsp.OutsideDomain),
            (lambda: forward(net, [0.5]), fastwsp.InexactRefused),
        ]
        for number, (call, refusal) in enumerate(cases):
            with self.subTest(case=number), self.assertRaises(refusal):
                call()
        self.assertEqual((str(Rational(3, 4)), str(Rational(5)), str(Address("L1", 0, 1))), ("3/4", "5", "L1.W[0, 1]"))


if __name__ == "__main__":
    unittest.main()
