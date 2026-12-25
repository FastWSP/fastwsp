"""The claim, the ruling in force and the exposure against a plain reference written apart
(`tests/reference/ledger.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small input, with the reference's answer and
its bytes beside the package's: every claim of a small set of inputs and verdicts; every set of 0 to 4 rulings of a
universe of 40 under two keys, every order of every set of up to 3 and every set given twice, and the checker given
every succession of up to two ids, under the key and under a third, on every list of up to 3 of 12 of them; every
list of 0 to 5 calls over three arguments against every list of 0 to 4 distinct differing arguments of four, at
every cut. Forged values, each refused by the checker, with the true one beside them, which
the checker accepts. And the caps, each at its edge and one past it.
"""
import hashlib
import importlib.util
import itertools
import random
import unittest
from fractions import Fraction
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.measure.ledger import (
    Claim,
    Exposure,
    Ledger,
    Ruling,
    Succession,
    exposure,
    first_break,
    in_force,
    verify_claim,
    verify_exposure,
    verify_in_force,
)

_spec = importlib.util.spec_from_file_location("ledger_reference", Path(__file__).parent / "reference" / "ledger.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

ZERO = ref.ZERO
VARIANT = {"OutsideDomain": OutsideDomain, "Overflow": Overflow}

# The worked claims of the design: inputs, length and digest.
C1 = ((b"2 + 2 = 4", b"", "sum", "holds", []), 355,
      "712b834b28c3c1f3eadfc220fef14df9c74a878524874b5d98723793364beec9")
C2 = ((b"every row is met", b"x 1/2\ngap 1/3\n", "lp::verify_feasible", "refused",
       ["row 2 is not met", "the gap is not\nabove zero"]), 451,
      "b42f9b529e1ab1d82973943fef82c29c27aba708e37f477185c1c6df7add48ac")
C3 = ((b"", b"", "c", "unevaluated", ["Overflow"]), 384,
      "ddd9203641058faa14c86558bd22bc3058a5df3669f32b5b81f3a32172a61da7")
C4 = ((b"a shape", b"no node", "shape", "nothing", []), 359,
      "986019719ad9ea6800aa567ece0174565d7abd60a72b14a2d67e27486ccdf86b")
CLAIMS = (C1, C2, C3, C4)
OTHER = "5" * 64


def built_claim(claim, certificate, checker, verdict, reasons):
    return Claim(claim, certificate, checker, verdict, reasons)


def put(rec, name, value):
    """The record with the value of one field replaced, written by the reference."""
    fs = ref.read(rec)
    return ref.record(fs[0][1], fs[1][1], [(n.decode(), value if n.decode() == name else v) for n, v in fs[3:]])


def pairs_of(rec):
    return [(n.decode(), v) for n, v in ref.read(rec)]


def write(pairs):
    return b"".join(n.encode() + b" " + str(len(v)).encode() + b"\n" + v + b"\n" for n, v in pairs)


class Claims(unittest.TestCase):
    def test_the_worked_claims_are_the_references_to_the_byte(self):
        for inputs, length, digest in CLAIMS:
            c = built_claim(*inputs)
            want = ref.claim_bytes(*inputs)
            self.assertEqual((c.bytes(), len(c.bytes()), c.digest()), (want, length, digest), inputs)
            claim, certificate, checker, verdict, reasons = inputs
            self.assertEqual((c.claim, c.claim_bytes, c.certificate, c.certificate_bytes),
                             (ref.sha(claim), len(claim), ref.sha(certificate), len(certificate)))
            self.assertEqual((c.checker, c.verdict, tuple(c.reasons), c.kind), (checker, verdict, tuple(reasons),
                                                                                "claim"))
            self.assertEqual(verify_claim(want, *inputs), [])

    def test_a_claim_record_chains_as_any_record_and_is_checked_wherever_it_stands(self):
        ledger = Ledger()
        for inputs, _, _ in (C1, C2):
            c = built_claim(*inputs)
            prev = ledger.head
            ledger.append(c.kind, c.fields())
            self.assertEqual(ledger.records[-1], ref.claim_bytes(*inputs, prev=prev))
            self.assertEqual(verify_claim(ledger.records[-1], *inputs), [])
        self.assertEqual(ledger.head, "7f075f1d4a69732a30a76c9f647d8e5d11f1cf2bbcb3281df305d047faa7fa73")
        ledger.end()
        self.assertEqual(ledger.head, "028ac708354e3a368a3df109e00db20d0420ffb0c3b5cf39bf0d25fd5a9ed491")
        self.assertIsNone(first_break(ledger.records))

    def test_every_small_claim_is_the_references_and_its_checker_tells_each_from_every_other(self):
        texts = [b"", b"a", b"ab", b"\xff\n"]
        checkers = ["c", "c d", "\u00e9\n"]
        shapes = [(v, rs) for v in ref.VERDICTS for rs in ([], [""], ["x"], ["x", "y\nz"])]
        made, n = [], 0
        for claim, certificate, checker, (verdict, reasons) in itertools.product(texts, texts[:3], checkers, shapes):
            why = ref.claim_refusal(checker, verdict, reasons)
            if why:
                with self.assertRaises(VARIANT[why]):
                    built_claim(claim, certificate, checker, verdict, reasons)
                self.assertNotEqual(verify_claim(ref.claim_bytes(claim, certificate, checker, verdict, reasons),
                                                 claim, certificate, checker, verdict, reasons), [])
                n += 1
                continue
            c = built_claim(claim, certificate, checker, verdict, reasons)
            self.assertEqual(c.bytes(), ref.claim_bytes(claim, certificate, checker, verdict, reasons))
            made.append(((claim, certificate, checker, verdict, reasons), c.bytes()))
        self.assertEqual((len(made), n), (288, 288))
        for inputs, rec in made:
            for other, other_rec in made:
                self.assertEqual(verify_claim(other_rec, *inputs) == [],
                                 ref.claim_holds(other_rec, *inputs), (inputs, other))
            moved = ref.claim_bytes(*inputs, prev=OTHER)
            self.assertEqual(verify_claim(moved, *inputs), [])

    def test_every_change_of_one_byte_of_a_worked_record_is_found_but_another_prev(self):
        for inputs, _, _ in CLAIMS:
            rec = ref.claim_bytes(*inputs)
            for i in range(len(rec)):
                for b in (0x30, 0x31, 0x61, 0x0a, 0x20, 0x7a, 0xff):
                    if rec[i] == b:
                        continue
                    forged = rec[:i] + bytes([b]) + rec[i + 1:]
                    self.assertEqual(verify_claim(forged, *inputs) == [], ref.claim_holds(forged, *inputs),
                                     (inputs, i, b))
            for cut in range(len(rec)):
                self.assertNotEqual(verify_claim(rec[:cut], *inputs), [], cut)
            self.assertNotEqual(verify_claim(rec + b"x 0\n\n", *inputs), [])

    def test_forged_claim_records_are_refused_and_the_true_one_passes(self):
        refused = controls = 0
        for inputs, _, _ in CLAIMS:
            claim, certificate, checker, verdict, reasons = inputs
            rec = ref.claim_bytes(*inputs)
            forged = []
            for name in ("in.claim", "in.certificate"):
                v = dict(pairs_of(rec))[name]
                forged.append(put(rec, name, (b"f" if v[:1] != b"f" else b"e") + v[1:]))
            for name in ("in.claim.bytes", "in.certificate.bytes", "out.reasons"):
                v = int(dict(pairs_of(rec))[name])
                forged += [put(rec, name, str(v + 1).encode())] + ([put(rec, name, str(v - 1).encode())] if v else [])
                forged += [put(rec, name, b"0" + str(v).encode()), put(rec, name, b"x"),
                           put(rec, name, b"99999999999999999999999"), put(rec, name, b"")]
            forged.append(put(rec, "in.checker", b"other"))
            forged += [put(rec, "out.verdict", w.encode()) for w in ref.VERDICTS if w != verdict]
            forged.append(put(rec, "out.verdict", verdict.upper().encode()))
            ps = pairs_of(rec)
            if reasons:
                forged.append(write(ps[:-1]))
                forged.append(write(ps[:-1] + [(ps[-1][0], ps[-1][1] + b"!")]))
            forged.append(write(ps + [(f"out.reason.{len(reasons)}", b"more")]))
            forged.append(write(ps + [("x", b"")]))
            for i in range(3, len(ps) - 1):
                swapped = list(ps)
                swapped[i], swapped[i + 1] = swapped[i + 1], swapped[i]
                forged.append(write(swapped))
            forged.append(write([("kind", b"claims")] + ps[1:]))
            forged.append(write(ps[:2] + [("streams", b"x")] + ps[3:]))
            forged.append(write(ps[:2] + [("streams", b"")] + ps[3:]))
            forged.append(write([("kind", b"claim"), ("prev", b"\xff" * 64)] + ps[2:]))
            forged.append(rec.replace(b"in.checker ", b"in.checker 0", 1))
            forged.append(rec[:-1])
            forged.append(b"")
            for f in forged:
                self.assertFalse(ref.claim_holds(f, *inputs), f)
                self.assertNotEqual(verify_claim(f, *inputs), [], f)
                refused += 1
            # The prev is not judged: the chain is first_break's.
            for prev in (ZERO, OTHER, "f" * 64, hashlib.sha256(b"x").hexdigest(), "g" * 64, "A" * 64, "0" * 63, ""):
                self.assertEqual(verify_claim(ref.claim_bytes(*inputs, prev=prev), *inputs), [])
                controls += 1
            for w in ref.VERDICTS:
                if w != verdict:
                    self.assertNotEqual(verify_claim(rec, claim, certificate, checker, w, reasons), [])
            for other in (claim + b"x", claim[:-1] if claim else b"x"):
                self.assertNotEqual(verify_claim(rec, other, certificate, checker, verdict, reasons), [])
                self.assertNotEqual(verify_claim(rec, claim, other if certificate != other else b"y", checker,
                                                 verdict, reasons), [])
        self.assertGreater(refused, 87)
        self.assertEqual(controls, 32)

    def test_the_claims_caps_at_their_edge_and_one_past(self):
        ok = built_claim(b"", b"", "c", "refused", ["r"] * ref.MAX_REASONS)
        self.assertEqual(ok.bytes(), ref.claim_bytes(b"", b"", "c", "refused", ["r"] * ref.MAX_REASONS))
        self.assertEqual(verify_claim(ok.bytes(), b"", b"", "c", "refused", ["r"] * ref.MAX_REASONS), [])
        big = ["x" * (ref.MAX_REASON_BYTES - 1)]
        self.assertEqual(len(built_claim(b"", b"", "c", "refused", big).bytes()),
                         len(ref.claim_bytes(b"", b"", "c", "refused", big)))
        for checker, reasons in (("", ["r"]), ("c", ["r"] * (ref.MAX_REASONS + 1)),
                                 ("c", ["x" * ref.MAX_REASON_BYTES]), ("cc", big)):
            with self.assertRaises(OutsideDomain):
                built_claim(b"", b"", checker, "refused", reasons)
            with self.assertRaises(OutsideDomain):
                verify_claim(b"", b"", b"", checker, "refused", reasons)
        for word in ("true", "Holds", "", "holds "):
            with self.assertRaises(OutsideDomain):
                built_claim(b"", b"", "c", word, [])
            with self.assertRaises(OutsideDomain):
                verify_claim(b"", b"", b"", "c", word, [])


# LEDGER-SUPERSEDE: the universe of every set of rulings tried, stated exactly.
H = hashlib.sha256(b"no ruling").hexdigest()


def universe():
    """40 rulings as (key, replaces, body): the 4 first rulings (k x, k y, l x, l y); the 16 that replace one of them,
    under each key with each body; the 4 that replace H, an id of no ruling (k x, k y, l x, l y); and for each of
    the 16 of the second layer, one that replaces it with its key and body z."""
    first = [(k, ZERO, b) for k in ("k", "l") for b in ("x", "y")]
    second = [(k, ref.ruling_id(*f), b) for f in first for k in ("k", "l") for b in ("x", "y")]
    lost = [(k, H, b) for k in ("k", "l") for b in ("x", "y")]
    third = [(s[0], ref.ruling_id(*s), "z") for s in second]
    return first + second + lost + third


def built_rulings(rs):
    return [Ruling(*r) for r in rs]


def succession_of(standing, replaces, ids, key):
    return ref.succession_bytes(key, standing, replaces, ids)


class Rulings(unittest.TestCase):
    def test_the_worked_rulings_and_answers(self):
        r1 = ("rate", ZERO, "1/4")
        self.assertEqual(Ruling(*r1).bytes(), ref.ruling_bytes(*r1))
        self.assertEqual(len(Ruling(*r1).bytes()), 127)
        self.assertEqual(Ruling(*r1).id, "270787297be224f1d06403db1c5bd33c79995fdb7ed414ba58f3660b3acd82f1")
        for rs, key, digest in (([], "rate", "324afda2b59eeeee99b1e3264a3597da98a4796fa287cb4becfeeb3375a8bae2"),
                                ([r1], "rate", "b65bda66c4738fcabf9666b76b58cd0abaa4274a909962415281b27dfd0a4cbd")):
            s = in_force(built_rulings(rs), key)
            self.assertEqual(s.digest(), digest)
            self.assertEqual(s.bytes(), succession_of(*ref.answer(rs, key), key))

    def test_read_gives_back_every_ruling_and_refuses_every_other_bytes(self):
        rs = universe() + [("a key\nwith a line", ZERO, ""), ("\u00e9", H, "body\n\n")]
        for r in rs:
            b = ref.ruling_bytes(*r)
            got = Ruling.read(b)
            self.assertEqual((got.key, got.replaces, got.body, got.bytes(), got.id), r + (b, ref.sha(b)))
        r1 = ref.ruling_bytes("rate", ZERO, "1/4")
        n = 0
        for i in range(len(r1)):
            for b in (0x30, 0x31, 0x41, 0x61, 0x0a, 0x20, 0x2d, 0xff):
                if r1[i] == b:
                    continue
                f = r1[:i] + bytes([b]) + r1[i + 1:]
                want = ref.read_ruling(f)
                if want is None:
                    with self.assertRaises(OutsideDomain, msg=(i, b)):
                        Ruling.read(f)
                    n += 1
                else:
                    self.assertEqual(Ruling.read(f).bytes(), f)
        for cut in range(len(r1)):
            with self.assertRaises(OutsideDomain):
                Ruling.read(r1[:cut])
        ps = pairs_of(r1)
        forged = [write([(n2 + "x" if j == k else n2, v) for k, (n2, v) in enumerate(ps)]) for j in range(5)]
        forged += [write(ps + [("x", b"")]), write(ps[:-1]), write(ps[:3] + ps[4:]),
                   write([ps[0], ps[1], ps[2], ps[4], ps[3]]),
                   r1.replace(b"in.body 3", b"in.body 03"), write([("kind", b"ruling")] + ps[1:3] + [("in.key", b"")]
                                                                  + ps[4:]),
                   write([("kind", b"ruling"), ("prev", b"-")] + ps[2:]),
                   write(ps[:3] + [("in.key", b"\xff")] + ps[4:]),
                   ref.claim_bytes(*C1[0]), b""]
        for f in forged:
            self.assertIsNone(ref.read_ruling(f))
            with self.assertRaises(OutsideDomain, msg=f):
                Ruling.read(f)
        self.assertGreater(n, 500)

    def test_the_constructors_refuse_as_the_reference(self):
        for key, replaces in (("", ZERO), ("k", ""), ("k", "-"), ("k", "0" * 63), ("k", "0" * 65),
                              ("k", ZERO.upper()[:-1] + "A"), ("k", "A" * 64), ("k", "g" * 64)):
            self.assertEqual(ref.ruling_refusal(key, replaces), "OutsideDomain")
            with self.assertRaises(OutsideDomain):
                Ruling(key, replaces, "b")
        a, b = sorted([ref.ruling_id("k", ZERO, "x"), ref.ruling_id("k", ZERO, "y")])
        pool = [None, ZERO, a, b, "A" * 64, ""]
        idss = [[], [a], [b], [a, b], [b, a], [a, a], [ZERO], ["-"], [a, b, H]]
        for key, standing, replaces, ids in itertools.product(("k", ""), ref.STANDINGS, pool, idss):
            why = ref.succession_refusal(key, standing, replaces, ids)
            if why:
                with self.assertRaises(OutsideDomain, msg=(key, standing, replaces, ids)):
                    Succession(key, standing, replaces, ids)
            else:
                s = Succession(key, standing, replaces, ids)
                self.assertEqual(s.bytes(), ref.succession_bytes(key, standing, replaces, ids))
                self.assertEqual((s.key, s.standing, s.replaces, tuple(s.ids)), (key, standing, replaces, tuple(ids)))
                self.assertEqual(s.in_force, ids[-1] if standing == "chain" else None)
        for word in ("true", "Chain", "", "chain "):
            with self.assertRaises(OutsideDomain):
                Succession("k", word, None, [a])
        with self.assertRaises(OutsideDomain):
            Succession("k", "chain", None, [a] * (ref.MAX_RULINGS + 1))

    def test_every_set_of_up_to_four_of_forty_under_two_keys_is_the_references_and_is_checked(self):
        u = universe()
        built = built_rulings(u)
        tally, n = {}, 0
        for size in range(5):
            for picked in itertools.combinations(range(len(u)), size):
                rs = [u[i] for i in picked]
                bs = [built[i] for i in picked]
                for key in ("k", "l"):
                    want = ref.answer(rs, key)
                    s = in_force(bs, key)
                    self.assertEqual(s.bytes(), succession_of(*want, key), (picked, key))
                    self.assertEqual(verify_in_force(bs, key, s), [], (picked, key))
                    tally[want[0]] = tally.get(want[0], 0) + 1
                    n += 1
                    if size <= 3:
                        for order in itertools.permutations(bs):
                            self.assertEqual(in_force(list(order), key).bytes(), s.bytes())
                    self.assertEqual(in_force(bs + bs, key).bytes(), s.bytes())
                    self.assertEqual(in_force(bs[::-1] + bs[:1], key).bytes(), s.bytes())
        self.assertEqual(n, 2 * 102091)
        self.assertEqual(sum(tally.values()), 204182)
        self.assertEqual(tally["absent"], 2 * sum(1 for size in range(5) for _ in itertools.combinations(range(20), size)))
        self.assertEqual(tally, {"absent": 12392, "chain": 7260, "fork": 8874, "missing": 175656})

    def test_a_fork_stays_a_fork_and_a_key_once_present_stays_present_when_lists_are_joined(self):
        u = universe()
        built = built_rulings(u)
        rng = random.Random(1016)
        for _ in range(1016):
            a = rng.sample(range(len(u)), rng.randrange(0, 6))
            b = rng.sample(range(len(u)), rng.randrange(0, 6))
            for key in ("k", "l"):
                on_a = in_force([built[i] for i in a], key).standing
                joined = in_force([built[i] for i in a + b], key)
                self.assertEqual(joined.bytes(), succession_of(*ref.answer([u[i] for i in a + b], key), key))
                if on_a == "fork":
                    self.assertEqual(joined.standing, "fork")
                if on_a != "absent":
                    self.assertNotEqual(joined.standing, "absent")
                self.assertEqual(in_force([built[i] for i in b + a], key).bytes(), joined.bytes())

    def test_the_checker_accepts_exactly_the_true_statements_on_small_lists(self):
        u = universe()
        small = [u[i] for i in (0, 1, 2, 4, 5, 6, 8, 16, 20, 21, 24, 36)]
        built = {r: Ruling(*r) for r in small}
        accepted = rejected = 0
        for size in range(4):
            for rs in itertools.combinations(small, size):
                bs = [built[r] for r in rs]
                for key in ("k", "l"):
                    ids = sorted({ref.ruling_id(*r) for r in rs if r[0] == key})
                    seqs = [list(p) for m in range(3) for p in itertools.permutations(ids + [H], m)]
                    pool = [None, ZERO, H] + ids + [ref.ruling_id(*r) for r in rs if r[0] != key][:1]
                    for standing, replaces, seq in itertools.product(ref.STANDINGS, pool, seqs):
                        for k2 in (key, "m"):
                            if ref.succession_refusal(k2, standing, replaces, seq):
                                continue
                            s = Succession(k2, standing, replaces, seq)
                            want = ref.true_statement(rs, key, k2, standing, replaces, seq)
                            got = verify_in_force(bs, key, s)
                            self.assertEqual(got == [], want, (rs, key, k2, standing, replaces, seq, got))
                            accepted += want
                            rejected += not want
                    s = in_force(bs, key)
                    self.assertEqual(verify_in_force(bs, key, s), [])
                    self.assertEqual(verify_in_force(bs[::-1] + bs, key, s), [])
        self.assertEqual((accepted, rejected), (421, 30875))

    def test_forged_answers_on_a_chain_of_three_are_refused(self):
        a = ("rate", ZERO, "1/4")
        b = ("rate", ref.ruling_id(*a), "1/5")
        c = ("rate", ref.ruling_id(*b), "1/8")
        fork = ("rate", ref.ruling_id(*a), "1/6")
        ia, ib, ic, i_fork = (ref.ruling_id(*r) for r in (a, b, c, fork))
        rs = built_rulings([a, b, c])
        self.assertEqual(tuple(in_force(rs, "rate").ids), (ia, ib, ic))
        forged = [Succession("rate", "chain", None, [ia, ib]), Succession("rate", "chain", None, [ib, ic]),
                  Succession("rate", "chain", None, [ia, ic, ib]), Succession("rate", "chain", None, [ia, ib, ic, i_fork]),
                  Succession("rate", "chain", None, [ia, i_fork, ic]), Succession("rate", "absent", None, []),
                  Succession("rate", "fork", ia, sorted([ib, i_fork])), Succession("rate", "missing", ia, [ib]),
                  Succession("rat", "chain", None, [ia, ib, ic]), Succession("rate", "chain", None, [ia])]
        for s in forged:
            self.assertNotEqual(verify_in_force(rs, "rate", s), [], s.bytes())
        for control in (rs[::-1], rs + rs, [rs[1], rs[2], rs[0]]):
            self.assertEqual(verify_in_force(control, "rate", Succession("rate", "chain", None, [ia, ib, ic])), [])

    def test_the_cap_of_rulings_at_its_edge_and_one_past(self):
        chain, prev = [], ZERO
        for i in range(ref.MAX_RULINGS):
            r = Ruling("k", prev, str(i))
            chain.append(r)
            prev = r.id
        other = [Ruling("o", ZERO, "x"), Ruling("o", ZERO, "y")]
        s = in_force(chain + other, "k")
        self.assertEqual((s.standing, len(s.ids), s.in_force), ("chain", ref.MAX_RULINGS, prev))
        self.assertEqual(verify_in_force(other + chain, "k", s), [])
        self.assertEqual(in_force(chain + other, "o").standing, "fork")
        past = chain + [chain[0]]
        with self.assertRaises(OutsideDomain):
            in_force(past, "k")
        with self.assertRaises(OutsideDomain):
            verify_in_force(past, "k", s)
        half = chain[:40000]
        self.assertEqual(in_force(half, "k").standing, "chain")
        with self.assertRaises(OutsideDomain):
            in_force(half + half, "k")
        for key in ("",):
            with self.assertRaises(OutsideDomain):
                in_force([], key)
            with self.assertRaises(OutsideDomain):
                verify_in_force([], key, Succession("k", "absent", None, []))


class Exposures(unittest.TestCase):
    ARGS = (b"a", b"b", b"c", b"d")

    def built_is_ref(self, calls, differ):
        why = ref.exposure_refusal(calls, differ)
        if why:
            with self.assertRaises(VARIANT[why]):
                exposure(calls, differ)
            with self.assertRaises(VARIANT[why]):
                verify_exposure(calls, differ, Exposure(0, ZERO, ZERO, []))
            return None
        n, cd, dd, cs = ref.exposure_of(calls, differ)
        e = exposure(calls, differ)
        self.assertEqual(e.bytes(), ref.exposure_bytes(n, cd, dd, cs), (calls, differ))
        self.assertEqual((e.calls, e.calls_digest, e.differ_digest, tuple(e.counts)), (n, cd, dd, tuple(cs)))
        self.assertEqual((e.exposed, e.met, e.sight, e.share),
                         (sum(cs), sum(1 for c in cs if c), ref.sight(n, cs), ref.share(n, cs)))
        self.assertEqual(e.digest(), ref.sha(e.bytes()))
        self.assertEqual(verify_exposure(calls, differ, e), [])
        return e

    def test_the_worked_exposures(self):
        a, b, c, z = b"a", b"b", b"c", b"z"
        for calls, differ, digest in (
                ([a, b, a, c], [a, z], "69b13d2705eb7ee42ebe10affa95738d14f22edc12225f07cbcdd2876f6afd30"),
                ([b, c], [a], "085257dd59b6c2ff03a4d6e4c6c9ad128490f75626cdebc2f6b60ad9b13b58ef"),
                ([], [a], "f113157da3d7e5b510c7f4261d3566eb189f5d441b1a8684742b7ea7318bf02e"),
                ([a], [], "bd6e1e544f4874167b21431f4934dee8d3f8a595e76bdfb408821b21f9bdc1cd"),
                ([], [], "28c72421da885bbb8612b518e96499a842a211030c4f78cde7e882bf096975c8"),
                ([b""], [b""], "26ad0792851d1f8d41511498949bcce77b1eaaa1dfac613d63c02d36f1973c6a"),
                ([a, b, c, a, b, a], [c, a, b], "3462c8673cdc226afa176d926baeecc784d9de1e17dcd2c60de7c13e5f632390"),
                ([b"\xff\x00", b"a\n"], [b"a\n", b"\xff\x00", b"a"],
                 "fbf38914ba23ff60568a4d495574495d48e62ddaa1f3b110894ab50830eed278")):
            self.assertEqual(self.built_is_ref(calls, differ).digest(), digest)
        with self.assertRaises(OutsideDomain):
            exposure([a], [a, a])

    def test_every_small_list_of_calls_against_every_small_set_of_differing_arguments(self):
        call_lists = [list(c) for n in range(6) for c in itertools.product(self.ARGS[:3], repeat=n)]
        differ_lists = [list(d) for n in range(5) for d in itertools.permutations(self.ARGS, n)]
        self.assertEqual((len(call_lists), len(differ_lists)), (364, 65))
        tally = {}
        for calls in call_lists:
            for differ in differ_lists:
                e = self.built_is_ref(calls, differ)
                tally[e.sight] = tally.get(e.sight, 0) + 1
                for cut in range(len(calls) + 1):
                    left, right = exposure(calls[:cut], differ), exposure(calls[cut:], differ)
                    self.assertEqual(tuple(x + y for x, y in zip(left.counts, right.counts)), e.counts)
                back = exposure(calls[::-1], differ)
                self.assertEqual((back.calls, back.differ_digest, back.counts, back.exposed, back.met, back.sight,
                                  back.share), (e.calls, e.differ_digest, e.counts, e.exposed, e.met, e.sight,
                                                e.share))
                self.assertEqual(back.calls_digest, ref.list_digest(calls[::-1]))
        self.assertEqual(tally, {"nothing": 364, "blind": 1105, "exposed": 22191})

    def test_forged_exposures_are_refused_and_the_true_one_passes(self):
        rng = random.Random(9)
        call_lists = [list(c) for n in range(5) for c in itertools.product(self.ARGS[:3], repeat=n)]
        differ_lists = [list(d) for n in range(4) for d in itertools.permutations(self.ARGS, n)]
        refused = 0
        for calls in call_lists:
            for differ in rng.sample(differ_lists, 6):
                n, cd, dd, cs = ref.exposure_of(calls, differ)
                self.assertEqual(verify_exposure(calls, differ, Exposure(n, cd, dd, cs)), [])
                shuffled = calls[::-1]
                self.assertEqual(verify_exposure(shuffled, differ, Exposure(n, ref.list_digest(shuffled), dd, cs)),
                                 [])
                forged = [(n + 1, cd, dd, cs), (n - 1, cd, dd, cs) if n else None,
                          (n, cd[:-1] + ("0" if cd[-1] != "0" else "1"), dd, cs),
                          (n, cd, dd[:-1] + ("0" if dd[-1] != "0" else "1"), cs),
                          (n, dd, cd, cs) if cd != dd else None, (n, cd, dd, cs + [0]), (n, cd, dd, cs[:-1]) if cs else None]
                for i in range(len(cs)):
                    forged.append((n + 1, cd, dd, cs[:i] + [cs[i] + 1] + cs[i + 1:]))
                    if cs[i]:
                        forged.append((n, cd, dd, cs[:i] + [cs[i] - 1] + cs[i + 1:]))
                    for j in range(i + 1, len(cs)):
                        if cs[i] != cs[j]:
                            sw = list(cs)
                            sw[i], sw[j] = sw[j], sw[i]
                            forged.append((n, cd, dd, sw))
                for f in forged:
                    if f is None or ref.value_refusal(*f):
                        continue
                    self.assertNotEqual(verify_exposure(calls, differ, Exposure(*f)), [], (calls, differ, f))
                    refused += 1
        self.assertGreater(refused, 3000)

    def test_the_values_constructor_refuses_as_the_reference_at_the_extremes(self):
        m = ref.U64
        for calls, cs in ((m, [m]), (m, [1]), (m, [m - 1]), (m, [m - 1, 1]), (m, [0] * 3), (0, []), (0, [0]),
                          (1, [1]), (2, [1, 1]), (m, [m, 1]), (1, [2]), (0, [1]), (m, [1 << 63, 1 << 63]),
                          (5, [0] * (ref.MAX_DIFFER + 1)), (5, [0] * ref.MAX_DIFFER)):
            why = ref.value_refusal(calls, ZERO, OTHER, cs)
            if why:
                with self.assertRaises(VARIANT[why], msg=(calls, len(cs))):
                    Exposure(calls, ZERO, OTHER, cs)
                continue
            e = Exposure(calls, ZERO, OTHER, cs)
            self.assertEqual(e.bytes(), ref.exposure_bytes(calls, ZERO, OTHER, cs))
            self.assertEqual(e.share, ref.share(calls, cs))
        self.assertEqual(Exposure(m, ZERO, ZERO, [1]).share, Fraction(1, m))
        for bad in ("", "-", ZERO[:-1], ZERO + "0", ZERO.upper()[:-1] + "A", "g" * 64):
            with self.assertRaises(OutsideDomain):
                Exposure(0, bad, ZERO, [])
            with self.assertRaises(OutsideDomain):
                Exposure(0, ZERO, bad, [])
        for wrong, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (-1, OutsideDomain),
                               (2 ** 64, Overflow), (2 ** 127 - 1, Overflow), (-2 ** 127, OutsideDomain)):
            with self.assertRaises(variant, msg=wrong):
                Exposure(wrong, ZERO, ZERO, [])
            with self.assertRaises(variant, msg=wrong):
                Exposure(2, ZERO, ZERO, [wrong])

    def test_the_caps_of_exposure_at_their_edge_and_one_past(self):
        differ = [i.to_bytes(2, "big") for i in range(ref.MAX_DIFFER)]
        e = exposure([], differ)
        self.assertEqual((e.sight, len(e.counts), sum(e.counts), e.share), ("blind", ref.MAX_DIFFER, 0, None))
        self.assertEqual(verify_exposure([], differ, e), [])
        with self.assertRaises(OutsideDomain):
            exposure([], differ + [b"\x80\x00\x00"])
        calls = [i.to_bytes(2, "big") for i in range(ref.MAX_DIFFER)]
        e = exposure(calls, differ)
        self.assertEqual((e.exposed, e.met, e.share), (ref.MAX_DIFFER, ref.MAX_DIFFER, 1))
        with self.assertRaises(OutsideDomain):
            exposure(calls + [b""], differ)
        with self.assertRaises(OutsideDomain):
            verify_exposure(calls + [b""], differ, e)
        d, c = differ[:1024], calls[:1024]
        self.assertEqual(self.built_is_ref(c, d).exposed, 1024)
        with self.assertRaises(OutsideDomain):
            exposure([b"a"], [b"a", b"b", b"a"])
        with self.assertRaises(OutsideDomain):
            verify_exposure([b"a"], [b"a", b"b", b"a"], Exposure(1, ZERO, ZERO, [1, 0, 0]))


if __name__ == "__main__":
    unittest.main()
