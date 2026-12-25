"""The closed sets of a table and its canonical base against a plain reference written apart
(`tests/reference/concept.py`, standard library only).

Each on the built package as a black box. The design's worked tables, which the reference reproduces to the digest,
and the package beside them. Every table of up to four objects and four attributes, 74,963 of them: its text and
digest, its whole listing and its base, each accepted by its checker. On each of the 2,702 different tables the
first closed set and the next after every set of attributes, the group, the closure and what every group of
objects shares, the closure under the rules of every set, every part of the listing after every set and of every
length, going on from each, and the budget of the base at, below and far past what it needs. The minimal nodes of
Guigues and Duquenne (1986) by their own definitions, on their table of p. 8 and on every table of up to four by
four, against the pseudo-closed sets and the package's premises. Tables at the word boundaries of the attribute
sets (63, 64, 65, 127, 128 and 129 attributes). Every limit at its value and one past, every refusal in its order,
the readers of a whole number at a binding. And forged listings and bases, a closed set left out at each place, a
set that is not closed put in, a part that skips or starts wrong, a rule left out, a premise moved by one attribute,
a conclusion short of one or with one more, a rule added: each found by `verify_listing` or `verify_basis` exactly
where the reference finds it false, beside the same values rebuilt through their constructors, which pass.
"""
import importlib.util
import itertools
import unittest
from pathlib import Path

from fastwsp import BudgetSpent, OutsideDomain, Overflow, Refused
from fastwsp.make.concept import (Basis, Context, Listing, concepts, implications, next_intent, verify_basis,
                                  verify_listing)

_spec = importlib.util.spec_from_file_location("concept_reference", Path(__file__).parent / "reference" / "concept.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

U32_MAX = 2**32 - 1
U64_MAX = 2**64 - 1
OPERATIONS = {"a table", "a listing", "an implication base"}


def kind(call):
    """The name of the refusal a call meets, or None when it answers."""
    try:
        call()
    except Refused as e:
        return type(e).__name__
    except (TypeError, OverflowError, ValueError) as e:
        return type(e).__name__
    return None


def every_set(m):
    return [tuple(a for a in range(m) if mask >> a & 1) for mask in range(1 << m)]


class Memo:
    """The reference's answers for one table, made once."""

    def __init__(self, m, rows):
        self.m, self.rows = m, rows
        self.closed = ref.closed_sets(m, rows)
        self.base = ref.base(m, rows)
        self.walked = ref.walked(m, rows)
        self.closed_set = set(self.closed)
        self.pseudo = set(p for p, _ in self.base)

    def after(self, after):
        if after is None:
            return self.closed
        return [c for c in self.closed if ref.later(self.m, after, c)]


def distinct_tables():
    """Every table of up to four attributes and up to four different rows, the rows in the order of their masks."""
    for m in range(5):
        sets = every_set(m)
        for n in range(5):
            for rows in itertools.combinations(sets, n):
                yield m, list(rows)


class TheWorkedTables(unittest.TestCase):
    """The design's examples: the reference gives each to the digest, and so does the package."""

    EXAMPLES = [
        (4, [(0, 1), (0, 2), (1, 2, 3), (0, 1, 2)], 11, "16e29860b9dad9af93e0b3d0c5fdb28455adb541188e414e8a375c2d3a989329",
         "19bf39736cf58d24ff37e57b9c0509f8366274861e6137244bd024fcc32ad8b5",
         "4d38ab9666b572bb22c9ba6939a8d4209d86257d60f65870e6c8c2d11861e167"),
        (3, [(1, 2), (0, 2), (0, 1)], 8, "3f21324a5bd725193cf1162a1293253a8d062c8da89df673ce43fe636a12173b",
         "1ed7538124f11a21a0543f55ee51668747f433e77d0925bb05fe1f55c8b4c45c",
         "05537c1d32e8db22611b120538e661bd3dc1dd44aa329dcd859c892867961107"),
        (3, [(0,), (1,), (2,)], 8, "c34bb5727a782b7531d581320607854eb231a0f3777d0737d935e2782b020bab",
         "243d10fd086a461b5bf6f2afc17be084316b412deb7a894ef562c538b9448896",
         "7c35838ac285601700d18c9ccc9ed3e8c3fd16bfd13d7feb84a0327d54d0f99b"),
        (3, [], 2, "587e7755a5d1e8352b82d1e75ef7591e19112562b39f90c9fb9fac0cc330195c",
         "b43d0b196823ec903bd49f3e0edaeb7e7bcfbcf444060c83e1576c2f30416d1c",
         "da9b98cf3e718b479a70c2c56b49554b5dbe7bc0fe3bfeb2b2793c27734297c5"),
        (0, [(), ()], 1, "ce813a0a9dc86e1b934e1ae6d0cb459ac41f6011055642f77efe6a2c738701d3",
         "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57",
         "f07d9c3a0a17b8d7a6d1aefc120a3570d187260f51d2a8f886a7b9c92a3cf71c"),
        (0, [], 1, "a8e6c6bafd3b8a05617e8a689ce1896eb6ed78e31cd2af47e0297c02df8147ad",
         "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57",
         "f07d9c3a0a17b8d7a6d1aefc120a3570d187260f51d2a8f886a7b9c92a3cf71c"),
        (2, [()], 4, "2b945d8912e1a166bc34fe2799e56a637edefbb43d7b7cd508cb60350b542224",
         "5191a55aa5c8207e0c7889ccf3470f565937443621a6f2cbee1020fdd75a45f3",
         "6bb22460ac395b6ceab1ada350d03ba078c8d8448aa2cec79ceb72276357d593"),
        (3, [(0,), (0, 1), (0, 1, 2)], 5, "825d9a5a0c2e78756238bccef657be65ea600ce829457f94a74220afd62c7de9",
         "71d269cd3e060e1d754d2c83602b6334347923ef998aac39da155e9862302932",
         "438cc7b5b0b760f2aa3ccffcd27b207b11155e0ca51e427d169f947128f77e07"),
        (5, [(0, 1, 4), (0, 2), (1, 2, 3), (0, 1, 2, 4), (3,)], 16,
         "0eae327140695e3b2c23f6521b6d975385d41fb86f684bdc3ecdb15c05c89c7c",
         "64a38b6c26dd0efe17480a9b8cafe055ff1591b9eff0d773462f81f6a24979fb",
         "1273ae03d3ccb4f2f3edabaf38424608237ffb5a8a7f5abc83c4522ab3f83e1f"),
        (1, [(0,)], 2, "2506463f46a3a2b8248f47b9e36aad0ed782835fa13a17204cc038fb7e565c2c",
         "5392c893007a8fa5adb4b9660fdb3eb9345662d9864aed101de1b48462477518",
         "5d7ba15975ea8fd64e05bcbebb312324436dfbe7e5b7967700e8ac0337e092fc"),
        (1, [()], 2, "d90b71a270b36bfcdd22e1f505e9632d946faab98544172d84aaa009302e4a8e",
         "55b41b5ed158334397a0129b68e0aea414a892d546d9948ae68ff09121721a04",
         "7d56e6ead2551ea48888eccc610df8b32c4487a01b79a5b92681cf499a3a9d0c"),
    ]

    def test_each_example_to_the_digest(self):
        for m, rows, t, dc, dl, db in self.EXAMPLES:
            with self.subTest(m=m, rows=rows):
                memo = Memo(m, rows)
                self.assertEqual(len(memo.walked), t)
                self.assertEqual(ref.digest(ref.context_text(m, rows)), dc)
                self.assertEqual(ref.digest(ref.listing_text(m, None, memo.closed)), dl)
                self.assertEqual(ref.digest(ref.basis_text(m, memo.base)), db)
                c = Context(m, rows)
                self.assertEqual(c.digest(), dc)
                listing = concepts(c, None, ref.MAX_LISTED)
                self.assertEqual(listing.digest(), dl)
                self.assertEqual(implications(c, t).digest(), db)
                self.assertIsInstance(kind(lambda: implications(c, t - 1)), str)

    def test_the_vectors_of_example_9(self):
        m, rows = 5, [(0, 1, 4), (0, 2), (1, 2, 3), (0, 1, 2, 4), (3,)]
        c = Context(m, rows)
        for after, want in [((1,), (1, 2)), ((4,), (3,)), ((0, 3), (0, 2)), ((0, 1, 2, 3, 4), None)]:
            self.assertEqual(ref.next_intent(m, rows, after), want)
            self.assertEqual(next_intent(c, after), want)
        part = concepts(c, None, 4)
        self.assertEqual(part.digest(), "65dbeb3d798d985e510d6b37fb74f912bf22e1f4090c4250b5204fa31ed83506")
        self.assertEqual((part.last, part.ended, part.whole), ((1,), False, False))
        part = concepts(c, (2,), 2)
        self.assertEqual(part.text(), "concept-listing\nattributes 5\nafter 2\nintent 1\nintent 1 2\n")
        self.assertEqual(part.digest(), "9fdf7588f29470027de19a9d3beb4796412506d7588049899205fb1954f10eff")
        part = concepts(c, None, 0)
        self.assertEqual(part.digest(), "0a94263aa07e123c03a067d690f027e3a217da1967cdb321f71cfea36e0a61a4")
        self.assertIsNone(part.last)
        stars = [(4,), (2, 3), (1, 3), (0, 3), (0, 1)]
        self.assertEqual([s for s in ref.walked(m, rows) if s in stars], stars)
        with self.assertRaises(BudgetSpent) as e:
            implications(c, 15)
        self.assertEqual(e.exception.budget, 15)
        basis = implications(c, 16)
        for x, want in [((3,), (3,)), ((0, 3), (0, 1, 2, 3, 4)), ((0, 1), (0, 1, 4)), ((2, 4), (0, 1, 2, 4))]:
            self.assertEqual(basis.closure(x), want)
            self.assertEqual(c.closure(x), want)

    def test_one_attribute_each(self):
        for n, counts in zip(range(1, 7), [(1, 1, 2), (4, 0, 4), (5, 3, 8), (6, 6, 12), (7, 10, 17), (8, 15, 23)]):
            rows = [(g,) for g in range(n)]
            memo = Memo(n, rows)
            self.assertEqual((len(memo.closed), len(memo.base), len(memo.walked)), counts)
            c = Context(n, rows)
            self.assertEqual(len(concepts(c, None, 100)), counts[0])
            self.assertEqual(len(implications(c, counts[2])), counts[1])
            self.assertEqual(kind(lambda: implications(c, counts[2] - 1)), "BudgetSpent")


class EveryTableUpToFourByFour(unittest.TestCase):
    """Every table of 0 to 4 objects and 0 to 4 attributes, rows in every order and repeated."""

    def test_every_table(self):
        memos, tables, closed, rules, walked = {}, 0, 0, 0, 0
        for m in range(5):
            sets = every_set(m)
            for n in range(5):
                for rows in itertools.product(sets, repeat=n):
                    tables += 1
                    rows = list(rows)
                    key = (m, frozenset(rows))
                    if key not in memos:
                        memos[key] = Memo(m, sorted(set(rows)))
                    memo = memos[key]
                    closed, rules, walked = closed + len(memo.closed), rules + len(memo.base), walked + len(memo.walked)
                    c = Context(m, rows)
                    text = ref.context_text(m, rows)
                    self.assertEqual(c.text(), text)
                    self.assertEqual(c.bytes(), text.encode())
                    self.assertEqual(c.digest(), ref.digest(text))
                    self.assertEqual((c.objects, c.attributes), (n, m))
                    listing = concepts(c, None, ref.MAX_LISTED)
                    self.assertEqual(list(listing.intents), memo.closed, (m, rows))
                    self.assertEqual(listing.text(), ref.listing_text(m, None, memo.closed))
                    self.assertTrue(listing.whole)
                    basis = implications(c, U32_MAX)
                    self.assertEqual(list(basis.rules), memo.base, (m, rows))
                    self.assertEqual(basis.text(), ref.basis_text(m, memo.base))
                    self.assertEqual(basis.digest(), ref.digest(ref.basis_text(m, memo.base)))
                    self.assertEqual(verify_listing(c, listing), [])
                    self.assertEqual(verify_basis(c, listing, basis), [])
        self.assertEqual((tables, len(memos)), (74963, 2702))
        self.assertEqual((closed, rules, walked), (428519, 216700, 645219))
        self.assertEqual(sum(len(memo.closed) for memo in memos.values()), 15694)


class EachDifferentTable(unittest.TestCase):
    """The 2,702 different tables, every set of attributes and of objects."""

    def test_sets_steps_and_closures(self):
        for m, rows in distinct_tables():
            memo = Memo(m, rows)
            c = Context(m, rows)
            basis = implications(c, U32_MAX)
            self.assertEqual(next_intent(c, None), memo.closed[0])
            for b in every_set(m):
                want = memo.after(b)
                self.assertEqual(next_intent(c, b), want[0] if want else None, (m, rows, b))
                self.assertEqual(c.extent(b), ref.extent(rows, b))
                self.assertEqual(c.closure(b), ref.closure(m, rows, b))
                self.assertEqual(basis.closure(b), ref.rule_closure(m, memo.base, b))
                self.assertEqual(basis.closure(b), ref.closure(m, rows, b))
            for a in every_set(len(rows)):
                self.assertEqual(c.intent(a), ref.intent(m, rows, a))
            for g in range(len(rows) + 2):
                self.assertEqual(c.row(g), rows[g] if g < len(rows) else None)

    def test_every_part_after_every_set(self):
        for m, rows in distinct_tables():
            memo = Memo(m, rows)
            c = Context(m, rows)
            for after in [None] + every_set(m):
                rest = memo.after(after)
                for limit in range(len(rest) + 2):
                    part = concepts(c, after, limit)
                    want = rest[:limit]
                    self.assertEqual(list(part.intents), want, (m, rows, after, limit))
                    self.assertEqual(part.after, after)
                    self.assertEqual(len(part), len(want))
                    self.assertEqual(part.last, ref.last(after, want))
                    self.assertEqual(part.ended, ref.ended(m, after, want))
                    self.assertEqual(part.whole, ref.whole(m, after, want))
                    self.assertEqual(part.text(), ref.listing_text(m, after, want))
                    self.assertEqual(verify_listing(c, part), [])
                    rebuilt = Listing(m, after, want)
                    self.assertEqual(rebuilt.text(), part.text())
                    self.assertEqual(verify_listing(c, rebuilt), [])
                    if limit >= 1 and limit <= len(rest):
                        going_on = concepts(c, part.last, len(rest))
                        self.assertEqual(list(part.intents) + list(going_on.intents), rest)

    def test_the_budget(self):
        for m, rows in distinct_tables():
            memo = Memo(m, rows)
            c = Context(m, rows)
            t = len(memo.walked)
            for budget in [0, 1, t - 1, t, t + 1, U32_MAX]:
                if budget < 0:
                    continue
                want = ref.implications(m, rows, budget)
                try:
                    got = list(implications(c, budget).rules)
                except BudgetSpent as e:
                    got = ("BudgetSpent", e.budget)
                self.assertEqual(got, want, (m, rows, budget))


class TheWordBoundaries(unittest.TestCase):
    """Tables whose attributes cross a word: most attributes are in every row, the others sit at the edges of the
    words, so the reference tries every set it must."""

    EDGES = [0, 1, 62, 63, 64, 65, 126, 127, 128]

    def tables(self):
        for m in [63, 64, 65, 127, 128, 129]:
            edges = [a for a in self.EDGES if a < m] + [m - 1]
            edges = sorted(set(edges))
            lacks = [edges[0::2], edges[1::2], edges[::3], [edges[-1]], edges]
            for n in range(1, 4):
                for chosen in [lacks[:n], lacks[1:n + 1], lacks[-n:]]:
                    rows = [tuple(a for a in range(m) if a not in lack) for lack in chosen]
                    yield m, rows

    def test_listing_base_and_steps(self):
        seen = 0
        for m, rows in self.tables():
            seen += 1
            memo = Memo(m, rows)
            c = Context(m, rows)
            self.assertEqual(c.text(), ref.context_text(m, rows))
            listing = concepts(c, None, ref.MAX_LISTED)
            self.assertEqual(list(listing.intents), memo.closed, (m, len(rows)))
            self.assertEqual(listing.digest(), ref.digest(ref.listing_text(m, None, memo.closed)))
            t = len(memo.walked)
            basis = implications(c, t)
            self.assertEqual(list(basis.rules), memo.base, (m, len(rows)))
            self.assertEqual(basis.digest(), ref.digest(ref.basis_text(m, memo.base)))
            self.assertEqual(kind(lambda: implications(c, t - 1)), "BudgetSpent")
            self.assertEqual(verify_listing(c, listing), [])
            self.assertEqual(verify_basis(c, listing, basis), [])
            probes = sorted(ref.tried(m, rows)) + [(a,) for a in range(m)] + [tuple(range(a)) for a in range(m + 1)]
            for b in probes:
                want = memo.after(b)
                self.assertEqual(next_intent(c, b), want[0] if want else None, (m, b))
                self.assertEqual(c.closure(b), ref.closure(m, rows, b))
                self.assertEqual(basis.closure(b), ref.closure(m, rows, b))
            for after in [None] + memo.closed:
                rest = memo.after(after)
                self.assertEqual(list(concepts(c, after, 3).intents), rest[:3])
            for i, closed in enumerate(memo.closed):
                forged = memo.closed[:i] + memo.closed[i + 1:]
                if forged and i < len(memo.closed) - 1:
                    self.assertNotEqual(verify_listing(c, Listing(m, None, forged)), [])
        self.assertEqual(seen, 54)


class TheLimits(unittest.TestCase):
    """Every limit at its value and one past it."""

    def refused(self, call, variant=OutsideDomain):
        with self.assertRaises(variant) as e:
            call()
        return e.exception

    def test_attributes(self):
        Context(ref.MAX_ATTRIBUTES, [()])
        e = self.refused(lambda: Context(ref.MAX_ATTRIBUTES + 1, [()]))
        self.assertEqual(e.operation, "a table")
        Listing(ref.MAX_ATTRIBUTES, None, [])
        self.assertEqual(self.refused(lambda: Listing(ref.MAX_ATTRIBUTES + 1, None, [])).operation, "a listing")
        Basis(ref.MAX_ATTRIBUTES, [])
        self.assertEqual(self.refused(lambda: Basis(ref.MAX_ATTRIBUTES + 1, [])).operation, "an implication base")

    def test_objects_and_cells(self):
        self.assertEqual(Context(0, [()] * ref.MAX_OBJECTS).objects, ref.MAX_OBJECTS)
        self.assertEqual(self.refused(lambda: Context(0, [()] * (ref.MAX_OBJECTS + 1))).operation, "a table")
        wide = ref.MAX_ATTRIBUTES
        rows = [()] * (ref.MAX_CELLS // wide)
        self.assertEqual(Context(wide, rows).objects, 4096)
        self.assertEqual(self.refused(lambda: Context(wide, rows + [()])).operation, "a table")

    def test_a_listing_of_the_most_sets(self):
        m = 16
        rows = [tuple(a for a in range(m) if a != g) for g in range(m)]
        c = Context(m, rows)
        listing = concepts(c, None, ref.MAX_LISTED)
        self.assertEqual(len(listing), ref.MAX_LISTED)
        self.assertTrue(listing.whole)
        self.assertEqual(verify_listing(c, listing), [])
        basis = implications(c, U32_MAX)
        self.assertEqual(len(basis), 0)
        self.assertEqual(verify_basis(c, listing, basis), [])
        self.assertEqual(kind(lambda: concepts(c, None, ref.MAX_LISTED + 1)), "OutsideDomain")
        sets = ref.ordered(17, every_set(17))[: ref.MAX_LISTED + 1]
        Listing(17, None, sets[:-1])
        self.assertEqual(self.refused(lambda: Listing(17, None, sets)).operation, "a listing")

    def test_a_base_of_the_most_rules(self):
        premises = ref.ordered(17, every_set(17))[: ref.MAX_RULES]
        self.assertTrue(all(0 not in p for p in premises))
        self.assertEqual(len(Basis(17, [(p, (0,)) for p in premises])), ref.MAX_RULES)
        premises = ref.ordered(18, every_set(18))[: ref.MAX_RULES + 1]
        self.assertTrue(all(0 not in p for p in premises))
        e = self.refused(lambda: Basis(18, [(p, (0,)) for p in premises]))
        self.assertEqual(e.operation, "an implication base")

    def test_the_most_rules_found(self):
        """`g` with `g` alone: the pairs are the pseudo-closed sets, and 363 attributes give more than a base may hold,
        refused once the 65,537-th pair is met within the budget, and spent one unit before it."""
        m = 363
        walk = ref.ordered(m, [()] + [(a,) for a in range(m)] + list(itertools.combinations(range(m), 2))
                           + [tuple(range(m))])
        pairs = [k for k, s in enumerate(walk, start=1) if len(s) == 2]
        self.assertEqual(len(pairs), 65703)
        at = pairs[ref.MAX_RULES]
        c = Context(m, [(g,) for g in range(m)])
        with self.assertRaises(OutsideDomain) as e:
            implications(c, at)
        self.assertEqual(e.exception.operation, "an implication base")
        with self.assertRaises(BudgetSpent) as e:
            implications(c, at - 1)
        self.assertEqual(e.exception.budget, at - 1)


class TheTableOfGuiguesAndDuquenne(unittest.TestCase):
    """Their table of six subjects and five traits (p. 8), read with a to e as attributes 0 to 4 and the subjects 1
    to 6 as objects 0 to 5; their minimal nodes by their own definitions ((4) p. 12, (10) and (12) p. 13, (14) p. 14),
    against the pseudo-closed sets and the package's premises, on their table and on every table of up to four
    objects and four attributes."""

    ROWS = [(0, 1), (1, 2, 3), (3, 4), (2,), (0, 2), (0, 1, 2, 3, 4)]
    T = (0, 1, 2, 3, 4)

    def test_their_table_and_its_lattice(self):
        m, rows = 5, self.ROWS
        c = Context(m, rows)
        # p. 8: 3' = {d, e}, d' = {2, 3, 6}, e' = {3, 6}, 3'' = {3, 6} = d' meet e'.
        self.assertEqual(c.row(2), (3, 4))
        self.assertEqual(c.extent((3,)), (1, 2, 5))
        self.assertEqual(c.extent((4,)), (2, 5))
        self.assertEqual(c.extent(c.intent((2,))), (2, 5))
        # Fig. 1: ten concepts, each closed set with its group.
        fig1 = {(): (0, 1, 2, 3, 4, 5), (0,): (0, 4, 5), (1,): (0, 1, 5), (2,): (1, 3, 4, 5), (3,): (1, 2, 5),
                (0, 1): (0, 5), (0, 2): (4, 5), (1, 2, 3): (1, 5), (3, 4): (2, 5), self.T: (5,)}
        listing = concepts(c, None, 100)
        self.assertEqual(set(listing.intents), set(fig1))
        self.assertEqual(list(listing.intents), ref.closed_sets(m, rows))
        for intent, group in fig1.items():
            self.assertEqual(c.extent(intent), group)

    def test_their_minimal_nodes_are_the_premises(self):
        m, rows = 5, self.ROWS
        no = [(4,), (0, 3), (1, 2), (1, 3), (2, 3), (1, 2, 3, 4)]  # p. 16: e, ad, bc, bd, cd, bcde
        self.assertEqual(ref.minimal_nodes(m, rows), ref.ordered(m, no))
        self.assertEqual(ref.pseudo_closed(m, rows), ref.ordered(m, no))
        # p. 16: abcd is a node and not a minimal one; p. 13: the pre-saturation of abc is abcd.
        self.assertIn((0, 1, 2, 3), ref.nodes(m, rows))
        self.assertNotIn((0, 1, 2, 3), ref.minimal_nodes(m, rows))
        self.assertEqual(ref.pre_saturated(m, rows, (0, 1, 2)), (0, 1, 2, 3))
        c = Context(m, rows)
        basis = implications(c, U32_MAX)
        self.assertEqual([p for p, _ in basis.rules], ref.ordered(m, no))
        for p, q in basis.rules:
            self.assertEqual(q, ref.tup(set(c.closure(p)) - set(p)))
        self.assertEqual(verify_basis(c, concepts(c, None, 100), basis), [])
        # p. 16: six implications, five forced and one of two: e -> de; ad -> T; bc -> bcd; cd -> bcd; bd -> bcd;
        # and be -> T (or ce -> T). Each holds, and either family closes every set as the base does.
        for chosen in [(1, 4), (2, 4)]:
            theirs = [((4,), (3, 4)), ((0, 3), self.T), ((1, 2), (1, 2, 3)), ((2, 3), (1, 2, 3)),
                      ((1, 3), (1, 2, 3)), (chosen, self.T)]
            self.assertEqual(len(theirs), len(basis))
            for p, q in theirs:
                self.assertTrue(set(q) <= set(c.closure(p)))
            for x in every_set(m):
                self.assertEqual(ref.rule_closure(m, theirs, x), basis.closure(x))
        # p. 12: (bc -> bcd and ad -> T) give abc -> T; (e -> de and cd -> bcd) give ce -> bcde.
        self.assertEqual(ref.rule_closure(m, [((1, 2), (1, 2, 3)), ((0, 3), self.T)], (0, 1, 2)), self.T)
        self.assertEqual(ref.rule_closure(m, [((4,), (3, 4)), ((2, 3), (1, 2, 3))], (2, 4)), (1, 2, 3, 4))

    def test_on_every_small_table(self):
        tables = 0
        for m, rows in distinct_tables():
            tables += 1
            nodes = ref.minimal_nodes(m, rows)
            self.assertEqual(nodes, ref.pseudo_closed(m, rows), (m, rows))
            self.assertEqual([p for p, _ in implications(Context(m, rows), U32_MAX).rules], nodes)
        self.assertEqual(tables, 2702)


class TheRefusals(unittest.TestCase):
    """Each refusal in its order, and the readers of a whole number at a binding."""

    def test_members_and_the_order_of_refusals(self):
        c = Context(4, [(0, 1), (2,)])
        self.assertEqual(c.closure((3,)), c.closure([3]))
        for call in [lambda: Context(4, [(4,)]), lambda: c.extent((4,)), lambda: c.closure((4,)),
                     lambda: c.intent((2,)), lambda: next_intent(c, (4,)), lambda: concepts(c, (4,), 1),
                     lambda: Listing(4, (4,), []), lambda: Listing(4, None, [(4,)]), lambda: Basis(4, [((4,), (0,))]),
                     lambda: Basis(4, [((0,), (4,))]), lambda: implications(c, U32_MAX).closure((4,))]:
            self.assertEqual(kind(call), "OutsideDomain")
        # a member past the set's width is the set's own refusal, met before the limit of a listing
        with self.assertRaises(OutsideDomain) as e:
            concepts(c, (4,), ref.MAX_LISTED + 1)
        self.assertNotIn(e.exception.operation, OPERATIONS)
        with self.assertRaises(OutsideDomain) as e:
            concepts(c, (3,), ref.MAX_LISTED + 1)
        self.assertIn(e.exception.operation, OPERATIONS)
        self.assertEqual(kind(lambda: concepts(c, None, U64_MAX)), "OutsideDomain")

    def test_constructors_as_the_reference_reads_them(self):
        m = 3
        sets = every_set(m)
        for after in [None] + sets:
            for intents in itertools.chain.from_iterable(itertools.permutations(sets, k) for k in range(3)):
                want = ref.new_listing(m, after, list(intents))
                self.assertEqual(kind(lambda: Listing(m, after, list(intents))), want, (after, intents))
        pairs = [(p, q) for p in sets for q in sets]
        for k in range(3):
            for rules in itertools.permutations(pairs, k):
                want = ref.new_basis(m, list(rules))
                self.assertEqual(kind(lambda: Basis(m, list(rules))), want, rules)

    def test_the_inputs_the_design_names(self):
        self.assertEqual(kind(lambda: Listing(3, None, [(1,), (2,)])), "OutsideDomain")
        self.assertEqual(kind(lambda: Listing(3, (0,), [(1,)])), "OutsideDomain")
        self.assertEqual(kind(lambda: Basis(2, [((0,), ())])), "OutsideDomain")
        self.assertEqual(kind(lambda: Basis(2, [((0,), (0, 1))])), "OutsideDomain")
        self.assertEqual(kind(lambda: Basis(2, [((0,), (1,)), ((0,), (1,))])), "OutsideDomain")
        c = Context(3, [(0,)])
        self.assertEqual(kind(lambda: implications(c, 0)), "BudgetSpent")
        self.assertEqual(kind(lambda: Context(3, [(0,)]).intent((1,))), "OutsideDomain")

    def test_whole_numbers_at_the_binding(self):
        """Each count and member is read by the surface's reader of a whole number, its variant recorded here."""
        c = Context(2, [(0,)])
        readers = {-1: OutsideDomain, 2**64: Overflow, 2**127 - 1: Overflow, -(2**127): OutsideDomain,
                   True: OutsideDomain, 1.0: OutsideDomain}
        for bad, variant in readers.items():
            for call in [lambda: Context(bad, []), lambda: Context(2, [(bad,)]), lambda: c.closure((bad,)),
                         lambda: c.intent((bad,)), lambda: next_intent(c, (bad,)), lambda: concepts(c, None, bad),
                         lambda: Listing(2, (bad,), []), lambda: Basis(2, [((bad,), (0,))]),
                         lambda: implications(c, bad), lambda: c.row(bad)]:
                with self.assertRaises(variant) as e:
                    call()
                self.assertEqual(e.exception.operation, "a count")
        for bad in [U32_MAX + 1, U64_MAX]:
            with self.assertRaises(Overflow):
                implications(c, bad)
        with self.assertRaises(OutsideDomain) as e:
            concepts(c, None, U64_MAX)
        self.assertIn(e.exception.operation, OPERATIONS)
        self.assertEqual(len(implications(c, U32_MAX)), len(ref.base(2, [(0,)])))


class ForgedListings(unittest.TestCase):
    """A closed set left out, a set that is not closed put in, a part that skips: each refused exactly where the
    reference finds the listing false, and the true one passes."""

    def test_forged_listings(self):
        found = passed = 0
        for m, rows in distinct_tables():
            memo = Memo(m, rows)
            c = Context(m, rows)
            forgeries = []
            closed = memo.closed
            for i in range(len(closed)):
                forgeries.append((None, closed[:i] + closed[i + 1:]))
            for s in every_set(m):
                if s in memo.closed_set:
                    continue
                with_it = ref.ordered(m, closed + [s])
                forgeries.append((None, with_it))
            for after in every_set(m):
                rest = memo.after(after)
                for j in range(1, len(rest) + 1):
                    forgeries.append((after, rest[1:j + 1]))
                    forgeries.append((after, rest[:j]))
            for after, intents in forgeries:
                if ref.new_listing(m, after, intents) is not None:
                    continue
                listing = Listing(m, after, intents)
                reasons = verify_listing(c, listing)
                self.assertLessEqual(len(reasons), 5)
                holds = ref.listing_holds(m, rows, m, after, intents)
                self.assertEqual(reasons == [], holds, (m, rows, after, intents, reasons))
                if holds:
                    passed += 1
                else:
                    found += 1
            other = Listing(m + 1, None, [])
            self.assertEqual(len(verify_listing(c, other)), 1)
        self.assertEqual((found, passed), (141103, 124473))


class ForgedBases(unittest.TestCase):
    """A rule left out, a premise moved by one attribute, a conclusion short of one or with one more, a rule added:
    each refused exactly where the reference finds the base false, and the true one passes."""

    def test_forged_bases(self):
        found = kept_true = 0
        for m, rows in distinct_tables():
            memo = Memo(m, rows)
            c = Context(m, rows)
            listing = concepts(c, None, ref.MAX_LISTED)
            rules = memo.base
            rebuilt = Basis(m, rules)
            self.assertEqual(verify_basis(c, listing, rebuilt), [])
            self.assertEqual(verify_basis(c, Listing(m, None, memo.closed), rebuilt), [])
            forgeries = []
            for i, (p, q) in enumerate(rules):
                forgeries.append(rules[:i] + rules[i + 1:])
                for a in range(m):
                    moved = ref.tup(set(p) ^ {a})
                    gives = ref.tup(set(ref.closure(m, rows, moved)) - set(moved))
                    forgeries.append(rules[:i] + [(moved, gives)] + rules[i + 1:])
                    if a in q:
                        forgeries.append(rules[:i] + [(p, ref.tup(set(q) - {a}))] + rules[i + 1:])
                    elif a not in p:
                        forgeries.append(rules[:i] + [(p, ref.tup(set(q) | {a}))] + rules[i + 1:])
            for s in every_set(m):
                if s in memo.pseudo:
                    continue
                gives = ref.tup(set(ref.closure(m, rows, s)) - set(s))
                for g in {gives, ref.tup(set(range(m)) - set(s))}:
                    forgeries.append(rules + [(s, g)])
            for forged in forgeries:
                forged = sorted(forged, key=lambda r: ref.order_key(m, r[0]))
                if ref.new_basis(m, forged) is not None:
                    continue
                reasons = verify_basis(c, listing, Basis(m, forged))
                self.assertLessEqual(len(reasons), 8)
                holds = ref.basis_holds(m, rows, (m, None, memo.closed), m, forged)
                self.assertEqual(reasons == [], holds, (m, rows, forged, reasons))
                found += not holds
                kept_true += holds
            if len(memo.closed) > 1:
                for i in range(len(memo.closed) - 1):
                    part = Listing(m, None, memo.closed[:i] + memo.closed[i + 1:])
                    self.assertNotEqual(verify_basis(c, part, rebuilt), [])
                self.assertNotEqual(verify_basis(c, Listing(m, None, memo.closed[:-1]), rebuilt), [])
            self.assertNotEqual(verify_basis(c, listing, Basis(m + 1, [])), [])
            self.assertNotEqual(verify_basis(c, Listing(m + 1, None, []), rebuilt), [])
        self.assertEqual((found, kept_true), (75200, 0))


if __name__ == "__main__":
    unittest.main()
