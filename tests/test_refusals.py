"""Every refusal crosses into Python as fastwsp's own exception, never as a builtin error.

Each Rust error variant is an exception of the same name that carries the variant's fields as attributes (L13). A
number given where a whole number is meant is read as one or refused: a `bool`, a `float` or a number below the least
is `OutsideDomain`, and one too large for its Rust type is `Overflow`. A `float` given for an exact number is
`InexactRefused`.
"""
import unittest

import fastwsp
from fastwsp._fastwsp import error_names
from fastwsp.ground.net import Address, Network, forward
from fastwsp.ground.num import Rational
from fastwsp.ground.text import length, parse, render
from fastwsp.make.data import from_rule, split
from fastwsp.measure.oracle import Budget, Host


def fields(call):
    """The refusal a call raises: its exception's name and the attributes it carries."""
    try:
        call()
    except fastwsp.Refused as e:
        return type(e).__name__, {k: v for k, v in vars(e).items() if k != "__notes__"}
    raise AssertionError("no refusal")


class Refusals(unittest.TestCase):
    def test_every_variant_crosses_with_its_fields(self):
        net = Network.random([1, 1], 0)
        table = from_rule("D5", 7)
        host = Host(table, split(table, 7, 16), Budget(1), seed=7)
        host.aim.evaluate(table.reference)
        host.report(table.reference)
        got = [
            fields(lambda: parse("arch 1-1 linear\nnan")),
            fields(lambda: host.aim.evaluate(table.reference)),
            fields(lambda: host.report(table.reference)),
            fields(lambda: forward(net, [0.5])),
            fields(lambda: Rational(2**130)),
            fields(lambda: Rational(1, 0)),
        ]
        self.assertEqual([name for name, _ in got], error_names())
        self.assertEqual([attrs for _, attrs in got], [
            {"errors": [(2, "not a statement")]},
            {"budget": 1},
            {},
            {"operation": "a float where an exact number is expected (give an int or a Fraction)"},
            {"operation": "an integer"},
            {"operation": "a rational", "reason": "the denominator is zero"},
        ])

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
