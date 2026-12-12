"""A classifier that may abstain, keeping each ask's lean, and answers that never came."""

import unittest
from fractions import Fraction

import fastwsp
from fastwsp.ground.net import decide
from fastwsp.ground.text import parse
from fastwsp.measure.stat import (
    Reply,
    SelectiveLean,
    SelectiveLeanFold,
    SelectiveLeanPaired,
    reply,
    selective,
    selective_lean,
    selective_lean_paired,
    selective_paired,
)

# The 1-2-1-2 reference network: between 10 and 11 its outputs are [1, 2(x - 10)].
D1 = parse(
    "arch 1-2-1-2 relu relu linear\n"
    "L1.W[:, :] = [1, 1]\nL1.b[:] = [-10, -11]\n"
    "L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\n"
    "L3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]"
)

MIXED = [
    Reply("answer", 0),
    Reply("answer", 1),
    Reply("ask", 2),
    Reply("ask", 0, tie=True),
    Reply("ask"),
    Reply("nothing"),
    Reply("answer", 2),
    Reply("nothing"),
    Reply("ask", 1),
]
KEY = [0, 0, 2, 1, 1, 2, 2, 0, 1]


def refusal(test, call, operation, reason):
    with test.assertRaises(fastwsp.OutsideDomain) as e:
        call()
    test.assertEqual((e.exception.operation, e.exception.reason), (operation, reason))


class Replies(unittest.TestCase):
    def test_a_reply_is_an_answer_an_ask_that_may_lean_or_nothing(self):
        r = Reply("ask", 1, tie=True)
        self.assertEqual((r.form, r.choice, r.tie), ("ask", 1, True))
        self.assertEqual(r, Reply("ask", 1, tie=True))
        self.assertEqual(repr(Reply("answer", 2)), "Reply('answer', 2)")
        self.assertEqual((Reply("nothing").choice, Reply("ask").choice), (None, None))
        refusal(self, lambda: Reply("maybe"), "a reply", 'the form "maybe" is none of answer, ask and nothing')
        refusal(self, lambda: Reply("answer"), "a reply", "an answer names its class")
        refusal(self, lambda: Reply("nothing", 0), "a reply", "nothing names no class")
        refusal(self, lambda: Reply("ask", tie=True), "a reply", "only an ask that leans can lean on a tie")

    def test_a_network_replies_as_the_reject_option_does_and_keeps_its_lean(self):
        for mode in ("exact", "float"):
            self.assertEqual(reply(D1, [Fraction(41, 4)], Fraction(1, 4), mode), Reply("answer", 0))
            self.assertEqual(reply(D1, [Fraction(21, 2)], Fraction(1, 4), mode), Reply("ask", 0, tie=True))
            self.assertEqual(reply(D1, [Fraction(43, 4)], 1, mode), Reply("ask", decide(D1, [Fraction(43, 4)])))
        refusal(self, lambda: reply(D1, [1], Fraction(-1, 2)), "a decision that may abstain",
                "a margin of -1/2; a margin is at least 0")


class Counts(unittest.TestCase):
    def test_replies_are_counted_in_four_cases_with_the_lean_and_its_divisor(self):
        s = selective_lean(MIXED, KEY)
        self.assertIsInstance(s, SelectiveLean)
        self.assertEqual((s.right, s.wrong, s.asked, s.nothing), (2, 1, 4, 2))
        self.assertEqual((s.asked_with_lean, s.asked_without_lean, s.asked_on_tie, s.asked_lean_right), (3, 1, 1, 2))
        self.assertEqual((s.top_right, s.top_of), (4, 6))
        self.assertEqual((s.coverage, s.risk), (Fraction(3, 7), Fraction(1, 3)))
        everything_missing = selective_lean([Reply("nothing")], [0])
        self.assertEqual((everything_missing.coverage, everything_missing.risk), (None, None))

    def test_without_nothing_the_counts_are_the_selective_counts(self):
        kept = [(r, k) for r, k in zip(MIXED, KEY) if r.form != "nothing"]
        answers = [r.choice if r.form == "answer" else None for r, _ in kept]
        g3 = selective(answers, [k for _, k in kept])
        s = selective_lean(MIXED, KEY)
        self.assertEqual((s.right, s.wrong, s.asked, s.coverage, s.risk),
                         (g3.right, g3.wrong, g3.asked, g3.coverage, g3.risk))

    def test_a_fold_gives_the_list_form_however_the_items_are_split(self):
        whole = selective_lean(MIXED, KEY)
        for cut in range(len(MIXED) + 1):
            a, b = SelectiveLeanFold(), SelectiveLeanFold()
            for r, k in zip(MIXED[:cut], KEY[:cut]):
                a.add(r, k)
            for r, k in zip(MIXED[cut:], KEY[cut:]):
                b.add(r, k)
            a.merge(b)
            self.assertEqual(a.items, len(MIXED))
            got = a.result()
            self.assertEqual((got.right, got.asked, got.nothing, got.top_right, got.top_of, got.coverage),
                             (whole.right, whole.asked, whole.nothing, whole.top_right, whole.top_of, whole.coverage))
        refusal(self, lambda: SelectiveLeanFold().result(), "a lean count", "there are no items")

    def test_the_counts_refuse_what_does_not_match(self):
        refusal(self, lambda: selective_lean([], []), "a lean count", "there are no items")
        refusal(self, lambda: selective_lean([Reply("answer", 0)], [0, 1]), "a lean count",
                "1 reply for 2 keys; each item has one of each")


class Pairs(unittest.TestCase):
    A = [Reply("answer", 0), Reply("ask", 0), Reply("answer", 1), Reply("nothing"), Reply("answer", 0), Reply("answer", 0)]
    B = [Reply("ask"), Reply("answer", 1), Reply("answer", 1), Reply("answer", 1), Reply("nothing"), Reply("nothing")]
    KEY = [0, 0, 1, 1, 1, 0]

    def test_nothing_is_never_right_and_what_it_touches_is_counted(self):
        p = selective_lean_paired(self.A, self.B, self.KEY, "right-asked-wrong")
        self.assertIsInstance(p, SelectiveLeanPaired)
        self.assertEqual((p.wins, p.losses, p.items), (3, 1, 6))
        self.assertEqual((p.wins_with_nothing, p.losses_with_nothing, p.items_with_nothing), (1, 1, 3))
        q = selective_lean_paired(self.A, self.B, self.KEY, "right-or-not")
        self.assertEqual((q.wins, q.losses), (2, 1))

    def test_without_nothing_the_graded_pair_is_the_selective_pair(self):
        a, b, key = [0, None, 1, None, 0], [None, 1, 1, None, 1], [0, 0, 1, 1, 1]
        lean = [Reply("answer", x) if x is not None else Reply("ask", 1) for x in a]
        other = [Reply("answer", x) if x is not None else Reply("ask") for x in b]
        p = selective_lean_paired(lean, other, key, "right-asked-wrong")
        self.assertEqual((p.wins, p.losses), selective_paired(a, b, key))

    def test_an_order_must_be_declared_by_name(self):
        refusal(self, lambda: selective_lean_paired(self.A, self.B, self.KEY, "best"), "a pair order",
                '"best" is no pair order; the orders are right-asked-wrong and right-or-not')


if __name__ == "__main__":
    unittest.main()
