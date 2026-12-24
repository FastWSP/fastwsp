"""The infer module against a plain reference written apart (`tests/reference/infer.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small set of rules, with the reference's
rules, stages, reasons and derivations and their bytes beside the package's. Forged closures, built as bytes by the
reference and read back by the package: each is refused, by the reader where it is no value at all and by the check
where it is a value that is not the true one, by the test the reference names, and beside each group the true
closure, which the check accepts. And values read from forged bytes, asked every question they answer: none may
fail in any way but a typed refusal.
"""
import importlib.util
import itertools
import random
import struct
import unittest
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.know.infer import HornClosure, HornRules, horn_check, horn_closure

_spec = importlib.util.spec_from_file_location("infer_reference", Path(__file__).parent / "reference" / "infer.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

# The worked examples of the design: atoms, rules as (body, head), and the digests of the rules and of the closure.
E3 = (4, [([], 0), ([0], 1), ([1], 2)],
      "fd1f1cb05d9aafd935e12ec917cdac69d404dc29fe8abacbf68d0678509660ee",
      "883136018da2ec67d7b3c0d7dd8f9d60ed54a367f60ce5b16db5715882e60e89")
E4 = (5, [([], 0), ([], 1), ([0, 1], 2), ([0], 3), ([3], 2), ([0], 4), ([1], 4)],
      "d56be2d1c5818585622fba37d661048092fe2e1f25bc765fba02d5a05ef95e2a",
      "0c1e3035626685e507fe0bf9e0584ff78ee03f21d70c8d9f3414430f838c013e")
E5 = (2, [([0], 1), ([1], 0)],
      "d736a63f4d010f2afe2ef8063bada2eb1b9bec5ba8ba6e50743101eeba30a150",
      "77d5b6ca6bca2336e310007473d8995e4ba7610941765b3a0b58992d6eab0341")
E6 = (2, [([0, 0], 1), ([0], 1), ([], 0), ([1], 1)],
      "3ae5854d545097ca7acac17d9cb307aa36edf9915a953a647e22104412b0bca7",
      "a81dd8ac168a7f01fb4bff4ba6ba989af0fc4b4679861206bfd0898ddda5a351")
E2 = (3, [], "8a89501dd3690f122f425928891791a13709029725dc7da492498bc743d33eaa",
      "5dc8f0b3cbecca9f7125d87028928413b4fdf76be6d0eb54af5c6bb94ff5ca17")


def small_rules(atoms, widest):
    """Every rule over the atoms whose body has at most `widest` atoms, as (body, head)."""
    bodies = [list(b) for k in range(widest + 1) for b in itertools.combinations(range(atoms), k)]
    return [(body, head) for head in range(atoms) for body in bodies]


def beside(atoms, rules):
    """The package's rules and closure, held to the reference's to the byte; with the reference's own values."""
    canon = ref.canonical(atoms, rules)
    stage, reason = ref.rounds(atoms, canon)
    built = HornRules(atoms, rules)
    closure = horn_closure(built)
    if built.bytes() != ref.rules_bytes(atoms, canon):
        raise AssertionError(f"the rules of {atoms} atoms, {rules}")
    if closure.bytes() != ref.closure_bytes(stage, reason):
        raise AssertionError(f"the closure of {atoms} atoms, {rules}")
    return built, closure, canon, stage, reason


def every_set(atoms, widest, most):
    """Every set of up to `most` small rules, handed in backwards: bytes, the check, and every derivation."""
    pool, sets = small_rules(atoms, widest), 0
    for k in range(most + 1):
        for chosen in itertools.combinations(pool, k):
            sets += 1
            rules = [(body[::-1], head) for body, head in reversed(chosen)]
            built, closure, canon, stage, reason = beside(atoms, rules)
            horn_check(built, closure)
            for a in range(atoms):
                if closure.derivation(built, a) != ref.derivation(atoms, canon, stage, reason, a):
                    raise AssertionError(f"the derivation of {a} from {rules}")
    return sets


def raw(cells):
    """The bytes of a closure written from (stage, reason) cells as they are, the count true to the stages."""
    return ref.header("horn-closure", len(cells), sum(1 for s, _ in cells if s != 0)) + b"".join(
        struct.pack("<II", s, ref.NO_REASON if r is None else r) for s, r in cells
    )


def cells(top_stage, top_reason, held_only):
    """The cells an atom can be given: all the type holds up to the tops and, unless `held_only`, the others too."""
    out = [(0, None)] + [(s, r) for s in range(1, top_stage + 1) for r in range(top_reason + 1)]
    if not held_only:
        out += [(0, r) for r in range(top_reason + 1)] + [(s, None) for s in range(1, top_stage + 1)]
    return out


class Small(unittest.TestCase):
    def test_the_reference_gives_the_worked_examples(self):
        for atoms, rules, rules_digest, closure_digest in (E2, E3, E4, E5, E6):
            canon = ref.canonical(atoms, rules)
            self.assertEqual(ref.digest(ref.rules_bytes(atoms, canon)), rules_digest)
            self.assertEqual(ref.digest(ref.closure_bytes(*ref.rounds(atoms, canon))), closure_digest)
            built, closure, _, _, _ = beside(atoms, rules)
            self.assertEqual((built.digest(), closure.digest()), (rules_digest, closure_digest))
        canon = ref.canonical(*E4[:2])
        stage, reason = ref.rounds(5, canon)
        self.assertEqual((stage, reason), ([1, 1, 2, 2, 2], [0, 1, 2, 4, 5]))
        self.assertEqual(ref.derivation(5, canon, stage, reason, 2), [0, 1, 2])
        self.assertEqual(ref.derivation(5, canon, stage, reason, 4), [0, 5])

    def test_every_set_of_up_to_three_rules_over_five_atoms(self):
        self.assertEqual(len(small_rules(5, 2)), 80)
        self.assertEqual(every_set(5, 2, 3), 85_401)

    def test_every_set_of_up_to_four_rules_over_three_atoms(self):
        self.assertEqual(every_set(3, 2, 4), 1 + 21 + 210 + 1_330 + 5_985)

    def test_seeded_sets_of_four_to_six_rules_over_five_atoms(self):
        pool, rng = small_rules(5, 2), random.Random(20261224)
        for k in (4, 5, 6):
            for _ in range(2_000):
                rules = rng.sample(pool, k)
                built, closure, canon, stage, reason = beside(5, rules)
                horn_check(built, closure)
                for a in range(5):
                    self.assertEqual(closure.derivation(built, a), ref.derivation(5, canon, stage, reason, a))

    def test_seeded_rules_with_repeats_answer_every_question_as_the_reference(self):
        rng = random.Random(7)
        for _ in range(400):
            atoms = rng.randrange(1, 40)
            rules = [([rng.randrange(atoms) for _ in range(rng.choice((0, 0, 1, 1, 2, 3, 5)))], rng.randrange(atoms))
                     for _ in range(rng.randrange(0, 80))]
            rules += rng.sample(rules, len(rules) // 3)
            built, closure, canon, stage, reason = beside(atoms, rules)
            self.assertEqual((built.atoms(), len(built)), (atoms, len(canon)))
            for index, (head, body) in enumerate(canon):
                self.assertEqual(built.rule(index), (list(body), head))
            self.assertIsNone(built.rule(len(canon)))
            self.assertEqual(HornRules.read(built.bytes()), built)
            self.assertEqual(HornClosure.read(closure.bytes()), closure)
            self.assertEqual(closure.atoms(), atoms)
            self.assertEqual(closure.count(), sum(1 for s in stage if s != 0))
            self.assertEqual(closure.derived(), [a for a in range(atoms) if stage[a] != 0])
            for a in range(atoms):
                self.assertEqual((closure.follows(a), closure.stage(a), closure.reason(a)),
                                 (stage[a] != 0, stage[a], reason[a]))
                self.assertEqual(closure.derivation(built, a), ref.derivation(atoms, canon, stage, reason, a))
            self.assertIsNone(horn_check(built, closure))
            self.assertIsNone(ref.failing(atoms, canon, stage, reason))

    def test_a_rule_index_past_every_list_is_absent(self):
        built = HornRules(*E3[:2])
        self.assertEqual(built.rule(2), ([1], 2))
        for index in (3, 2**24, 2**32 - 1, 2**32, 2**32 + 2, 2**53 - 1, 2**64 - 1):
            self.assertIsNone(built.rule(index), index)
        with self.assertRaises(Overflow):
            built.rule(2**64)
        for bad in (-1, 1.5, True):
            with self.assertRaises(OutsideDomain, msg=bad):
                built.rule(bad)

    def test_rules_are_refused_exactly_where_the_reference_refuses(self):
        rng, refused = random.Random(11), 0
        for _ in range(3_000):
            atoms = rng.randrange(0, 6)
            pick = lambda: rng.choice((rng.randrange(0, 7), rng.randrange(0, 7), atoms, 2**32 - 1))  # noqa: E731
            rules = [([pick() for _ in range(rng.randrange(0, 3))], pick()) for _ in range(rng.randrange(0, 3))]
            try:
                canon = ref.canonical(atoms, rules)
            except ref.Refusal:
                refused += 1
                with self.assertRaises(OutsideDomain, msg=(atoms, rules)):
                    HornRules(atoms, rules)
            else:
                self.assertEqual(HornRules(atoms, rules).bytes(), ref.rules_bytes(atoms, canon), (atoms, rules))
        self.assertGreater(refused, 500)
        self.assertLess(refused, 2_900)


class Forged(unittest.TestCase):
    def judged(self, built, canon, data, true):
        """What the package makes of closure bytes, held to the reference: unread, the failing test, or passed."""
        try:
            stage, reason = ref.read_closure(data)
        except ref.Refusal:
            with self.assertRaises(OutsideDomain, msg=data):
                HornClosure.read(data)
            return "unread"
        claimed = HornClosure.read(data)
        self.assertEqual(claimed.bytes(), data)
        self.asked(built, canon, claimed, stage, reason)
        expected = ref.failing(built.atoms(), canon, stage, reason)
        try:
            horn_check(built, claimed)
        except OutsideDomain as refusal:
            self.assertIsNotNone(expected, (data, str(refusal)))
            test, at = expected
            where = ": same universe: " if at is None else rf": {test}: (atom|rule) {at}\b"
            self.assertRegex(str(refusal), where, data)
            self.assertNotEqual((stage, reason), true, data)
            return expected[0]
        self.assertIsNone(expected, data)
        self.assertEqual((stage, reason), true, data)
        return "passed"

    def asked(self, built, canon, claimed, stage, reason):
        """A closure read from bytes answers every question with a value or a typed refusal, as the reference."""
        atoms = len(stage)
        self.assertEqual((claimed.atoms(), claimed.count()), (atoms, sum(1 for s in stage if s != 0)))
        self.assertEqual(claimed.derived(), [a for a in range(atoms) if stage[a] != 0])
        for a in range(atoms + 2):
            if a < atoms:
                self.assertEqual((claimed.follows(a), claimed.stage(a), claimed.reason(a)),
                                 (stage[a] != 0, stage[a], reason[a]))
            else:
                for ask in (claimed.follows, claimed.stage, claimed.reason):
                    with self.assertRaises(OutsideDomain):
                        ask(a)
            try:
                expected = ref.derivation(built.atoms(), canon, stage, reason, a)
            except ref.Refusal:
                with self.assertRaises(OutsideDomain, msg=(stage, reason, a)):
                    claimed.derivation(built, a)
            else:
                self.assertEqual(claimed.derivation(built, a), expected, (stage, reason, a))

    def test_the_named_forgeries_are_refused_by_the_named_tests(self):
        e2, e3, e4, e5 = (HornRules(e[0], e[1]) for e in (E2, E3, E4, E5))
        c2, c3, c4, c5 = (ref.canonical(e[0], e[1]) for e in (E2, E3, E4, E5))
        forgeries = (
            (e5, c5, [(1, 0), (2, 1)], "well founded"),
            (e3, c3, [(1, 0), (2, 1), (0, None), (0, None)], "closed and least"),
            (e4, c4, [(1, 0), (1, 1), (2, 2), (2, 4), (2, 6)], "closed and least"),
            (e4, c4, [(1, 0), (1, 1), (2, 3), (2, 4), (2, 5)], "well founded"),
            (e3, c3, [(1, 0), (2, 1), (4, 2), (0, None)], "well founded"),
            (e3, c3, [(1, 0), (2, 2), (3, 2), (0, None)], "membership"),
            (e3, c3, [(1, 0), (2, 3), (3, 2), (0, None)], "membership"),
            (e3, c3, [(1, 0), (2, 1), (3, 2), (1, 0)], "membership"),
            (e3, c3, [(0, None)] * 3, "same universe"),
        )
        for built, canon, forged, test in forgeries:
            true = ref.rounds(built.atoms(), canon)
            self.assertEqual(self.judged(built, canon, raw(forged), true), test, forged)
        # The control: the true closure of the fourth example, against its rules handed in reversed and doubled.
        doubled = HornRules(5, E4[1][::-1] + E4[1])
        true = ref.rounds(5, c4)
        self.assertEqual(self.judged(doubled, c4, ref.closure_bytes(*true), true), "passed")
        self.assertEqual(ref.digest(ref.closure_bytes(*true)), E4[3])
        del e2, c2

    def test_every_closure_of_three_atoms_against_every_two_rules(self):
        grid = [list(c) for c in itertools.product(cells(3, 2, True), repeat=3)]
        self.assertEqual(len(grid), 1_000)
        claims = [([s for s, _ in c], [r for _, r in c], HornClosure.read(raw(c))) for c in grid]
        pool, pairs, passed = small_rules(3, 2), 0, 0
        for k in range(3):
            for chosen in itertools.combinations(pool, k):
                built, _, canon, stage, reason = beside(3, list(chosen))
                for claimed_stage, claimed_reason, claimed in claims:
                    pairs += 1
                    expected = ref.failing(3, canon, claimed_stage, claimed_reason)
                    try:
                        horn_check(built, claimed)
                    except OutsideDomain as refusal:
                        if expected is None or f": {expected[0]}: " not in str(refusal):
                            self.fail((chosen, claimed_stage, claimed_reason, str(refusal), expected))
                    else:
                        passed += 1
                        if expected is not None or (claimed_stage, claimed_reason) != (stage, reason):
                            self.fail((chosen, claimed_stage, claimed_reason, expected))
        self.assertEqual(pairs, 232_000)
        self.assertEqual(passed, 232)

    def test_every_closure_of_two_atoms_answers_every_question_as_the_reference(self):
        grid = [list(c) for c in itertools.product(cells(2, 3, True), repeat=2)]
        pool = small_rules(2, 2)
        for k in range(4):
            for chosen in itertools.combinations(pool, k):
                built, _, canon, stage, reason = beside(2, list(chosen))
                verdicts = [self.judged(built, canon, raw(claim), (stage, reason)) for claim in grid]
                self.assertEqual(verdicts.count("passed"), 1, chosen)

    def test_the_worked_examples_changed_at_one_atom_and_at_two(self):
        for atoms, rules, _, _ in (E3, E4, E6):
            built, _, canon, stage, reason = beside(atoms, rules)
            true = list(zip(stage, reason))
            seen = {"passed": 0}
            for a in range(atoms):
                for cell in cells(8, 8, False):
                    claim = true[:a] + [cell] + true[a + 1 :]
                    verdict = self.judged(built, canon, raw(claim), (stage, reason))
                    seen[verdict] = seen.get(verdict, 0) + 1
            self.assertEqual(seen["passed"], atoms)  # the true one, met once for each atom
            self.assertGreater(seen["unread"], 0)
            for a, b in itertools.combinations(range(atoms), 2):
                for first in cells(4, 7, True):
                    for second in cells(4, 7, True):
                        claim = list(true)
                        claim[a], claim[b] = first, second
                        verdict = self.judged(built, canon, raw(claim), (stage, reason))
                        self.assertEqual(verdict == "passed", claim == true, claim)

    def test_a_closure_over_fewer_or_more_atoms_is_refused(self):
        for atoms, rules, _, _ in (E3, E4, E6):
            built, _, canon, stage, reason = beside(atoms, rules)
            true = list(zip(stage, reason))
            for claim in (true[:-1], true + [(0, None)], true + [(1, 0)], []):
                self.assertEqual(self.judged(built, canon, raw(claim), (stage, reason)), "same universe", claim)


class Bytes(unittest.TestCase):
    VALUES = (0x00, 0x01, 0x02, 0x03, 0x0A, 0x20, 0x30, 0x31, 0x39, 0x7F, 0x80, 0xFF)

    def near(self, data):
        """Byte strings one change away: each byte given other values, dropped or doubled, and every prefix."""
        for at in range(len(data)):
            for value in self.VALUES:
                if value != data[at]:
                    yield data[:at] + bytes([value]) + data[at + 1 :]
            yield data[:at] + data[at + 1 :]
            yield data[:at] + data[at : at + 1] + data[at:]
            yield data[:at]
        yield data + b"\x00"
        yield data + data

    def test_rules_one_change_away_are_read_exactly_where_the_reference_reads_them(self):
        for atoms, rules, _, _ in (E3, E4, E6, E2):
            true = ref.rules_bytes(atoms, ref.canonical(atoms, rules))
            read = 0
            for data in itertools.chain([true], self.near(true)):
                try:
                    got_atoms, canon = ref.read_rules(data)
                except ref.Refusal:
                    with self.assertRaises(OutsideDomain, msg=data):
                        HornRules.read(data)
                    continue
                read += 1
                value = HornRules.read(data)
                self.assertEqual(value.bytes(), data)
                self.assertEqual((value.atoms(), len(value)), (got_atoms, len(canon)))
                self.assertEqual([value.rule(i) for i in range(len(value))], [(list(b), h) for h, b in canon])
                self.assertEqual(value, HornRules(got_atoms, [(list(b), h) for h, b in canon]))
                closure = horn_closure(value)
                self.assertEqual(closure.bytes(), ref.closure_bytes(*ref.rounds(got_atoms, canon)))
            self.assertGreater(read, 1 if rules else 0, atoms)

    def test_closures_one_change_away_are_read_exactly_where_the_reference_reads_them(self):
        forged = Forged()
        for atoms, rules, _, _ in (E3, E4, E6, E2):
            built, _, canon, stage, reason = beside(atoms, rules)
            true = ref.closure_bytes(stage, reason)
            verdicts = [forged.judged(built, canon, data, (stage, reason)) for data in self.near(true)]
            self.assertEqual(forged.judged(built, canon, true, (stage, reason)), "passed")
            self.assertNotIn("passed", verdicts)
            self.assertIn("unread", verdicts)

    def test_a_header_whose_number_passes_any_width_is_refused(self):
        wide = (2**22 + 1, 2**24 + 1, 2**32, 2**32 + 4, 2**64, 2**64 + 4, 2**128 + 4, 10**40 + 4)
        for number in wide:
            for line in (f"horn-rules {number} 0 0", f"horn-rules 4 {number} 0", f"horn-rules 4 0 {number}",
                         f"horn-rules {number} {number} {number}"):
                data = (line + " " * (-(len(line) + 1) % 8) + "\n").encode()
                for more in (b"", bytes(8), bytes(32)):
                    with self.assertRaises(ref.Refusal):
                        ref.read_rules(data + more)
                    with self.assertRaises(OutsideDomain, msg=line):
                        HornRules.read(data + more)
            for line in (f"horn-closure {number} 0", f"horn-closure 4 {number}", f"horn-closure {number} {number}"):
                data = (line + " " * (-(len(line) + 1) % 8) + "\n").encode()
                for more in (b"", bytes(8), struct.pack("<II", 0, ref.NO_REASON) * 4):
                    with self.assertRaises(ref.Refusal):
                        ref.read_closure(data + more)
                    with self.assertRaises(OutsideDomain, msg=line):
                        HornClosure.read(data + more)
        # The controls: the same lines with numbers the bytes keep are read.
        self.assertEqual(HornRules.read(ref.rules_bytes(4, [])).atoms(), 4)
        self.assertEqual(HornClosure.read(ref.closure_bytes([0] * 4, [None] * 4)).atoms(), 4)


if __name__ == "__main__":
    unittest.main()
