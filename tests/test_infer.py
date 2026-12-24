"""fastwsp.know.infer: what follows from if-then rules over atoms, each atom with its stage and its reason; the
canonical bytes, the laws against the plain rounds written here, every refusal by its name, and the check that
accepts one closure and no other."""
import hashlib
import random
import struct
import unittest

import fastwsp
from fastwsp.know.infer import HornClosure, HornRules, horn_check, horn_closure

NONE = 0xFFFFFFFF
TOP, LOW = 2**127 - 1, -2**127
# What is not a whole number in range, with the refusal the reader of a whole number gives it.
NOT_COUNTS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
              (LOW, fastwsp.OutsideDomain), (2**32, fastwsp.Overflow), (TOP, fastwsp.Overflow))

# The worked examples: atoms, the rules as (body, head), stages, reasons, and the lengths and digests of both values.
E1 = (0, [], [], [], 24, "40e30eb2177886d3b1f86fb8f358bddd84119540bd5e89d87416de6580e9ec25",
      24, "8311653955a50dcad56fa6bd1ea75f41bf9afd529725a267c0b4cadffe8a7776")
E2 = (3, [], [0, 0, 0], [None] * 3, 24, "8a89501dd3690f122f425928891791a13709029725dc7da492498bc743d33eaa",
      48, "5dc8f0b3cbecca9f7125d87028928413b4fdf76be6d0eb54af5c6bb94ff5ca17")
E3 = (4, [([], 0), ([0], 1), ([1], 2)], [1, 2, 3, 0], [0, 1, 2, None],
      56, "fd1f1cb05d9aafd935e12ec917cdac69d404dc29fe8abacbf68d0678509660ee",
      56, "883136018da2ec67d7b3c0d7dd8f9d60ed54a367f60ce5b16db5715882e60e89")
E4 = (5, [([], 0), ([], 1), ([0, 1], 2), ([0], 3), ([3], 2), ([0], 4), ([1], 4)], [1, 1, 2, 2, 2], [0, 1, 2, 4, 5],
      104, "d56be2d1c5818585622fba37d661048092fe2e1f25bc765fba02d5a05ef95e2a",
      64, "0c1e3035626685e507fe0bf9e0584ff78ee03f21d70c8d9f3414430f838c013e")
E5 = (2, [([0], 1), ([1], 0)], [0, 0], [None, None],
      48, "d736a63f4d010f2afe2ef8063bada2eb1b9bec5ba8ba6e50743101eeba30a150",
      40, "77d5b6ca6bca2336e310007473d8995e4ba7610941765b3a0b58992d6eab0341")
E6 = (2, [([0, 0], 1), ([0], 1), ([], 0), ([1], 1)], [1, 2], [0, 1],
      56, "3ae5854d545097ca7acac17d9cb307aa36edf9915a953a647e22104412b0bca7",
      40, "a81dd8ac168a7f01fb4bff4ba6ba989af0fc4b4679861206bfd0898ddda5a351")
E7 = (1, [([], 0)], [1], [0], 32, "221c20b5dad3b3303a4cf943998d298e5360160f02a36c06fe1e10b7704a1a25",
      32, "4e9f4d611c7e21e5b05e6b824294144737706bc5e93aa21729f3ac9b4d87a00c")
EXAMPLES = (E1, E2, E3, E4, E5, E6, E7)
E3_RULES = bytes.fromhex("686f726e2d72756c6573203420332032202020202020200a" "0000000000000000"
                         "010000000100000000000000" "020000000100000001000000")
E3_CLOSURE = bytes.fromhex("686f726e2d636c6f7375726520342033202020202020200a" "0100000000000000" "0200000001000000"
                           "0300000002000000" "00000000ffffffff")


def header(word, *numbers):
    """The header line: the word and its numbers, padded so that the line with its line feed fills eights."""
    line = " ".join([word, *map(str, numbers)])
    return (line + " " * (-(len(line) + 1) % 8) + "\n").encode()


def canonical(rules):
    """The rules in the one form: each body ascending without repeats, the rules by (head, body) without repeats."""
    return sorted({(head, tuple(sorted(set(body)))) for body, head in rules})


def rules_bytes(atoms, rules):
    canon = canonical(rules)
    out = header("horn-rules", atoms, len(canon), sum(len(body) for _, body in canon))
    for head, body in canon:
        out += struct.pack(f"<II{len(body)}I", head, len(body), *body)
    return out


def closure_bytes(stages, reasons):
    out = header("horn-closure", len(stages), sum(1 for s in stages if s))
    for stage, reason in zip(stages, reasons):
        out += struct.pack("<II", stage, NONE if reason is None else reason)
    return out


def plain(atoms, rules):
    """The plain rounds: add every head whose body is already in, a round at a time, the least rule taken."""
    canon = canonical(rules)
    stages, reasons, n = [0] * atoms, [None] * atoms, 0
    while True:
        n += 1
        new = {}
        for index, (head, body) in enumerate(canon):
            if not stages[head] and head not in new and all(stages[a] for a in body):
                new[head] = index
        if not new:
            return canon, stages, reasons
        for head, index in new.items():
            stages[head], reasons[head] = n, index


def drawn(rng, atoms, most_rules, most_body):
    """Rules drawn under a seed, facts and rules that hold their own head among them."""
    rules = []
    for _ in range(rng.randrange(most_rules + 1)):
        body = [rng.randrange(atoms) for _ in range(rng.randrange(most_body + 1))]
        rules.append((body, rng.randrange(atoms)))
    return rules


def minstd(seed, atoms, count):
    """Rules from the generator x -> 48271 x mod (2^31 - 1), the same on every surface."""
    x, rules = seed, []

    def step():
        nonlocal x
        x = x * 48271 % 2147483647
        return x

    for _ in range(count):
        body = [step() % atoms for _ in range(step() % 4)]
        rules.append((body, step() % atoms))
    return rules


def read_of(closure):
    return [closure.stage(a) for a in range(closure.atoms())], [closure.reason(a) for a in range(closure.atoms())]


def refusal(test, call, *words):
    with test.assertRaises(fastwsp.OutsideDomain) as caught:
        call()
    for word in words:
        test.assertIn(word, str(caught.exception))
    return caught.exception


class Rules(unittest.TestCase):
    def test_the_worked_examples_have_their_bytes_and_digests(self):
        for atoms, rules, _, _, size, digest, _, _ in EXAMPLES:
            value = HornRules(atoms, rules)
            data = value.bytes()
            self.assertIsInstance(data, bytes)
            self.assertEqual((value.atoms(), len(data), value.digest()), (atoms, size, digest))
            self.assertEqual((data, hashlib.sha256(data).hexdigest()), (rules_bytes(atoms, rules), digest))
        self.assertEqual(HornRules(4, E3[1]).bytes(), E3_RULES)
        self.assertEqual(HornRules(0, []).bytes().hex(), "686f726e2d72756c6573203020302030202020202020200a")

    def test_the_rules_are_read_in_the_canonical_order(self):
        rules = HornRules(5, E4[1])
        self.assertEqual(len(rules), 7)
        self.assertEqual([rules.rule(i) for i in range(7)],
                         [([], 0), ([], 1), ([0, 1], 2), ([3], 2), ([0], 3), ([0], 4), ([1], 4)])
        body, head = rules.rule(2)
        self.assertIsInstance(body, list)
        self.assertIsInstance(head, int)
        self.assertEqual((rules.rule(7), rules.rule(2**63), len(HornRules(3, []))), (None, None, 0))
        self.assertEqual([HornRules(2, E6[1]).rule(i) for i in range(4)], [([], 0), ([0], 1), ([1], 1), None])
        self.assertIn("d56be2d1", repr(rules))
        for bad, refused in NOT_COUNTS:
            if bad != 2**32:
                with self.assertRaises(refused, msg=bad):
                    rules.rule(bad)

    def test_one_form_whatever_the_order_and_the_repeats(self):
        atoms, rules = E4[0], E4[1]
        again = [(body[::-1] + body, head) for body, head in reversed(rules)] + rules
        a, b = HornRules(atoms, rules), HornRules(atoms, again)
        self.assertEqual((a, a.bytes(), a.digest()), (b, b.bytes(), b.digest()))
        self.assertEqual(horn_closure(b).digest(), E4[7])
        self.assertNotEqual(a, HornRules(atoms, rules[:-1]))
        self.assertNotEqual(a, HornRules(atoms + 1, rules))
        self.assertEqual(HornRules(2, iter([((0, 0), 1), (iter([0]), 1)])), HornRules(2, [([0], 1)]))
        rng = random.Random(20261224)
        for _ in range(200):
            atoms = rng.randrange(1, 7)
            rules = drawn(rng, atoms, 8, 3)
            mixed = rules + rules[: rng.randrange(len(rules) + 1)]
            rng.shuffle(mixed)
            mixed = [(rng.sample(body, len(body)) + body[:1], head) for body, head in mixed]
            a, b = HornRules(atoms, rules), HornRules(atoms, mixed)
            self.assertEqual((a, a.bytes(), a.digest()), (b, b.bytes(), b.digest()))
            self.assertEqual(a.bytes(), rules_bytes(atoms, rules))
            self.assertEqual(horn_closure(a).digest(), horn_closure(b).digest())

    def test_bytes_read_back_and_only_canonical_bytes_are_read(self):
        for atoms, rules, *_ in EXAMPLES:
            value = HornRules(atoms, rules)
            back = HornRules.read(value.bytes())
            self.assertEqual((back, back.bytes()), (value, value.bytes()))
        swapped = E3_RULES[:24] + E3_RULES[:32][24:] + E3_RULES[44:56] + E3_RULES[32:44]
        self.assertEqual(len(swapped), 56)
        for bad in (b"", E3_RULES[:-1], E3_RULES + b"\0", swapped, header("horn-rules", "04", 3, 2) + E3_RULES[24:],
                    b"horn-rules 4 3 2\n" + E3_RULES[24:], b"horn-rule  4 3 2       \n" + E3_RULES[24:],
                    header("horn-rules", 4, 3, 3) + E3_RULES[24:], header("horn-rules", 2, 3, 2) + E3_RULES[24:],
                    header("horn-rules", 4194305, 0, 0), header("horn-rules", 1, 16777216, 1),
                    header("horn-rules", 2, 1, 2) + struct.pack("<IIII", 0, 2, 1, 0),
                    header("horn-rules", 2, 1, 2) + struct.pack("<IIII", 0, 2, 1, 1),
                    header("horn-rules", 2, 2, 0) + struct.pack("<IIII", 0, 0, 0, 0)):
            refusal(self, lambda bad=bad: HornRules.read(bad), "infer::HornRules::read")
        self.assertEqual(HornRules.read(header("horn-rules", 4194304, 0, 0)).atoms(), 4194304)

    def test_what_the_rules_refuse(self):
        refusal(self, lambda: HornRules(4194305, []), "infer::HornRules::new", "2^22")
        self.assertEqual((HornRules(4194304, []).atoms(), len(HornRules(4194304, []))), (4194304, 0))
        for atoms, rules in ((2, [([], 2)]), (0, [([], 0)]), (2, [([2**32 - 1], 0)]), (2, [([0, 2], 0)]),
                             (2, [([], 2**32 - 1)])):
            refusal(self, lambda: HornRules(atoms, rules), "infer::HornRules::new", "not below")
        for bad, refused in NOT_COUNTS:
            for call in (lambda: HornRules(bad, []), lambda: HornRules(3, [([bad], 0)]),
                         lambda: HornRules(3, [([], bad)])):
                with self.assertRaises(refused, msg=bad):
                    call()

    def test_the_most_occurrences_are_taken_and_one_more_is_refused(self):
        body = [0] * (2**24 - 1)
        self.assertEqual(HornRules(1, [(body, 0)]), HornRules(1, [([0], 0)]))
        body.append(0)
        refusal(self, lambda: HornRules(1, [(body, 0)]), "infer::HornRules::new", "2^24")
        del body
        facts = [([], 0)] * 2**24
        self.assertEqual(HornRules(1, facts), HornRules(1, [([], 0)]))
        facts.append(([], 0))
        refusal(self, lambda: HornRules(1, facts), "infer::HornRules::new", "2^24")
        # The count is the first refusal the rules give: a head out of range past it is never reached.
        facts.append(([], 7))
        refusal(self, lambda: HornRules(1, facts), "infer::HornRules::new", "2^24")


class Closure(unittest.TestCase):
    def test_the_worked_examples_have_their_stages_reasons_bytes_and_digests(self):
        for atoms, rules, stages, reasons, _, _, size, digest in EXAMPLES:
            value = HornRules(atoms, rules)
            closure = horn_closure(value)
            data = closure.bytes()
            self.assertIsInstance(data, bytes)
            self.assertEqual(read_of(closure), (stages, reasons))
            self.assertEqual((closure.atoms(), closure.count()), (atoms, sum(1 for s in stages if s)))
            self.assertEqual(closure.derived(), [a for a in range(atoms) if stages[a]])
            self.assertEqual([closure.follows(a) for a in range(atoms)], [s > 0 for s in stages])
            self.assertEqual((len(data), closure.digest(), data), (size, digest, closure_bytes(stages, reasons)))
            self.assertEqual(hashlib.sha256(data).hexdigest(), digest)
            self.assertIsNone(horn_check(value, closure))
            self.assertEqual(plain(atoms, rules)[1:], (stages, reasons))
        self.assertEqual(horn_closure(HornRules(4, E3[1])).bytes(), E3_CLOSURE)
        self.assertEqual(horn_closure(HornRules(1, E7[1])).bytes().hex(),
                         "686f726e2d636c6f7375726520312031202020202020200a0100000000000000")
        self.assertIn("88313601", repr(horn_closure(HornRules(4, E3[1]))))
        self.assertIs(type(horn_closure(HornRules(4, E3[1])).follows(0)), bool)
        with self.assertRaises(TypeError):
            HornClosure()

    def test_the_derivations_of_the_worked_examples(self):
        def derivation(example, atom):
            rules = HornRules(example[0], example[1])
            return horn_closure(rules).derivation(rules, atom)

        self.assertEqual((derivation(E3, 2), derivation(E3, 3)), ([0, 1, 2], []))
        self.assertEqual((derivation(E4, 2), derivation(E4, 4)), ([0, 1, 2], [0, 5]))
        self.assertEqual((derivation(E6, 1), derivation(E7, 0), derivation(E5, 0)), ([0, 1], [0], []))

    def test_a_chain_of_65536_atoms_and_the_largest_universe(self):
        n = 65536
        chain = [([], 0)] + [([i - 1], i) for i in range(1, n)]
        rules = HornRules(n, chain)
        closure = horn_closure(rules)
        self.assertEqual((len(rules.bytes()), rules.digest()),
                         (786460, "e7d9eaaaf328abb9df771df21bb71622e951b9aa2f7db3543884a7cebb746b4f"))
        self.assertEqual((len(closure.bytes()), closure.digest()),
                         (524320, "634a15ed89663291b07737d8b918357c04d89eeb304462890a4f37902378df3c"))
        self.assertEqual((closure.count(), closure.stage(n - 1), closure.reason(n - 1)), (n, n, n - 1))
        self.assertEqual(closure.derivation(rules, n - 1), list(range(n)))
        self.assertIsNone(horn_check(rules, closure))
        self.assertEqual(HornClosure.read(closure.bytes()), closure)
        widest = HornRules(2**22, [([], 2**22 - 1), ([2**22 - 1], 0)])
        closure = horn_closure(widest)
        self.assertEqual((closure.atoms(), closure.derived(), closure.stage(0), closure.reason(2**22 - 1)),
                         (2**22, [0, 2**22 - 1], 2, 1))
        self.assertEqual(len(closure.bytes()), 24 + 8 * 2**22)
        self.assertIsNone(horn_check(widest, closure))
        self.assertEqual(closure.derivation(widest, 0), [1, 0])

    def test_the_laws_against_the_plain_rounds(self):
        rng = random.Random(1984)
        for trial in range(400):
            atoms = rng.randrange(1, 8)
            given = drawn(rng, atoms, 10, 3)
            rules = HornRules(atoms, given)
            closure = horn_closure(rules)
            canon, stages, reasons = plain(atoms, given)
            # Least: the stages and reasons of the plain rounds, and so the bytes.
            self.assertEqual(read_of(closure), (stages, reasons), given)
            self.assertEqual(closure.bytes(), closure_bytes(stages, reasons))
            self.assertEqual([rules.rule(i) for i in range(len(rules))], [(list(b), h) for h, b in canon])
            for atom in closure.derived():
                body, head = rules.rule(closure.reason(atom))
                # Sound, and a rule that holds its own head is never a reason.
                self.assertEqual(head, atom)
                self.assertNotIn(atom, body)
                self.assertTrue(all(0 < closure.stage(a) < closure.stage(atom) for a in body))
            for head, body in canon:
                # Closed.
                self.assertTrue(stages[head] or not all(stages[a] for a in body))
            # One fixed point, whatever the order of arrival.
            shuffled = rng.sample(given, len(given))
            self.assertEqual(horn_closure(HornRules(atoms, shuffled)).digest(), closure.digest())
            # One certificate, and bytes that read back.
            self.assertIsNone(horn_check(rules, closure))
            self.assertEqual(HornClosure.read(closure.bytes()), closure)
            # Derivation: empty exactly where the atom does not follow, no repeat, each body given before.
            for atom in range(atoms):
                steps = closure.derivation(rules, atom)
                self.assertEqual(bool(steps), stages[atom] > 0)
                self.assertEqual(len(set(steps)), len(steps))
                self.assertLessEqual(len(steps), closure.count())
                given_before = set()
                for index in steps:
                    body, head = rules.rule(index)
                    self.assertTrue(set(body) <= given_before)
                    given_before.add(head)
                if steps:
                    self.assertEqual(steps[-1], reasons[atom])
            # Monotone: more rules never remove an atom and never raise a stage.
            more = horn_closure(HornRules(atoms, given + drawn(rng, atoms, 4, 2)))
            for atom in closure.derived():
                self.assertTrue(0 < more.stage(atom) <= stages[atom])
            # Idempotent: what follows, added as facts, follows in round 1 and nothing else follows.
            facts = horn_closure(HornRules(atoms, given + [([], a) for a in closure.derived()]))
            self.assertEqual(facts.derived(), closure.derived())
            self.assertEqual({facts.stage(a) for a in facts.derived()} - {1}, set())

    def test_seeded_rules_give_the_digests_every_surface_gives(self):
        found = []
        for seed, atoms, count in ((1, 8, 12), (20261224, 64, 200), (48271, 1000, 3000)):
            rules = HornRules(atoms, minstd(seed, atoms, count))
            closure = horn_closure(rules)
            self.assertIsNone(horn_check(rules, closure))
            found.append((rules.digest(), closure.digest(), closure.count()))
        self.assertEqual(found, SEEDED)

    def test_bytes_read_back_and_only_what_bytes_writes_is_read(self):
        for stages, reasons in (([0, 2, 3, 0], [None, 1, 2, None]), ([1, 2], [0, 1]), ([4, 4, 4, 4], [2**24 - 1] * 4)):
            data = closure_bytes(stages, reasons)
            closure = HornClosure.read(data)
            self.assertEqual((closure.bytes(), read_of(closure)), (data, (stages, reasons)))
        five = E3_CLOSURE[:24] + struct.pack("<I", 5) + E3_CLOSURE[28:]
        for bad in (b"", E3_CLOSURE[:-1], E3_CLOSURE + b"\0", E3_CLOSURE[:-4] + bytes(4), five,
                    header("horn-closure", 4, 2) + E3_CLOSURE[24:], header("horn-closure", "04", 3) + E3_CLOSURE[24:],
                    b"horn-closure 4 3\n" + E3_CLOSURE[24:], header("horn-closures", 4, 3) + E3_CLOSURE[24:],
                    closure_bytes([1], [None]), closure_bytes([1], [2**24]), closure_bytes([0], [0]),
                    closure_bytes([2], [0]), header("horn-closure", 4194305, 0) + bytes(8 * 4194305)):
            refusal(self, lambda bad=bad: HornClosure.read(bad), "infer::HornClosure::read")

    def test_an_atom_that_is_not_there_is_refused(self):
        rules = HornRules(4, E3[1])
        closure = horn_closure(rules)
        for name, call in (("follows", closure.follows), ("stage", closure.stage), ("reason", closure.reason),
                           ("derivation", lambda atom: closure.derivation(rules, atom))):
            for atom in (4, 2**32 - 1):
                refusal(self, lambda: call(atom), f"infer::HornClosure::{name}")
            for bad, refused in NOT_COUNTS:
                with self.assertRaises(refused, msg=(name, bad)):
                    call(bad)
        empty = horn_closure(HornRules(0, []))
        refusal(self, lambda: empty.follows(0), "infer::HornClosure::follows")

    def test_a_derivation_ends_on_a_closure_that_is_not_of_these_rules(self):
        e3, e5 = HornRules(4, E3[1]), HornRules(2, E5[1])
        refusal(self, lambda: horn_closure(e3).derivation(e5, 0), "infer::HornClosure::derivation")
        each_from_the_other = HornClosure.read(closure_bytes([1, 2], [0, 1]))
        for atom in (0, 1):
            refusal(self, lambda: each_from_the_other.derivation(e5, atom), "infer::HornClosure::derivation")
        no_fact = HornClosure.read(closure_bytes([0, 2, 3, 0], [None, 1, 2, None]))
        refusal(self, lambda: no_fact.derivation(e3, 2), "infer::HornClosure::derivation")
        self.assertEqual(no_fact.derivation(e3, 0), [])
        for stages, reasons in (([1, 2, 3, 0], [0, 1, 7, None]), ([1, 2, 3, 0], [0, 1, 1, None])):
            forged = HornClosure.read(closure_bytes(stages, reasons))
            refusal(self, lambda: forged.derivation(e3, 2), "infer::HornClosure::derivation")


class Check(unittest.TestCase):
    def test_each_forged_closure_is_refused_by_its_test(self):
        e2, e3, e4, e5 = (HornRules(e[0], e[1]) for e in (E2, E3, E4, E5))
        forged = ((e5, [1, 2], [0, 1], "well founded"), (e3, [1, 2, 0, 0], [0, 1, None, None], "closed and least"),
                  (e4, [1, 1, 2, 2, 2], [0, 1, 2, 4, 6], "closed and least"),
                  (e4, [1, 1, 2, 2, 2], [0, 1, 3, 4, 5], "well founded"),
                  (e3, [1, 2, 4, 0], [0, 1, 2, None], "well founded"),
                  (e3, [1, 2, 3, 0], [0, 2, 2, None], "membership"),
                  (e3, [1, 2, 3, 0], [0, 3, 2, None], "membership"),
                  (e3, [1, 2, 3, 1], [0, 1, 2, 0], "membership"))
        for rules, stages, reasons, test in forged:
            closure = HornClosure.read(closure_bytes(stages, reasons))
            refusal(self, lambda: horn_check(rules, closure), "infer::horn_check", test)
            self.assertNotEqual(closure, horn_closure(rules))
        refusal(self, lambda: horn_check(e3, horn_closure(e2)), "infer::horn_check", "same universe")
        doubled = HornRules(5, [(body, head) for body, head in reversed(E4[1])] * 2)
        self.assertIsNone(horn_check(doubled, horn_closure(e4)))

    def test_only_the_true_closure_passes_among_its_neighbours(self):
        for example in (E3, E4, E6):
            atoms, given, stages, reasons = example[:4]
            rules = HornRules(atoms, given)
            passed = 0
            for atom in range(atoms):
                for stage in range(9):
                    for reason in (None, *range(9)):
                        s, r = list(stages), list(reasons)
                        s[atom], r[atom] = stage, reason
                        try:
                            closure = HornClosure.read(closure_bytes(s, r))
                            horn_check(rules, closure)
                        except fastwsp.OutsideDomain:
                            self.assertNotEqual((s, r), (stages, reasons))
                            continue
                        self.assertEqual((s, r), (stages, reasons))
                        passed += 1
            self.assertEqual(passed, atoms)

    def test_every_closure_of_two_atoms_is_accepted_exactly_when_it_is_the_true_one(self):
        rng = random.Random(7)
        for _ in range(60):
            given = drawn(rng, 2, 4, 2)
            rules = HornRules(2, given)
            true = horn_closure(rules)
            accepted = []
            for s0 in range(3):
                for s1 in range(3):
                    for r0 in (None, *range(len(rules) + 1)):
                        for r1 in (None, *range(len(rules) + 1)):
                            try:
                                closure = HornClosure.read(closure_bytes([s0, s1], [r0, r1]))
                                horn_check(rules, closure)
                            except fastwsp.OutsideDomain:
                                continue
                            accepted.append(closure)
            self.assertEqual(accepted, [true], given)


# The digests of the rules of `minstd` and of what follows from them, with how many atoms follow.
SEEDED = [
    ("1207508a4293b7a82655b6d56a05673f5d99d880126880854afec7538045af65",
     "805701390bb5539d77daa07f96d84c8bf922564a5f656d55d7167989e09093cd", 4),
    ("4bbfa195972af1905a1d00808641c82fcff00dc14fa29cbc8eb1ea68c34ab5ee",
     "ca392dbdb373bd3edca9e75618bb084baf73e13b16c95149be24007b8cc88fd1", 59),
    ("872cefd9343e6baf65e484dc37952d75a49cf202bfd70ee370c103c946e43710",
     "eacf49b9d13d5c3e81aebf3878d0e6592c497e3324e60cdf6da6c90a521a1767", 931),
]


if __name__ == "__main__":
    unittest.main()
