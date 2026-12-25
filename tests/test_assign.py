"""fastwsp.ground.assign: a largest pairing of a two-sided relation proved by a cover of its size, and a cheapest
one-to-one assignment proved by its prices (ASSIGN-MATCHING, ASSIGN-COST), held against the worked numbers of its
design, every refusal and its variant, the ends of every stated size, the laws on small inputs tried in full, and
forged answers, each refused, beside true ones that pass."""

import hashlib
import itertools
import unittest

from fastwsp import Overflow, OutsideDomain
from fastwsp.ground.assign import (Assignment, Matching, cheapest, cheapest_bytes, cheapest_digest, cheapest_read,
                                   matching, verify_cheapest, verify_matching)

X = 1 << 100
MAX_NODES = MAX_PAIRS = 1 << 20
MAX_SIDE = 1 << 10
MAX_PRICE = 1 << 112


def rel(text):
    return [tuple(int(v) for v in p.strip("()").split(",")) for p in text.split()]


def table(text):
    cell = {"x": None, "X": X, "-X": -X}
    rows = [[cell[c] if c in cell else int(c) for c in row.split()] for row in text.split("/")]
    return len(rows), [c for row in rows for c in row]


PAIRINGS = [  # left, right, pairs, size, cover_left, cover_right, bytes and digest where the design gives them
    (3, 3, "(0,0) (0,1) (1,0) (2,0)", 2, (0,), (0,), None),
    (0, 0, "", 0, (), (), (58, "0e7c8693d6127af5975a7aeaea21b573686fcab8bc797c6808aa5524ecf47210")),
    (2, 2, "", 0, (), (), (58, "85c7c736d36bb434beaaa31b0b297b94e08d70f05cb11627aa357cfc6659bf69")),
    (1, 1, "(0,0)", 1, (0,), (), (82, "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4")),
    (3, 3, "(0,0) (0,1) (0,2) (1,0) (1,1) (1,2) (2,0) (2,1) (2,2)", 3, (0, 1, 2), (), None),
    (3, 2, "(0,0) (1,0) (1,1) (2,1)", 2, (), (0, 1), None),
    (1, 1, "(0,0) (0,0)", 1, (0,), (), (82, "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4")),
    (2, 3, "(0,2) (1,2)", 1, (), (2,), None),
    (4, 4, "(0,0) (1,0) (1,1) (2,1) (2,2) (3,2) (3,3)", 4, (0, 1, 2, 3), (),
     (154, "484f2b56e2ccfa1d2bae81edffea2c592f577d38c3b9d872fccba308744cd762")),
    (3, 3, "(0,0) (1,1) (2,2)", 3, (0, 1, 2), (), (130, "7f1d62c6b8dcdab80d922d69bbc9a1e99fdfa34e003630c6d47dc0c8f51f2d78")),
    (4, 4, "(0,1) (1,0) (1,1) (2,1) (2,3) (3,2) (3,3)", 4, (0, 1, 2, 3), (),
     (154, "a49a044a6cd7153ee97fd51c0b02a4b2f0f5cb4f69f947c5b79523e4d93e6dd4")),
    (2, 1, "(0,0) (1,0)", 1, (), (0,), None),
    (1, 2, "(0,0) (0,1)", 1, (0,), (), None),
    (4, 4, "(0,0) (0,1) (1,1) (1,2) (2,2) (2,3) (3,0)", 4, (0, 1, 2, 3), (),
     (154, "bc3f9f97bcdea1ea96453474bb50057ff3b89509c7c1e23640eb786ec7c151e4")),
]

COSTS = [  # table, columns, total, row prices, column prices, ("order" or "second", list), bytes, digest
    ("4 1 3 / 2 0 5 / 3 2 2", (1, 0, 2), 5, (0, -1, 0), (3, 1, 2), ("order", (0, 1, 2)), 187,
     "508a4b61e93ce68a597638aea26eb69abef946be10c407d4c6c44ff2e153a3ce"),
    ("1 2 / 2 3", (0, 1), 4, (-1, 0), (2, 3), ("second", (1, 0)), 139,
     "65acf6eb83e3d4e751bd736d36c51e6ffcde23ea267b6b1e6a36791af4ef5db8"),
    ("7", (0,), 7, (0,), (7,), ("order", (0,)), 91, "e2f35541fa04650a92c11ab3f5269d402745dee04efe75558a65ba61823eafc0"),
    ("x 1 / 2 x", (1, 0), 3, (0, 0), (2, 1), ("order", (0, 1)), 139,
     "2d98ea6853bad42bdf02fa148c96dfbd902242edb8c9bf73eda56bb907b4dde0"),
    ("X -X / -X X", (1, 0), -2 * X, (0, 0), (-X, -X), ("order", (0, 1)), 139,
     "9ffad1125b8f0df3643a59e1b2040313616057d00266ac0d832e651948ea061b"),
    ("9 2 7 8 / 6 4 3 7 / 5 8 1 8 / 7 6 9 4", (1, 0, 2, 3), 13, (0, 0, -1, 0), (6, 2, 2, 4), ("order", (0, 1, 2, 3)),
     235, "144fb3e5b1c024a15a280d154091e366165e641e88f02dab44f5f99b638dc4be"),
    ("0 0 0 / 0 0 0 / 0 0 0", (0, 1, 2), 0, (0, 0, 0), (0, 0, 0), ("second", (0, 2, 1)), 187,
     "7879f5d2bee8398e109d4b720284f05f104e372cf856474611433303b2466373"),
    ("-5 -3 / -4 -1", (1, 0), -7, (-1, 0), (-4, -2), ("order", (1, 0)), 139,
     "18ed2fe565dd56cb7083bbe12b8f766562d589fabf13e0c546ca5460d3b6d0bc"),
    ("1 x x / x 1 5 / x 2 x", (0, 2, 1), 8, (0, -1, 0), (1, 2, 6), ("order", (0, 2, 1)), 187,
     "1345e69d4b384a17576fb213ca14e917efa8ad56edce1f0ba000352b9e672e97"),
    ("X X X / X X -X / X -X -X", (0, 2, 1), -X, (0, 0, 0), (X, -X, -X), ("order", (0, 1, 2)), 187,
     "ee8501ea9b8a1154526289fe33fb173c6e22bc1056917b635b017fcba0040651"),
    ("0 0 x / x 0 0 / 0 x 0", (0, 1, 2), 0, (0, 0, 0), (0, 0, 0), ("second", (1, 2, 0)), 187,
     "819bfff82f223fa8d81ec6a048c36eae2da1f7a04d55177746be6c5719558c67"),
    ("-X", (0,), -X, (0,), (-X,), ("order", (0,)), 91, "cede273d6753afc6481bf427d677eb694c2e2a91590dd87c11ee4a5a6f13844b"),
    ("10 19 8 / 10 18 7 / 13 16 9", (0, 2, 1), 33, (0, 0, 0), (10, 16, 7), ("order", (0, 1, 2)), 187,
     "1b6213b8d27d27ae1ac479275586e794211aad169d2df9aaa5e73f2c4be5ab08"),
    ("0 0 / 1 1", (0, 1), 1, (-1, 0), (1, 1), ("second", (1, 0)), 139,
     "9c3f241473f8f17db285e548504afca64964b2b00e3e4811ef062e73a410ad95"),
]


def by_trial(n, costs):
    """Every assignment of a small table tried: the least total and the cheapest, in order."""
    best, cheapest_ones = None, []
    for p in itertools.permutations(range(n)):
        cells = [costs[i * n + j] for i, j in enumerate(p)]
        if None in cells:
            continue
        t = sum(cells)
        if best is None or t < best:
            best, cheapest_ones = t, [p]
        elif t == best:
            cheapest_ones.append(p)
    return best, cheapest_ones


class Pairing(unittest.TestCase):
    def test_the_worked_examples_hold_to_the_byte(self):
        for left, right, text, size, cl, cr, form in PAIRINGS:
            with self.subTest(text=text):
                pairs = rel(text)
                m = matching(left, right, pairs)
                self.assertIsInstance(m, Matching)
                self.assertEqual((m.left, m.right, m.size, m.cover_left, m.cover_right), (left, right, size, cl, cr))
                self.assertIsInstance(m.pairs, tuple)
                self.assertEqual(verify_matching(left, right, pairs, m), [])
                self.assertEqual(Matching.read(m.bytes()), m)
                self.assertEqual(m.digest(), hashlib.sha256(m.bytes()).hexdigest())
                if form:
                    self.assertEqual((len(m.bytes()), m.digest()), form)
        self.assertEqual(matching(4, 4, rel("(0,0) (0,1) (1,1) (1,2) (2,2) (2,3) (3,0)")).pairs,
                         ((0, 1), (1, 2), (2, 3), (3, 0)))
        one = Matching(1, 1, [(0, 0)], [0], [])
        self.assertEqual(one.bytes().hex(), "61737369676e2d6d61746368696e6720310a" + "".join(
            ["0100000000000000"] * 3 + ["0000000000000000"] * 2 + ["0100000000000000"] + ["0000000000000000"] * 2))

    def test_the_refusals_come_in_order_each_with_its_variant(self):
        with self.assertRaises(OutsideDomain):
            matching(MAX_NODES + 1, 0, [])
        with self.assertRaises(OutsideDomain):
            matching(0, MAX_NODES + 1, [])
        with self.assertRaises(OutsideDomain) as e:
            matching(1, 1, [(0, 0)] * (MAX_PAIRS + 1))
        self.assertIn("MAX_PAIRS", str(e.exception))
        with self.assertRaises(OutsideDomain) as e:
            matching(MAX_NODES + 1, 1, [(0, 0)] * (MAX_PAIRS + 1))
        self.assertIn("MAX_NODES", str(e.exception))
        for pairs in ([(0, 1)], [((1 << 32) - 1, 0)]):
            with self.assertRaises(OutsideDomain):
                matching(1, 1, pairs)
        with self.assertRaises(OutsideDomain):
            matching(0, 3, [(0, 0)])
        for bad in (MAX_NODES + 1,):
            with self.assertRaises(OutsideDomain):
                verify_matching(bad, 0, [], matching(0, 0, []))
        with self.assertRaises(OutsideDomain):
            verify_matching(1, 1, [(0, 1)], matching(1, 1, []))

    def test_a_side_or_a_node_is_read_as_a_count(self):
        for side, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (-1, OutsideDomain), (2**64, Overflow),
                              (2**64 - 1, OutsideDomain)):
            with self.subTest(side=side):
                with self.assertRaises(variant):
                    matching(side, 0, [])
                with self.assertRaises(variant):
                    cheapest(side, [])
        for node, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (-1, OutsideDomain), (2**64, Overflow),
                              (2**64 - 1, Overflow), (2**32, Overflow)):
            with self.subTest(node=node):
                with self.assertRaises(variant):
                    matching(1, 1, [(node, 0)])
                with self.assertRaises(variant):
                    Matching(1, 1, [], [node], [])

    def test_the_ends(self):
        for left, right in ((MAX_NODES, 0), (0, MAX_NODES)):
            m = matching(left, right, [])
            self.assertEqual((m.size, m.cover_left, m.cover_right), (0, (), ()))
        everything = [(0, 0)] * MAX_PAIRS
        m = matching(1, 1, everything)
        self.assertEqual((m.pairs, m.cover_left), (((0, 0),), (0,)))
        self.assertEqual(verify_matching(1, 1, everything, m), [])
        m = matching(0, 0, [])
        self.assertEqual((m.size, len(m.bytes())), (0, 58))
        n = 1 << 12
        chain = [p for i in range(n - 1) for p in ((i, i), (i, i + 1))] + [(n - 1, 0)]
        m = matching(n, n, chain)
        self.assertEqual((m.size, len(m.cover_left), m.cover_right), (n, n, ()))
        self.assertEqual(m.pairs, tuple((i, i + 1) for i in range(n - 1)) + ((n - 1, 0),))

    def test_the_laws_on_every_small_relation(self):
        for left, right in itertools.product(range(4), repeat=2):
            cells = list(itertools.product(range(left), range(right)))
            for mask in range(1 << len(cells)):
                pairs = [c for k, c in enumerate(cells) if mask >> k & 1]
                m = matching(left, right, pairs)
                self.assertEqual(verify_matching(left, right, pairs, m), [])
                self.assertEqual(matching(left, right, pairs[::-1] + pairs), m)  # M5
                self.assertEqual(matching(right, left, [(b, a) for a, b in pairs]).size, m.size)  # M7
                for extra in cells[:2]:
                    self.assertIn(matching(left, right, pairs + [extra]).size, (m.size, m.size + 1))

    def test_each_forgery_is_refused_and_each_true_answer_passes(self):
        pairs = rel("(0,0) (0,1) (1,0) (2,0)")
        for forged in (Matching(3, 3, [(0, 2), (1, 0)], [0], [0]), Matching(3, 3, [(1, 0), (2, 0)], [0], [0]),
                       Matching(3, 3, [(0, 1), (1, 0)], [], [0]), Matching(3, 3, [(0, 1), (1, 0)], [0, 1], [0]),
                       Matching(3, 3, [(0, 1)], [0], [0])):
            self.assertNotEqual(verify_matching(3, 3, pairs, forged), [])
        self.assertEqual(len(verify_matching(3, 3, pairs, Matching(3, 4, [], [], []))), 1)
        self.assertEqual(verify_matching(3, 3, pairs, Matching(3, 3, [(0, 1), (2, 0)], [0], [0])), [])

    def test_the_structure_is_refused_and_the_bytes_read_back(self):
        for args in ((MAX_NODES + 1, 0, [], [], []), (2, 2, [(1, 0), (0, 1)], [], []), (2, 2, [(0, 2)], [], []),
                     (2, 2, [], [0, 0], []), (2, 2, [], [], [2])):
            with self.assertRaises(OutsideDomain):
                Matching(*args)
        m = matching(3, 2, rel("(0,0) (1,0) (1,1) (2,1)"))
        b = m.bytes()
        for wrong in (b"", b[:18], b[:-1], b + b"\x00", b[:34] + (2**64 - 1).to_bytes(8, "little") + b[42:]):
            with self.assertRaises(OutsideDomain):
                Matching.read(wrong)
        self.assertIn("Matching(", repr(m))


class Cost(unittest.TestCase):
    def test_the_worked_examples_hold_to_the_byte(self):
        for text, columns, total, rows, cols, (kind, listed), size, digest in COSTS:
            with self.subTest(text=text):
                n, costs = table(text)
                answer = cheapest(n, costs)
                self.assertEqual(answer[0], "found")
                a = answer[1]
                self.assertIsInstance(a, Assignment)
                self.assertEqual((a.side, a.columns, a.total, a.row_prices, a.column_prices),
                                 (n, columns, total, rows, cols))
                self.assertEqual((a.only, a.order if kind == "order" else a.second), (kind == "order", listed))
                self.assertIsNone(a.second if kind == "order" else a.order)
                self.assertEqual((len(cheapest_bytes(answer)), cheapest_digest(answer)), (size, digest))
                self.assertEqual((a.bytes(), a.digest()), (cheapest_bytes(answer), digest))
                self.assertEqual(cheapest_read(cheapest_bytes(answer)), answer)
                self.assertEqual(Assignment.read(a.bytes()), a)
                self.assertEqual(verify_cheapest(n, costs, answer), [])
        empty = cheapest(0, [])
        self.assertEqual((empty[1].side, empty[1].total, empty[1].order, len(cheapest_bytes(empty))), (0, 0, (), 43))
        self.assertEqual(cheapest_digest(empty), "43f4ffca10de06b6ab2aac77d6e7f43b8bc463ce8c11a3f70970becc0c909a20")
        c4 = cheapest(1, [7])
        self.assertEqual(cheapest_bytes(c4).hex(), "61737369676e2d636865617065737420310a" + "0100000000000000"
                         + "0000000000000000" + "07" + "00" * 15 + "00" * 16 + "07" + "00" * 15 + "01" + "00" * 8)

    def test_a_shortfall_is_a_largest_pairing_of_the_allowed_cells(self):
        c5 = cheapest(1, [None])
        self.assertEqual(c5[0], "short")
        self.assertEqual((c5[1].size, c5[1].cover_left, c5[1].cover_right), (0, (), ()))
        self.assertEqual((len(cheapest_bytes(c5)), cheapest_digest(c5)),
                         (73, "d1ee18e78bf44f98e4d97637bf02767d6e943ddac3784adced958167cb0eeaa3"))
        self.assertEqual(cheapest_read(cheapest_bytes(c5)), c5)
        for text, size, cl, cr in (("1 x / 2 x", 1, (), (0,)), ("5 x x / x x 6 / x x 7", 2, (0,), (2,))):
            n, costs = table(text)
            kind, m = cheapest(n, costs)
            self.assertEqual((kind, m.size, m.cover_left, m.cover_right), ("short", size, cl, cr))
            self.assertEqual(m, matching(n, n, [(k // n, k % n) for k, c in enumerate(costs) if c is not None]))
            self.assertEqual(verify_cheapest(n, costs, (kind, m)), [])

    def test_the_refusals_come_in_order_each_with_its_variant(self):
        with self.assertRaises(OutsideDomain):
            cheapest(MAX_SIDE + 1, [])
        with self.assertRaises(OutsideDomain):
            cheapest(2, [0, 0, 0])
        with self.assertRaises(OutsideDomain):
            cheapest(0, [0])
        with self.assertRaises(OutsideDomain):
            cheapest(2, [2**127 - 1] * 3)  # refusal 6 before refusal 7
        for cost, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (2**127, Overflow), (-2**127 - 1, Overflow),
                              (2**127 - 1, Overflow), (-2**127, Overflow), (X + 1, Overflow), (-X - 1, Overflow)):
            with self.subTest(cost=cost):
                with self.assertRaises(variant):
                    cheapest(1, [cost])
                with self.assertRaises(variant):
                    verify_cheapest(1, [cost], cheapest(1, [0]))
        for cost in (-1, X, -X):
            self.assertEqual(cheapest(1, [cost])[1].total, cost)
        with self.assertRaises(OutsideDomain):
            verify_cheapest(MAX_SIDE + 1, [], cheapest(0, []))

    def test_the_ends_of_a_table(self):
        n = MAX_SIDE
        costs = [0 if k // n == k % n else None for k in range(n * n)]
        kind, a = cheapest(n, costs)
        self.assertEqual((kind, a.columns, a.total, a.order), ("found", tuple(range(n)), 0, tuple(range(n))))
        self.assertEqual(set(a.row_prices + a.column_prices), {0})
        self.assertEqual(verify_cheapest(n, costs, (kind, a)), [])
        a = Assignment([0], 2**127 - 1, [MAX_PRICE], [-MAX_PRICE], order=[0])
        self.assertEqual((a.total, a.row_prices, a.column_prices), (2**127 - 1, (MAX_PRICE,), (-MAX_PRICE,)))
        self.assertEqual(Assignment([0], -2**127, [0], [0], second=[0]).total, -2**127)
        for price in (MAX_PRICE + 1, -MAX_PRICE - 1, 2**127 - 1, -2**127):
            with self.assertRaises(OutsideDomain):
                Assignment([0], 0, [price], [0], order=[0])
        for wrong in (dict(), dict(order=[0], second=[0]), dict(order=None, second=None)):
            with self.assertRaises(OutsideDomain):
                Assignment([0], 0, [0], [0], **wrong)
        for args in (([2], 0, [0], [0]), ([0], 0, [0, 0], [0]), ([0] * (MAX_SIDE + 1), 0, [0] * (MAX_SIDE + 1),
                                                                 [0] * (MAX_SIDE + 1))):
            with self.assertRaises(OutsideDomain):
                Assignment(*args, order=list(range(len(args[0]))))
        with self.assertRaises(Overflow):
            Assignment([0], 2**127, [0], [0], order=[0])

    def test_the_laws_on_every_small_table(self):
        for n in range(3):
            for cells in itertools.product((0, 1, 2, None), repeat=n * n):
                costs = list(cells)
                answer = cheapest(n, costs)
                self.assertEqual(verify_cheapest(n, costs, answer), [])
                best, ones = by_trial(n, costs)
                if best is None:
                    self.assertEqual(answer[0], "short")
                    continue
                a = answer[1]
                self.assertEqual((a.total, a.columns, a.only), (best, ones[0], len(ones) == 1))
                if not a.only:
                    self.assertEqual(a.second, ones[1])
                self.assertTrue(all(p <= 0 for p in a.row_prices))
                if n:  # C7: a column raised by one
                    raised = [c + 1 if c is not None and k % n == 0 else c for k, c in enumerate(costs)]
                    b = cheapest(n, raised)[1]
                    self.assertEqual((b.total, b.columns, b.row_prices, b.only, b.second),
                                     (a.total + 1, a.columns, a.row_prices, a.only, a.second))
                    t = [costs[(k % n) * n + k // n] for k in range(n * n)]  # C8: transposed
                    self.assertEqual((cheapest(n, t)[1].total, cheapest(n, t)[1].only), (a.total, a.only))

    def test_each_forgery_is_refused_and_each_true_answer_passes(self):
        costs = [1, 2, 2, 3]

        def check(*args, **only):
            return verify_cheapest(2, costs, ("found", Assignment(*args, **only)))

        self.assertEqual(check([0, 1], 4, [-1, 0], [2, 3], second=[1, 0]), [])
        self.assertEqual(check([0, 1], 4, [0, 1], [1, 2], second=[1, 0]), [])  # the prices shifted
        self.assertEqual(check([1, 0], 4, [-1, 0], [2, 3], second=[0, 1]), [])  # another cheapest
        for args, only in ((([0, 0], 4, [-1, 0], [2, 3]), dict(second=[1, 0])),
                           (([0, 1], 4, [0, 0], [2, 3]), dict(second=[1, 0])),
                           (([0, 1], 4, [-2, 0], [2, 3]), dict(second=[1, 0])),
                           (([0, 1], 5, [-1, 0], [2, 3]), dict(second=[1, 0])),
                           (([0, 1], 2**127 - 1, [-1, 0], [2, 3]), dict(second=[1, 0])),
                           (([0, 1], -2**127, [-1, 0], [2, 3]), dict(second=[1, 0])),
                           (([0, 1], 4, [-1, 0], [2, 3]), dict(order=[0, 1])),
                           (([0, 1], 4, [-1, 0], [2, 3]), dict(order=[0, 0])),
                           (([0, 1], 4, [-1, 0], [2, 3]), dict(second=[0, 1])),
                           (([0, 1], 4, [-1, 0], [2, 3]), dict(second=[0, 0]))):
            self.assertNotEqual(check(*args, **only), [], (args, only))
        short = [1, None, 2, None]
        self.assertEqual(verify_cheapest(2, short, ("short", Matching(2, 2, [(1, 0)], [], [0]))), [])
        for m in (Matching(2, 2, [(0, 0), (1, 0)], [], [0]), Matching(2, 2, [(0, 1)], [], [0]),
                  Matching(2, 2, [(0, 0)], [], []), Matching(2, 3, [(0, 0)], [], [0]), Matching(2, 2, [], [], [0]),
                  Matching(2, 2, [(0, 0)], [0, 1], [])):
            self.assertNotEqual(verify_cheapest(2, short, ("short", m)), [], m)
        self.assertNotEqual(verify_cheapest(2, costs, ("short", Matching(2, 2, [(0, 0)], [0], []))), [])

    def test_an_answer_that_does_not_read(self):
        a = cheapest(1, [7])[1]
        m = matching(1, 1, [(0, 0)])
        for wrong in (("other", None), ("found", m), ("short", a), "found", ("found",), 7):
            with self.subTest(wrong=wrong):
                reasons = verify_cheapest(1, [7], wrong)
                self.assertEqual(len(reasons), 1)
                self.assertTrue(reasons[0].startswith("the answer does not read"))
                with self.assertRaises(OutsideDomain):
                    cheapest_bytes(wrong)
                with self.assertRaises(OutsideDomain):
                    cheapest_digest(wrong)

    def test_the_bytes_are_refused_unless_whole(self):
        answer = cheapest(*table("1 2 / 2 3"))
        b = cheapest_bytes(answer)
        for wrong in (b"", b[:18], b[:-1], b + b"\x00", b[:18] + (2**64 - 1).to_bytes(8, "little") + b[26:],
                      b"assign-short 1\n"):
            with self.assertRaises(OutsideDomain):
                cheapest_read(wrong)
        with self.assertRaises(OutsideDomain):
            Assignment.read(b"")
        self.assertIn("Assignment(", repr(answer[1]))


if __name__ == "__main__":
    unittest.main()
