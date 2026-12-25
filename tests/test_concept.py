"""fastwsp.make.concept: the closed sets of a table of objects and attributes, one after another in one order, and
the fewest rules that hold in the table and entail every other; each value checked against the table alone, and
every refusal by its name."""
import itertools
import unittest

import fastwsp
from fastwsp.make.concept import Basis, Context, Listing, concepts, implications, next_intent, verify_basis, verify_listing

TOP, LOW = 2**127 - 1, -2**127
# What is not a count, with the refusal the reader of a whole number gives it.
NOT_COUNTS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
              (2**64, fastwsp.Overflow), (TOP, fastwsp.Overflow), (LOW, fastwsp.OutsideDomain))
MAX_LISTED = MAX_RULES = 1 << 16

# The worked examples: attributes, rows, closed sets, rules, t, and the lengths and digests of the three texts.
EXAMPLES = (
    (4, ((0, 1), (0, 2), (1, 2, 3), (0, 1, 2)),
     ((), (2,), (1,), (1, 2), (1, 2, 3), (0,), (0, 2), (0, 1), (0, 1, 2), (0, 1, 2, 3)),
     (((3,), (1, 2)),), 11,
     (75, "16e29860b9dad9af93e0b3d0c5fdb28455adb541188e414e8a375c2d3a989329"),
     (154, "19bf39736cf58d24ff37e57b9c0509f8366274861e6137244bd024fcc32ad8b5"),
     (47, "4d38ab9666b572bb22c9ba6939a8d4209d86257d60f65870e6c8c2d11861e167")),
    (3, ((1, 2), (0, 2), (0, 1)), ((), (2,), (1,), (1, 2), (0,), (0, 2), (0, 1), (0, 1, 2)), (), 8,
     (63, "3f21324a5bd725193cf1162a1293253a8d062c8da89df673ce43fe636a12173b"),
     (126, "1ed7538124f11a21a0543f55ee51668747f433e77d0925bb05fe1f55c8b4c45c"),
     (27, "05537c1d32e8db22611b120538e661bd3dc1dd44aa329dcd859c892867961107")),
    (3, ((0,), (1,), (2,)), ((), (2,), (1,), (0,), (0, 1, 2)), (((1, 2), (0,)), ((0, 2), (1,)), ((0, 1), (2,))), 8,
     (57, "c34bb5727a782b7531d581320607854eb231a0f3777d0737d935e2782b020bab"),
     (93, "243d10fd086a461b5bf6f2afc17be084316b412deb7a894ef562c538b9448896"),
     (87, "7c35838ac285601700d18c9ccc9ed3e8c3fd16bfd13d7feb84a0327d54d0f99b")),
    (3, (), ((0, 1, 2),), (((), (0, 1, 2)),), 2,
     (39, "587e7755a5d1e8352b82d1e75ef7591e19112562b39f90c9fb9fac0cc330195c"),
     (54, "b43d0b196823ec903bd49f3e0edaeb7e7bcfbcf444060c83e1576c2f30416d1c"),
     (52, "da9b98cf3e718b479a70c2c56b49554b5dbe7bc0fe3bfeb2b2793c27734297c5")),
    (0, ((), ()), ((),), (), 1,
     (57, "ce813a0a9dc86e1b934e1ae6d0cb459ac41f6011055642f77efe6a2c738701d3"),
     (53, "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57"),
     (27, "f07d9c3a0a17b8d7a6d1aefc120a3570d187260f51d2a8f886a7b9c92a3cf71c")),
    (0, (), ((),), (), 1,
     (39, "a8e6c6bafd3b8a05617e8a689ce1896eb6ed78e31cd2af47e0297c02df8147ad"),
     (53, "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57"),
     (27, "f07d9c3a0a17b8d7a6d1aefc120a3570d187260f51d2a8f886a7b9c92a3cf71c")),
    (2, ((),), ((), (0, 1)), (((1,), (0,)), ((0,), (1,))), 4,
     (48, "2b945d8912e1a166bc34fe2799e56a637edefbb43d7b7cd508cb60350b542224"),
     (64, "5191a55aa5c8207e0c7889ccf3470f565937443621a6f2cbee1020fdd75a45f3"),
     (63, "6bb22460ac395b6ceab1ada350d03ba078c8d8448aa2cec79ceb72276357d593")),
    (3, ((0,), (0, 1), (0, 1, 2)), ((0,), (0, 1), (0, 1, 2)), (((), (0,)), ((0, 2), (1,))), 5,
     (63, "825d9a5a0c2e78756238bccef657be65ea600ce829457f94a74220afd62c7de9"),
     (74, "71d269cd3e060e1d754d2c83602b6334347923ef998aac39da155e9862302932"),
     (68, "438cc7b5b0b760f2aa3ccffcd27b207b11155e0ca51e427d169f947128f77e07")),
    (5, ((0, 1, 4), (0, 2), (1, 2, 3), (0, 1, 2, 4), (3,)),
     ((), (3,), (2,), (1,), (1, 2), (1, 2, 3), (0,), (0, 2), (0, 1, 4), (0, 1, 2, 4), (0, 1, 2, 3, 4)),
     (((4,), (0, 1)), ((2, 3), (1,)), ((1, 3), (2,)), ((0, 3), (1, 2, 4)), ((0, 1), (4,))), 16,
     (85, "0eae327140695e3b2c23f6521b6d975385d41fb86f684bdc3ecdb15c05c89c7c"),
     (169, "64a38b6c26dd0efe17480a9b8cafe055ff1591b9eff0d773462f81f6a24979fb"),
     (131, "1273ae03d3ccb4f2f3edabaf38424608237ffb5a8a7f5abc83c4522ab3f83e1f")),
    (1, ((0,),), ((0,),), (((), (0,)),), 2,
     (45, "2506463f46a3a2b8248f47b9e36aad0ed782835fa13a17204cc038fb7e565c2c"),
     (50, "5392c893007a8fa5adb4b9660fdb3eb9345662d9864aed101de1b48462477518"),
     (48, "5d7ba15975ea8fd64e05bcbebb312324436dfbe7e5b7967700e8ac0337e092fc")),
    (1, ((),), ((), (0,)), (), 2,
     (48, "d90b71a270b36bfcdd22e1f505e9632d946faab98544172d84aaa009302e4a8e"),
     (62, "55b41b5ed158334397a0129b68e0aea414a892d546d9948ae68ff09121721a04"),
     (27, "7d56e6ead2551ea48888eccc610df8b32c4487a01b79a5b92681cf499a3a9d0c")),
)
NINE = (5, ((0, 1, 4), (0, 2), (1, 2, 3), (0, 1, 2, 4), (3,)))


def later(a, b):
    """Whether b comes after a: the smallest attribute in exactly one of them is in b."""
    d = set(a) ^ set(b)
    return bool(d) and min(d) in b


def closure(rows, m, b):
    out = set(range(m))
    for r in rows:
        if set(b) <= set(r):
            out &= set(r)
    return tuple(sorted(out))


class Examples(unittest.TestCase):
    def test_the_worked_examples_hold_to_the_byte_and_the_digest(self):
        for m, rows, closed, rules, t, ctext, ltext, btext in EXAMPLES:
            with self.subTest(m=m, rows=rows):
                c = Context(m, rows)
                self.assertEqual((c.objects, c.attributes), (len(rows), m))
                self.assertEqual((len(c.bytes()), c.digest()), ctext)
                self.assertEqual(c.bytes(), c.text().encode())
                listing = concepts(c, None, MAX_LISTED)
                self.assertEqual(listing.intents, closed)
                self.assertTrue(listing.whole and listing.ended)
                self.assertEqual(len(listing), len(closed))
                self.assertEqual((len(listing.bytes()), listing.digest()), ltext)
                base = implications(c, t)
                self.assertEqual(base.rules, rules)
                self.assertEqual((len(base.bytes()), base.digest()), btext)
                self.assertEqual((len(base), base.attributes), (len(rules), m))
                with self.assertRaises(fastwsp.BudgetSpent) as e:
                    implications(c, t - 1)
                self.assertEqual(e.exception.budget, t - 1)
                self.assertEqual(verify_listing(c, listing), [])
                self.assertEqual(verify_basis(c, listing, base), [])

    def test_the_texts_are_as_printed(self):
        c = Context(3, [[0], [1], [2]])
        self.assertEqual(c.text(), "concept-context\nobjects 3\nattributes 3\nrow 0\nrow 1\nrow 2\n")
        self.assertEqual(implications(c, 8).text(),
                         "concept-basis\nattributes 3\npremise 1 2\ngives 0\npremise 0 2\ngives 1\npremise 0 1\ngives 2\n")
        self.assertEqual(concepts(Context(3, []), None, 1).text(),
                         "concept-listing\nattributes 3\nafter start\nintent 0 1 2\n")
        self.assertTrue(repr(c).startswith("Context(digest="))

    def test_the_further_vectors_on_the_five_by_five_table_hold(self):
        c = Context(*NINE)
        self.assertEqual(next_intent(c, [1]), (1, 2))
        self.assertEqual(next_intent(c, (4,)), (3,))
        self.assertEqual(next_intent(c, [0, 3]), (0, 2))
        self.assertIsNone(next_intent(c, [0, 1, 2, 3, 4]))
        self.assertEqual(next_intent(c, None), ())
        self.assertEqual(next_intent(c), ())
        first = concepts(c, None, 4)
        self.assertEqual(first.intents, ((), (3,), (2,), (1,)))
        self.assertFalse(first.ended)
        self.assertEqual(first.last, (1,))
        self.assertIsNone(first.after)
        self.assertEqual(first.digest(), "65dbeb3d798d985e510d6b37fb74f912bf22e1f4090c4250b5204fa31ed83506")
        part = concepts(c, [2], 2)
        self.assertEqual(part.text(), "concept-listing\nattributes 5\nafter 2\nintent 1\nintent 1 2\n")
        self.assertEqual(part.digest(), "9fdf7588f29470027de19a9d3beb4796412506d7588049899205fb1954f10eff")
        self.assertEqual(part.after, (2,))
        empty = concepts(c, None, 0)
        self.assertEqual((len(empty), empty.last, empty.intents), (0, None, ()))
        self.assertEqual(empty.digest(), "0a94263aa07e123c03a067d690f027e3a217da1967cdb321f71cfea36e0a61a4")
        with self.assertRaises(fastwsp.BudgetSpent):
            implications(c, 15)
        base = implications(c, 16)
        for x, want in (((3,), (3,)), ((0, 3), (0, 1, 2, 3, 4)), ((0, 1), (0, 1, 4)), ((2, 4), (0, 1, 2, 4))):
            self.assertEqual(base.closure(x), want)
            self.assertEqual(c.closure(x), want)
        groups = tuple(c.extent(b) for b in concepts(c, None, 20).intents)
        self.assertEqual(groups, ((0, 1, 2, 3, 4), (2, 4), (1, 2, 3), (0, 2, 3), (2, 3), (2,), (0, 1, 3), (1, 3),
                                  (0, 3), (3,), ()))
        self.assertEqual(c.intent([0, 3]), (0, 1, 4))
        self.assertEqual(c.intent([]), (0, 1, 2, 3, 4))
        self.assertEqual((c.row(0), c.row(4), c.row(5)), ((0, 1, 4), (3,), None))

    def test_two_words_and_a_bit_wide(self):
        c = Context(130, [[0, 64, 129], [64, 65, 129]])
        self.assertEqual(c.digest(), "ed61ab954d17f1dfc057237548b1c92a2c2c4e10c6a5fbce5606d9fbe2dee074")
        listing = concepts(c, None, 10)
        self.assertEqual(listing.intents[:3], ((64, 129), (64, 65, 129), (0, 64, 129)))
        self.assertEqual(listing.intents[3], tuple(range(130)))
        self.assertEqual(listing.digest(), "61121fee7e6ea2b6d97664f9578cb6ebdc7009a225d6bf407a37640938d58bd4")
        base = implications(c, 132)
        self.assertEqual((len(base), len(base.bytes())), (128, 53903))
        self.assertEqual(base.digest(), "9eb6fdebf83541f451d0c0068e27f7bde5c51a6300687ad3c212a538d912d651")
        self.assertEqual(base.rules[0], ((), (64, 129)))
        self.assertEqual([r[0] for r in base.rules[-2:]], [(1, 64, 129), (0, 64, 65, 129)])
        self.assertEqual(verify_basis(c, listing, base), [])

    def test_the_table_of_guigues_and_duquenne_page_8(self):
        # Six subjects and five traits a to e, read as attributes 0 to 4 (their page 8); their minimal nodes,
        # e, ad, bc, bd, cd and bcde, and six implications (their page 16).
        c = Context(5, [[0, 1], [1, 2, 3], [3, 4], [2], [0, 2], [0, 1, 2, 3, 4]])
        listing = concepts(c, None, 100)
        concepts_found = sorted((b, c.extent(b)) for b in listing.intents)
        self.assertEqual(concepts_found, sorted([((), (0, 1, 2, 3, 4, 5)), ((0,), (0, 4, 5)), ((1,), (0, 1, 5)),
                                                 ((2,), (1, 3, 4, 5)), ((3,), (1, 2, 5)), ((0, 1), (0, 5)),
                                                 ((0, 2), (4, 5)), ((1, 2, 3), (1, 5)), ((3, 4), (2, 5)),
                                                 ((0, 1, 2, 3, 4), (5,))]))
        base = implications(c, 2**32 - 1)
        self.assertEqual(sorted(p for p, _ in base.rules), sorted([(4,), (0, 3), (1, 2), (1, 3), (2, 3), (1, 2, 3, 4)]))
        self.assertEqual(len(base), 6)
        self.assertEqual(verify_basis(c, listing, base), [])


class Laws(unittest.TestCase):
    def tables(self):
        for m in range(4):
            for n in range(3):
                for rows in itertools.product(list(itertools.product((0, 1), repeat=m)), repeat=n):
                    yield m, [tuple(a for a in range(m) if r[a]) for r in rows]

    def test_every_small_table_against_the_definitions(self):
        for m, rows in self.tables():
            c = Context(m, rows)
            subsets = [tuple(a for a in range(m) if x >> a & 1) for x in range(1 << m)]
            closed = [b for b in subsets if closure(rows, m, b) == b]
            listing = concepts(c, None, MAX_LISTED)
            # The order: each listed set after the one before, and every closed set once.
            self.assertEqual(sorted(listing.intents), sorted(closed))
            self.assertTrue(all(later(a, b) for a, b in zip(listing.intents, listing.intents[1:])))
            for b in subsets:
                self.assertEqual(c.closure(b), closure(rows, m, b))
                after = [s for s in listing.intents if later(b, s)]
                self.assertEqual(next_intent(c, b), after[0] if after else None)
            base = implications(c, 2**32 - 1)
            for x in subsets:
                self.assertEqual(base.closure(x), c.closure(x))
            for p, q in base.rules:
                self.assertEqual(set(q), set(closure(rows, m, p)) - set(p))
            self.assertEqual(verify_listing(c, listing), [])
            self.assertEqual(verify_basis(c, listing, base), [])

    def test_going_on_changes_nothing(self):
        c = Context(*NINE)
        for j in range(12):
            for k in range(12):
                a = concepts(c, None, j)
                b = concepts(c, a.last, k)
                self.assertEqual(a.intents + b.intents, concepts(c, None, j + k).intents)

    def test_reordering_objects_or_repeating_a_row_changes_no_closed_set_and_no_rule(self):
        m, rows = NINE
        c, d = Context(m, rows), Context(m, [rows[3], rows[0], rows[4], rows[1], rows[2], rows[0]])
        self.assertNotEqual(c.digest(), d.digest())
        self.assertEqual(concepts(c, None, 100), concepts(d, None, 100))
        self.assertEqual(implications(c, 100), implications(d, 100))
        self.assertEqual(implications(c, 100).bytes(), implications(d, 100).bytes())


class Checks(unittest.TestCase):
    def test_a_forged_listing_is_refused_and_a_true_one_passes(self):
        c = Context(*NINE)
        sets = concepts(c, None, MAX_LISTED).intents
        self.assertEqual(verify_listing(c, Listing(5, None, sets)), [])
        for k in range(len(sets)):
            reasons = verify_listing(c, Listing(5, None, sets[:k] + sets[k + 1:]))
            self.assertEqual(reasons == [], k == len(sets) - 1, k)
            self.assertLessEqual(len(reasons), 5)
            self.assertTrue(all(isinstance(r, str) for r in reasons))
        self.assertNotEqual(verify_listing(c, Listing(5, [2], [[1, 2]])), [])
        self.assertEqual(verify_listing(c, Listing(5, [2], [[1], [1, 2]])), [])
        self.assertNotEqual(verify_listing(c, Listing(5, None, [[3], [2]])), [])
        self.assertNotEqual(verify_listing(c, Listing(5, None, [[], [4]])), [])
        self.assertEqual(len(verify_listing(Context(4, []), Listing(5, None, sets))), 1)

    def test_a_forged_basis_is_refused_and_a_true_one_passes(self):
        c = Context(*NINE)
        listing = concepts(c, None, MAX_LISTED)
        rules = implications(c, 100).rules
        self.assertEqual(verify_basis(c, listing, Basis(5, rules)), [])
        for k in range(len(rules)):
            fewer = rules[:k] + rules[k + 1:]
            self.assertNotEqual(verify_basis(c, listing, Basis(5, fewer)), [], k)
            p, q = rules[k]
            if len(q) > 1:
                forged = list(rules)
                forged[k] = (p, q[1:])
                self.assertNotEqual(verify_basis(c, listing, Basis(5, forged)), [])
        more = sorted(rules + (((0, 1, 2, 3), (4,)),), key=lambda r: sum(1 << (4 - a) for a in r[0]))
        reasons = verify_basis(c, listing, Basis(5, more))
        self.assertTrue(0 < len(reasons) <= 8)
        self.assertEqual(len(verify_basis(c, concepts(c, None, 4), Basis(5, rules))), 1)
        self.assertEqual(len(verify_basis(c, listing, Basis(4, []))), 1)


class Refusals(unittest.TestCase):
    def test_the_table_refuses_in_order(self):
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            Context(1025, [])
        self.assertEqual(e.exception.operation, "a table")
        self.assertIn("1025 attributes", e.exception.reason)
        Context(1024, [])
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            Context(0, [[]] * (MAX_LISTED + 1))
        self.assertIn("65537 rows", e.exception.reason)
        Context(0, [[]] * MAX_LISTED)
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            Context(1024, [[]] * 4097)
        self.assertIn("cells", e.exception.reason)
        self.assertEqual(Context(1024, [[]] * 4096).objects, 4096)
        with self.assertRaises(fastwsp.OutsideDomain):
            Context(4, [[4]])  # a member at the capacity, refused by the set
        self.assertEqual(Context(4, [[3, 3]]).row(0), (3,))  # a repeated member taken once
        # A count past the most a table may have is refused without building wide sets first.
        with self.assertRaises(fastwsp.OutsideDomain):
            Context(2**32 - 1, [[0]])
        for bad, error in NOT_COUNTS:
            with self.subTest(bad=bad):
                with self.assertRaises(error):
                    Context(bad, [])
                with self.assertRaises(error):
                    Context(3, [[bad]])

    def test_the_sets_and_counts_of_a_call_are_refused_by_name(self):
        c = Context(*NINE)
        for call in (lambda: c.extent([5]), lambda: c.closure([5]), lambda: next_intent(c, [5]),
                     lambda: concepts(c, [5], 1), lambda: c.intent([5]), lambda: implications(c, 16).closure([5])):
            with self.assertRaises(fastwsp.OutsideDomain):
                call()
        with self.assertRaises(fastwsp.OutsideDomain):
            concepts(c, None, MAX_LISTED + 1)
        with self.assertRaises(fastwsp.OutsideDomain):
            concepts(c, None, 2**64 - 1)
        with self.assertRaises(fastwsp.BudgetSpent) as e:
            implications(c, 0)
        self.assertEqual(e.exception.budget, 0)
        with self.assertRaises(fastwsp.Overflow):
            implications(c, 2**32)
        with self.assertRaises(fastwsp.Overflow):
            implications(c, 2**64 - 1)
        self.assertEqual(len(implications(c, 2**32 - 1)), 5)
        for bad, error in NOT_COUNTS:
            with self.subTest(bad=bad):
                for call in (lambda: concepts(c, None, bad), lambda: implications(c, bad), lambda: c.row(bad),
                             lambda: next_intent(c, [bad])):
                    with self.assertRaises(error):
                        call()

    def test_a_listing_and_a_base_refuse_in_order(self):
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            Listing(1025, None, [])
        self.assertEqual(e.exception.operation, "a listing")
        with self.assertRaises(fastwsp.OutsideDomain):
            Listing(0, None, [[]] * (MAX_LISTED + 1))
        with self.assertRaises(fastwsp.OutsideDomain):
            Listing(3, None, [[1], [2]])
        with self.assertRaises(fastwsp.OutsideDomain):
            Listing(3, [0], [[1]])
        with self.assertRaises(fastwsp.OutsideDomain):
            Listing(3, [3], [])
        listing = Listing(3, [1], [[0]])
        self.assertEqual((listing.after, listing.last, listing.ended, listing.whole), ((1,), (0,), False, False))
        self.assertTrue(repr(listing).startswith("Listing(digest="))
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            Basis(1025, [])
        self.assertEqual(e.exception.operation, "an implication base")
        with self.assertRaises(fastwsp.OutsideDomain) as e:
            Basis(2, [((0,), (1,))] * (MAX_RULES + 1))
        self.assertIn("65537 rules", e.exception.reason)
        for rules in ([((0,), ())], [((0,), (0, 1))], [((0,), (1,)), ((0,), (1,))], [((0,), (1,)), ((1,), (0,))],
                      [((2,), (1,))]):
            with self.assertRaises(fastwsp.OutsideDomain):
                Basis(2, rules)
        base = Basis(2, [((1,), (0,)), ((0,), (1,))])
        self.assertEqual((base.rules, len(base), base.closure([1])), ((((1,), (0,)), ((0,), (1,))), 2, (0, 1)))
        self.assertTrue(repr(base).startswith("Basis(digest="))

    def test_one_object_one_attribute_and_nothing(self):
        has, lacks = Context(1, [[0]]), Context(1, [[]])
        self.assertEqual(concepts(has, None, 9).intents, ((0,),))
        self.assertEqual(implications(has, 2).rules, (((), (0,)),))
        self.assertEqual(concepts(lacks, None, 9).intents, ((), (0,)))
        self.assertEqual(implications(lacks, 2).rules, ())
        nothing = Context(0, [])
        self.assertEqual(concepts(nothing, None, 9).intents, ((),))
        self.assertTrue(concepts(nothing, None, 9).whole)
        self.assertEqual(len(implications(nothing, 1)), 0)
        after_whole = concepts(Context(*NINE), [0, 1, 2, 3, 4], 3)
        self.assertEqual((len(after_whole), after_whole.ended, after_whole.whole), (0, True, False))

    def test_the_longest_listing_and_one_more(self):
        # g with every attribute but g: all 2^m sets are closed; at 16 the whole listing is the longest there can be.
        def all_but(m):
            return Context(m, [[a for a in range(m) if a != g] for g in range(m)])
        c = all_but(16)
        whole = concepts(c, None, MAX_LISTED)
        self.assertEqual((len(whole), whole.whole), (MAX_LISTED, True))
        self.assertEqual(verify_listing(c, whole), [])
        self.assertEqual(Listing(16, None, whole.intents), whole)
        with self.assertRaises(fastwsp.OutsideDomain):
            concepts(c, None, MAX_LISTED + 1)
        c = all_but(17)
        part = concepts(c, None, MAX_LISTED)
        self.assertEqual((len(part), part.ended, part.last), (MAX_LISTED, False, tuple(range(1, 17))))
        self.assertEqual(verify_listing(c, part), [])
        # Its sets as premises, each giving attribute 0: a list of exactly the most rules a base may hold.
        self.assertEqual(len(Basis(17, [(p, (0,)) for p in part.intents])), MAX_RULES)
        rest = concepts(c, part.last, MAX_LISTED)
        self.assertEqual((len(rest), rest.ended, rest.intents[0]), (MAX_LISTED, True, (0,)))
        self.assertEqual(verify_listing(c, rest), [])


if __name__ == "__main__":
    unittest.main()
