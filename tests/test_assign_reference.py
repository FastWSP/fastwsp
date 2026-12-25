"""The assign module against a plain reference written apart (`tests/reference/assign.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small input, with the reference's answer
beside the package's: the size of a largest pairing and the cover the design fixes, the least cheapest assignment,
its prices and its order or second, and the bytes wherever the design fixes them. Forged answers, each refused by
the checker with a reason, beside true ones that it accepts. And values read from forged bytes: none may fail in
any way but a typed refusal.
"""
import importlib.util
import itertools
import random
import unittest
from pathlib import Path

from fastwsp import OutsideDomain, Overflow, Refused
from fastwsp.ground.assign import (
    Assignment,
    Matching,
    cheapest,
    cheapest_bytes,
    cheapest_digest,
    cheapest_read,
    matching,
    verify_cheapest,
    verify_matching,
)

_spec = importlib.util.spec_from_file_location("assign_reference", Path(__file__).parent / "reference" / "assign.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

I128_MAX = 2**127 - 1
I128_MIN = -(2**127)
U64 = 2**64 - 1
X = 2**100


def relations(left, right):
    cells = [(a, b) for a in range(left) for b in range(right)]
    for mask in range(1 << len(cells)):
        yield [cells[k] for k in range(len(cells)) if mask >> k & 1]


def fields(m):
    return (m.left, m.right, list(m.pairs), list(m.cover_left), list(m.cover_right))


def found_fields(a):
    return ("found", list(a.columns), a.total, list(a.row_prices), list(a.column_prices), a.order, a.second)


def short_fields(m):
    return ("short", m.left, m.right, list(m.pairs), list(m.cover_left), list(m.cover_right))


def as_ref(answer):
    word, value = answer
    return found_fields(value) if word == "found" else short_fields(value)


def tables(side, cells):
    for t in itertools.product(cells, repeat=side * side):
        yield list(t)


def subsets(items):
    for k in range(len(items) + 1):
        yield from itertools.combinations(items, k)


class Refusals:
    def refused(self, variant, operation, call, *args):
        with self.assertRaises(variant) as caught:
            call(*args)
        self.assertEqual(type(caught.exception), variant, args[:2])
        if operation is not None:
            self.assertEqual(caught.exception.operation, operation)
        return caught.exception


class PairingsAgainstTheReference(unittest.TestCase, Refusals):
    def check(self, left, right, pairs, every=None):
        m = matching(left, right, pairs)
        every = every if every is not None else ref.largest(left, right, pairs)
        cover = ref.fixed_cover(left, right, pairs)
        least = ref.smallest_covers(left, right, pairs)
        # No pairing is larger than the least cover (the equality is held here, not assumed).
        self.assertEqual(len(every[0]), len(least[0][0]) + len(least[0][1]), (left, right, pairs))
        self.assertEqual((m.left, m.right), (left, right))
        self.assertEqual(m.size, len(every[0]), (left, right, pairs))
        self.assertEqual((list(m.cover_left), list(m.cover_right)), tuple(cover), (left, right, pairs))
        self.assertIn(tuple(tuple(p) for p in m.pairs), every)
        expected = ref.matching_bytes(*fields(m))
        self.assertEqual(m.bytes(), expected)
        self.assertEqual(m.digest(), ref.digest(expected))
        if len(every) == 1:
            self.assertEqual(m.bytes(), ref.matching_bytes(left, right, list(every[0]), *cover))
        self.assertEqual(verify_matching(left, right, pairs, m), [])
        self.assertEqual(ref.verify_matching(left, right, pairs, fields(m)), [])
        return m

    def test_every_relation_of_up_to_four_by_four(self):
        count = pairings = one = 0
        for left in range(5):
            for right in range(5):
                for pairs in relations(left, right):
                    every = ref.largest(left, right, pairs)
                    m = self.check(left, right, pairs, every)
                    count += 1
                    pairings += len(every)
                    one += len(every) == 1
                    # The relation as a set: the order of the pairs and a repeated pair change nothing.
                    again = list(reversed(pairs)) + pairs[:1]
                    self.assertEqual(matching(left, right, again).bytes(), m.bytes(), pairs)
        self.assertEqual((count, pairings, one), (74963, 259537, 17507))

    def test_every_value_against_every_relation_of_two_by_two_and_two_by_three(self):
        # Every pairing value the constructor takes on these sides, against every relation: the checker passes
        # exactly those whose pairs are of the relation, on distinct right nodes, with a cover of their size.
        for left, right in ((2, 2), (2, 3), (3, 2)):
            values = []
            for partners in itertools.product([None] + list(range(right)), repeat=left):
                ps = [(a, b) for a, b in enumerate(partners) if b is not None]
                for cl in subsets(range(left)):
                    for cr in subsets(range(right)):
                        values.append(Matching(left, right, ps, list(cl), list(cr)))
            for pairs in relations(left, right):
                for v in values:
                    got = verify_matching(left, right, pairs, v)
                    want = ref.verify_matching(left, right, pairs, fields(v))
                    self.assertEqual(got == [], want == [], (left, right, pairs, fields(v), got))
                    self.assertTrue(all(isinstance(r, str) and r for r in got))

    def forgeries(self, left, right, pairs, m):
        f = fields(m)
        ps, cl, cr = f[2], f[3], f[4]
        out = []
        relation = set(pairs)
        for a in range(left):  # a pair not of the input, in place of the pair of its left node or added
            for b in range(right):
                if (a, b) not in relation:
                    out.append((left, right, sorted([p for p in ps if p[0] != a] + [(a, b)]), cl, cr))
        for k in range(len(ps)):  # two pairs on one right node
            for a in range(left):
                if all(p[0] != a for p in ps):
                    new = sorted(ps + [(a, ps[k][1])])
                    out.append((left, right, new, cl, cr))
        for k in range(len(cl)):  # a node taken out of the cover
            out.append((left, right, ps, cl[:k] + cl[k + 1 :], cr))
        for k in range(len(cr)):
            out.append((left, right, ps, cl, cr[:k] + cr[k + 1 :]))
        for a in range(left):  # a node added
            if a not in cl:
                out.append((left, right, ps, sorted(cl + [a]), cr))
        for b in range(right):
            if b not in cr:
                out.append((left, right, ps, cl, sorted(cr + [b])))
        for k in range(len(ps)):  # a pair taken out
            out.append((left, right, ps[:k] + ps[k + 1 :], cl, cr))
        if left < ref.MAX_NODES:  # a side changed
            out.append((left + 1, right, ps, cl, cr))
            out.append((left, right + 1, ps, cl, cr))
        if left > 0 and all(a < left - 1 for a, _ in ps) and all(a < left - 1 for a in cl):
            out.append((left - 1, right, ps, cl, cr))
        return out

    def test_forged_pairings_are_refused_and_true_ones_pass(self):
        forged = passed = 0
        for left in range(4):
            for right in range(4):
                for pairs in relations(left, right):
                    m = matching(left, right, pairs)
                    for value in self.forgeries(left, right, pairs, m):
                        v = Matching(*value)
                        want = ref.verify_matching(left, right, pairs, value)
                        got = verify_matching(left, right, pairs, v)
                        self.assertEqual(got == [], want == [], (pairs, value, got))
                        forged += want != []
                    # Controls: every other largest pairing with the same cover, and every other smallest cover
                    # with the same pairing.
                    for other in ref.largest(left, right, pairs):
                        v = Matching(left, right, list(other), list(m.cover_left), list(m.cover_right))
                        self.assertEqual(verify_matching(left, right, pairs, v), [])
                        passed += 1
                    for cl, cr in ref.smallest_covers(left, right, pairs):
                        v = Matching(left, right, list(m.pairs), list(cl), list(cr))
                        self.assertEqual(verify_matching(left, right, pairs, v), [])
                        passed += 1
        self.assertGreater(forged, 10000)
        self.assertGreater(passed, 1000)

    def test_the_answer_of_one_relation_given_for_another(self):
        rng = random.Random(41)
        for _ in range(3000):
            left, right = rng.randint(1, 5), rng.randint(1, 5)
            p = [(a, b) for a in range(left) for b in range(right) if rng.random() < 0.4]
            q = [(a, b) for a in range(left) for b in range(right) if rng.random() < 0.4]
            m = matching(left, right, p)
            got = verify_matching(left, right, q, m)
            want = ref.verify_matching(left, right, q, fields(m))
            self.assertEqual(got == [], want == [], (p, q))

    def test_the_worked_vectors(self):
        self.assertEqual(matching(0, 0, []).digest(), "0e7c8693d6127af5975a7aeaea21b573686fcab8bc797c6808aa5524ecf47210")
        self.assertEqual(matching(2, 2, []).digest(), "85c7c736d36bb434beaaa31b0b297b94e08d70f05cb11627aa357cfc6659bf69")
        m = matching(1, 1, [(0, 0)])
        self.assertEqual(m.digest(), "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4")
        self.assertEqual(len(m.bytes()), 82)
        chain = [(0, 0), (0, 1), (1, 1), (1, 2), (2, 2), (2, 3), (3, 0)]
        m = matching(4, 4, chain)
        self.assertEqual(list(m.pairs), [(0, 1), (1, 2), (2, 3), (3, 0)])
        self.assertEqual(m.digest(), "bc3f9f97bcdea1ea96453474bb50057ff3b89509c7c1e23640eb786ec7c151e4")

    def test_a_path_through_every_node_at_half_the_cap(self):
        n = 1 << 19
        pairs = [(i, i) for i in range(n - 1)] + [(i, i + 1) for i in range(n - 1)] + [(n - 1, 0)]
        pairs.sort()
        m = matching(n, n, pairs)
        self.assertEqual(m.size, n)
        self.assertEqual(len(m.cover_left), n)
        self.assertEqual(list(m.cover_right), [])
        self.assertEqual(m.pairs[0], (0, 1))
        self.assertEqual(m.pairs[-1], (n - 1, 0))
        self.assertEqual(verify_matching(n, n, pairs, m), [])

    def test_the_sizes_at_the_caps_and_one_past(self):
        N, P = ref.MAX_NODES, ref.MAX_PAIRS
        for left, right in ((N, 0), (0, N)):
            m = matching(left, right, [])
            self.assertEqual((m.size, list(m.cover_left), list(m.cover_right)), (0, [], []))
            self.assertEqual(verify_matching(left, right, [], m), [])
        one = matching(1, 1, [(0, 0)] * P)
        self.assertEqual((one.size, list(one.cover_left)), (1, [0]))
        self.assertEqual(verify_matching(1, 1, [(0, 0)] * P, one), [])
        side = self.refused(OutsideDomain, ref.PAIRING, matching, N + 1, 0, []).reason
        self.refused(OutsideDomain, ref.PAIRING, matching, 0, N + 1, [])
        self.refused(OutsideDomain, ref.PAIRING, matching, U64, 0, [])
        many = self.refused(OutsideDomain, ref.PAIRING, matching, 1, 1, [(0, 0)] * (P + 1)).reason
        outside = self.refused(OutsideDomain, ref.PAIRING, matching, 1, 1, [(0, 1)]).reason
        self.assertEqual(len({side, many, outside}), 3)
        # In order: a side before the number of pairs, the number of pairs before a node outside its side.
        first = self.refused(OutsideDomain, None, matching, N + 1, 1, []).reason
        self.assertEqual(self.refused(OutsideDomain, None, matching, N + 1, 1, [(0, 5)] * (P + 1)).reason, first)
        self.assertEqual(self.refused(OutsideDomain, None, matching, 1, 1, [(0, 5)] * (P + 1)).reason, many)
        for args in ((1, 1, [(2**32 - 1, 0)]), (0, 3, [(0, 0)]), (3, 0, [(0, 0)])):
            self.refused(OutsideDomain, ref.PAIRING, matching, *args)
        # The checker applies the input's refusals itself, before it reads the answer.
        m = matching(1, 1, [(0, 0)])
        checked = [
            self.refused(OutsideDomain, ref.PAIRING, verify_matching, N + 1, 1, [], m).reason,
            self.refused(OutsideDomain, ref.PAIRING, verify_matching, 1, 1, [(0, 0)] * (P + 1), m).reason,
            self.refused(OutsideDomain, ref.PAIRING, verify_matching, 1, 1, [(0, 1)], m).reason,
        ]
        self.assertEqual(len(set(checked)), 3)
        self.assertEqual(self.refused(OutsideDomain, None, verify_matching, N + 1, 1, [(0, 5)] * (P + 1), m).reason, checked[0])

    def test_the_constructor_and_the_reader_refuse_what_is_no_pairing(self):
        N = ref.MAX_NODES
        good = Matching(2, 2, [(0, 1), (1, 0)], [0], [1])
        self.assertEqual(Matching.read(good.bytes()), good)
        for args in (
            (N + 1, 0, [], [], []),
            (2, 2, [(1, 0), (0, 1)], [], []),
            (2, 2, [(0, 0), (0, 1)], [], []),
            (2, 2, [(2, 0)], [], []),
            (2, 2, [(0, 2)], [], []),
            (2, 2, [], [0, 0], []),
            (2, 2, [], [1, 0], []),
            (2, 2, [], [2], []),
            (2, 2, [], [], [2]),
            (2, 2, [], [], [1, 1]),
        ):
            self.refused(OutsideDomain, None, Matching, *args)
        b = good.bytes()
        for bad in (b"", b[:18], b + b"\x00", b[:-1], b"assign-matching 2\n" + b[18:]):
            self.refused(OutsideDomain, "reading a pairing", Matching.read, bad)
        huge = b[:34] + U64.to_bytes(8, "little") + b[42:]
        self.refused(OutsideDomain, "reading a pairing", Matching.read, huge)

    def test_every_byte_of_a_worked_pairing_changed(self):
        m = matching(4, 4, [(0, 0), (1, 0), (1, 1), (2, 1), (2, 2), (3, 2), (3, 3)])
        b = m.bytes()
        self.assertEqual(m.digest(), "484f2b56e2ccfa1d2bae81edffea2c592f577d38c3b9d872fccba308744cd762")
        for k in range(len(b)):
            for x in (0, 1, 0xFF, b[k] ^ 0x80):
                forged = b[:k] + bytes([x]) + b[k + 1 :]
                try:
                    v = Matching.read(forged)
                except OutsideDomain as e:
                    self.assertEqual(e.operation, "reading a pairing")
                    continue
                self.assertEqual(v.bytes(), forged)
                got = verify_matching(4, 4, [(0, 0), (1, 0), (1, 1), (2, 1), (2, 2), (3, 2), (3, 3)], v)
                if forged != b:
                    self.assertNotEqual(got, [], k)


class CostsAgainstTheReference(unittest.TestCase, Refusals):
    def check(self, side, costs):
        word, value = cheapest(side, costs)
        want = ref.cheapest(side, costs)
        self.assertEqual(word, want[0], (side, costs))
        if word == "found":
            _, columns, total, rows, cols, only, entries = want
            self.assertEqual(
                (list(value.columns), value.total, list(value.row_prices), list(value.column_prices), value.only),
                (columns, total, rows, cols, only),
                (side, costs),
            )
            self.assertEqual(value.side, side)
            self.assertEqual(list(value.order if only else value.second), entries, (side, costs))
            self.assertIsNone(value.second if only else value.order)
            expected = ref.assignment_bytes(columns, total, rows, cols, only, entries)
            self.assertEqual(value.bytes(), expected, (side, costs))
            self.assertEqual(cheapest_bytes((word, value)), expected)
            self.assertEqual(value.digest(), ref.digest(expected))
            self.assertEqual(cheapest_digest((word, value)), ref.digest(expected))
        else:
            _, size, cl, cr = want
            self.assertEqual((value.left, value.right), (side, side))
            self.assertEqual((value.size, list(value.cover_left), list(value.cover_right)), (size, cl, cr), costs)
            self.assertEqual(value.bytes(), matching(side, side, ref.allowed_pairs(side, costs)).bytes())
            expected = ref.short_bytes(ref.matching_bytes(*fields(value)))
            self.assertEqual(cheapest_bytes((word, value)), expected)
            self.assertEqual(cheapest_digest((word, value)), ref.digest(expected))
        self.assertEqual(cheapest_read(cheapest_bytes((word, value))), (word, value))
        self.assertEqual(verify_cheapest(side, costs, (word, value)), [])
        self.assertEqual(ref.verify_cheapest(side, costs, as_ref((word, value))), [])
        return word, value

    def test_every_table_of_side_up_to_three_over_three_costs_and_forbidden(self):
        found = only = short = 0
        for side in range(4):
            for costs in tables(side, (0, 1, 2, None)):
                word, value = self.check(side, costs)
                found += word == "found"
                only += word == "found" and value.only
                short += word == "short"
        self.assertEqual((found, only, short), (237298, 178998, 25107))

    def test_every_table_of_side_four_over_zero_and_forbidden(self):
        for costs in tables(4, (0, None)):
            self.check(4, costs)

    def test_seeded_tables_of_side_four_and_five(self):
        rng = random.Random(7)
        for _ in range(1500):
            side = rng.choice((4, 5))
            costs = [None if rng.random() < 0.15 else rng.randint(-3, 3) for _ in range(side * side)]
            self.check(side, costs)

    def test_the_worked_vectors(self):
        vectors = {
            "C1": (3, [4, 1, 3, 2, 0, 5, 3, 2, 2], "508a4b61e93ce68a597638aea26eb69abef946be10c407d4c6c44ff2e153a3ce"),
            "C2": (2, [1, 2, 2, 3], "65acf6eb83e3d4e751bd736d36c51e6ffcde23ea267b6b1e6a36791af4ef5db8"),
            "C3": (0, [], "43f4ffca10de06b6ab2aac77d6e7f43b8bc463ce8c11a3f70970becc0c909a20"),
            "C4": (1, [7], "e2f35541fa04650a92c11ab3f5269d402745dee04efe75558a65ba61823eafc0"),
            "C5": (1, [None], "d1ee18e78bf44f98e4d97637bf02767d6e943ddac3784adced958167cb0eeaa3"),
            "C8": (2, [X, -X, -X, X], "9ffad1125b8f0df3643a59e1b2040313616057d00266ac0d832e651948ea061b"),
            "C13": (3, [X, X, X, X, X, -X, X, -X, -X], "ee8501ea9b8a1154526289fe33fb173c6e22bc1056917b635b017fcba0040651"),
            "C15": (1, [-X], "cede273d6753afc6481bf427d677eb694c2e2a91590dd87c11ee4a5a6f13844b"),
            "C19": (2, [0, 0, 1, 1], "9c3f241473f8f17db285e548504afca64964b2b00e3e4811ef062e73a410ad95"),
        }
        for name, (side, costs, want) in vectors.items():
            self.check(side, costs)
            self.assertEqual(cheapest_digest(cheapest(side, costs)), want, name)

    def forgeries(self, side, costs, a):
        """Forged answers built from a true one, each with what the reference says of it."""
        cols, total = list(a.columns), a.total
        rp, cp = list(a.row_prices), list(a.column_prices)
        entries = list(a.order) if a.only else list(a.second)

        def value(columns=cols, total=total, rows=rp, prices=cp, order=None, second=None):
            if order is None and second is None:
                order, second = (entries, None) if a.only else (None, entries)
            return Assignment(columns, total, rows, prices, order=order, second=second)

        out = []
        for i in range(side):
            out.append(value(rows=rp[:i] + [rp[i] + 1] + rp[i + 1 :]))
            out.append(value(rows=rp[:i] + [rp[i] - 1] + rp[i + 1 :]))
            out.append(value(prices=cp[:i] + [cp[i] + 1] + cp[i + 1 :]))
            out.append(value(prices=cp[:i] + [cp[i] - 1] + cp[i + 1 :]))
            for j in range(side):
                if j != cols[i]:
                    out.append(value(columns=cols[:i] + [j] + cols[i + 1 :]))
        for t in (total + 1, total - 1, I128_MAX, I128_MIN):
            out.append(value(total=t))
        if a.only:
            for k in range(side):  # a row twice in the order
                for r in range(side):
                    if r != entries[k]:
                        out.append(value(order=entries[:k] + [r] + entries[k + 1 :]))
            for k in range(side - 1):  # two neighbours exchanged
                o = list(entries)
                o[k], o[k + 1] = o[k + 1], o[k]
                out.append(value(order=o))
            out.append(value(order=None, second=cols))
            for perm in itertools.permutations(range(side)):  # any second at all, where there is none
                out.append(value(order=None, second=list(perm)))
        else:
            for perm in itertools.permutations(range(side)):  # any order at all, where a second exists
                out.append(value(order=list(perm), second=None))
            out.append(value(order=None, second=cols))
            for perm in itertools.permutations(range(side)):
                out.append(value(order=None, second=list(perm)))
        # Prices shifted, every row's up by one and every column's down by one: a control.
        shifted = value(rows=[p + 1 for p in rp], prices=[p - 1 for p in cp])
        return out, shifted

    def test_forged_assignments_are_refused_and_true_ones_pass(self):
        refused = 0
        rng = random.Random(3)
        cases = [(s, c) for s in range(3) for c in tables(s, (0, 1, 2, None))]
        cases += [(3, [rng.choice((0, 1, 2, None)) for _ in range(9)]) for _ in range(1500)]
        cases += [(3, [rng.choice((-1, 0, 1)) for _ in range(9)]) for _ in range(500)]
        for side, costs in cases:
            word, a = cheapest(side, costs)
            if word != "found":
                continue
            out, shifted = self.forgeries(side, costs, a)
            for v in out:
                got = verify_cheapest(side, costs, ("found", v))
                want = ref.verify_cheapest(side, costs, found_fields(v))
                self.assertEqual(got == [], want == [], (costs, found_fields(v), got))
                refused += want != []
            self.assertEqual(verify_cheapest(side, costs, ("found", shifted)), [])
            # Controls: every other cheapest assignment, with the same prices and a true second.
            _, every = ref.cheapest_of(side, costs)
            for other in every:
                for second in every:
                    if second != other:
                        v = Assignment(list(other), a.total, list(a.row_prices), list(a.column_prices), second=list(second))
                        self.assertEqual(verify_cheapest(side, costs, ("found", v)), [], (costs, other, second))
            # A Short where an assignment exists: every value of these sides is refused.
            if side <= 2:
                for partners in itertools.product([None] + list(range(side)), repeat=side):
                    ps = [(i, j) for i, j in enumerate(partners) if j is not None]
                    for cl in subsets(range(side)):
                        for cr in subsets(range(side)):
                            m = Matching(side, side, ps, list(cl), list(cr))
                            self.assertNotEqual(verify_cheapest(side, costs, ("short", m)), [], (costs, fields(m)))
        self.assertGreater(refused, 50000)

    def test_forged_shorts_are_refused_and_true_ones_pass(self):
        for side in range(4):
            for costs in tables(side, (0, None)) if side == 3 else tables(side, (0, 1, None)):
                word, m = cheapest(side, costs)
                if word != "short":
                    continue
                allowed = ref.allowed_pairs(side, costs)
                values = [fields(m)]
                f = fields(m)
                for k in range(len(f[3])):
                    values.append(f[:3] + (f[3][:k] + f[3][k + 1 :], f[4]))
                for k in range(len(f[4])):
                    values.append(f[:4] + (f[4][:k] + f[4][k + 1 :],))
                for k in range(len(f[2])):
                    values.append(f[:2] + (f[2][:k] + f[2][k + 1 :],) + f[3:])
                values.append((side + 1, side) + f[2:])
                values.append((side, side + 1) + f[2:])
                for i in range(side):  # a cell not allowed, or a column twice
                    for j in range(side):
                        if all(p[0] != i for p in f[2]):
                            values.append(f[:2] + (sorted(f[2] + [(i, j)]),) + f[3:])
                for cl, cr in ref.smallest_covers(side, side, allowed):  # controls
                    values.append(f[:3] + (list(cl), list(cr)))
                for v in values:
                    got = verify_cheapest(side, costs, ("short", Matching(*v)))
                    want = ref.verify_cheapest(side, costs, ("short",) + tuple(v))
                    self.assertEqual(got == [], want == [], (costs, v, got))

    def test_an_answer_that_does_not_read(self):
        m = matching(1, 1, [(0, 0)])
        _, a = cheapest(1, [7])
        for answer in (("other", None), ("found", m), ("short", a), ("found", None)):
            got = verify_cheapest(1, [7], answer)
            self.assertEqual(len(got), 1, answer)
            self.assertTrue(got[0].startswith("the answer does not read"), got)
            for call in (cheapest_bytes, cheapest_digest):
                self.refused(OutsideDomain, None, call, answer)
        self.assertEqual(verify_cheapest(1, [7], ("found",)), ["the answer does not read: the answer holds 1 value, not 2"])

    def test_a_count_of_one_is_in_the_singular(self):
        self.assertEqual(self.refused(OutsideDomain, ref.CHEAPEST, cheapest, 0, [0]).reason, "the table has 1 cell, where a side of 0 has 0")
        checked = self.refused(OutsideDomain, ref.CHEAPEST, verify_cheapest, 0, [0], cheapest(1, [7])).reason
        self.assertEqual(checked, "the number of cells is 1, where a side of 0 takes 0")
        b = matching(1, 1, []).bytes() + b"\x00"
        self.assertEqual(self.refused(OutsideDomain, "reading a pairing", Matching.read, b).reason, "the last field is followed by 1 byte")
        words = self.refused(OutsideDomain, None, lambda: Assignment([0], 0, [0, 0], [0], order=[0])).reason
        self.assertEqual(words, "the length of the prices of the rows is 2, not the number of rows, 1")
        one = Matching(1, 1, [(0, 0)], [], [])
        self.assertIn("the pairing's size is 1 and the cover's 0", verify_matching(1, 1, [(0, 0)], one))

    def test_the_sizes_at_the_caps_and_one_past(self):
        S, C = ref.MAX_SIDE, ref.MAX_COST
        costs = [0 if i == j else None for i in range(S) for j in range(S)]
        word, a = cheapest(S, costs)
        self.assertEqual(word, "found")
        self.assertEqual((list(a.columns), a.total, a.only), (list(range(S)), 0, True))
        self.assertEqual((set(a.row_prices), set(a.column_prices), list(a.order)), ({0}, {0}, list(range(S))))
        self.assertEqual(verify_cheapest(S, costs, (word, a)), [])
        side = self.refused(OutsideDomain, ref.CHEAPEST, cheapest, S + 1, []).reason
        wide = self.refused(OutsideDomain, ref.CHEAPEST, cheapest, U64, []).reason
        self.assertEqual(self.refused(OutsideDomain, ref.CHEAPEST, cheapest, U64, [X + 1]).reason, wide)
        cells = self.refused(OutsideDomain, ref.CHEAPEST, cheapest, 2, [0, 0, 0]).reason
        self.refused(OutsideDomain, ref.CHEAPEST, cheapest, 0, [0])
        self.assertNotEqual(side, cells)
        # In order: the side, then the number of cells, then a cost.
        self.assertEqual(self.refused(OutsideDomain, None, cheapest, 2, [C + 1] * 3).reason, cells)
        for c in (C + 1, -C - 1, I128_MAX, I128_MIN, 2**127 - 1):
            self.refused(Overflow, ref.CHEAPEST, cheapest, 1, [c])
            self.refused(Overflow, ref.CHEAPEST, verify_cheapest, 1, [c], cheapest(1, [0]))
        for c in (2**127, -(2**127) - 1):
            self.refused(Overflow, None, cheapest, 1, [c])
        for c in (1.0, True):
            self.refused(OutsideDomain, None, cheapest, 1, [c])
        for c in (C, -C, -1):
            self.check(1, [c])
            self.check(2, [c, None, None, -c])
        for s in (1.0, True, -1, 2**64):
            with self.assertRaises(Refused):
                cheapest(s, [])
        self.refused(OutsideDomain, ref.CHEAPEST, verify_cheapest, S + 1, [], cheapest(1, [0]))
        self.refused(OutsideDomain, ref.CHEAPEST, verify_cheapest, 2, [0], cheapest(1, [0]))

    def test_the_constructor_and_the_reader_refuse_what_is_no_assignment(self):
        P = ref.MAX_PRICE
        top = Assignment([0], 0, [P], [-P], order=[0])
        self.assertEqual(Assignment.read(top.bytes()), top)
        for t in (I128_MAX, I128_MIN):
            v = Assignment([0], t, [0], [7], order=[0])
            self.assertEqual(Assignment.read(v.bytes()), v)
            self.assertNotEqual(verify_cheapest(1, [7], ("found", v)), [])
        for args, kw in (
            (([2], 0, [0], [0]), {"order": [0]}),
            (([0], 0, [0, 0], [0]), {"order": [0]}),
            (([0], 0, [0], []), {"order": [0]}),
            (([0], 0, [0], [0]), {"order": []}),
            (([0], 0, [0], [0]), {"order": [1]}),
            (([0], 0, [0], [0]), {"second": [1]}),
            (([0], 0, [P + 1], [0]), {"order": [0]}),
            (([0], 0, [0], [-P - 1]), {"order": [0]}),
            (([0], 0, [I128_MAX], [0]), {"order": [0]}),
            (([0], 0, [0], [I128_MIN]), {"order": [0]}),
            (([0], 0, [0], [0]), {}),
            (([0], 0, [0], [0]), {"order": [0], "second": [0]}),
            ((list(range(ref.MAX_SIDE + 1)), 0, [0] * 1025, [0] * 1025), {"order": list(range(1025))}),
        ):
            with self.assertRaises(Refused) as caught:
                Assignment(*args, **kw)
            self.assertIs(type(caught.exception), OutsideDomain, (args, kw))
        b = top.bytes()
        for bad in (b"", b[:18], b + b"\x00", b[:-1], b[:-8], b[:82] + b"\x02" + b[83:]):
            self.refused(OutsideDomain, "reading a cheapest assignment", Assignment.read, bad)
        huge = b[:18] + U64.to_bytes(8, "little") + b[26:]
        self.refused(OutsideDomain, "reading a cheapest assignment", Assignment.read, huge)
        for bad in (b"", b"assign-short 1\n", b"assign-short 1\n" + matching(1, 1, []).bytes() + b"\x00"):
            self.refused(OutsideDomain, None, cheapest_read, bad)

    def test_every_byte_of_worked_answers_changed(self):
        for side, costs in ((3, [4, 1, 3, 2, 0, 5, 3, 2, 2]), (2, [1, 2, 2, 3]), (2, [1, None, 2, None])):
            answer = cheapest(side, costs)
            b = cheapest_bytes(answer)
            for k in range(len(b)):
                for x in (0, 1, 0xFF, b[k] ^ 0x80):
                    forged = b[:k] + bytes([x]) + b[k + 1 :]
                    try:
                        v = cheapest_read(forged)
                    except OutsideDomain:
                        continue
                    self.assertEqual(cheapest_bytes(v), forged)
                    got = verify_cheapest(side, costs, v)
                    self.assertIsInstance(got, list)
                    if forged != b and v[0] == "found":
                        a = v[1]
                        truth = ref.verify_cheapest(side, costs, found_fields(a))
                        self.assertEqual(got == [], truth == [], (k, x))


class TheLaws(unittest.TestCase):
    def test_shifts_transposes_and_forbidden_cells_large(self):
        rng = random.Random(11)
        for _ in range(3000):
            side = rng.randint(1, 4)
            costs = [None if rng.random() < 0.2 else rng.randint(-4, 4) for _ in range(side * side)]
            word, value = cheapest(side, costs)
            col, t = rng.randrange(side), rng.randint(-5, 5)
            by_col = [c + t if c is not None and k % side == col else c for k, c in enumerate(costs)]
            by_row = [c + t if c is not None and k // side == col else c for k, c in enumerate(costs)]
            transposed = [costs[j * side + i] for i in range(side) for j in range(side)]
            w2, v2 = cheapest(side, by_col)
            w3, v3 = cheapest(side, by_row)
            w4, v4 = cheapest(side, transposed)
            self.assertEqual((w2, w3, w4), (word, word, word))
            if word == "short":
                self.assertEqual((v2.bytes(), v3.bytes()), (value.bytes(), value.bytes()))
                self.assertEqual(v4.size, value.size)
                continue
            self.assertEqual(v2.total, value.total + t)
            self.assertEqual(list(v2.column_prices), [p + t * (j == col) for j, p in enumerate(value.column_prices)])
            self.assertEqual((list(v2.columns), list(v2.row_prices), v2.only), (list(value.columns), list(value.row_prices), value.only))
            self.assertEqual((v2.order, v2.second), (value.order, value.second))
            self.assertEqual((v3.total, list(v3.columns), v3.only, v3.second), (value.total + t, list(value.columns), value.only, value.second))
            self.assertEqual((v4.total, v4.only), (value.total, value.only))
            allowed = [c for c in costs if c is not None]
            lo, hi = min(allowed), max(allowed)
            big = side * (hi - lo) + hi + 1
            filled = [big if c is None else c for c in costs]
            self.assertEqual(cheapest(side, filled)[1].bytes(), value.bytes(), costs)
            self.assertGreaterEqual(min(value.row_prices), -(side - 1) * (hi - lo))
            self.assertLessEqual(max(value.row_prices), 0)

    def test_adding_a_pair_and_exchanging_the_sides(self):
        rng = random.Random(5)
        for _ in range(3000):
            left, right = rng.randint(0, 6), rng.randint(0, 6)
            pairs = [(a, b) for a in range(left) for b in range(right) if rng.random() < 0.3]
            m = matching(left, right, pairs)
            self.assertEqual(matching(right, left, [(b, a) for a, b in pairs]).size, m.size)
            if left and right:
                more = matching(left, right, pairs + [(rng.randrange(left), rng.randrange(right))])
                self.assertIn(more.size - m.size, (0, 1))


if __name__ == "__main__":
    unittest.main()
